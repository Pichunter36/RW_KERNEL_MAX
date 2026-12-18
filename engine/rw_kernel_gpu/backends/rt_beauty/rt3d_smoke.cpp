// RC83 RT3-C2 / standalone QA: renders using raster's ONE shared D3D12 session.
// The ONLY readback is explicit, after the provider's completed GPU fence.
#include "../d3d12_raster/rw_raster_backend_abi.h"
#ifndef WIN32_LEAN_AND_MEAN
#define WIN32_LEAN_AND_MEAN
#endif
#ifndef NOMINMAX
#define NOMINMAX
#endif
#include <windows.h>
#include <d3d12.h>
#include <d3d12sdklayers.h>
#include "rt3c2b_agility_version.h"
#include "rt3d_quality_metrics.h"
// Microsoft Agility SDK: these exports MUST exist in the process EXE.
// The standalone QA build generates the version from the installed vendor cache.
extern "C" {
__declspec(dllexport) extern const UINT D3D12SDKVersion = RW_RT3C2B_AGILITY_VERSION;
__declspec(dllexport) extern const char* D3D12SDKPath = ".\\D3D12\\";
}
#include <algorithm>
#include <array>
#include <cmath>
#include <cstring>
#include <cstdint>
#include <cstdio>
#include <filesystem>
#include <fstream>
#include <stdexcept>
#include <string>
#include <vector>
namespace {
struct V{float x,y,z;};
V sub(V a,V b){return {a.x-b.x,a.y-b.y,a.z-b.z};}
V cross(V a,V b){return {a.y*b.z-a.z*b.y,a.z*b.x-a.x*b.z,a.x*b.y-a.y*b.x};}
float dot(V a,V b){return a.x*b.x+a.y*b.y+a.z*b.z;}
V norm(V a){float l=std::sqrt(dot(a,a));return {a.x/l,a.y/l,a.z/l};}
void vp(float m[16]){
    const V eye{4,-6,4},forward=norm(sub({0,0,0},eye));
    const V right=norm(cross(forward,{0,0,1}));
    const V up=norm(cross(right,forward));
    if(!(std::isfinite(up.z) && up.z>0.0f &&
         std::abs(dot(right,up))<1e-4f &&
         std::abs(dot(right,forward))<1e-4f &&
         std::abs(dot(up,forward))<1e-4f))
        throw std::runtime_error("RC83_RT3D_SMOKE_CAMERA_BASIS_INVALID");
    const float width=6, height=3.375f,nearZ=0.1f,farZ=30;
    const float r[]={right.x,right.y,right.z};
    const float u[]={up.x,up.y,up.z};
    const float f[]={forward.x,forward.y,forward.z};
    std::fill(m,m+16,0.0f);
    for(int i=0;i<3;++i){m[i*4]=r[i]*2/width;
        m[i*4+1]=u[i]*2/height;m[i*4+2]=f[i]/(farZ-nearZ);}
    m[12]=-dot(right,eye)*2/width;m[13]=-dot(up,eye)*2/height;
    m[14]=(-dot(forward,eye)-nearZ)/(farZ-nearZ);m[15]=1;
}
uint64_t hash(const std::vector<uint8_t>& bytes){
    uint64_t x=14695981039346656037ull;
    for(uint8_t c:bytes){x^=c;x*=1099511628211ull;}
    return x;
}
void ppm(const std::filesystem::path& path,const std::vector<uint8_t>& rgba,int w,int h){
    std::ofstream out(path,std::ios::binary);
    if(!out)throw std::runtime_error("RC83_RT3D_PPM_OPEN_FAILED");
    out<<"P6\n"<<w<<" "<<h<<"\n255\n";
    for(size_t i=0;i<rgba.size();i+=4)out.write(reinterpret_cast<const char*>(rgba.data()+i),3);
    if(!out)throw std::runtime_error("RC83_RT3D_PPM_WRITE_FAILED");
}
struct OwnedSession{
    uint64_t id=0;
    ~OwnedSession(){if(id)rw_gpu_raster_close_v1(id);}
};
}
int wmain(int argc,wchar_t* argv[]){
    if(argc<3){std::fputs("usage: rt3d_smoke.exe SHADERS OUTPUT_DIR\n",stderr);return 2;}
    try{
        // Enable the optional Windows Graphics Tools diagnostics BEFORE the
        // raster provider creates its one and only D3D12 device. Does not
        // create another device, change the production code path, or download.
        ID3D12Debug* debug=nullptr;
        if(SUCCEEDED(D3D12GetDebugInterface(IID_PPV_ARGS(&debug))) && debug){
            debug->EnableDebugLayer();debug->Release();
            std::puts("[INFO] RC83_RT3D_D3D12_DEBUG_LAYER_ENABLED");
        }else std::puts("[WARN] RC83_RT3D_D3D12_DEBUG_LAYER_NOT_INSTALLED");
        RwRasterProbeV1 probe{};probe.size=sizeof(probe);
        if(rw_gpu_raster_probe_v1(&probe)!=0||!probe.hardware_available)
            throw std::runtime_error(std::string("RC83_RT3D_D3D12_UNAVAILABLE:")+probe.diagnostic);
        RwRasterSessionInfoV1 session{};session.size=sizeof(session);
        if(rw_gpu_raster_open_v1(argv[1],&session)!=0)
            throw std::runtime_error(std::string("RC83_RT3D_OPEN_FAILED:")+session.diagnostic);
        OwnedSession owned{session.session};
        // Verify that the D3D12 runtime selected by the loader is the
        // application-local binary compiled for this NRI build, rather than
        // silently falling back to an incompatible Windows inbox D3D12Core.
        HMODULE agilityCore = GetModuleHandleW(L"D3D12Core.dll");
        if (!agilityCore) throw std::runtime_error("RC83_RT3D_AGILITY_CORE_NOT_LOADED");
        wchar_t loadedCore[MAX_PATH]{};
        const DWORD pathLen=GetModuleFileNameW(agilityCore,loadedCore,MAX_PATH);
        if(!pathLen || pathLen>=MAX_PATH)
            throw std::runtime_error("RC83_RT3D_AGILITY_CORE_PATH_INVALID");
        const auto expectedCore=std::filesystem::path(argv[2])/L"D3D12"/L"D3D12Core.dll";
        if(!std::filesystem::exists(expectedCore) ||
           !std::filesystem::equivalent(expectedCore,std::filesystem::path(loadedCore)))
            throw std::runtime_error("RC83_RT3D_AGILITY_CORE_WRONG_RUNTIME");
        std::printf("[PASS] RC83_RT3D_APPLOCAL_AGILITY_LOADED sdkVersion=%u core=local\n",
            static_cast<unsigned>(D3D12SDKVersion));
        RwRasterUnifiedRtInfoV1 rt{};rt.size=sizeof(rt);
        if(rw_gpu_raster_unified_rt_probe_v1(owned.id,&rt)!=0||!rt.same_device_queue)
            throw std::runtime_error("RC83_RT3D_SHARED_DEVICE_OR_DXR_INVALID");
        // A cube and a broad floor in ONE authored mesh. Secondary rays from
        // the cube can now actually intersect another surface; a lone convex
        // cube would leave almost all outwards secondary hit distances at 0.
        static constexpr float vertices[]={
            -1,-1,-1,1,-1,-1,1,1,-1,-1,1,-1,
            -1,-1,1,1,-1,1,1,1,1,-1,1,1,
            -8,-8,-1.6f,8,-8,-1.6f,8,8,-1.6f,-8,8,-1.6f};
        static constexpr uint32_t indices[]={
            0,1,2,0,2,3,4,6,5,4,7,6,0,4,5,0,5,1,
            1,5,6,1,6,2,2,6,7,2,7,3,3,7,4,3,4,0,
            8,9,10,8,10,11};
        const RwRasterMeshV1 mesh{vertices,12,indices,42};
        RwRasterInstanceV1 instance{};
        for(int i=0;i<4;++i)instance.model_column_major[i*4+i]=1;
        instance.base_rgba[0]=0.65f;instance.base_rgba[1]=0.21f;
        instance.base_rgba[2]=0.12f;instance.base_rgba[3]=1;
        RwRasterDrawRequestV1 draw{};draw.size=sizeof(draw);
        draw.abi_version=RW_RASTER_ABI_V1;draw.mode=RW_RASTER_MODE_BEAUTY;
        draw.width=320;draw.height=180;draw.mesh_count=1;draw.instance_count=1;
        draw.meshes=&mesh;draw.instances=&instance;draw.scene_revision=83;
        vp(draw.view_projection_column_major);
        RwRasterBeautyMaterialV1 material{};
        material.base_color_linear[0]=.68f;material.base_color_linear[1]=.13f;
        material.base_color_linear[2]=.075f;material.roughness=.45f;
        material.opacity=1;
        RwRasterBeautyRequestV1 beauty{};beauty.size=sizeof(beauty);
        beauty.abi_version=RW_RASTER_BEAUTY_ABI_V1;beauty.material_count=1;
        beauty.materials=&material;beauty.camera_position_xyz[0]=4;
        beauty.camera_position_xyz[1]=-6;beauty.camera_position_xyz[2]=4;
        beauty.lighting_mode=0;beauty.environment=1.0f;beauty.exposure=1;beauty.ambient=.27f;
        beauty.key=2.2f;beauty.fill=.8f;beauty.rim=1.1f;
        std::array<uint64_t,8> hashes{};
        const int expectedPathSamples[8]={1,2,3,1,1,1,2,1};
        const int expectedNrdFrames[8]={0,1,2,0,0,0,1,0};
        const int expectedNrdResets[8]={1,0,0,1,1,1,0,1};
        // S20E_19B: remove any inherited diagnostic internal shader override.
        // Setting it to "0" used to force legacy raygen instead of metric 84,
        // producing zero progressive mean AOVs with the new QA000 vendor pack.
        SetEnvironmentVariableW(L"RW_GPU_RT3C2_QA_VIEW",nullptr);
        wchar_t qaOverride[2]{};
        if(GetEnvironmentVariableW(L"RW_GPU_RT3C2_QA_VIEW",qaOverride,2u)!=0u)
            throw std::runtime_error("RC83_RT3D_INTERNAL_SHADER_OVERRIDE_FORBIDDEN");
        uint64_t previousFence=0;
        std::vector<uint8_t> previousRGBA;
        std::ofstream qa(std::filesystem::path(argv[2])/L"rt3d_quality.csv",
                          std::ios::trunc);
        if(!qa)throw std::runtime_error("RC83_RT3D_QA_METRICS_OPEN_FAILED");
        qa<<"frame,path_samples,nrd_frame_index,nrd_reset,mean_luma,variance,delta_mae,saturated_fraction\n";
        const bool integration=argc==4&&std::wstring(argv[3])==L"--integration";
        for(int i=0;i<(integration?3:8);++i){
            // Stationary [0..2]; two camera moves [3,4] with valid geometry
            // correspondence; material edit [5]; stable [6]; topology/scene
            // change [7]. Metric progressive-mean RELAX resets NRD on EVERY
            // new accumulation epoch, including camera motion.
            if(i==3||i==4)draw.view_projection_column_major[12]+=.035f;
            if(i==5)material.base_color_linear[1]=.72f;
            if(i==7)draw.scene_revision=84u;
            RwRasterDrawInfoV1 result{};result.size=sizeof(result);
            if(rw_gpu_raster_draw_beauty_v1(owned.id,&draw,&beauty,&result)!=0||
               !result.completed_fence||result.completed_fence<=previousFence)
                throw std::runtime_error(std::string("RC83_RT3D_RELAX_DRAW_FAILED:")+result.diagnostic);
            previousFence=result.completed_fence;
            const std::string expected=std::string("rt3dSamples=")+std::to_string(expectedPathSamples[i]);
            const std::string dispatched=std::string("nrdGpuDispatches=")+std::to_string(i+1);
            const std::string frameIndex=std::string("nrdFrameIndex=")+std::to_string(expectedNrdFrames[i]);
            const std::string historyReset=std::string("nrdHistoryReset=")+std::to_string(expectedNrdResets[i]);
            if(!std::strstr(result.diagnostic,expected.c_str())||
               !std::strstr(result.diagnostic,dispatched.c_str())||
               !std::strstr(result.diagnostic,frameIndex.c_str())||
               !std::strstr(result.diagnostic,historyReset.c_str()))
                throw std::runtime_error(std::string("RC83_RT3D_VENDOR_GPU_RECEIPT_MISSING:")+result.diagnostic);
            std::vector<uint8_t> rgba(size_t(draw.width)*draw.height*4u);
            if(rw_gpu_raster_debug_readback_v1(owned.id,rgba.data(),rgba.size())!=0)
                throw std::runtime_error("RC83_RT3D_QA_READBACK_FAILED");
            hashes[static_cast<size_t>(i)]=hash(rgba);
            const auto qm=rw_rt3d::measure(rgba.data(),rgba.size(),
                previousRGBA.empty()?nullptr:previousRGBA.data(),previousRGBA.size());
            if(!(std::isfinite(qm.luminanceMean)&&std::isfinite(qm.luminanceVariance)&&
                 std::isfinite(qm.temporalMeanAbsoluteError)))
                throw std::runtime_error("RC83_RT3D_QA_METRICS_NONFINITE");
            qa<<i<<","<<expectedPathSamples[i]<<","<<expectedNrdFrames[i]<<","<<expectedNrdResets[i]<<","<<
                qm.luminanceMean<<","<<qm.luminanceVariance<<","<<qm.temporalMeanAbsoluteError<<","<<qm.saturatedFraction<<"\n";
            previousRGBA=rgba;
            // Fail-closed: the vendor recorded commands are not proof of a
            // nonblack GPU beauty image. Write a stable PPM before aborting.
            if(i==2){
                bool firstThreeOpaqueBlack=true;
                for(const uint8_t *pixel=rgba.data();pixel<rgba.data()+rgba.size();pixel+=4){
                    if(pixel[0]!=0u || pixel[1]!=0u || pixel[2]!=0u || pixel[3]!=255u){
                        firstThreeOpaqueBlack=false;break;
                    }
                }
                if(firstThreeOpaqueBlack && hashes[0]==hashes[1] && hashes[1]==hashes[2]){
                    ppm(std::filesystem::path(argv[2])/L"rt3d_black_gpu_frame.ppm",rgba,int(draw.width),int(draw.height));
                    throw std::runtime_error("RC83_RT3D_OPAQUE_BLACK_GPU_OUTPUT");
                }
            }
            if(i==2||i==4||i==5||i==7){
                const wchar_t* name=i==2?L"rt3d_static_frame.ppm":
                    (i==4?L"rt3d_camera_frame.ppm":
                    (i==5?L"rt3d_material_frame.ppm":L"rt3d_geometry_frame.ppm"));
                ppm(std::filesystem::path(argv[2])/name,rgba,int(draw.width),int(draw.height));
            }
            std::printf("[INFO] RC83_RT3D_TEMPORAL_SAMPLE i=%d pathSamples=%d nrdFrameIndex=%d "
                "nrdHistoryReset=%d fence=%llu hash=%016llX vendorGpuRecords=%d\n",
                i,expectedPathSamples[i],expectedNrdFrames[i],expectedNrdResets[i],
                static_cast<unsigned long long>(result.completed_fence),
                static_cast<unsigned long long>(hashes[static_cast<size_t>(i)]),i+1);
        }
        if(integration){
            if(hashes[0]==0||hashes[0]==hashes[1]||hashes[1]==hashes[2])throw std::runtime_error("CLOS_RELAX_NO_GPU_IMAGE_CHANGE");
            qa.flush();if(!qa)throw std::runtime_error("RC83_RT3D_QA_METRICS_WRITE_FAILED");
            std::puts("[PASS] CLOS_RELAX_FRAME");return 0;
        }
        if(hashes[0]==0||hashes[0]==hashes[1]||hashes[1]==hashes[2]||
           hashes[2]==hashes[3]||hashes[3]==hashes[4]||hashes[4]==hashes[5]||
           hashes[5]==hashes[6]||hashes[6]==hashes[7])
            throw std::runtime_error("RC83_RT3D_NO_RELAX_GPU_IMAGE_CHANGE");
        qa.flush();
        if(!qa)throw std::runtime_error("RC83_RT3D_QA_METRICS_WRITE_FAILED");
        std::puts("[PASS] RC83_RT3D_8_FRAME_TEMPORAL_REPROJECTION_QA");
        std::printf("[PASS] RC83_RT3D_SAME_D3D12_DEVICE_QUEUE; adapterLuid=%lld dxrTier=%u\n",
            static_cast<long long>(rt.adapter_luid),rt.dxr_tier);
        // The integration API DenoiseD3D12 returns void. The native bridge
        // counts record attempts, NOT verified vendor pipeline success. An
        // NRI ERROR can be printed even if this process returns 0. The BAT
        // promotes this candidate to PASS only when the vendor log is clean.
        std::puts("[INFO] RC83_RT3D_NATIVE_CANDIDATE; vendorLogGate=PENDING");
        std::puts("[INFO] NRD_RELAX_RECORD_ATTEMPTS=8; FENCE_COMPLETED=1; SAME_DEVICE_QUEUE=1; CPU_READBACK_ONLY_FOR_QA=1");
        return 0;
    }catch(const std::exception& e){
        std::fprintf(stderr,"[FAIL] RC83_RT3D_NATIVE_PROOF %s\n",e.what());return 1;
    }
}
