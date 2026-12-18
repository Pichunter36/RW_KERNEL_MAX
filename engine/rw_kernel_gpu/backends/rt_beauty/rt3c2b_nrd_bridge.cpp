// RC83 RT3C2B. NVIDIA NRD/NRI linked only into this OPTIONAL GPU plugin.
// The host owns the ONE D3D12 device, queue, command list, fence and Present.
// Requires LOCAL pinned NRD 4.18.0 + NRI v191 headers and Release DLLs.
#include "rt3c2b_private_bridge.h"
#include "NRD.h"
#include "NRI.h"
#include "Extensions/NRIHelper.h"
#include "Extensions/NRIWrapperD3D12.h"
#include "NRDIntegration.hpp"
#include "rt6_relax_spatial_probe.h"
#include "rt6_nrd_camera_motion_probe.h"
#include "rt6_nrd_metric_space.h"
#include "rt6_nrd_atrous_probe.h"
#include "rt_specular_firefly0a3_policy.h"
#include <d3dcommon.h> // complete ID3DBlob for DX root-signature error blobs
#include <chrono>
#include <cstdio>
#include <cstring>
#include <exception>
#include <memory>
#include <string>

static_assert(NRD_VERSION_MAJOR==4 && NRD_VERSION_MINOR==18 && NRD_VERSION_BUILD==0,
              "RC83 RT3C2B requires NRD 4.18.0");
static_assert(NRI_VERSION==191,"RC83 RT3C2B requires NRI v191");
namespace {
constexpr nrd::Identifier kRelaxId=83;
constexpr nrd::Identifier kReblurId=84;
struct Bridge final {
    nrd::Integration integration;
    uint32_t width=0,height=0,recorded=0;
    uint32_t lastMetricProbeLogged=0xffffffffu;
    uint32_t lastAntiFireflyLogged=0xffffffffu;
    uint32_t lastAntiFireflyBackendLogged=0xffffffffu;
};
// QA-only diagnostic: serializer is tested on the BORROWED D3D12 device.
// A minimal valid root signature is NOT proof that NRI's generated layout is
// valid. The probe distinguishes a broken D3D12 serializer/runtime from an
// NRD/NRI-specific generated layout failure.
void probeRootSignatureSerializer(ID3D12Device* device) noexcept {
    D3D12_FEATURE_DATA_ROOT_SIGNATURE capability{};
    capability.HighestVersion=D3D_ROOT_SIGNATURE_VERSION_1_1;
    const HRESULT capHr=device->CheckFeatureSupport(
        D3D12_FEATURE_ROOT_SIGNATURE,&capability,sizeof(capability));
    std::fprintf(stderr,"[INFO] RC83_RT3C2B_HOST_ROOT_SIGNATURE_FEATURE hr=0x%08lX version=%u\n",
        static_cast<unsigned long>(capHr),static_cast<unsigned>(capability.HighestVersion));
    std::fflush(stderr);
    for(unsigned mode=0;mode<3;++mode){
        D3D12_VERSIONED_ROOT_SIGNATURE_DESC desc{};
        const bool v11=mode!=0;
        desc.Version=v11?D3D_ROOT_SIGNATURE_VERSION_1_1:D3D_ROOT_SIGNATURE_VERSION_1_0;
        D3D12_DESCRIPTOR_RANGE1 range{};
        D3D12_ROOT_PARAMETER1 parameter{};
        if(mode==2){
            range.RangeType=D3D12_DESCRIPTOR_RANGE_TYPE_SRV;
            range.NumDescriptors=1;
            range.BaseShaderRegister=0;
            range.RegisterSpace=0;
            range.Flags=D3D12_DESCRIPTOR_RANGE_FLAG_DESCRIPTORS_VOLATILE;
            range.OffsetInDescriptorsFromTableStart=D3D12_DESCRIPTOR_RANGE_OFFSET_APPEND;
            parameter.ParameterType=D3D12_ROOT_PARAMETER_TYPE_DESCRIPTOR_TABLE;
            parameter.DescriptorTable.NumDescriptorRanges=1;
            parameter.DescriptorTable.pDescriptorRanges=&range;
            parameter.ShaderVisibility=D3D12_SHADER_VISIBILITY_ALL;
            desc.Desc_1_1.NumParameters=1;
            desc.Desc_1_1.pParameters=&parameter;
        }
        ID3DBlob* blob=nullptr;
        ID3DBlob* errors=nullptr;
        const HRESULT hr=D3D12SerializeVersionedRootSignature(&desc,&blob,&errors);
        std::fprintf(stderr,"[INFO] RC83_RT3C2B_ROOT_SERIALIZER_PROBE mode=%s hr=0x%08lX",
            mode==0?"EMPTY_V1_0":(mode==1?"EMPTY_V1_1":"SRV_TABLE_V1_1"),
            static_cast<unsigned long>(hr));
        if(errors && errors->GetBufferPointer() && errors->GetBufferSize()){
            const size_t length=errors->GetBufferSize();
            std::fprintf(stderr," diagnostic=%.*s",static_cast<int>(length>2048?2048:length),
                static_cast<const char*>(errors->GetBufferPointer()));
        }
        std::fputc('\n',stderr);
        std::fflush(stderr); // persistent log even if NVIDIA triggers a debug breakpoint
        if(blob)blob->Release();
        if(errors)errors->Release();
    }
}
void error(char* dst,size_t n,const char* message) noexcept {
    if(!dst||!n)return;
    std::snprintf(dst,n,"%s",message?message:"UNKNOWN");
}
nrd::Resource resource(ID3D12Resource* src){
    nrd::Resource r{};
    r.d3d12.resource=src;
    // Resources are typed DXGI textures, so no format override is needed.
    r.d3d12.format={};
    // The DXR AOVs and NRD outputs enter with D3D12_RESOURCE_STATE_UNORDERED_ACCESS.
    // Integration::DenoiseD3D12 restores this state after its compute passes.
    r.state={nri::AccessBits::SHADER_RESOURCE_STORAGE,
             nri::Layout::SHADER_RESOURCE_STORAGE,
             nri::StageBits::RAY_TRACING_SHADERS};
    return r;
}
} // namespace
extern "C" __declspec(dllexport) int __cdecl
rw_rt3c2b_nrd_create(const rw_rt3c2b::ContextDesc* d,void** out,char* diagnostic,size_t size) noexcept {
    if(out)*out=nullptr;
    if(!d||!out||d->abi!=rw_rt3c2b::kAbi||!d->device||!d->queue||
       !d->width||!d->height||d->width>4096||d->height>4096){
        error(diagnostic,size,"RC83_RT3C2B_BRIDGE_CREATE_ARGUMENT");return 1;
    }
    try{
        const nrd::LibraryDesc* vendor=nrd::GetLibraryDesc();
        if(!vendor || static_cast<uint32_t>(vendor->normalEncoding)!=4u ||
           static_cast<uint32_t>(vendor->roughnessEncoding)!=1u){
            error(diagnostic,size,"RW_S19D_NRD_VENDOR_ENCODING_MISMATCH");return 8;
        }
        auto b=std::make_unique<Bridge>();
        b->width=d->width;b->height=d->height;
        // Use stderr + explicit flush: Windows redirects stdout to a file,
        // and a vendor DebugBreak/abort can discard its buffered diagnostics.
        probeRootSignatureSerializer(d->device);
        ID3D12CommandQueue* queue=d->queue;
        nri::QueueFamilyD3D12Desc queueFamily{};
        queueFamily.d3d12Queues=&queue;
        queueFamily.queueNum=1;
        queueFamily.queueType=nri::QueueType::GRAPHICS;
        nri::DeviceCreationD3D12Desc wrapped{};
        wrapped.d3d12Device=d->device;
        wrapped.queueFamilies=&queueFamily;
        wrapped.queueFamilyNum=1;
        nrd::DenoiserDesc denoisers[2]{};
        denoisers[0].identifier=kRelaxId;
        denoisers[0].denoiser=nrd::Denoiser::RELAX_DIFFUSE_SPECULAR;
        denoisers[1].identifier=kReblurId;
        denoisers[1].denoiser=nrd::Denoiser::REBLUR_DIFFUSE_SPECULAR;
        nrd::InstanceCreationDesc instance{};
        instance.denoisers=denoisers;instance.denoisersNum=2;
        nrd::IntegrationCreationDesc desc{};
        std::snprintf(desc.name,sizeof(desc.name),"%s","RW_RT3C2B_RELAX");
        desc.resourceWidth=static_cast<uint16_t>(d->width);
        desc.resourceHeight=static_cast<uint16_t>(d->height);
        desc.queuedFrameNum=1; // raster session fences every submitted frame
        desc.autoWaitForIdle=true;
        desc.enableWholeLifetimeDescriptorCaching=false;
        const auto nrdBegin=std::chrono::steady_clock::now();
        const auto nrdResult=b->integration.RecreateD3D12(desc,instance,wrapped);
        std::fprintf(stderr,"[INFO] RW_RT_STARTUP_NRD_RECREATE_MS=%.2f; result=%d\n",
            std::chrono::duration<double,std::milli>(std::chrono::steady_clock::now()-nrdBegin).count(),
            static_cast<int>(nrdResult));
        if(nrdResult!=nrd::Result::SUCCESS){
            error(diagnostic,size,"RC83_RT3C2B_NRD_RECREATE_D3D12_FAILED");return 2;
        }
        *out=b.release();
        error(diagnostic,size,"OK");return 0;
    }catch(const std::exception& e){error(diagnostic,size,e.what());return 3;}
    catch(...){error(diagnostic,size,"RC83_RT3C2B_NRD_CREATE_UNKNOWN");return 4;}
}
extern "C" __declspec(dllexport) int __cdecl
rw_rt3c2b_nrd_record(void* context,const rw_rt3c2b::FrameDesc* frame,
                       char* diagnostic,size_t size) noexcept {
    if(!context||!frame||frame->abi!=rw_rt3c2b::kAbi||!frame->list||
       !frame->width||!frame->height){
        error(diagnostic,size,"RC83_RT3C2B_BRIDGE_FRAME_ARGUMENT");return 1;
    }
    if(frame->reconstructionBackend>1u){error(diagnostic,size,"RW_RT_RECONSTRUCTION_BACKEND_UNSUPPORTED_IN_NRD_BRIDGE");return 1;}
    if(frame->enableHistoryConfidence>1u ||
       (frame->enableHistoryConfidence && (frame->reconstructionBackend!=0u ||
           !frame->confidenceInputs[0] || !frame->confidenceInputs[1]))){
        error(diagnostic,size,"RW_RT_MOTION0F3_CONFIDENCE_INPUT_INVALID");return 1;
    }
    if(!rw_rt6_relax_spatial_probe::valid(frame->relaxSpatialProbe)){error(diagnostic,size,"RW_RT6_RELAX_SPATIAL_PROBE_INVALID");return 1;}
    // Private probe 14 = Interactive AF (normalized to 13);
    // private probe 15 = Progressive AF (normalized to 9). V11 ABI unchanged.
    // Both preserve their respective matrix/motion/history/NRD contracts.
    const uint32_t requestedProbe=frame->relaxSpatialProbe;
    const bool requestedAntiFirefly=rw_rt_specular_firefly0a3::enable_antifirefly(requestedProbe);
    rw_rt3c2b::FrameDesc normalizedFrame=*frame;
    normalizedFrame.relaxSpatialProbe=rw_rt_specular_firefly0a3::baseline_probe(requestedProbe);
    frame=&normalizedFrame;
    for(auto* ptr:frame->inputs)if(!ptr){error(diagnostic,size,"RC83_RT3C2B_INPUT_NULL");return 2;}
    for(auto* ptr:frame->outputs)if(!ptr){error(diagnostic,size,"RC83_RT3C2B_OUTPUT_NULL");return 2;}
    if(!rw_rt6_atrous_probe::valid_probe(frame->vendorAtrousProbe)){error(diagnostic,size,"RW_S19I_VENDOR_ATROUS_PROBE_INVALID");return 2;}
    if(frame->enableNrdValidation>1u || (frame->enableNrdValidation && !frame->validationOutput)){
        error(diagnostic,size,"RW_S19H_NRD_VALIDATION_OUTPUT_REQUIRED");return 2;
    }
    try{
        const auto desc=frame->inputs[2]->GetDesc();
        if(desc.Dimension!=D3D12_RESOURCE_DIMENSION_TEXTURE2D ||
           desc.Format!=DXGI_FORMAT_R32G32B32A32_FLOAT){
            error(diagnostic,size,"RW_S19D_NORMAL_GUIDE_FORMAT_MISMATCH");return 8;
        }
        auto& b=*static_cast<Bridge*>(context);
        if(b.width!=frame->width||b.height!=frame->height){
            error(diagnostic,size,"RC83_RT3C2B_RESIZE_REQUIRES_RECREATE");return 3;
        }
        b.integration.NewFrame();
        nrd::CommonSettings settings{};
        std::memcpy(settings.worldToViewMatrix,frame->worldToView,sizeof(frame->worldToView));
        std::memcpy(settings.worldToViewMatrixPrev,frame->worldToViewPrev,sizeof(frame->worldToViewPrev));
        std::memcpy(settings.viewToClipMatrix,frame->viewToClip,sizeof(frame->viewToClip));
        std::memcpy(settings.viewToClipMatrixPrev,frame->viewToClipPrev,sizeof(frame->viewToClipPrev));
        // QA148: compare identical RELAX radiance/histories at mm and metre
        // spatial scales. Scale BOTH camera transforms; never ViewZ alone.
        if(rw_rt6_nrd_metric_space::metric_matrices(frame->relaxSpatialProbe)){
            if(!rw_rt6_nrd_metric_space::standard_projection(settings.viewToClipMatrix) ||
               !rw_rt6_nrd_metric_space::standard_projection(settings.viewToClipMatrixPrev)){
                error(diagnostic,size,"RW_S20E15_NRD_NONSTANDARD_PROJECTION");return 9;
            }
            rw_rt6_nrd_metric_space::convert(settings.worldToViewMatrix,settings.viewToClipMatrix);
            rw_rt6_nrd_metric_space::convert(settings.worldToViewMatrixPrev,settings.viewToClipMatrixPrev);
        }
        // QA147: leave IN_MV texture and all camera matrices/jitter untouched;
        // interpret motion as world-space zero for camera-only reprojection.
        // Every other QA retains the original 2D screen-space motion contract.
        rw_rt6_nrd_camera_motion::apply(settings,frame->relaxSpatialProbe,frame->width,frame->height);
        settings.cameraJitter[0]=frame->cameraJitter[0];
        settings.cameraJitter[1]=frame->cameraJitter[1];
        settings.cameraJitterPrev[0]=frame->cameraJitterPrev[0];
        settings.cameraJitterPrev[1]=frame->cameraJitterPrev[1];
        settings.resourceSize[0]=settings.rectSize[0]=static_cast<uint16_t>(frame->width);
        settings.resourceSize[1]=settings.rectSize[1]=static_cast<uint16_t>(frame->height);
        settings.resourceSizePrev[0]=settings.rectSizePrev[0]=settings.resourceSize[0];
        settings.resourceSizePrev[1]=settings.rectSizePrev[1]=settings.resourceSize[1];
        // S19I: high-bit sentinel is used by the instrumented NVIDIA A-trous shader
        // ONLY in QA84..88; regular FINAL frameIndex is unchanged.
        settings.frameIndex=rw_rt6_atrous_probe::frame_tag(frame->frameIndex,frame->vendorAtrousProbe);
        settings.denoisingRange=rw_rt6_nrd_metric_space::denoising_range(frame->relaxSpatialProbe);
        // QA148 metric forensic: one bounded CPU-settings trace, NOT GPU truth.
        // The four-panel atlas shows the actual GPU AOVs and NRD output.
        if(rw_rt6_nrd_metric_space::is_forensic(frame->relaxSpatialProbe) &&
           b.lastMetricProbeLogged!=frame->relaxSpatialProbe){
            std::fprintf(stderr,
                "[INFO] RW_S20E17_NRD_UNIT_CONTRACT probe=%u range=%.6f "
                "wvTranslationZ=%.6f projectionWFromZ=%.6f projectionZConst=%.6f "
                "reset=%u frameIndex=%u\n",
                frame->relaxSpatialProbe,settings.denoisingRange,settings.worldToViewMatrix[14],
                settings.viewToClipMatrix[11],settings.viewToClipMatrix[14],
                frame->resetHistory,frame->frameIndex);
            std::fflush(stderr);
            b.lastMetricProbeLogged=frame->relaxSpatialProbe;
        }
        settings.accumulationMode=frame->resetHistory?
            nrd::AccumulationMode::CLEAR_AND_RESTART:nrd::AccumulationMode::CONTINUE;
        // S20F35 TEST: the first confidence transport trial carries 1.0 in
        // both channels. It probes correct NRD lifetime/ABI without degrading
        // accepted history. Never infer lighting trust from instance ID/depth.
        settings.isHistoryConfidenceAvailable=frame->enableHistoryConfidence==1u;
        // Motion-space ownership is set by the camera-motion probe above.
        // S19H: built-in NVIDIA validation from actual RELAX passes; never FINAL.
        settings.enableValidation=(frame->enableNrdValidation==1u);
        if(b.integration.SetCommonSettings(settings)!=nrd::Result::SUCCESS){
            error(diagnostic,size,"RC83_RT3C2B_SET_COMMON_SETTINGS_FAILED");return 4;
        }
        nrd::RelaxSettings relax{};
        // RC88-S8: vendor-documented RELAX settings; spatial A/B, never FINAL.
        // 0 = historical default (50px spec prepass, 5 A-trous iterations).
        // 1 = prepass off, same A-trous. 2 = prepass off, min valid A-trous (2).
        rw_rt6_relax_spatial_probe::apply(frame->relaxSpatialProbe,relax);
        // S20F52 accepted: Interactive MAIN/TEST (private 14) and Progressive
        // QA000 (private 15) enable RELAX Anti-Firefly. QA152 remains OFF.
        relax.enableAntiFirefly=requestedAntiFirefly;
        if(frame->vendorAtrousProbe)relax.atrousIterationNum=rw_rt6_atrous_probe::iterations(frame->vendorAtrousProbe);
        const bool reblur=frame->reconstructionBackend==1u;
        nrd::ReblurSettings reblurSettings{};
        // S169: use the NORMALIZED probe, not 14 (already mapped to 13).
        // QA105 uses probe 9, Interactive uses probe 13. Both metric.
        // Legacy REBLUR diagnostics remain in their historical mm domain.
        const bool metricReblur=reblur && rw_rt6_nrd_metric_space::metric_depth_and_range(frame->relaxSpatialProbe);
        reblurSettings.hitDistanceParameters.A=metricReblur?
            rw_rt_reconstruction::kReblurHitA*0.001f:
            rw_rt_reconstruction::kReblurHitA;
        reblurSettings.hitDistanceParameters.B=rw_rt_reconstruction::kReblurHitB;
        reblurSettings.hitDistanceParameters.C=rw_rt_reconstruction::kReblurHitC;
        // NRD 4.18 already enables its distinct REBLUR anti-firefly by default.
        // Pin explicitly for readability; no parameter tuning or ABI changes.
        reblurSettings.enableAntiFirefly=true;
        if(reblur){
            if(b.integration.SetDenoiserSettings(kReblurId,&reblurSettings)!=nrd::Result::SUCCESS){
                error(diagnostic,size,"RW_RT_REBLUR_SET_SETTINGS_FAILED");return 5;
            }
        }else if(b.integration.SetDenoiserSettings(kRelaxId,&relax)!=nrd::Result::SUCCESS){
            error(diagnostic,size,"RC83_RT3C2B_SET_RELAX_SETTINGS_FAILED");return 5;
        }
        // Report the setting only AFTER successful SetDenoiserSettings.
        const uint32_t antiFirefly=(reblur?reblurSettings.enableAntiFirefly:relax.enableAntiFirefly)?1u:0u;
        if(b.lastAntiFireflyLogged!=antiFirefly ||
           b.lastAntiFireflyBackendLogged!=frame->reconstructionBackend){
            std::fprintf(stderr,
                "[INFO] RW_RT_SPECULAR_FIREFLY_0A3_NRD_ENABLE=%u backend=%s requestedProbe=%u baseProbe=%u\n",
                antiFirefly,reblur?"REBLUR":"RELAX",requestedProbe,frame->relaxSpatialProbe);
            std::fflush(stderr);
            b.lastAntiFireflyLogged=antiFirefly;
            b.lastAntiFireflyBackendLogged=frame->reconstructionBackend;
        }
        nrd::ResourceSnapshot snapshot{};
        snapshot.restoreInitialState=true; // all AOVs go back to host UAV state
        snapshot.SetResource(nrd::ResourceType::IN_DIFF_RADIANCE_HITDIST,resource(frame->inputs[0]));
        snapshot.SetResource(nrd::ResourceType::IN_SPEC_RADIANCE_HITDIST,resource(frame->inputs[1]));
        snapshot.SetResource(nrd::ResourceType::IN_NORMAL_ROUGHNESS,resource(frame->inputs[2]));
        snapshot.SetResource(nrd::ResourceType::IN_VIEWZ,resource(frame->inputs[3]));
        snapshot.SetResource(nrd::ResourceType::IN_MV,resource(frame->inputs[4]));
        if(frame->enableHistoryConfidence){
            snapshot.SetResource(nrd::ResourceType::IN_DIFF_CONFIDENCE,resource(frame->confidenceInputs[0]));
            snapshot.SetResource(nrd::ResourceType::IN_SPEC_CONFIDENCE,resource(frame->confidenceInputs[1]));
        }
        snapshot.SetResource(nrd::ResourceType::OUT_DIFF_RADIANCE_HITDIST,resource(frame->outputs[0]));
        snapshot.SetResource(nrd::ResourceType::OUT_SPEC_RADIANCE_HITDIST,resource(frame->outputs[1]));
        if(frame->enableNrdValidation)
            snapshot.SetResource(nrd::ResourceType::OUT_VALIDATION,resource(frame->validationOutput));
        nri::CommandBufferD3D12Desc cmd{};
        cmd.d3d12CommandList=frame->list; // the EXISTING raster list, not a new device
        const nrd::Identifier activeId=reblur?kReblurId:kRelaxId;
        b.integration.DenoiseD3D12(&activeId,1,cmd,snapshot);
        ++b.recorded;
        std::snprintf(diagnostic,size,"%s_RECORDED;%u",reblur?"REBLUR":"RELAX",b.recorded);
        return 0;
    }catch(const std::exception& e){error(diagnostic,size,e.what());return 6;}
    catch(...){error(diagnostic,size,"RC83_RT3C2B_NRD_RECORD_UNKNOWN");return 7;}
}
extern "C" __declspec(dllexport) void __cdecl rw_rt3c2b_nrd_destroy(void* ptr) noexcept {
    delete static_cast<Bridge*>(ptr);
}
