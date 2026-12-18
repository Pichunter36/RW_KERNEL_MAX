#pragma once
// R8-RC75 / AA2-S1C. Real Streamline 2.14.16 SDK DLAA frame evaluation.
// Developer-only GPU test: successful API calls do not prove Windows visual acceptance.
// The official NVIDIA SDK headers are REQUIRED for RW_ENABLE_NVIDIA_STREAMLINE.
// Default builds do not depend on NVIDIA and never load arbitrary DLLs.
#include <cstdint>
#include <cstdio>
#include <filesystem>
#include <string>
#include <mutex>
#include <cstring>
#include "rw_raster_nvidia_camera.h"
#include "rw_raster_rr_camera_packet.h"
#include "../rt_beauty/rw_rt_reconstruction_contract.h"
#include "rw_raster_nvidia_frame_policy.h"
#include <windows.h>
#include <d3d12.h>
#include <dxgi1_6.h>

#if defined(RW_ENABLE_NVIDIA_STREAMLINE)
#include <sl.h>
#include <sl_dlss.h>
#include <sl_dlss_d.h>
#endif

namespace rw_raster_nvidia {
namespace fs=std::filesystem;
struct Status {
    bool compiled=false,requested=false,loaded=false,initialized=false;
    bool device_bound=false,dlss_supported=false,dlss_evaluated=false;
    bool rr_supported=false,rr_optimal_settings_available=false,rr_evaluated=false; // RR-1C: SDK call stays unavailable to production until RR-1D
    int32_t sdk_result=0;
    char detail[128]="RW_NV_NOT_REQUESTED";
};
inline fs::path runtime_directory(){
    wchar_t exe[MAX_PATH]{};
    const DWORD n=GetModuleFileNameW(nullptr,exe,MAX_PATH);
    return n&&n<MAX_PATH?fs::path(exe).parent_path()/L"streamline":fs::path{};
}
inline bool runtime_installed(){
    const auto dir=runtime_directory();
    if(dir.empty())return false;
    for(const auto* name:{L"sl.interposer.dll",L"sl.common.dll",L"sl.dlss.dll",L"nvngx_dlss.dll"}){
        std::error_code ec;
        if(!fs::is_regular_file(dir/name,ec)||ec)return false;
    }
    return true;
}
// RR plugin stays unloaded until the GPU integration stage. No ENV opt-in.
inline bool rr_feature_enabled() noexcept {
    if(!rw_rt_reconstruction::rr_activation_available())return false;
    const auto dir=runtime_directory();
    for(const auto* name:{L"sl.dlss_d.dll",L"nvngx_dlssd.dll"}){
        std::error_code ec;if(!fs::is_regular_file(dir/name,ec)||ec)return false;
    }return true;
}
inline void message(Status& s,const char* text){
    std::snprintf(s.detail,sizeof(s.detail),"%.127s",text);
}
// RR-1C: exact already-produced GPU resources, not a reconstructed post-NRD
// approximation. The producer records on the SAME D3D12 command list.
// Slots 0..6 match Rr1bGuideProducer::Slot; validity slot 6 is diagnostic
// and intentionally never tagged as an NVIDIA input.
struct RrFrameResources {
    ID3D12Resource* noisy_hdr=nullptr;
    ID3D12Resource* output_hdr=nullptr;
    ID3D12Resource* diffuse_albedo=nullptr;
    ID3D12Resource* specular_albedo=nullptr;
    ID3D12Resource* normal_roughness=nullptr;
    ID3D12Resource* linear_depth=nullptr;
    ID3D12Resource* motion=nullptr;
    ID3D12Resource* specular_hit_distance=nullptr;
    uint32_t input_width=0,input_height=0;
    uint32_t output_width=0,output_height=0;
};
class Bridge;
// SL is process-global. Main viewport and Material Preview may share a DLL but
// never initialize SL twice or bind two different D3D12 devices.
inline std::mutex global_sdk_mutex;
inline Bridge* global_sdk_owner=nullptr;
class Bridge {
    Status status_{};
#if defined(RW_ENABLE_NVIDIA_STREAMLINE)
    HMODULE module_=nullptr;
    PFun_slInit* init_=nullptr;
    PFun_slShutdown* shutdown_=nullptr;
    PFun_slSetD3DDevice* set_device_=nullptr;
    PFun_slIsFeatureSupported* is_supported_=nullptr;
    PFun_slGetFeatureFunction* get_feature_=nullptr;
    PFun_slGetNewFrameToken* frame_token_=nullptr;
    PFun_slSetConstants* set_constants_=nullptr;
    PFun_slSetTagForFrame* set_tags_=nullptr;
    PFun_slEvaluateFeature* evaluate_=nullptr;
    PFun_slFreeResources* free_resources_=nullptr;
    PFun_slDLSSSetOptions* set_dlss_options_=nullptr;
    PFun_slDLSSGetOptimalSettings* get_optimal_settings_=nullptr;
    PFun_slDLSSDGetOptimalSettings* get_rr_optimal_settings_=nullptr;
    PFun_slDLSSDSetOptions* set_rr_options_=nullptr;
    bool owns_init_=false;
    bool rr_options_active_=false,rr_resources_touched_=false;
    uint32_t rr_cached_quality_=~0u,rr_cached_out_w_=0,rr_cached_out_h_=0,rr_cached_in_w_=0,rr_cached_in_h_=0;
#endif
public:
    Bridge()=default;
    Bridge(const Bridge&)=delete;
    Bridge& operator=(const Bridge&)=delete;
    const Status& status() const noexcept {return status_;}
    // RR-1A: query the actual Streamline RR feature for a chosen quality.
    // This method does NOT evaluate RR; no noisy HDR/guides are wired yet.
    enum class RrQuality : uint8_t { Performance, Balanced, Quality };
    bool rr_optimal_render_extent(RrQuality quality,uint32_t out_w,uint32_t out_h,
                                  uint32_t& in_w,uint32_t& in_h) noexcept {
#if defined(RW_ENABLE_NVIDIA_STREAMLINE)
        if(!status_.rr_supported || !get_rr_optimal_settings_ ||
           !out_w || !out_h || out_w>8192u || out_h>8192u)return false;
        if(rr_cached_quality_==static_cast<uint32_t>(quality)&&rr_cached_out_w_==out_w&&rr_cached_out_h_==out_h){
            in_w=rr_cached_in_w_;in_h=rr_cached_in_h_;return true;
        }
        sl::DLSSDOptions options{};
        options.mode=quality==RrQuality::Performance?sl::DLSSMode::eMaxPerformance:
                     quality==RrQuality::Balanced?sl::DLSSMode::eBalanced:sl::DLSSMode::eMaxQuality;
        options.outputWidth=out_w;options.outputHeight=out_h;
        options.colorBuffersHDR=sl::Boolean::eTrue;
        sl::DLSSDOptimalSettings settings{};
        const auto result=get_rr_optimal_settings_(options,settings);
        status_.sdk_result=static_cast<int32_t>(result);
        if(result!=sl::Result::eOk){message(status_,"RW_RR1A_OPTIMAL_SETTINGS_FAILED");return false;}
        if(!settings.optimalRenderWidth || !settings.optimalRenderHeight ||
           settings.optimalRenderWidth>out_w || settings.optimalRenderHeight>out_h ||
           uint64_t(settings.optimalRenderWidth)*settings.optimalRenderHeight>16777216u){
            message(status_,"RW_RR1A_EXTENT_OUT_OF_CONTRACT");return false;
        }
        in_w=settings.optimalRenderWidth;in_h=settings.optimalRenderHeight;
        rr_cached_quality_=static_cast<uint32_t>(quality);rr_cached_out_w_=out_w;rr_cached_out_h_=out_h;
        rr_cached_in_w_=in_w;rr_cached_in_h_=in_h;
        return true;
#else
        (void)quality;(void)out_w;(void)out_h;(void)in_w;(void)in_h;return false;
#endif
    }
    // NVIDIA SDK determines the internal resolution; never hand-roll an arbitrary
    // SR ratio. The output extent remains the native DComp viewport.
    bool quality_render_extent(uint32_t out_w,uint32_t out_h,
                               uint32_t& in_w,uint32_t& in_h) noexcept {
#if defined(RW_ENABLE_NVIDIA_STREAMLINE)
        if(!status_.dlss_supported||!get_optimal_settings_||!out_w||!out_h||
           out_w>8192u||out_h>8192u)return false;
        sl::DLSSOptions options{};
        options.mode=sl::DLSSMode::eMaxQuality;
        options.outputWidth=out_w;options.outputHeight=out_h;
        options.qualityPreset=sl::DLSSPreset::ePresetK;
        options.colorBuffersHDR=sl::Boolean::eTrue;
        options.useAutoExposure=sl::Boolean::eTrue;
        sl::DLSSOptimalSettings optimal{};
        const auto result=get_optimal_settings_(options,optimal);
        status_.sdk_result=static_cast<int32_t>(result);
        if(result!=sl::Result::eOk){message(status_,"RC81_SR_OPTIMAL_SETTINGS_FAILED");return false;}
        if(!optimal.optimalRenderWidth||!optimal.optimalRenderHeight||
           optimal.optimalRenderWidth>out_w||optimal.optimalRenderHeight>out_h||
           uint64_t(optimal.optimalRenderWidth)*optimal.optimalRenderHeight>16777216u)return false;
        in_w=optimal.optimalRenderWidth;in_h=optimal.optimalRenderHeight;
        return in_w<out_w&&in_h<out_h;
#else
        (void)out_w;(void)out_h;(void)in_w;(void)in_h;return false;
#endif
    }
    // Only called from the existing single D3D12 raster command list.
    // This is NOT a DLAA acceptance claim until the GPU fence and Wry Present
    // complete and Windows NVIDIA visual/debug checks pass.
    bool evaluate_frame(ID3D12GraphicsCommandList* command,
        ID3D12Resource* hdr, ID3D12Resource* depth,
        ID3D12Resource* velocity, ID3D12Resource* output,
        const CameraState& camera, const uint32_t width,
        const uint32_t height, const float jitter_x,
        const float jitter_y, const uint32_t frame_id,
        const bool super_resolution=false,
        const uint32_t output_width=0u,const uint32_t output_height=0u){
#if defined(RW_ENABLE_NVIDIA_STREAMLINE)
        const uint32_t out_w=super_resolution?output_width:width;
        const uint32_t out_h=super_resolution?output_height:height;
        if(!status_.dlss_supported||!get_feature_||!frame_token_||
           !set_constants_||!set_tags_||!evaluate_||!set_dlss_options_||
           !command||!hdr||!depth||!velocity||!output||
           !camera.sdk_supported_projection()||!width||!height||width>8192||height>8192||
           !out_w||!out_h||out_w>8192||out_h>8192||
           (super_resolution&&(width>=out_w||height>=out_h))){
            message(status_,"RW08_RC75_NV_EVAL_INPUTS_NOT_READY");return false;
        }
        const auto validate=[&](ID3D12Resource* resource,DXGI_FORMAT format,
                                D3D12_RESOURCE_FLAGS flag,uint32_t w,uint32_t h){
            const auto d=resource->GetDesc();
            return d.Dimension==D3D12_RESOURCE_DIMENSION_TEXTURE2D &&
                d.Width==w&&d.Height==h&&d.Format==format&&
                d.SampleDesc.Count==1&&d.DepthOrArraySize==1&&
                ((d.Flags&flag)==flag);
        };
        if(!validate(hdr,DXGI_FORMAT_R16G16B16A16_FLOAT,D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET,width,height)||
           !validate(depth,DXGI_FORMAT_R32_TYPELESS,D3D12_RESOURCE_FLAG_ALLOW_DEPTH_STENCIL,width,height)||
           !validate(velocity,DXGI_FORMAT_R16G16_FLOAT,D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET,width,height)||
           !validate(output,DXGI_FORMAT_R16G16B16A16_FLOAT,D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS,out_w,out_h)){
            message(status_,"RW08_RC75_NV_RESOURCE_MISMATCH");return false;
        }
        sl::FrameToken* token=nullptr;
        auto result=frame_token_(token,&frame_id);
        status_.sdk_result=static_cast<int32_t>(result);
        if(result!=sl::Result::eOk||!token){message(status_,"RW08_RC75_NV_FRAME_TOKEN_FAILED");return false;}
        const sl::ViewportHandle viewport(1u);
        sl::DLSSOptions options{};
        options.mode=super_resolution?sl::DLSSMode::eMaxQuality:sl::DLSSMode::eDLAA;
        options.outputWidth=out_w;options.outputHeight=out_h;
        options.qualityPreset=sl::DLSSPreset::ePresetK;
        options.dlaaPreset=sl::DLSSPreset::ePresetK;
        options.colorBuffersHDR=sl::Boolean::eTrue;
        options.useAutoExposure=sl::Boolean::eTrue;
        options.alphaUpscalingEnabled=sl::Boolean::eFalse;
        result=set_dlss_options_(viewport,options);
        status_.sdk_result=static_cast<int32_t>(result);
        if(result!=sl::Result::eOk){message(status_,"RW08_RC75_NV_DLAA_OPTIONS_FAILED");return false;}
        sl::Constants constants{};
        std::memcpy(&constants.cameraViewToClip,camera.view_to_clip_row.data(),64u);
        std::memcpy(&constants.clipToCameraView,camera.clip_to_view_row.data(),64u);
        std::memcpy(&constants.clipToPrevClip,camera.clip_to_prev_clip_row.data(),64u);
        std::memcpy(&constants.prevClipToClip,camera.prev_clip_to_clip_row.data(),64u);
        constants.jitterOffset={jitter_x,jitter_y};
        // NVIDIA DLSS maps CURRENT pixel -> PREVIOUS pixel, while the shared
        // RC59 velocity texture stores currentPx - previousPx. The negative
        // SDK scale converts direction and normalizes pixels to [-1,1].
        // Never reverse the shared texture: RC65/66 Temporal AA needs it.
        const auto mv_scale=sdk_motion_scale(width,height);
        constants.mvecScale={mv_scale.x,mv_scale.y};
        const auto& iv=camera.inverse_view_column;
        constants.cameraPos={iv[12],iv[13],iv[14]};
        constants.cameraRight={iv[0],iv[1],iv[2]};
        constants.cameraUp={iv[4],iv[5],iv[6]};
        constants.cameraFwd={iv[8],iv[9],iv[10]};
        constants.cameraNear=camera.near_mm;constants.cameraFar=camera.far_mm;
        if(camera.sdk_perspective)constants.cameraFOV=camera.fov_rad;
        constants.cameraAspectRatio=camera.aspect;
        constants.depthInverted=sl::Boolean::eFalse;
        constants.cameraMotionIncluded=sl::Boolean::eTrue;
        constants.motionVectors3D=sl::Boolean::eFalse;
        constants.motionVectorsJittered=sl::Boolean::eFalse;
        constants.motionVectorsDilated=sl::Boolean::eFalse;
        constants.reset=camera.reset?sl::Boolean::eTrue:sl::Boolean::eFalse;
        constants.orthographicProjection=camera.sdk_orthographic?sl::Boolean::eTrue:sl::Boolean::eFalse;
        result=set_constants_(constants,*token,viewport);
        status_.sdk_result=static_cast<int32_t>(result);
        if(result!=sl::Result::eOk){message(status_,"RW08_RC75_NV_SET_CONSTANTS_FAILED");return false;}
        // Tagged states must match the actual state at the Evaluate boundary;
        // SDK owns any transitions it needs while processing tagged resources.
        sl::Resource color_in(sl::ResourceType::eTex2d,hdr,
            static_cast<uint32_t>(D3D12_RESOURCE_STATE_RENDER_TARGET));
        sl::Resource color_out(sl::ResourceType::eTex2d,output,
            static_cast<uint32_t>(D3D12_RESOURCE_STATE_UNORDERED_ACCESS));
        sl::Resource z(sl::ResourceType::eTex2d,depth,
            static_cast<uint32_t>(D3D12_RESOURCE_STATE_DEPTH_WRITE));
        sl::Resource motion(sl::ResourceType::eTex2d,velocity,
            static_cast<uint32_t>(D3D12_RESOURCE_STATE_RENDER_TARGET));
        const sl::Extent input_extent{0u,0u,width,height};
        const sl::Extent output_extent{0u,0u,out_w,out_h};
        const sl::ResourceTag tags[]={
            {&color_in,sl::kBufferTypeScalingInputColor,sl::ResourceLifecycle::eValidUntilEvaluate,&input_extent},
            {&color_out,sl::kBufferTypeScalingOutputColor,sl::ResourceLifecycle::eValidUntilEvaluate,&output_extent},
            {&z,sl::kBufferTypeDepth,sl::ResourceLifecycle::eValidUntilEvaluate,&input_extent},
            {&motion,sl::kBufferTypeMotionVectors,sl::ResourceLifecycle::eValidUntilEvaluate,&input_extent}
        };
        result=set_tags_(*token,viewport,tags,4u,command);
        status_.sdk_result=static_cast<int32_t>(result);
        if(result!=sl::Result::eOk){message(status_,"RW08_RC75_NV_RESOURCE_TAG_FAILED");return false;}
        const sl::BaseStructure* inputs[]={&viewport};
        result=evaluate_(sl::kFeatureDLSS,*token,inputs,1u,command);
        status_.sdk_result=static_cast<int32_t>(result);
        if(result!=sl::Result::eOk){message(status_,"RW08_RC75_NV_EVALUATE_FAILED");return false;}
        status_.dlss_evaluated=true;
        message(status_,"RW08_RC75_NV_EVALUATED_PENDING_GPU_FENCE_AND_WINDOWS_QA");
        return true;
#else
        (void)command;(void)hdr;(void)depth;(void)velocity;(void)output;
        (void)camera;(void)width;(void)height;(void)jitter_x;(void)jitter_y;(void)frame_id;
        (void)super_resolution;(void)output_width;(void)output_height;
        return false;
#endif
    }
    // Only called after the raster fence has completed (submit() waits).
    // RR-1C: actual Streamline DLSS Ray Reconstruction evaluation adapter.
    // There is intentionally NO production caller until RR-1D supplies a
    // low-resolution DXR render and a native-size DComp output. This method
    // cannot accept native-1x RT inputs or fabricate a denoised image.
    // The caller must own/fence all resources and restore CL state afterward.
    bool evaluate_rr_frame(ID3D12GraphicsCommandList* command,
        const RrFrameResources& f,const CameraState& camera,
        RrQuality quality,float jitter_x,float jitter_y,uint32_t frame_id){
#if defined(RW_ENABLE_NVIDIA_STREAMLINE)
        if(!status_.rr_supported||!status_.rr_optimal_settings_available||
           !frame_token_||!set_constants_||!set_tags_||!evaluate_||
           !set_rr_options_||!set_dlss_options_||!command||!camera.sdk_supported_projection()||
           !f.input_width||!f.input_height||!f.output_width||!f.output_height||
           f.input_width>=f.output_width||f.input_height>=f.output_height){
            message(status_,"RW_RR1C_INPUT_OR_FEATURE_NOT_READY");return false;
        }
        uint32_t optimal_w=0,optimal_h=0;
        if(!rr_optimal_render_extent(quality,f.output_width,f.output_height,optimal_w,optimal_h)||
           f.input_width!=optimal_w||f.input_height!=optimal_h){
            message(status_,"RW_RR1C_SDK_OPTIMAL_RENDER_EXTENT_REQUIRED");return false;
        }
        const auto tex=[&](ID3D12Resource* r,DXGI_FORMAT format,uint32_t w,uint32_t h,
                           D3D12_RESOURCE_FLAGS required)->bool{
            if(!r)return false;
            const auto d=r->GetDesc();
            return d.Dimension==D3D12_RESOURCE_DIMENSION_TEXTURE2D &&
                d.Width==w&&d.Height==h&&d.DepthOrArraySize==1u&&
                d.MipLevels==1u&&d.SampleDesc.Count==1u&&d.Format==format&&
                (d.Flags&required)==required;
        };
        const uint32_t w=f.input_width,h=f.input_height;
        if(!tex(f.noisy_hdr,DXGI_FORMAT_R32G32B32A32_FLOAT,w,h,D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS)||
           !tex(f.output_hdr,DXGI_FORMAT_R16G16B16A16_FLOAT,f.output_width,f.output_height,D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS)||
           !tex(f.diffuse_albedo,DXGI_FORMAT_R16G16B16A16_FLOAT,w,h,D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS)||
           !tex(f.specular_albedo,DXGI_FORMAT_R16G16B16A16_FLOAT,w,h,D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS)||
           !tex(f.normal_roughness,DXGI_FORMAT_R16G16B16A16_FLOAT,w,h,D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS)||
           !tex(f.linear_depth,DXGI_FORMAT_R32_FLOAT,w,h,D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS)||
           !tex(f.motion,DXGI_FORMAT_R16G16_FLOAT,w,h,D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS)||
           !tex(f.specular_hit_distance,DXGI_FORMAT_R32_FLOAT,w,h,D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS)){
            message(status_,"RW_RR1C_GPU_GUIDE_FORMAT_OR_EXTENT_MISMATCH");return false;
        }
        // RR-1B leaves guides in NON_PIXEL_SHADER_RESOURCE; original noisy
        // DXR HDR is restored to UAV and output is allocated as UAV.
        sl::FrameToken* token=nullptr;
        auto r=frame_token_(token,&frame_id);
        status_.sdk_result=static_cast<int32_t>(r);
        if(r!=sl::Result::eOk||!token){message(status_,"RW_RR1C_FRAME_TOKEN_FAILED");return false;}
        const sl::ViewportHandle viewport(1u);
        sl::DLSSDOptions options{};
        options.mode=quality==RrQuality::Performance?sl::DLSSMode::eMaxPerformance:
                     quality==RrQuality::Balanced?sl::DLSSMode::eBalanced:sl::DLSSMode::eMaxQuality;
        options.outputWidth=f.output_width;options.outputHeight=f.output_height;
        options.colorBuffersHDR=sl::Boolean::eTrue;
        options.normalRoughnessMode=sl::DLSSDNormalRoughnessMode::ePacked;
        options.alphaUpscalingEnabled=sl::Boolean::eFalse;
        RrCameraPacket rrCamera{};
        if(!rr_camera_packet(camera,rrCamera)){
            message(status_,"RW_RR_CAMERA_PACKET_INVALID");return false;
        }
        // SL uses row vectors. The dedicated RR packet converts algebra and
        // storage together; the existing DLAA adapter is intentionally unchanged.
        std::memcpy(&options.worldToCameraView,rrCamera.world_to_view.data(),64u);
        std::memcpy(&options.cameraViewToWorld,rrCamera.view_to_world.data(),64u);
        // Both features share one viewport. Set the matching DLSS mode before RR options.
        sl::DLSSOptions dlss{};
        dlss.mode=options.mode;dlss.outputWidth=f.output_width;dlss.outputHeight=f.output_height;
        dlss.colorBuffersHDR=sl::Boolean::eTrue;dlss.useAutoExposure=sl::Boolean::eTrue;
        rr_options_active_=true; // even a failed SDK call needs explicit cleanup
        r=set_dlss_options_(viewport,dlss);
        status_.sdk_result=static_cast<int32_t>(r);
        if(r!=sl::Result::eOk){message(status_,"RW_RR2B_DLSS_OPTIONS_FAILED");return false;}
        r=set_rr_options_(viewport,options);
        status_.sdk_result=static_cast<int32_t>(r);
        if(r!=sl::Result::eOk){message(status_,"RW_RR1C_DLSSD_OPTIONS_FAILED");return false;}
        sl::Constants constants{};
        std::memcpy(&constants.cameraViewToClip,rrCamera.view_to_clip.data(),64u);
        std::memcpy(&constants.clipToCameraView,rrCamera.clip_to_view.data(),64u);
        std::memcpy(&constants.clipToPrevClip,rrCamera.clip_to_prev_clip.data(),64u);
        std::memcpy(&constants.prevClipToClip,rrCamera.prev_clip_to_clip.data(),64u);
        const auto sdkJitter=rr_sdk_jitter(jitter_x,jitter_y);
        constants.jitterOffset={sdkJitter.x,sdkJitter.y};
        constants.cameraPinholeOffset={0.0f,0.0f};
        const auto mv=sdk_motion_scale(w,h);
        constants.mvecScale={mv.x,mv.y};
        const auto& iv=camera.inverse_view_column;
        constants.cameraPos={iv[12],iv[13],iv[14]};
        constants.cameraRight={iv[0],iv[1],iv[2]};
        constants.cameraUp={iv[4],iv[5],iv[6]};
        constants.cameraFwd={iv[8],iv[9],iv[10]};
        constants.cameraNear=camera.near_mm;constants.cameraFar=camera.far_mm;
        if(camera.sdk_perspective)constants.cameraFOV=camera.fov_rad;
        constants.cameraAspectRatio=camera.aspect;
        constants.depthInverted=sl::Boolean::eFalse;
        constants.cameraMotionIncluded=sl::Boolean::eTrue;
        constants.motionVectors3D=sl::Boolean::eFalse;
        constants.motionVectorsJittered=sl::Boolean::eFalse;
        constants.motionVectorsDilated=sl::Boolean::eFalse;
        constants.reset=camera.reset?sl::Boolean::eTrue:sl::Boolean::eFalse;
        constants.orthographicProjection=camera.sdk_orthographic?sl::Boolean::eTrue:sl::Boolean::eFalse;
        r=set_constants_(constants,*token,viewport);
        status_.sdk_result=static_cast<int32_t>(r);
        if(r!=sl::Result::eOk){message(status_,"RW_RR1C_CONSTANTS_FAILED");return false;}
        constexpr uint32_t shader_read=static_cast<uint32_t>(D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE);
        sl::Resource noisy(sl::ResourceType::eTex2d,f.noisy_hdr,
            static_cast<uint32_t>(D3D12_RESOURCE_STATE_UNORDERED_ACCESS));
        sl::Resource output(sl::ResourceType::eTex2d,f.output_hdr,
            static_cast<uint32_t>(D3D12_RESOURCE_STATE_UNORDERED_ACCESS));
        sl::Resource diffuse(sl::ResourceType::eTex2d,f.diffuse_albedo,shader_read);
        sl::Resource specular(sl::ResourceType::eTex2d,f.specular_albedo,shader_read);
        sl::Resource nr(sl::ResourceType::eTex2d,f.normal_roughness,shader_read);
        sl::Resource z(sl::ResourceType::eTex2d,f.linear_depth,shader_read);
        sl::Resource motion(sl::ResourceType::eTex2d,f.motion,shader_read);
        sl::Resource hit(sl::ResourceType::eTex2d,f.specular_hit_distance,shader_read);
        const sl::Extent src{0u,0u,w,h},dst{0u,0u,f.output_width,f.output_height};
        const sl::ResourceTag tags[]={
            {&noisy,sl::kBufferTypeScalingInputColor,sl::ResourceLifecycle::eValidUntilEvaluate,&src},
            {&output,sl::kBufferTypeScalingOutputColor,sl::ResourceLifecycle::eValidUntilEvaluate,&dst},
            {&diffuse,sl::kBufferTypeAlbedo,sl::ResourceLifecycle::eValidUntilEvaluate,&src},
            {&specular,sl::kBufferTypeSpecularAlbedo,sl::ResourceLifecycle::eValidUntilEvaluate,&src},
            {&nr,sl::kBufferTypeNormalRoughness,sl::ResourceLifecycle::eValidUntilEvaluate,&src},
            {&z,sl::kBufferTypeLinearDepth,sl::ResourceLifecycle::eValidUntilEvaluate,&src},
            {&motion,sl::kBufferTypeMotionVectors,sl::ResourceLifecycle::eValidUntilEvaluate,&src},
            {&hit,sl::kBufferTypeSpecularHitDistance,sl::ResourceLifecycle::eValidUntilEvaluate,&src}
        };
        r=set_tags_(*token,viewport,tags,8u,command);
        status_.sdk_result=static_cast<int32_t>(r);
        if(r!=sl::Result::eOk){message(status_,"RW_RR1C_RESOURCE_TAGS_FAILED");return false;}
        const sl::BaseStructure* inputs[]={&viewport};
        rr_resources_touched_=true; // evaluate may allocate even on failure
        r=evaluate_(sl::kFeatureDLSS_RR,*token,inputs,1u,command);
        status_.sdk_result=static_cast<int32_t>(r);
        if(r!=sl::Result::eOk){message(status_,"RW_RR1C_SL_EVALUATE_FAILED");return false;}
        status_.rr_evaluated=true;
        message(status_,"RW_RR1C_EVALUATED_PENDING_SHARED_FENCE_NOT_PRESENTED");
        return true;
#else
        (void)command;(void)f;(void)camera;(void)quality;
        (void)jitter_x;(void)jitter_y;(void)frame_id;
        message(status_,"RW_RR1C_SDK_NOT_COMPILED");return false;
#endif
    }
    // Releasing SDK-owned history before a resize avoids stale DLAA texture
    // dimensions and avoids accumulating NVIDIA resources across resizes.
    bool release_rr_resources() noexcept {
#if defined(RW_ENABLE_NVIDIA_STREAMLINE)
        if(rr_options_active_ && set_rr_options_){
            sl::DLSSDOptions off{};off.mode=sl::DLSSMode::eOff;
            const auto result=set_rr_options_(sl::ViewportHandle(1u),off);
            status_.sdk_result=static_cast<int32_t>(result);
            if(result!=sl::Result::eOk){message(status_,"RW_RR2B_DISABLE_FAILED");return false;}
            rr_options_active_=false;
        }
        if(rr_resources_touched_ && free_resources_){
            const auto result=free_resources_(sl::kFeatureDLSS_RR,sl::ViewportHandle(1u));
            status_.sdk_result=static_cast<int32_t>(result);
            if(result!=sl::Result::eOk){
                message(status_,"RW_RR1C_FREE_RESOURCES_FAILED");return false;
            }
            rr_resources_touched_=false;status_.rr_evaluated=false;
        }
#endif
        return true;
    }
    bool release_dlss_resources() noexcept {
#if defined(RW_ENABLE_NVIDIA_STREAMLINE)
        if(status_.dlss_evaluated && free_resources_){
            const auto result=free_resources_(sl::kFeatureDLSS,sl::ViewportHandle(1u));
            status_.sdk_result=static_cast<int32_t>(result);
            if(result!=sl::Result::eOk){
                message(status_,"RW08_RC75_NV_FREE_RESOURCES_FAILED");return false;
            }
            status_.dlss_evaluated=false;
        }
#endif
        return true;
    }
    bool release_frame_resources() noexcept {
        const bool rr=release_rr_resources();
        const bool dlss=release_dlss_resources();
        return rr&&dlss;
    }
    void start(ID3D12Device* device){
        status_={};
#if defined(RW_ENABLE_NVIDIA_STREAMLINE)
        status_.compiled=true;
#endif
        status_.requested=runtime_installed();
        if(!status_.requested){message(status_,"RW_NV_SDK_BINARIES_MISSING");return;}
#if defined(RW_ENABLE_NVIDIA_STREAMLINE)
        if(!device){message(status_,"RW_NV_D3D12_DEVICE_MISSING");return;}
        std::lock_guard<std::mutex> global_lock(global_sdk_mutex);
        if(global_sdk_owner){message(status_,"RW_NV_SDK_ALREADY_OWNED_BY_OTHER_RASTER_SESSION");return;}
        // No PATH probing; only the explicit private deployment directory.
        const fs::path dir=runtime_directory();
        const std::wstring dll=(dir/L"sl.interposer.dll").wstring();
        module_=LoadLibraryExW(dll.c_str(),nullptr,
            LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR|LOAD_LIBRARY_SEARCH_DEFAULT_DIRS);
        if(!module_){message(status_,"RW_NV_INTERPOSER_LOAD_FAILED");return;}
        status_.loaded=true;
        // Official SDK function types, not handwritten guesses about the ABI.
        init_=reinterpret_cast<PFun_slInit*>(GetProcAddress(module_,"slInit"));
        shutdown_=reinterpret_cast<PFun_slShutdown*>(GetProcAddress(module_,"slShutdown"));
        set_device_=reinterpret_cast<PFun_slSetD3DDevice*>(GetProcAddress(module_,"slSetD3DDevice"));
        is_supported_=reinterpret_cast<PFun_slIsFeatureSupported*>(GetProcAddress(module_,"slIsFeatureSupported"));
        get_feature_=reinterpret_cast<PFun_slGetFeatureFunction*>(GetProcAddress(module_,"slGetFeatureFunction"));
        frame_token_=reinterpret_cast<PFun_slGetNewFrameToken*>(GetProcAddress(module_,"slGetNewFrameToken"));
        set_constants_=reinterpret_cast<PFun_slSetConstants*>(GetProcAddress(module_,"slSetConstants"));
        set_tags_=reinterpret_cast<PFun_slSetTagForFrame*>(GetProcAddress(module_,"slSetTagForFrame"));
        evaluate_=reinterpret_cast<PFun_slEvaluateFeature*>(GetProcAddress(module_,"slEvaluateFeature"));
        free_resources_=reinterpret_cast<PFun_slFreeResources*>(GetProcAddress(module_,"slFreeResources"));
        if(!init_||!shutdown_||!set_device_||!is_supported_||!get_feature_||
           !frame_token_||!set_constants_||!set_tags_||!evaluate_||!free_resources_){
            message(status_,"RW_NV_API_EXPORT_MISSING");return;
        }
        sl::Preferences prefs{};
        const sl::Feature features[]={sl::kFeatureDLSS,sl::kFeatureDLSS_RR};
        prefs.featuresToLoad=features;
        prefs.numFeaturesToLoad=rr_feature_enabled()?2:1;
        // SDK-owned application identity; no fabricated NVIDIA-assigned numeric app ID.
        prefs.projectId="d6593b72-1ffa-5a3f-b371-54dd0d3098a4";
        prefs.engine=sl::EngineType::eCustom;
        prefs.engineVersion="RW_KERNEL_MAX/0.8";
        prefs.renderAPI=sl::RenderAPI::eD3D12;
        // Do not permit implicit OTA plugin changes during controlled QA.
        prefs.flags=sl::PreferenceFlags::eDisableCLStateTracking |
                    sl::PreferenceFlags::eUseManualHooking |
                    sl::PreferenceFlags::eUseFrameBasedResourceTagging;
        const std::wstring plugin_dir=dir.wstring();
        const wchar_t* plugin_paths[]={plugin_dir.c_str()};
        prefs.pathsToPlugins=plugin_paths;
        prefs.numPathsToPlugins=1;
        const auto initialized=init_(prefs,sl::kSDKVersion);
        status_.sdk_result=static_cast<int32_t>(initialized);
        if(initialized!=sl::Result::eOk){message(status_,"RW_NV_SL_INIT_FAILED");return;}
        owns_init_=true;
        global_sdk_owner=this;
        status_.initialized=true;
        // This is the EXISTING native renderer device, not a new SL device.
        const auto bound=set_device_(device);
        status_.sdk_result=static_cast<int32_t>(bound);
        if(bound!=sl::Result::eOk){message(status_,"RW_NV_SET_D3D_DEVICE_FAILED");return;}
        status_.device_bound=true;
        LUID luid=device->GetAdapterLuid();
        sl::AdapterInfo adapter{};
        adapter.deviceLUID=reinterpret_cast<uint8_t*>(&luid);
        adapter.deviceLUIDSizeInBytes=sizeof(luid);
        const auto available=is_supported_(sl::kFeatureDLSS,adapter);
        status_.sdk_result=static_cast<int32_t>(available);
        status_.dlss_supported=available==sl::Result::eOk;
        if(status_.dlss_supported){
            void* api=nullptr;
            const auto method=get_feature_(sl::kFeatureDLSS,"slDLSSSetOptions",api);
            set_dlss_options_=method==sl::Result::eOk?
                reinterpret_cast<PFun_slDLSSSetOptions*>(api):nullptr;
            api=nullptr;
            const auto optimal_method=get_feature_(sl::kFeatureDLSS,"slDLSSGetOptimalSettings",api);
            get_optimal_settings_=optimal_method==sl::Result::eOk?
                reinterpret_cast<PFun_slDLSSGetOptimalSettings*>(api):nullptr;
            if(!set_dlss_options_){status_.dlss_supported=false;
                status_.sdk_result=static_cast<int32_t>(method);
                message(status_,"RW08_RC75_NV_DLSS_FEATURE_FUNCTION_UNAVAILABLE");return;}
        }
        // RR-1A is independent from DLSS/DLAA capability and never reports
        // a rendered image. Missing plugin or unsupported adapter is explicit.
        if(rr_feature_enabled()){
        const auto rr_available=is_supported_(sl::kFeatureDLSS_RR,adapter);
        status_.rr_supported=(rr_available==sl::Result::eOk);
        if(status_.rr_supported){
            void* api=nullptr;
            const auto rr_optimal=get_feature_(sl::kFeatureDLSS_RR,"slDLSSDGetOptimalSettings",api);
            get_rr_optimal_settings_=rr_optimal==sl::Result::eOk?
                reinterpret_cast<PFun_slDLSSDGetOptimalSettings*>(api):nullptr;
            api=nullptr;
            const auto rr_options=get_feature_(sl::kFeatureDLSS_RR,"slDLSSDSetOptions",api);
            set_rr_options_=rr_options==sl::Result::eOk?
                reinterpret_cast<PFun_slDLSSDSetOptions*>(api):nullptr;
            status_.rr_optimal_settings_available=get_rr_optimal_settings_&&set_rr_options_;
            status_.rr_supported=status_.rr_optimal_settings_available&&status_.dlss_supported;
        }
        }
        std::fprintf(stderr,"[INFO] RW_RR1A_SDK_DISCOVERY; supported=%u; optimalApi=%u; rrEvaluate=0\n",
            unsigned(status_.rr_supported),unsigned(status_.rr_optimal_settings_available));
        message(status_,status_.dlss_supported?
            "RW_NV_DLSS_SDK_DEVICE_SUPPORTED_NO_EVALUATION":
            "RW_NV_DLSS_NOT_SUPPORTED_ON_SELECTED_DEVICE");
#else
        (void)device;
        message(status_,"RW_NV_NOT_COMPILED_WITH_OFFICIAL_SDK");
#endif
    }
    void stop() noexcept {
#if defined(RW_ENABLE_NVIDIA_STREAMLINE)
        std::lock_guard<std::mutex> global_lock(global_sdk_mutex);
        (void)release_frame_resources();
        if(owns_init_&&shutdown_){(void)shutdown_();owns_init_=false;}
        if(global_sdk_owner==this)global_sdk_owner=nullptr;
        if(module_){FreeLibrary(module_);module_=nullptr;}
#endif
    }
    ~Bridge(){stop();}
};
} // namespace rw_raster_nvidia
