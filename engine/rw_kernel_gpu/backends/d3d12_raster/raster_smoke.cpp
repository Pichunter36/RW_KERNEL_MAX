// Standalone Windows hardware acceptance: creates Box without RW_KERNEL or MAX.
// GPU draw is mandatory. CPU readback exists ONLY to verify/export QA reference PPMs.
#include <windows.h> // SSS smoke uses WinAPI in ordinary, GAS and Agility builds.
#include "rw_raster_backend_abi.h"
#include "rw_raster_matrix.h"
#include "rw_authored_uv_sidecar_v1.h"
#include "tests/rw_relay_material_qa.h"
#include "s224_vm_typed_fixture.h"
#include "tests/rw_optical_scene_qa.h"
#include "tests/rw_final_equivalence_qa.h"
#ifdef RW_GPU_GAS_CANDIDATE_BUILD
#include "tests/rw_gas_raster_qa.h"
#include "../../adapters/raster_dcomp/rw08_material_preview_geometry.h"
#include <d3d12.h>
#include <d3d12sdklayers.h>
#include <memory>
#pragma comment(lib,"d3d12.lib")
RW_RASTER_API int32_t rw_gpu_raster_read_gas_reflection_workbench_v1(uint64_t,uint64_t,uint64_t,uint32_t*,uint64_t) noexcept;
RW_RASTER_API int32_t rw_gpu_raster_read_gas_primary_workbench_v1(uint64_t,uint64_t,uint64_t,uint32_t,uint16_t*,uint64_t) noexcept;
RW_RASTER_API int32_t rw_gpu_raster_draw_gas_workbench_v2(uint64_t,const RwRasterDrawRequestV1*,const RwRasterBeautyRequestV1*,RwRasterDrawInfoV1*,const RwRasterRegionalUniformV1*,const rw_compiled_material::Request*,const uint32_t*,size_t,const uint8_t*,const char* const*,const char* const*,const RwAuthoredUvSetV1*,const uint64_t*,const RwAuthoredFrameSetV1*) noexcept;
#endif
#ifdef RW_CLOS_FRAME_SMOKE_AGILITY
#include "tests/rw_final_ggx_ms_qa.h"
#include "tests/rw_final_width_qa.h"
#include <d3d12.h>
#include <d3d12sdklayers.h>
#pragma comment(lib,"d3d12.lib")
#include "rt3c2b_agility_version.h"
extern "C" {
__declspec(dllexport) extern const UINT D3D12SDKVersion = RW_RT3C2B_AGILITY_VERSION;
__declspec(dllexport) extern const char* D3D12SDKPath = ".\\D3D12\\";
}
#endif
#include <algorithm>
#include <array>
#include <iterator>
#include <utility>
#include <cmath>
#include <cstring>
#include <stdexcept>
#include <filesystem>
#include <cstdint>
#include <cstdio>
#include <fstream>
#include <string>
#include <vector>

namespace {
struct Vec3 {float x,y,z;};
Vec3 sub(Vec3 a,Vec3 b){return {a.x-b.x,a.y-b.y,a.z-b.z};}
Vec3 cross(Vec3 a,Vec3 b){return {a.y*b.z-a.z*b.y,a.z*b.x-a.x*b.z,a.x*b.y-a.y*b.x};}
float dot(Vec3 a,Vec3 b){return a.x*b.x+a.y*b.y+a.z*b.z;}
Vec3 norm(Vec3 a){const auto l=std::sqrt(dot(a,a));return {a.x/l,a.y/l,a.z/l};}
void camera(float m[16]){
    // RH, Z-up, D3D positive depth [0,1]. Column-major portable wire matrix.
    const Vec3 eye{4.0f,-6.0f,4.0f},focus{0,0,0};
    const auto forward=norm(sub(focus,eye));
    const auto right=norm(cross(forward,{0,0,1}));
    const auto up=cross(right,forward);
    const float world_w=6.0f,world_h=3.375f,near_plane=0.1f,far_plane=30.0f;
    const float rx[]={right.x,right.y,right.z};
    const float uy[]={up.x,up.y,up.z};
    const float fz[]={forward.x,forward.y,forward.z};
    for(int i=0;i<16;++i)m[i]=0;
    for(int i=0;i<3;++i){
        m[i*4+0]=rx[i]*2.0f/world_w;
        m[i*4+1]=uy[i]*2.0f/world_h;
        m[i*4+2]=fz[i]/(far_plane-near_plane);
    }
    m[12]=-dot(right,eye)*2.0f/world_w;
    m[13]=-dot(up,eye)*2.0f/world_h;
    m[14]=(-dot(forward,eye)-near_plane)/(far_plane-near_plane);
    m[15]=1.0f;
}
#pragma pack(push,1)
struct BmpFileHeader {uint16_t magic;uint32_t file_size;uint16_t a;uint16_t b;uint32_t pixel_offset;};
struct BmpInfoHeader {uint32_t size;int32_t width;int32_t height;uint16_t planes;uint16_t bpp;
    uint32_t compression;uint32_t image_size;int32_t xppm;int32_t yppm;uint32_t used;uint32_t important;};
#pragma pack(pop)
static_assert(sizeof(BmpFileHeader)==14);
static_assert(sizeof(BmpInfoHeader)==40);
void save_bmp(const std::filesystem::path& file_path,const std::vector<uint8_t>& rgba,int w,int h){
    const uint32_t pitch=(uint32_t(w)*3u+3u)&~3u;
    const BmpFileHeader f{0x4D42u,54u+pitch*uint32_t(h),0,0,54u};
    const BmpInfoHeader info{40,w,h,1,24,0,pitch*uint32_t(h),2835,2835,0,0};
    std::ofstream out(file_path,std::ios::binary);
    if(!out)throw std::runtime_error("RW_RASTER_BMP_OUTPUT_UNWRITABLE");
    out.write(reinterpret_cast<const char*>(&f),sizeof(f));
    out.write(reinterpret_cast<const char*>(&info),sizeof(info));
    std::vector<char> row(pitch,0);
    for(int y=h-1;y>=0;--y){
        for(int x=0;x<w;++x){
            const auto src=(size_t(y)*w+x)*4;
            row[size_t(x)*3+0]=static_cast<char>(rgba[src+2]);
            row[size_t(x)*3+1]=static_cast<char>(rgba[src+1]);
            row[size_t(x)*3+2]=static_cast<char>(rgba[src]);
        }
        out.write(row.data(),row.size());
    }
    if(!out)throw std::runtime_error("RW_RASTER_BMP_WRITE_FAILED");
}
uint64_t checksum(const std::vector<uint8_t>& rgba){
    uint64_t hash=14695981039346656037ull;
    for(uint8_t byte:rgba){hash^=byte;hash*=1099511628211ull;}
    return hash;
}
}
#ifdef RW_GPU_GAS_CANDIDATE_BUILD
static void primary_qa(uint64_t sid,const rw_gas_raster_qa::Fixture& f,const RwRasterDrawInfoV1& info,bool reflection){
    const auto count=uint64_t(f.draw.width)*f.draw.height;
    std::vector<uint16_t> base(size_t(count)*2u,0x7e00u),frames,weights;
    static uint64_t previousDrawFence=0; // one fresh QA process/session per target
    auto read=[&](uint32_t channel,std::vector<uint16_t>& data){
        if(rw_gpu_raster_read_gas_primary_workbench_v1(sid,f.draw.scene_revision,info.completed_fence,channel,data.data(),data.size()))throw std::runtime_error("RW_GAS_PRIMARY_QA_READBACK");};
    if(!rw_gpu_raster_read_gas_primary_workbench_v1(sid,f.draw.scene_revision+1u,info.completed_fence,0u,base.data(),base.size())||
       !rw_gpu_raster_read_gas_primary_workbench_v1(sid,f.draw.scene_revision,info.completed_fence+1u,0u,base.data(),base.size())||
       !rw_gpu_raster_read_gas_primary_workbench_v1(sid,f.draw.scene_revision,info.completed_fence,0u,base.data(),base.size()-1u))throw std::runtime_error("RW_GAS_PRIMARY_QA_NEGATIVE");
    if(!SetEnvironmentVariableW(L"RW_GPU_GAS_QA_DIAGNOSTICS",L"0"))throw std::runtime_error("RW_GAS_PRIMARY_QA_ENV");
    const auto denied=rw_gpu_raster_read_gas_primary_workbench_v1(sid,f.draw.scene_revision,info.completed_fence,0u,base.data(),base.size());
    if(!SetEnvironmentVariableW(L"RW_GPU_GAS_QA_DIAGNOSTICS",L"1")||!denied)throw std::runtime_error("RW_GAS_PRIMARY_QA_ENV_FENCE");
    if(previousDrawFence&&!rw_gpu_raster_read_gas_primary_workbench_v1(sid,f.draw.scene_revision,previousDrawFence,0u,base.data(),base.size()))throw std::runtime_error("RW_GAS_PRIMARY_QA_STALE_FENCE");
    if(!std::all_of(base.begin(),base.end(),[](uint16_t value){return value==0x7e00u;}))throw std::runtime_error("RW_GAS_PRIMARY_QA_REJECTED_WRITE");
    read(0u,base);previousDrawFence=info.completed_fence;
    if(reflection){frames.resize(size_t(count)*4u);weights.resize(size_t(count)*2u);read(1u,frames);read(2u,weights);}
    else if(!rw_gpu_raster_read_gas_primary_workbench_v1(sid,f.draw.scene_revision,info.completed_fence,2u,base.data(),base.size()))throw std::runtime_error("RW_GAS_PRIMARY_QA_INACTIVE_COAT_GUIDE");
    const auto result=rw_gas_raster_qa::verify_primary_guides(f,base,frames,weights);
    std::printf("[GAS PRIMARY NUMERIC] groups=%zu,%zu,%zu,%zu base=%g coat=%g geometry=%g\n",result.groups[0],result.groups[1],result.groups[2],result.groups[3],result.maxBase,result.maxCoat,result.maxGeometry);
}
#endif
int wmain(int argc,wchar_t* argv[]){
    if(argc<3){std::fprintf(stderr,"usage: rw_raster_smoke.exe SHADER_DIRECTORY OUTPUT_DIRECTORY\n");return 2;}
    try {
#ifdef RW_GPU_GAS_CANDIDATE_BUILD
        const std::wstring gasArg=argc==4?argv[3]:L"";
        const uint32_t dxrProbe=gasArg==L"--gas-dxr-probe-traversal"?1u:gasArg==L"--gas-dxr-probe-bank"?2u:gasArg==L"--gas-dxr-probe-vm"?3u:gasArg==L"--gas-dxr-probe-batch"?4u:gasArg==L"--gas-dxr-probe-small"?5u:gasArg==L"--gas-dxr-aov-owner-uv"?6u:gasArg==L"--gas-dxr-aov-attribute"?7u:gasArg==L"--gas-dxr-aov-normal"?8u:gasArg==L"--gas-dxr-aov-tangent"?9u:gasArg==L"--gas-dxr-aov-bitangent"?10u:gasArg==L"--gas-dxr-secondary-owner-uv"?11u:gasArg==L"--gas-dxr-secondary-attribute"?12u:gasArg==L"--gas-dxr-secondary-normal"?13u:gasArg==L"--gas-dxr-secondary-tangent"?14u:gasArg==L"--gas-dxr-secondary-bitangent"?15u:gasArg==L"--gas-dxr-secondary-base-normal"?16u:gasArg==L"--gas-dxr-secondary-coat-normal"?17u:gasArg==L"--gas-dxr-secondary-base-tangent"?18u:gasArg==L"--gas-dxr-secondary-coat-tangent"?19u:0u;
        if(argc==4&&gasArg.rfind(L"--gas-",0)==0){
            const auto mode=std::to_wstring(dxrProbe);
            if(dxrProbe&&dxrProbe!=5u){
                if(!SetEnvironmentVariableW(L"RW_GPU_GAS_DXR_QA_PROBE",mode.c_str()))throw std::runtime_error("RW_GAS_QA_PROBE_ENV");
            }else{
                wchar_t prior[2]{};
                if(GetEnvironmentVariableW(L"RW_GPU_GAS_DXR_QA_PROBE",prior,2u)!=0u&&!SetEnvironmentVariableW(L"RW_GPU_GAS_DXR_QA_PROBE",nullptr))throw std::runtime_error("RW_GAS_QA_PROBE_ENV_CLEAR");
            }
            if(!SetEnvironmentVariableW(L"RW_GPU_GAS_QA_DIAGNOSTICS",L"1"))throw std::runtime_error("RW_GAS_QA_DIAGNOSTICS_ENV");
            ID3D12Debug* debug=nullptr;
            if(SUCCEEDED(D3D12GetDebugInterface(IID_PPV_ARGS(&debug)))&&debug){debug->EnableDebugLayer();debug->Release();std::puts("[GAS QA] D3D12 debug layer enabled");}
            ID3D12DeviceRemovedExtendedDataSettings* dred=nullptr;
            if(SUCCEEDED(D3D12GetDebugInterface(IID_PPV_ARGS(&dred)))&&dred){
                dred->SetAutoBreadcrumbsEnablement(D3D12_DRED_ENABLEMENT_FORCED_ON);
                dred->SetPageFaultEnablement(D3D12_DRED_ENABLEMENT_FORCED_ON);
                dred->Release();std::puts("[GAS QA] DRED enabled");
            }
        }
#endif
#ifdef RW_CLOS_FRAME_SMOKE_AGILITY
        const std::wstring finalArg=argc==4?argv[3]:L"";
        if(finalArg==L"--integration-rt"||finalArg==L"--integration-fuzz-rt"){
            if(!SetEnvironmentVariableW(L"RW_GPU_RT_FENCE_QA",L"1"))throw std::runtime_error("RT_FENCE_QA_ENV");
            ID3D12DeviceRemovedExtendedDataSettings* dred=nullptr;
            if(SUCCEEDED(D3D12GetDebugInterface(IID_PPV_ARGS(&dred)))&&dred){dred->SetAutoBreadcrumbsEnablement(D3D12_DRED_ENABLEMENT_FORCED_ON);dred->SetPageFaultEnablement(D3D12_DRED_ENABLEMENT_FORCED_ON);dred->Release();std::puts("[RT QA] DRED enabled");}
            else std::puts("[RT QA] DRED unavailable");
        }
        const bool finalSequence=finalArg==L"--integration-final-depth";
        const bool extendedLongSequence=finalArg==L"--integration-final-extended-long";
        const bool extendedSequence=finalArg==L"--integration-final-extended-surface"||extendedLongSequence;
        const bool productionSequence=finalArg==L"--integration-final-production-surface";
        const bool generalSequence=finalArg==L"--integration-final-general-surface";
        const bool widthSequence=finalArg==L"--integration-final-width";
        const bool fuzzSequence=finalArg==L"--integration-final-fuzz";
        const bool layerSequence=finalArg==L"--integration-final-layer";
        const bool msSequence=finalArg==L"--integration-final-ggx-ms"||generalSequence||productionSequence||extendedSequence||widthSequence||fuzzSequence||layerSequence;
        const uint32_t freshDepth=finalArg==L"--integration-final-fresh-6"?6u:
            finalArg==L"--integration-final-fresh-8"?8u:
            finalArg==L"--integration-final-fresh-12"?12u:
            finalArg==L"--integration-final-fresh-compiled1080"?8u:0u;
        const bool freshCompiled=finalArg==L"--integration-final-fresh-compiled1080";
        if(finalSequence||freshDepth||msSequence){
            if(productionSequence||extendedSequence||widthSequence||fuzzSequence||layerSequence){if(GetEnvironmentVariableW(L"RW_GPU_FINAL_QA_DIAGNOSTICS",nullptr,0u)&&!SetEnvironmentVariableW(L"RW_GPU_FINAL_QA_DIAGNOSTICS",nullptr))throw std::runtime_error("FINAL_QA_ENV");}
            else if(!SetEnvironmentVariableW(L"RW_GPU_FINAL_QA_DIAGNOSTICS",L"1"))throw std::runtime_error("FINAL_QA_ENV");
            // Breadcrumb collection only; do not change production debug layer or TDR.
            ID3D12DeviceRemovedExtendedDataSettings* dred=nullptr;
            if(SUCCEEDED(D3D12GetDebugInterface(IID_PPV_ARGS(&dred)))&&dred){
                dred->SetAutoBreadcrumbsEnablement(D3D12_DRED_ENABLEMENT_FORCED_ON);
                dred->SetPageFaultEnablement(D3D12_DRED_ENABLEMENT_FORCED_ON);
                dred->Release();std::puts("[FINAL QA] DRED enabled");
            }else std::puts("[FINAL QA] DRED unavailable");
        }
#endif
        RwRasterProbeV1 probe{};probe.size=sizeof(probe);
        if(rw_gpu_raster_probe_v1(&probe)!=0||!probe.hardware_available){
            std::fprintf(stderr,"[FAIL] RW08_RASTER_HARDWARE_PROBE %s\n",probe.diagnostic);return 3;
        }
        RwRasterSessionInfoV1 session{};session.size=sizeof(session);
#ifdef RW_GPU_GAS_CANDIDATE_BUILD
        const bool assignedPreview=gasArg==L"--gas-preview-workbench"||gasArg==L"--gas-preview-cross";
        if((assignedPreview?rw_gpu_raster_open_material_preview_v1(argv[1],&session):rw_gpu_raster_open_v1(argv[1],&session))!=0){
#else
        if(rw_gpu_raster_open_v1(argv[1],&session)!=0){
#endif
            std::fprintf(stderr,"[FAIL] RW08_RASTER_OPEN %s\n",session.diagnostic);return 4;
        }
        // Canonical 0.8 synthetic Box topology, identical to the JS/Rust SDK fixture.
        constexpr float vertices[]={
            -1,-1,-1, 1,-1,-1, 1,1,-1, -1,1,-1,
            -1,-1, 1, 1,-1, 1, 1,1,1, -1,1,1
        };
        constexpr uint32_t indices[]={
            0,1,2,0,2,3, 4,6,5,4,7,6,
            0,4,5,0,5,1, 1,5,6,1,6,2,
            2,6,7,2,7,3, 3,7,4,3,4,0
        };
        const RwRasterMeshV1 mesh{vertices,8,indices,36};
        RwRasterInstanceV1 instance{};
        instance.mesh_index=0;
        for(int i=0;i<4;++i)instance.model_column_major[i*4+i]=1.0f;
        instance.base_rgba[0]=0.56f;instance.base_rgba[1]=0.68f;
        instance.base_rgba[2]=0.82f;instance.base_rgba[3]=1.0f;
        RwRasterDrawRequestV1 request{};
        request.size=sizeof(request);request.abi_version=RW_RASTER_ABI_V1;
        request.width=640;request.height=360;
        request.mesh_count=1;request.instance_count=1;
        request.meshes=&mesh;request.instances=&instance;request.scene_revision=1;
        camera(request.view_projection_column_major);
#ifdef RW_CLOS_FRAME_SMOKE_AGILITY
        if(finalArg==L"--integration-fuzz-raster"||finalArg==L"--integration-fuzz-rt"){
            // WB42: actual ordinary opaque scene, same indexed packet and authored
            // UV as the FINAL Fuzz furnace. Separate fresh process per target.
            const bool rt=finalArg==L"--integration-fuzz-rt";
            const auto sid=session.session;
            const float xyz[]={-1.f,-1.f,0.f,1.f,-1.f,0.f,1.f,1.f,0.f,-1.f,1.f,0.f};
            const uint32_t indices2[]={0u,1u,2u,0u,2u,3u};
            const RwRasterMeshV1 plane{xyz,4u,indices2,6u};
            request.width=160u;request.height=90u;request.mode=RW_RASTER_MODE_BEAUTY;
            request.meshes=&plane;request.instance_count=2u;
            RwRasterInstanceV1 pair[]={instance,instance};pair[1].model_column_major[12]=100.f;pair[1].model_column_major[14]=-2.f;request.instances=pair;
            RwRasterBeautyMaterialV1 materials[2]{};
            for(auto& m:materials){m.opacity=1.f;m.roughness=.85f;m.metallic=.25f;for(auto& channel:m.base_color_linear)channel=.4f;}
            RwRasterBeautyRequestRt6V12 raw{};auto& q=raw.v11.v10.v9.v8.v7;
            q.base.size=rt?sizeof(raw):sizeof(RwRasterBeautyRequestV1);q.base.abi_version=rt?RW_RASTER_BEAUTY_RT6_V12:RW_RASTER_BEAUTY_ABI_V1;
            q.base.material_count=2u;q.base.materials=materials;q.base.lighting_mode=1u;
            q.base.camera_position_xyz[0]=4.f;q.base.camera_position_xyz[1]=-6.f;q.base.camera_position_xyz[2]=4.f;
            q.base.exposure=1.f;q.base.ambient=.38f;q.base.environment=.9f;q.base.key=2.2f;q.base.fill=.95f;q.base.rim=1.35f;
            q.key_size=q.fill_size=q.rim_size=1.f;for(auto& light:q.lights){for(auto& c:light.color_linear)c=1.f;light.width_scale=light.height_scale=1.f;}
            q.quality_preset=0u;q.target_spp=16u;raw.v11.v10.v9.v8.max_indirect_depth=3u;
            raw.v11.v10.v9.render_scale_percent=100u;raw.v11.diagnostic_view=107u;raw.smooth_angle_degrees=25.f;raw.reserved_v12=1u;
            if(rw_gpu_raster_set_effects_v1(sid,request.mode,0u,0.f,12.f,0.f)||rw_gpu_raster_set_reflections_v1(sid,request.mode,0u,0.f,25.f,.72f,64u)||rw_gpu_raster_set_shadows_v1(sid,request.mode,0u,.85f))throw std::runtime_error("FUZZ_VIEW_EFFECTS");
            const float cornerUv[]={0.f,0.f,2.f,0.f,2.f,2.f,0.f,0.f,2.f,2.f,0.f,2.f};
            constexpr uint64_t meshUid=79u;const uint64_t uids[]={meshUid,meshUid};
            const RwAuthoredUvMeshV1 uvMesh{0u,0u,meshUid,6u,1000.f,cornerUv};
            std::vector<uint8_t> off,uniform;uint64_t lastFence=0u;
            for(uint32_t c=0;c<5u;++c){
                rw_relay_qa::IndexedReflectionFixture fixture(materials[0],true);
                if(c>=1u&&c<=3u)fixture.bind_fuzz(.6f,{.8f,.25f,.1f},.5f,c-1u);
                request.scene_revision=1u+c;
                if(rt&&c==4u&&!SetEnvironmentVariableW(L"RW_GPU_RT_COAT_COMPARE",L"1"))throw std::runtime_error("RAW107_ATLAS_QA_ENV");
                const RwAuthoredUvSetV1 uvSet{sizeof(uvSet),RW_AUTHORED_UV_ABI_V1,1u,0u,request.scene_revision,&uvMesh};
                if(rt&&(rw_gpu_raster_set_rt_progressive_v1(sid,0u)||rw_gpu_raster_set_rt_progressive_v1(sid,1u)||rw_gpu_raster_set_rt_render_profile_v1(sid,0u)))throw std::runtime_error("FUZZ_VIEW_RT_RESET");
                RwRasterDrawInfoV1 frame{};frame.size=sizeof(frame);
                if(rw_gpu_raster_draw_resident_scene_v1(sid,&request,&q.base,&frame,&fixture.packet,&uvSet,uids,nullptr,9040u+c)||frame.completed_fence<=lastFence||frame.completed_fence==UINT64_MAX||frame.width!=request.width||frame.height!=request.height||(rt&&(!std::strstr(frame.diagnostic,"rt3dSamples=1;")||!std::strstr(frame.diagnostic,"nrdGpuDispatches=0"))))throw std::runtime_error(std::string("FUZZ_VIEW_DRAW:")+frame.diagnostic);
                lastFence=frame.completed_fence;
                std::vector<uint8_t> pixels(size_t(request.width)*request.height*4u);
                if(rw_gpu_raster_debug_readback_v1(sid,pixels.data(),pixels.size()))throw std::runtime_error("FUZZ_VIEW_READBACK");
                for(size_t p=0;p<pixels.size();p+=4u)if(pixels[p]>200u&&pixels[p+1u]<20u&&pixels[p+2u]>200u)throw std::runtime_error("FUZZ_VIEW_DIAGNOSTIC");
                if(c==0u)off=pixels;
                else if(c==1u)uniform=pixels;
                else {const auto& reference=c==4u?off:uniform;for(size_t p=0;p<pixels.size();++p)if(std::abs(int(pixels[p])-int(reference[p]))>1)throw std::runtime_error("FUZZ_VIEW_UFD_OR_RESTORE");}
                if(c==1u){size_t changed=0;for(size_t p=0;p<pixels.size();p+=4u)if(std::max({std::abs(int(pixels[p])-int(off[p])),std::abs(int(pixels[p+1u])-int(off[p+1u])),std::abs(int(pixels[p+2u])-int(off[p+2u]))})>=3)++changed;if(changed<8u)throw std::runtime_error("FUZZ_VIEW_NOT_VISIBLE");std::printf("[FUZZ VIEW EDIT] target=%s pixels=%zu\n",rt?"RAW107":"Raster",changed);}
                std::printf("[FUZZ VIEW FENCED] target=%s case=%u fence=%llu\n",rt?"RAW107":"Raster",c,static_cast<unsigned long long>(lastFence));
            }
            if(rt){SetEnvironmentVariableW(L"RW_GPU_RT_COAT_COMPARE",nullptr);std::puts("[PASS] CLOS_I4_RAW107_ATLAS_ISOLATION; unauthorized legacy flag, ordinary display restore within one byte");}
            if(rw_gpu_raster_close_v1(sid))throw std::runtime_error("FUZZ_VIEW_CLOSE");
            std::printf("[PASS] CLOS_I4_FUZZ_VIEW; target=%s; active indexed U/F/D weight, visible edit and inactive restore; display parity only\n",rt?"RAW107":"Raster");return 0;
        }
        if(msSequence){
            // Actual ordinary FINAL transport, constant physical environment,
            // no extra shader export, no replacement light or reference renderer.
            const auto sid=session.session;
            const auto env=[](const wchar_t* key,const wchar_t* value){if(!value&&!GetEnvironmentVariableW(key,nullptr,0u))return;if(!SetEnvironmentVariableW(key,value))throw std::runtime_error("FINAL_GGX_MS_ENV");};
            const auto directory=std::filesystem::absolute(std::filesystem::path(argv[2]));
            std::filesystem::create_directories(directory);
            const auto ibl=directory/"unit_furnace.rwib";
            const auto source=std::filesystem::path(argv[1])/"rw_kernel_gpu_raster_studio_ibl.rwib";
            std::ifstream inputAsset(source,std::ios::binary);
            std::vector<uint8_t> bytes(std::istreambuf_iterator<char>{inputAsset},std::istreambuf_iterator<char>{});
            if(bytes.size()!=353656u)throw std::runtime_error("FINAL_GGX_MS_RWIB_SIZE");
            // Preserve header; every RGBA16F texel is exactly one, including mip0.
            for(size_t k=32;k+1u<bytes.size();k+=2u){bytes[k]=0u;bytes[k+1u]=0x3cu;}
            {std::ofstream out(ibl,std::ios::binary);if(!out.write(reinterpret_cast<const char*>(bytes.data()),static_cast<std::streamsize>(bytes.size())))throw std::runtime_error("FINAL_GGX_MS_RWIB_WRITE");}
            if(rw_gpu_raster_set_environment_asset_v1(sid,ibl.wstring().c_str()))throw std::runtime_error("FINAL_GGX_MS_RWIB_ACTIVATE");
            const float planeVertices[]={-1.f,-1.f,0.f,1.f,-1.f,0.f,1.f,1.f,0.f,-1.f,1.f,0.f};
            const uint32_t planeIndices[]={0u,1u,2u,0u,2u,3u};
            const RwRasterMeshV1 plane{planeVertices,4u,planeIndices,6u};
            request.width=256u;request.height=128u;request.mode=RW_RASTER_MODE_BEAUTY;
            request.meshes=&plane;request.scene_revision=7u;
            RwRasterInstanceV1 pair[]={instance,instance};
            pair[1].model_column_major[12]=100.f;pair[1].model_column_major[14]=-2.f; // offscreen, below reflecting plane
            request.instances=pair;
            RwRasterBeautyMaterialV1 materials[2]{};
            RwRasterBeautyRequestRt6V12 raw{};auto& q=raw.v11.v10.v9.v8.v7;
            q.base.size=sizeof(raw);q.base.abi_version=RW_RASTER_BEAUTY_RT6_V12;
            q.base.materials=materials;q.base.lighting_mode=0u;q.base.environment=1.f;q.base.exposure=1.f;
            q.base.camera_position_xyz[0]=4.f;q.base.camera_position_xyz[1]=-6.f;q.base.camera_position_xyz[2]=4.f;
            q.key_size=q.fill_size=q.rim_size=1.f;
            for(auto& light:q.lights){for(auto& channel:light.color_linear)channel=1.f;light.width_scale=light.height_scale=1.f;}
            q.quality_preset=5u;q.target_spp=16u;raw.v11.v10.custom_target_spp=16u;
            raw.v11.v10.v9.render_scale_percent=100u;raw.v11.diagnostic_view=0u;raw.smooth_angle_degrees=25.f;raw.reserved_v12=1u;
            if(rw_gpu_raster_set_effects_v1(sid,request.mode,0u,0.f,8.f,0.f)||
               rw_gpu_raster_set_reflections_v1(sid,request.mode,0u,0.f,20.f,.5f,16u)||
               rw_gpu_raster_set_shadows_v1(sid,request.mode,0u,0.f))throw std::runtime_error("FINAL_GGX_MS_EFFECTS");
            env(L"RW_GPU_FINAL_QA_LEGACY_SHORT",L"0");env(L"RW_GPU_FINAL_LIVE_PREVIEW",L"0");env(L"RW_GPU_FINAL_GUIDES",L"1");
            const auto quad=rw_final_equivalence_qa::project_quad(planeVertices,request.view_projection_column_major,request.width,request.height);
            constexpr double mu=4./8.246211251235321; // exact orthographic camera forward, dot +Z
            using rw_final_equivalence_qa::Capture;
            Capture fuzzOff,fuzzUniform,baseline,candidate,narrowBaseline,layerCandidate,productionBase,editedDynamic,widthUniform,widthAniso;uint64_t fence=0;bool failed=false;
            const float cornerUv[]={0.f,0.f,2.f,0.f,2.f,2.f,0.f,0.f,2.f,2.f,0.f,2.f};
            constexpr uint64_t meshUid=79u;const uint64_t uids[]={meshUid,meshUid};
            const RwAuthoredUvMeshV1 uvMesh{0u,0u,meshUid,6u,1000.f,cornerUv};
            const bool generalized=generalSequence||productionSequence||extendedSequence||widthSequence||fuzzSequence||layerSequence;
            for(uint32_t c=layerSequence?56u:fuzzSequence?48u:widthSequence?36u:extendedSequence?28u:productionSequence?21u:generalSequence?9u:1u;c<=(layerSequence?61u:fuzzSequence?55u:widthSequence?47u:extendedSequence?35u:productionSequence?27u:generalSequence?20u:8u);++c){
                const bool enabled=layerSequence||fuzzSequence||widthSequence||extendedSequence||productionSequence||(generalSequence&&c<=18u)||c==2u||c==3u||c==4u||c==5u||c==8u;
                const bool narrow=c==7u||c==8u,compiled=narrow||c==5u||c>=11u;
                const bool adaptive=productionSequence&&c==24u;const uint32_t spp=adaptive?256u:16u;
                const uint32_t depth=(extendedLongSequence||c==4u||c==13u||c==35u||c==45u||(fuzzSequence&&c==52u)||(layerSequence&&c==61u)||adaptive)?8u:5u;
                const bool colored=(layerSequence?c==58u||c==59u||c==61u:fuzzSequence?true:widthSequence?c>=39u:extendedSequence?c!=28u:c==5u||c==10u||(c>=11u&&c<=14u)||c==16u||c>=18u);
                const std::array<float,3> color=colored?std::array<float,3>{.2f,.6f,.9f}:std::array<float,3>{1.f,1.f,1.f};
                const float roughness=widthSequence?(c==36u?.3f:c==37u?.04f:c==38u?.2f:c<=41u?77.f/255.f:c==42u?.15f:.85f):productionSequence?(c>=26u?.6f:1.f):narrow?.3f:.85f;
                const float metal=layerSequence?0.f:fuzzSequence?(c==53u?0.f:.5f):widthSequence?(c==36u||c==37u||c==42u?1.f:c==38u?0.f:.5f):extendedSequence?(c==33u||c==34u?1.f:(c==30u||c==31u||c==35u?.5f:0.f)):productionSequence?.5f:!generalSequence?1.f:((c>=11u&&c<=13u)||c==16u||c==19u||c==20u?.5f:0.f);
                const float dielectricIor=layerSequence?1.f:c==14u?2.f:(c==17u||c==18u?1.f:1.5f);
                const float coat=layerSequence?(c==56u?0.f:c==59u||c==61u?.65f:1.f):fuzzSequence?(c==53u?.65f:0.f):widthSequence?(c==43u||c==47u?.65f:0.f):extendedSequence?(c==31u?.65f:0.f):c==15u||c==17u?1.f:(productionSequence||c==16u||c==20u?.65f:0.f);
                const float coatIor=layerSequence&&c==60u?2.f:c==17u?1.f:1.5f,coatRoughness=layerSequence&&c==60u?.3f:widthSequence&&c==43u?.3f:.8f;
                const std::array<float,3> coatColor=(layerSequence?(c==58u||c==59u||c==61u):fuzzSequence||widthSequence||productionSequence||c==16u||c==20u||c==31u)?std::array<float,3>{.25f,.6f,.9f}:std::array<float,3>{1.f,1.f,1.f};
                const float specWeight=widthSequence?(c==42u?.35f:1.f):extendedSequence?(c==32u?0.f:c==28u||c==33u?1.f:.35f):1.f;
                const float diffuseRoughness=extendedSequence?(c==28u||c==31u?1.f:c==30u||c==35u?.6f:0.f):0.f;
                const std::array<float,3> specTint=(widthSequence&&c==42u)||(extendedSequence&&(c==29u||c==30u||c==31u||c==33u||c==35u))?std::array<float,3>{.3f,.6f,.9f}:std::array<float,3>{1.f,1.f,1.f};
                const float fuzzWeight=fuzzSequence&&c!=48u&&c!=55u?.6f:0.f,fuzzRough=c==54u?.05f:.5f;const std::array<float,3> fuzzColor{.8f,.25f,.1f};
                const float aniso=narrow?.8f:widthSequence&&c>=44u&&c<=46u?.6f:0.f,coatAniso=widthSequence&&c==47u?.6f:0.f;const bool rotated=widthSequence&&c==46u;
                for(auto& material:materials){material.opacity=1.f;material.metallic=metal;material.roughness=roughness;material.clearcoat=coat;std::copy(color.begin(),color.end(),material.base_color_linear);}
                request.instance_count=compiled?2u:1u;q.base.material_count=request.instance_count;
                request.scene_revision=7u+c;
                rw_relay_qa::IndexedReflectionFixture indexed(materials[0],generalized,dielectricIor,coatRoughness,coatIor,coatColor);
                if(extendedSequence||widthSequence||fuzzSequence||layerSequence)indexed.bind_extended_specular(specWeight,specTint,diffuseRoughness);
                if(c==22u||c==23u||c==26u)indexed.bind_roughness_rate(c!=22u,c==26u?153u:255u);
                if(widthSequence&&(c==40u||c==41u))indexed.bind_roughness_rate(c==41u,77u);
                if(aniso>0.f||coatAniso>0.f)indexed.bind_anisotropy(aniso,coatAniso,rotated);
                if(fuzzWeight>0.f)indexed.bind_fuzz(fuzzWeight,fuzzColor,fuzzRough,c==50u?1u:c==51u?2u:0u);
                // Canonical data, not the fallback Beauty row, owns this surface.
                if(productionSequence||extendedSequence)materials[0].roughness=.3f;
                if(widthSequence)materials[0].roughness=.7f;
                const RwAuthoredUvSetV1 uvSet{sizeof(uvSet),RW_AUTHORED_UV_ABI_V1,1u,0u,request.scene_revision,&uvMesh};
                q.target_spp=spp;raw.v11.v10.custom_target_spp=spp;
                raw.v11.v10.v9.v8.max_indirect_depth=depth;
                env(L"RW_GPU_FINAL_QA_GGX_MS",(productionSequence||extendedSequence||widthSequence||fuzzSequence||layerSequence)?(c==25u?L"0":nullptr):(enabled?L"1":L"0"));env(L"RW_GPU_FINAL_QA_COMPARE_LONG",(c==3u||c==12u)?L"1":L"0");
                const auto token=std::wstring(L"ggx_ms_")+std::to_wstring(c);
                const auto dir=directory/token;std::filesystem::create_directories(dir);
                const auto stem=dir/("viewer_full_spp"+std::to_string(spp)+"_qa0");
                for(const auto* suffix:{L"_physical_hdr.f32le",L"_final_albedo.f32le",L"_final_normal.f32le",L".json"})std::filesystem::remove(stem.wstring()+suffix);
                env(L"RW_GPU_PFC2B_CAPTURE_DIR",dir.wstring().c_str());env(L"RW_GPU_PFC2B_CAPTURE_SPP",std::to_wstring(spp).c_str());
                env(L"RW_GPU_PFC2B_CAPTURE_TOKEN",token.c_str());env(L"RW_GPU_PFC2B_CAPTURE_ROI",L"");
                env(L"RW_GPU_PFC2B_CAPTURE_CENTER",L"0.5,0.5,128");env(L"RW_GPU_PFC2B_CAPTURE_FULL_HDR",L"1");env(L"RW_GPU_PFC2B_CAPTURE_BEAUTY",L"0");
                if(rw_gpu_raster_set_rt_progressive_v1(sid,0u)||rw_gpu_raster_set_rt_progressive_v1(sid,1u)||rw_gpu_raster_set_rt_render_profile_v1(sid,0u))throw std::runtime_error("FINAL_GGX_MS_RESET");
                for(uint32_t n=1u;n<=spp;++n){
                    RwRasterDrawInfoV1 info{};info.size=sizeof(info);
                    const auto rc=compiled?rw_gpu_raster_draw_resident_final_v1(sid,&request,&q.base,&info,&indexed.packet,(productionSequence||extendedSequence||widthSequence||fuzzSequence||layerSequence||narrow)?&uvSet:nullptr,(productionSequence||extendedSequence||widthSequence||fuzzSequence||layerSequence||narrow)?uids:nullptr,nullptr,(generalized||narrow)?7355u+c:7355u,adaptive?1u:0u):rw_gpu_raster_draw_final_sample_v2(sid,&request,&q.base,&info,0u);
                    const auto sample=std::string("rt3dSamples=")+std::to_string(n)+";";
                    if(rc||info.completed_fence<=fence||info.completed_fence==UINT64_MAX||info.width!=request.width||info.height!=request.height||!std::strstr(info.diagnostic,sample.c_str())||!std::strstr(info.diagnostic,"nrdGpuDispatches=0"))
                        throw std::runtime_error("FINAL_GGX_MS_DRAW:case="+std::to_string(c)+";sample="+std::to_string(n)+";"+info.diagnostic);
                    fence=info.completed_fence;
                }
                if(!std::filesystem::is_regular_file(stem.wstring()+L".json"))throw std::runtime_error("FINAL_GGX_MS_RECEIPT");
                if(productionSequence||extendedSequence||widthSequence||fuzzSequence||layerSequence){
                    std::ifstream meta(std::filesystem::path(stem.wstring()+L".json"));const std::string report((std::istreambuf_iterator<char>(meta)),std::istreambuf_iterator<char>());
                    const auto number=[&](const char* key){const auto field=std::string("\"")+key+"\":";const auto at=report.find(field);if(at==std::string::npos)throw std::runtime_error("FINAL_SURFACE_RECEIPT_FIELD");return std::stoull(report.substr(at+field.size()));};
                    const auto lo=number("sampleMin"),hi=number("sampleMax"),total=number("sampleTotal"),converged=number("convergedPixels");const uint64_t pixels=uint64_t(request.width)*request.height;
                    if(report.find(adaptive?"\"adaptive\":true":"\"adaptive\":false")==std::string::npos||number("spp")!=spp||lo>hi||hi>spp||lo<(adaptive?224u:spp)||total<pixels*lo||total>pixels*hi||(!adaptive&&(hi!=spp||total!=pixels*spp||converged))||(adaptive&&(!converged||total>=pixels*spp||converged>pixels)))throw std::runtime_error("FINAL_SURFACE_SAMPLING_RECEIPT");
                    std::printf("[FINAL SURFACE SAMPLES] case=%u adaptive=%u spp=%u min=%llu max=%llu total=%llu converged=%llu\n",c,unsigned(adaptive),spp,(unsigned long long)lo,(unsigned long long)hi,(unsigned long long)total,(unsigned long long)converged);
                }
                const auto read=[&](const wchar_t* suffix){
                    const std::filesystem::path path=stem.wstring()+suffix;
                    const size_t count=size_t(request.width)*request.height*4u;
                    if(std::filesystem::file_size(path)!=count*sizeof(float))throw std::runtime_error("FINAL_GGX_MS_CHANNEL_SIZE");
                    std::vector<float> data(count);std::ifstream in(path,std::ios::binary);
                    if(!in.read(reinterpret_cast<char*>(data.data()),static_cast<std::streamsize>(count*sizeof(float))))throw std::runtime_error("FINAL_GGX_MS_CHANNEL_READ");
                    for(float v:data)if(!std::isfinite(v))throw std::runtime_error("FINAL_GGX_MS_CHANNEL_NONFINITE");
                    return data;
                };
                Capture actual{read(L"_physical_hdr.f32le"),read(L"_final_albedo.f32le"),read(L"_final_normal.f32le")};
                if(!narrow){
                    const double f0=specWeight*std::pow((double(dielectricIor)-1.)/(double(dielectricIor)+1.),2.);
                    const rw_final_ggx_ms_qa::GeneralSurface general{double(roughness)*roughness,metal,f0,coat,double(coatRoughness)*coatRoughness,coatIor,color,coatColor,specWeight,diffuseRoughness,specTint};
                    const auto expected=layerSequence?rw_final_width_qa::reference(mu,{general,0.,0.,false,false}):fuzzSequence?rw_final_width_qa::reference(mu,{general,0.,0.,false,false,fuzzWeight,fuzzRough,fuzzColor}):widthSequence?rw_final_width_qa::reference(mu,{general,aniso,coatAniso,rotated,false}):generalized?rw_final_ggx_ms_qa::general_reference(mu,general,enabled):rw_final_ggx_ms_qa::reference(mu,roughness*roughness,color,enabled);
                    const auto proof=rw_final_ggx_ms_qa::measure(actual.hdr,quad,request.width,request.height,expected);
                    std::printf("[GGX MS GPU FURNACE] case=%u enabled=%u compiled=%u depth=%u interior=%zu sky=%zu mean=%g,%g,%g reference=%g,%g,%g error=%g sky_error=%g\n",c,unsigned(enabled),unsigned(compiled),depth,proof.interior,proof.sky,proof.mean[0],proof.mean[1],proof.mean[2],expected[0],expected[1],expected[2],proof.maxMean,proof.maxSky);
                    if(proof.maxMean>rw_final_ggx_ms_qa::meanTolerance||proof.maxSky>rw_final_ggx_ms_qa::skyTolerance)failed=true;
                }
                const auto compare=[&](const Capture& ref,const char* label,double tolerance){
                    const auto h=rw_final_equivalence_qa::difference(ref.hdr,actual.hdr),a=rw_final_equivalence_qa::difference(ref.albedo,actual.albedo),n=rw_final_equivalence_qa::difference(ref.normal,actual.normal);
                    std::printf("[GGX MS GPU PARITY] %s hdr=%g albedo=%g normal=%g tolerance=%g\n",label,h.maximum,a.maximum,n.maximum,tolerance);
                    if(h.maximum>tolerance||a.maximum>tolerance||n.maximum>tolerance)failed=true;
                };
                if(c==1u)baseline=actual;
                if(c==2u||c==11u)candidate=actual;
                if(c==3u)compare(candidate,"short-long",rw_final_equivalence_qa::tolerance);
                if(c==4u)compare(candidate,"depth5-depth8",rw_final_equivalence_qa::tolerance);
                if(c==12u)compare(candidate,"general-short-long",rw_final_equivalence_qa::tolerance);
                if(c==13u)compare(candidate,"general-depth5-depth8",rw_final_equivalence_qa::tolerance);
                if(c==16u)layerCandidate=actual;
                if(c==19u||c==20u){
                    const auto& prior=c==19u?candidate:layerCandidate;
                    const auto d=rw_final_equivalence_qa::difference(prior.hdr,actual.hdr);
                    // A positive image delta alone is not physical proof; both
                    // ON and OFF additionally pass the independent HDR oracle.
                    std::printf("[GENERAL SURFACE A/B] case=%u hdr=%g\n",c,d.maximum);
                    if(d.maximum<.02)failed=true;
                }
                if(c==21u)productionBase=actual;
                if(c==30u)candidate=actual;
                if(c==35u)compare(candidate,extendedLongSequence?"extended-mixed-long-repeat":"extended-mixed-depth5-depth8",rw_final_equivalence_qa::tolerance);
                if(c==22u)compare(productionBase,"production-uniform-fixed",rw_final_equivalence_qa::tolerance);
                if(c==23u)compare(productionBase,"production-uniform-dynamic",rw_final_equivalence_qa::tolerance);
                if(c==25u)compare(productionBase,"production-unauthorized-off",rw_final_equivalence_qa::tolerance);
                if(c==26u){editedDynamic=actual;const auto d=rw_final_equivalence_qa::difference(productionBase.hdr,actual.hdr);std::printf("[FINAL SURFACE EDIT] delta=%g\n",d.maximum);if(d.maximum<.02)failed=true;}
                if(c==27u)compare(editedDynamic,"production-edited-dynamic-uniform",rw_final_equivalence_qa::tolerance);
                if(c==6u)compare(baseline,"disabled-repeat",0.);
                if(c==39u)widthUniform=actual;
                if(c==40u)compare(widthUniform,"smooth-uniform-fixed",rw_final_equivalence_qa::tolerance);
                if(c==41u)compare(widthUniform,"smooth-uniform-dynamic",rw_final_equivalence_qa::tolerance);
                if(c==44u)widthAniso=actual;
                if(c==45u)compare(widthAniso,"anisotropic-depth5-depth8",rw_final_equivalence_qa::tolerance);
                if(c==46u){const auto d=rw_final_equivalence_qa::difference(widthAniso.hdr,actual.hdr);std::printf("[FINAL WIDTH TANGENT EDIT] delta=%g\n",d.maximum);if(d.maximum<.002)failed=true;}
                if(c==48u)fuzzOff=actual;
                if(c==49u){fuzzUniform=actual;const auto d=rw_final_equivalence_qa::difference(fuzzOff.hdr,actual.hdr);std::printf("[FINAL FUZZ EDIT] delta=%g\n",d.maximum);if(d.maximum<.02)failed=true;}
                if(c==50u)compare(fuzzUniform,"fuzz-uniform-fixed",rw_final_equivalence_qa::tolerance);
                if(c==51u)compare(fuzzUniform,"fuzz-uniform-dynamic",rw_final_equivalence_qa::tolerance);
                if(c==52u)compare(fuzzUniform,"fuzz-depth5-depth8",rw_final_equivalence_qa::tolerance);
                if(c==55u)compare(fuzzOff,"fuzz-zero-repeat",0.);
                if(c==59u)layerCandidate=actual;
                if(c==61u)compare(layerCandidate,"layer-depth5-depth8",rw_final_equivalence_qa::tolerance);
                if(c==7u)narrowBaseline=actual;
                if(c==8u)compare(narrowBaseline,"excluded-narrow-aniso-domain",0.);
                std::printf("[GGX MS FINAL FENCED] case=%u fence=%llu\n",c,static_cast<unsigned long long>(fence));std::fflush(stdout);
                // Leave private flags off and prove ordinary Raster restoration.
                env(L"RW_GPU_FINAL_QA_GGX_MS",L"0");env(L"RW_GPU_FINAL_QA_COMPARE_LONG",L"0");env(L"RW_GPU_PFC2B_CAPTURE_DIR",L"");env(L"RW_GPU_PFC2B_CAPTURE_FULL_HDR",L"0");
                if(rw_gpu_raster_set_rt_progressive_v1(sid,0u))throw std::runtime_error("FINAL_GGX_MS_RESTORE_RESET");
                RwRasterBeautyRequestV1 viewport=q.base;viewport.size=sizeof(viewport);viewport.abi_version=RW_RASTER_BEAUTY_ABI_V1;
                RwRasterDrawInfoV1 view{};view.size=sizeof(view);
                if(rw_gpu_raster_draw_beauty_v1(sid,&request,&viewport,&view)||view.completed_fence<=fence||view.completed_fence==UINT64_MAX)throw std::runtime_error("FINAL_GGX_MS_RESTORE_DRAW");
                fence=view.completed_fence;
            }
            if(rw_gpu_raster_set_environment_asset_v1(sid,nullptr)||rw_gpu_raster_close_v1(sid))throw std::runtime_error("FINAL_GGX_MS_CLOSE");
            if(failed)throw std::runtime_error("FINAL_GGX_MS_NUMERICAL_MISMATCH");
            if(layerSequence)std::puts("[PASS] RW_FINAL_LAYER; six native FINAL jobs, matched diffuse substrate, repeated internal returns, clear and colored partial coverage, depth parity");
            else if(fuzzSequence)std::puts("[PASS] RW_FINAL_FUZZ; eight native FINAL jobs, Fuzz U/F/D, outer layer, depth and zero repeat");
            else if(widthSequence)std::puts("[PASS] RW_FINAL_WIDTH; twelve actual native FINAL jobs, smooth/anisotropic base and Coat, U/F/D parity, tangent edit");
            else if(extendedLongSequence)std::puts("[PASS] RW_FINAL_EXTENDED_LONG; eight actual FINAL jobs, all native Long depth8, F82/weight/rough diffuse, canonical indexed and repeat parity");
            else if(extendedSequence)std::puts("[PASS] RW_FINAL_EXTENDED_SURFACE; eight actual FINAL jobs, F82/weight/rough diffuse, canonical indexed and depth parity");
            else if(productionSequence)std::puts("[PASS] RW_FINAL_PRODUCTION_SURFACE; seven actual FINAL jobs, U/F/D parity, adaptive and unauthorized override, canonical owner edit");
            else if(generalSequence)std::puts("[PASS] RW_FINAL_GENERAL_SURFACE; twelve actual FINAL jobs, dielectric/mixed/rough colored layer, same estimator MIS and Short/Long parity");
            else std::puts("[PASS] RW_FINAL_GGX_MS_FURNACE; eight actual FINAL jobs, ordinary and indexed material, same estimator MIS, long path and excluded-domain parity");
            return 0;
        }
        if(finalSequence||freshDepth){
            // Actual ordinary FINAL ABI, no GAS, no regional bank, no diagnostic SBT.
            // One session: short/long path boundary, reported depth 8, max depth, then short again.
            const auto sid=session.session;
            request.width=256u;request.height=128u;request.mode=RW_RASTER_MODE_BEAUTY;
            RwRasterInstanceV1 pair[]={instance,instance};
            // A thin ground box gives the ordinary object real secondary-hit geometry.
            pair[1].model_column_major[0]=4.f;pair[1].model_column_major[5]=4.f;
            pair[1].model_column_major[10]=.1f;pair[1].model_column_major[14]=-1.15f;
            request.instances=pair;request.instance_count=2;
            RwRasterBeautyMaterialV1 materials[2]{};
            for(auto& material:materials){material.opacity=1.f;material.roughness=.45f;for(auto& channel:material.base_color_linear)channel=.5f;}
            RwRasterBeautyRequestRt6V12 raw{};auto& q=raw.v11.v10.v9.v8.v7;
            q.base.size=sizeof(raw);q.base.abi_version=RW_RASTER_BEAUTY_RT6_V12;
            q.base.material_count=2;q.base.materials=materials;q.base.lighting_mode=0;
            q.base.camera_position_xyz[0]=4.f;q.base.camera_position_xyz[1]=-6.f;q.base.camera_position_xyz[2]=4.f;
            q.base.exposure=1.f;q.base.environment=1.f;
            q.key_size=q.fill_size=q.rim_size=1.f;
            for(auto& light:q.lights){for(auto& channel:light.color_linear)channel=1.f;light.width_scale=light.height_scale=1.f;}
            q.quality_preset=5u;q.target_spp=16u;raw.v11.v10.custom_target_spp=16u;
            raw.v11.v10.v9.render_scale_percent=100u;raw.v11.diagnostic_view=0u;
            raw.smooth_angle_degrees=25.f;raw.reserved_v12=1u;
            if(rw_gpu_raster_set_effects_v1(sid,request.mode,0u,0.f,8.f,0.f)||
               rw_gpu_raster_set_reflections_v1(sid,request.mode,0u,0.f,20.f,.5f,16u)||
               rw_gpu_raster_set_shadows_v1(sid,request.mode,0u,0.f))throw std::runtime_error("ORDINARY_FINAL_EFFECTS");
            const auto env=[](const wchar_t* key,const wchar_t* value){if(!SetEnvironmentVariableW(key,value))throw std::runtime_error("ORDINARY_FINAL_ENV");};
            uint64_t fence=0;uint32_t caseIndex=0;
            // A complete indexed owner + unbound ordinary owner, no images or GAS.
            rw_relay_qa::IndexedReflectionFixture compiled(materials[0]);
            using rw_final_equivalence_qa::Capture;
            Capture prior,legacyEmission;
            bool parityFailed=false;
            // Legacy physical continuity independent of sampling: isolated emissive plane,
            // black environment, no other lights, no secondary geometry or self-hit.
            const float emissionVertices[]={-1.f,-1.f,0.f,1.f,-1.f,0.f,1.f,1.f,0.f,-1.f,1.f,0.f};
            const uint32_t emissionIndices[]={0u,1u,2u,0u,2u,3u};
            const RwRasterMeshV1 emissionMesh{emissionVertices,4u,emissionIndices,6u};
            RwRasterBeautyMaterialV1 emissionMaterial=materials[0];
            emissionMaterial.base_color_linear[0]=.25f;emissionMaterial.base_color_linear[1]=.5f;emissionMaterial.base_color_linear[2]=.75f;emissionMaterial.reserved=2.f;
            const std::vector<uint32_t> depths=finalSequence?std::vector<uint32_t>{1u,5u,5u,6u,8u,12u,8u,8u,1u,5u,5u,5u,5u}:std::vector<uint32_t>{freshDepth};
            for(const uint32_t depth:depths){
                ++caseIndex;
                const bool emissionCase=finalSequence&&caseIndex>=11u;
                const bool legacyCase=emissionCase&&caseIndex==11u;
                const bool compareLong=finalSequence&&(caseIndex==3u||caseIndex==13u);
                const bool comparePair=finalSequence&&(caseIndex==2u||caseIndex==3u||caseIndex==10u||emissionCase);
                if(emissionCase){request.meshes=&emissionMesh;request.instances=&instance;request.instance_count=1u;request.scene_revision=2u;q.base.material_count=1u;q.base.materials=&emissionMaterial;q.base.environment=0.f;}
                env(L"RW_GPU_FINAL_QA_LEGACY_SHORT",legacyCase?L"1":L"0");
                const bool compiledRoute=freshCompiled||(finalSequence&&caseIndex==8u);
                request.width=compiledRoute?1920u:finalSequence&&caseIndex==7u?640u:256u;
                request.height=compiledRoute?1080u:finalSequence&&caseIndex==7u?360u:128u;
                env(L"RW_GPU_FINAL_QA_COMPARE_LONG",compareLong?L"1":L"0");
                const auto name=std::wstring(L"ordinary_final_")+std::to_wstring(caseIndex)+L"_depth_"+std::to_wstring(depth);
                const auto dir=std::filesystem::path(argv[2])/name;std::filesystem::create_directories(dir);
                const auto stem=std::string("viewer_full_spp16_qa0");
                const auto hdr=dir/(stem+"_physical_hdr.f32le"),receipt=dir/(stem+".json");
                std::filesystem::remove(hdr);std::filesystem::remove(receipt);
                for(const auto* suffix:{"_final_albedo.f32le","_final_normal.f32le"})std::filesystem::remove(dir/(stem+suffix));
                raw.v11.v10.v9.v8.max_indirect_depth=depth;
                if(rw_gpu_raster_set_rt_progressive_v1(sid,0u)||rw_gpu_raster_set_rt_progressive_v1(sid,1u)||rw_gpu_raster_set_rt_render_profile_v1(sid,0u))throw std::runtime_error("ORDINARY_FINAL_RESET");
                env(L"RW_GPU_PFC2B_CAPTURE_DIR",dir.wstring().c_str());env(L"RW_GPU_PFC2B_CAPTURE_SPP",L"16");
                env(L"RW_GPU_PFC2B_CAPTURE_TOKEN",name.c_str());env(L"RW_GPU_PFC2B_CAPTURE_ROI",L"");
                env(L"RW_GPU_PFC2B_CAPTURE_CENTER",L"0.5,0.5,128");env(L"RW_GPU_PFC2B_CAPTURE_FULL_HDR",L"1");
                env(L"RW_GPU_PFC2B_CAPTURE_BEAUTY",L"0");env(L"RW_GPU_FINAL_LIVE_PREVIEW",L"0");env(L"RW_GPU_FINAL_GUIDES",comparePair?L"1":L"0");
                std::printf("[ORDINARY FINAL START] case=%u depth=%u extent=%ux%u spp=16 route=%s compare=%u\n",caseIndex,depth,request.width,request.height,compiledRoute?"compiled":"ordinary",unsigned(compareLong));std::fflush(stdout);
                for(uint32_t n=1u;n<=16u;++n){
                    RwRasterDrawInfoV1 info{};info.size=sizeof(info);
                    const auto sample=std::string("rt3dSamples=")+std::to_string(n)+";";
                    const int32_t rc=compiledRoute?rw_gpu_raster_draw_resident_final_v1(sid,&request,&q.base,&info,&compiled.packet,nullptr,nullptr,nullptr,7000u+caseIndex,0u):rw_gpu_raster_draw_final_sample_v2(sid,&request,&q.base,&info,0u);
                    if(rc||
                       info.completed_fence<=fence||info.completed_fence==UINT64_MAX||info.width!=request.width||info.height!=request.height||
                       !std::strstr(info.diagnostic,sample.c_str())||!std::strstr(info.diagnostic,"nrdGpuDispatches=0"))
                        throw std::runtime_error("ORDINARY_FINAL_DRAW:depth="+std::to_string(depth)+";sample="+std::to_string(n)+";"+info.diagnostic);
                    fence=info.completed_fence;
                }
                const size_t count=size_t(request.width)*request.height*4u;
                if(!std::filesystem::is_regular_file(receipt)||std::filesystem::file_size(hdr)!=count*sizeof(float))throw std::runtime_error("ORDINARY_FINAL_HDR_MISSING");
                std::vector<float> pixels(count);std::ifstream input(hdr,std::ios::binary);
                if(!input.read(reinterpret_cast<char*>(pixels.data()),static_cast<std::streamsize>(count*sizeof(float))))throw std::runtime_error("ORDINARY_FINAL_HDR_READ");
                double energy=0.;for(size_t i=0;i<count;++i){if(!std::isfinite(pixels[i]))throw std::runtime_error("ORDINARY_FINAL_HDR_NONFINITE");if(i%4u!=3u)energy+=std::abs(pixels[i]);}
                if(energy<=1.)throw std::runtime_error("ORDINARY_FINAL_HDR_EMPTY");
                if(comparePair){
                    const auto readGuide=[&](const char* suffix){
                        const auto file=dir/(stem+suffix+".f32le");
                        if(std::filesystem::file_size(file)!=count*sizeof(float))throw std::runtime_error("FINAL_LONG_COMPARE_GUIDE_EXTENT");
                        std::vector<float> v(count);std::ifstream in(file,std::ios::binary);
                        if(!in.read(reinterpret_cast<char*>(v.data()),static_cast<std::streamsize>(count*sizeof(float))))throw std::runtime_error("FINAL_LONG_COMPARE_GUIDE_READ");
                        for(float value:v)if(!std::isfinite(value))throw std::runtime_error("FINAL_LONG_COMPARE_GUIDE_NONFINITE");
                        return v;
                    };
                    Capture actual{pixels,readGuide("_final_albedo"),readGuide("_final_normal")};
                    const auto compare=[&](const Capture& ref,const char* label){
                        bool ok=true;
                        const auto channel=[&](const std::vector<float>& a,const std::vector<float>& b,const char* channelName){
                            const auto d=rw_final_equivalence_qa::difference(a,b);
                            std::printf("[FINAL LONG PARITY] pair=%s channel=%s relative_max=%g rms=%g over=%llu pixel=%llu component=%u energy_ref=%g energy_actual=%g tolerance=0.0002\n",label,channelName,d.maximum,d.rms,static_cast<unsigned long long>(d.over),static_cast<unsigned long long>(d.index/4u),unsigned(d.index%4u),d.refEnergy,d.actualEnergy);std::fflush(stdout);
                            if(d.maximum>rw_final_equivalence_qa::tolerance)ok=false;
                        };
                        channel(ref.hdr,actual.hdr,"physical_hdr");channel(ref.albedo,actual.albedo,"albedo");channel(ref.normal,actual.normal,"normal");
                        if(!ok){parityFailed=true;std::printf("[FINAL PARITY MISMATCH] pair=%s\n",label);}return ok;
                    };
                    if(caseIndex==2u)prior=actual;
                    else if(caseIndex==3u){if(compare(prior,"stable-short-long"))std::puts("[PASS] RW_FINAL_LONG_SAME_DEPTH_PARITY; native depth 5 HDR and primary guides, common integer sample identity");}
                    else if(caseIndex==10u){if(compare(prior,"stable-short-repeat"))std::puts("[PASS] RW_FINAL_SHORT_REPEAT_PARITY; same session after full HD and depth changes");}
                    else if(emissionCase){
                        const auto q2=rw_final_equivalence_qa::project_quad(emissionVertices,request.view_projection_column_major,request.width,request.height);
                        const auto proof=rw_final_equivalence_qa::emission_reference(actual,q2,request.width,request.height);
                        std::printf("[FINAL EMISSION REFERENCE] case=%u interior=%llu sky=%llu relative_max=%g tolerance=0.0002\n",caseIndex,static_cast<unsigned long long>(proof.interior),static_cast<unsigned long long>(proof.sky),proof.maximum);
                        if(proof.maximum>rw_final_equivalence_qa::tolerance)parityFailed=true;
                        if(legacyCase)legacyEmission=actual;
                        else if(compare(legacyEmission,caseIndex==12u?"legacy-stable-emission-short":"legacy-stable-emission-long")&&proof.maximum<=rw_final_equivalence_qa::tolerance)
                            std::printf("[PASS] RW_FINAL_LEGACY_EMISSION_PARITY; case=%u analytic Le and primary guides\n",caseIndex);
                    }
                }
                std::printf("[ORDINARY FINAL PASS] case=%u depth=%u energy=%g fence=%llu\n",caseIndex,depth,energy,static_cast<unsigned long long>(fence));
                // Restore ordinary Raster on the same session, with capture disabled.
                env(L"RW_GPU_PFC2B_CAPTURE_DIR",L"");env(L"RW_GPU_PFC2B_CAPTURE_FULL_HDR",L"0");
                if(rw_gpu_raster_set_rt_progressive_v1(sid,0u))throw std::runtime_error("ORDINARY_FINAL_RESTORE_RESET");
                RwRasterBeautyRequestV1 viewport=q.base;viewport.size=sizeof(viewport);viewport.abi_version=RW_RASTER_BEAUTY_ABI_V1;
                auto viewportMaterial=emissionMaterial;viewportMaterial.reserved=0.f;
                if(emissionCase)viewport.materials=&viewportMaterial;
                RwRasterDrawInfoV1 view{};view.size=sizeof(view);
                if(rw_gpu_raster_draw_beauty_v1(sid,&request,&viewport,&view)||view.completed_fence<=fence||view.completed_fence==UINT64_MAX)
                    throw std::runtime_error(std::string("ORDINARY_FINAL_RESTORE:")+view.diagnostic);
                fence=view.completed_fence;
            }
            if(rw_gpu_raster_close_v1(sid))throw std::runtime_error("ORDINARY_FINAL_CLOSE");
            if(parityFailed)throw std::runtime_error("FINAL_LONG_COMPARE_MISMATCH:one or more mandatory numeric channels; all safe jobs collected");
            std::puts(finalSequence?"[PASS] RW_ORDINARY_FINAL_DEPTH; thirteen jobs; common-sample parity, analytic legacy emission and Raster restoration":"[PASS] RW_ORDINARY_FINAL_FRESH; one new session; native fenced FP32 HDR and Raster restoration");return 0;
        }
#endif
#ifdef RW_GPU_GAS_CANDIDATE_BUILD
        if(assignedPreview){
            rw_gas_raster_qa::Fixture f;const auto sid=session.session;
            const bool crossTarget=gasArg==L"--gas-preview-cross";
            if(crossTarget){f.numeric_context();f.activate_coat(true);f.world_base_normal();f.world_coat_normal({0.f,.6f,.8f,0.f});}
            if(rw_gpu_raster_set_effects_v1(sid,f.draw.mode,0u,0.f,12.f,0.f)||rw_gpu_raster_set_reflections_v1(sid,f.draw.mode,0u,0.f,25.f,.72f,64u)||rw_gpu_raster_set_shadows_v1(sid,f.draw.mode,0,.85f))throw std::runtime_error("RW_GAS_PREVIEW_QA_EFFECTS");
            auto render=[&](bool guides=false){auto regional=f.regional(true);rw08_preview::assigned_camera(f.draw,regional,1u,.2f,.2f,1.f,f.draw.view_projection_column_major,f.beauty.camera_position_xyz);
                RwRasterDrawInfoV1 info{};info.size=sizeof(info);
                if(rw_gpu_raster_draw_gas_workbench_v2(sid,&f.draw,&f.beauty,&info,&regional,&f.packet,f.gas.data(),f.gas.size(),f.pin.data(),f.instance_uids,f.mesh_uids,&f.uv_set,f.uv_uids,&f.frame_set)||!info.completed_fence||info.draw_calls!=4u)throw std::runtime_error(std::string("RW_GAS_PREVIEW_QA_DRAW:")+info.diagnostic);
                if(guides)primary_qa(sid,f,info,false);
                std::vector<uint8_t> pixels(size_t(f.draw.width)*f.draw.height*4u);if(rw_gpu_raster_debug_readback_v1(sid,pixels.data(),pixels.size()))throw std::runtime_error("RW_GAS_PREVIEW_QA_READBACK");return pixels;};
            if(crossTarget){const auto before=render();f.equivalent_domains(false);const auto a=render(true);f.equivalent_domains(true);const auto b=render(true);rw_gas_raster_qa::verify_domain_display(before,a,b);if(rw_gpu_raster_try_close_typed_preview_v1(sid))throw std::runtime_error("RW_GAS_PREVIEW_CROSS_CLOSE");std::puts("[PASS] RW_GAS_CROSS_PREVIEW; domain parity and native primary guide");return 0;}
            const auto before=render();f.vary_right_corner();const auto after=render();size_t changed=0;
            for(size_t i=0;i<before.size();i+=4u)if(std::abs(int(before[i])-int(after[i]))>=4||std::abs(int(before[i+1])-int(after[i+1]))>=4||std::abs(int(before[i+2])-int(after[i+2]))>=4)++changed;
            if(changed<8u)throw std::runtime_error("RW_GAS_PREVIEW_QA_ATTRIBUTE_NOT_EXECUTED");
            std::filesystem::create_directories(argv[2]);save_bmp(std::filesystem::path(argv[2])/L"GAS_preview_assigned_before.bmp",before,f.draw.width,f.draw.height);save_bmp(std::filesystem::path(argv[2])/L"GAS_preview_assigned_after.bmp",after,f.draw.width,f.draw.height);
            if(rw_gpu_raster_try_close_typed_preview_v1(sid)!=0)throw std::runtime_error("RW_GAS_PREVIEW_QA_CLOSE");
            std::printf("[PASS] RW_GAS_PREVIEW_WORKBENCH; assigned MAS geometry; actual preview session; changed=%zu\n",changed);return 0;
        }
        if(gasArg==L"--gas-final-workbench"||gasArg==L"--gas-final-cross"){
            rw_gas_raster_qa::Fixture f;const bool crossTarget=gasArg==L"--gas-final-cross";
            if(crossTarget){f.numeric_context();f.activate_coat(true);f.world_base_normal();f.world_coat_normal({0.f,.6f,.8f,0.f});}
            const auto sid=session.session;
            RwRasterBeautyRequestRt6V12 raw{};
            auto& q=raw.v11.v10.v9.v8.v7;q.base=f.beauty;
            q.base.size=sizeof(raw);q.base.abi_version=RW_RASTER_BEAUTY_RT6_V12;
            q.base.lighting_mode=0;q.base.environment=1;q.key_size=q.fill_size=q.rim_size=1.f;
            for(auto& light:q.lights){for(float& c:light.color_linear)c=1.f;light.width_scale=light.height_scale=1.f;}
            q.quality_preset=5u;q.target_spp=16u;raw.v11.v10.custom_target_spp=16u;
            raw.v11.v10.v9.v8.max_indirect_depth=1u;raw.v11.v10.v9.render_scale_percent=100u;
            raw.v11.diagnostic_view=0u;raw.smooth_angle_degrees=25.f;raw.reserved_v12=1u;
            if(rw_gpu_raster_set_effects_v1(sid,f.draw.mode,0u,0.f,8.f,0.f)||
               rw_gpu_raster_set_reflections_v1(sid,f.draw.mode,0u,0.f,20.f,.5f,16u)||
               rw_gpu_raster_set_shadows_v1(sid,f.draw.mode,0u,0.f))throw std::runtime_error("RW_GAS_FINAL_QA_EFFECTS");
            using Handle=std::unique_ptr<void,decltype(&rw_gpu_raster_release_gas_workbench_v1)>;
            auto capture=[&](){auto regional=f.regional(true);void* handle=nullptr;
                if(rw_gpu_raster_capture_gas_workbench_v1(&f.draw,&regional,&f.packet,f.gas.data(),f.gas.size(),f.pin.data(),f.instance_uids,f.mesh_uids,&handle)||!handle)
                    throw std::runtime_error("RW_GAS_FINAL_QA_CAPTURE");
                return Handle(handle,&rw_gpu_raster_release_gas_workbench_v1);
            };
            auto original=capture();const auto draw0=f.draw;const auto uv0=f.uv_set;const auto frame0=f.frame_set;
            auto render=[&](const void* handle,const RwRasterDrawRequestV1& draw,const RwAuthoredUvSetV1& uv,const RwAuthoredFrameSetV1& frames,const wchar_t* name,uint32_t spp=16u,bool adaptive=false,bool guides=false,bool numericGuides=false,bool equivalentGuides=false){
                auto regional=f.regional(true);
                if(rw_gpu_raster_set_rt_progressive_v1(sid,0u)||rw_gpu_raster_set_rt_progressive_v1(sid,1u)||rw_gpu_raster_set_rt_render_profile_v1(sid,0u))throw std::runtime_error("RW_GAS_FINAL_QA_RT_INIT");
                q.target_spp=spp;raw.v11.v10.custom_target_spp=spp;
                const auto dir=std::filesystem::path(argv[2])/name;std::filesystem::create_directories(dir);
                const auto stem=std::string("viewer_full_spp")+std::to_string(spp)+"_qa0";
                const auto hdr=dir/(stem+"_physical_hdr.f32le"),receipt=dir/(stem+".json");
                std::filesystem::remove(hdr);std::filesystem::remove(receipt);
                for(const auto* suffix:{"_final_albedo.f32le","_final_normal.f32le"})std::filesystem::remove(dir/(stem+suffix));
                auto env=[](const wchar_t* key,const wchar_t* value){if(!SetEnvironmentVariableW(key,value))throw std::runtime_error("RW_GAS_FINAL_QA_ENV");};
                env(L"RW_GPU_PFC2B_CAPTURE_DIR",dir.c_str());env(L"RW_GPU_PFC2B_CAPTURE_SPP",std::to_wstring(spp).c_str());
                env(L"RW_GPU_PFC2B_CAPTURE_TOKEN",name);env(L"RW_GPU_PFC2B_CAPTURE_ROI",L"");
                env(L"RW_GPU_PFC2B_CAPTURE_CENTER",L"0.5,0.5,128");env(L"RW_GPU_PFC2B_CAPTURE_FULL_HDR",L"1");
                env(L"RW_GPU_PFC2B_CAPTURE_BEAUTY",L"0");env(L"RW_GPU_FINAL_LIVE_PREVIEW",L"0");env(L"RW_GPU_FINAL_GUIDES",guides?L"1":L"0");
                std::printf("[GAS QA FINAL] %ls\n",name);std::fflush(stdout);
                uint64_t fence=0;
                for(uint32_t n=1;n<=spp;++n){RwRasterDrawInfoV1 info{};info.size=sizeof(info);
                    const auto sample=std::string("rt3dSamples=")+std::to_string(n)+";";
                    if(rw_gpu_raster_final_captured_gas_workbench_v2(sid,&draw,&q.base,&info,&regional,handle,&uv,f.uv_uids,&frames,adaptive?1u:0u)||
                       info.completed_fence<=fence||info.width!=draw.width||info.height!=draw.height||!std::strstr(info.diagnostic,sample.c_str())||!std::strstr(info.diagnostic,"nrdGpuDispatches=0"))
                        throw std::runtime_error(std::string("RW_GAS_FINAL_QA_SAMPLE:")+info.diagnostic);
                    fence=info.completed_fence;
                }
                const size_t count=size_t(draw.width)*draw.height*4u;
                if(!std::filesystem::is_regular_file(receipt)||std::filesystem::file_size(hdr)!=count*sizeof(float))throw std::runtime_error("RW_GAS_FINAL_QA_HDR_MISSING");
                std::vector<float> pixels(count);std::ifstream in(hdr,std::ios::binary);
                if(!in.read(reinterpret_cast<char*>(pixels.data()),static_cast<std::streamsize>(count*sizeof(float))))throw std::runtime_error("RW_GAS_FINAL_QA_HDR_READ");
                for(float v:pixels)if(!std::isfinite(v))throw std::runtime_error("RW_GAS_FINAL_QA_HDR_NONFINITE");
                std::ifstream meta(receipt);const std::string report((std::istreambuf_iterator<char>(meta)),std::istreambuf_iterator<char>());
                const auto number=[&](const char* key){const auto field=std::string("\"")+key+"\":";const auto at=report.find(field);if(at==std::string::npos)throw std::runtime_error("RW_GAS_FINAL_QA_RECEIPT_FIELD");return std::stoull(report.substr(at+field.size()));};
                if(report.find(adaptive?"\"adaptive\":true":"\"adaptive\":false")==std::string::npos||number("spp")!=spp||number("sampleMax")>spp||(!adaptive&&number("sampleMax")!=spp)||number("sampleMin")< (adaptive?224u:spp)||number("sampleTotal")>uint64_t(draw.width)*draw.height*spp)
                    throw std::runtime_error("RW_GAS_FINAL_QA_SAMPLE_RECEIPT");
                if(adaptive){
                    const auto converged=number("convergedPixels");const auto total=number("sampleTotal");
                    if(!converged||total>=uint64_t(draw.width)*draw.height*spp)throw std::runtime_error("RW_GAS_FINAL_QA_ADAPTIVE_NOT_EXECUTED");
                    std::printf("[GAS QA FINAL ADAPTIVE] spp=%u min=%llu max=%llu total=%llu converged=%llu\n",spp,static_cast<unsigned long long>(number("sampleMin")),static_cast<unsigned long long>(number("sampleMax")),static_cast<unsigned long long>(total),static_cast<unsigned long long>(converged));
                }
                if(guides){
                    const auto load=[&](const char* suffix){const auto path=dir/(stem+suffix);if(!std::filesystem::is_regular_file(path)||std::filesystem::file_size(path)!=count*sizeof(float))throw std::runtime_error("RW_GAS_FINAL_QA_GUIDE_MISSING");std::vector<float> v(count);std::ifstream input(path,std::ios::binary);if(!input.read(reinterpret_cast<char*>(v.data()),static_cast<std::streamsize>(count*sizeof(float))))throw std::runtime_error("RW_GAS_FINAL_QA_GUIDE_READ");for(float x:v)if(!std::isfinite(x))throw std::runtime_error("RW_GAS_FINAL_QA_GUIDE_NONFINITE");return v;};
                    const auto albedo=load("_final_albedo.f32le"),normal=load("_final_normal.f32le");
                    if(numericGuides){
                        if(report.find("RW_FINAL_PRIMARY_GUIDES_0.1")==std::string::npos)throw std::runtime_error("RW_GAS_FINAL_NUMERIC_RECEIPT");
                        const auto result=rw_gas_raster_qa::verify_final_numeric_guides(albedo,normal,draw.width,draw.height,equivalentGuides);
                        std::printf("[GAS FINAL NUMERIC] groups=%zu,%zu,%zu,%zu sky=%zu red=%g constants=%g normal=%g\n",result.groups[0],result.groups[1],result.groups[2],result.groups[3],result.sky,result.maxRed,result.maxConstant,result.maxNormal);
                        return pixels;
                    }
                    size_t surface=0,sky=0,left=0,right=0;
                    for(uint32_t y=0;y<draw.height;++y)for(uint32_t x=0;x<draw.width;++x){const auto k=(size_t(y)*draw.width+x)*4u;const float coverage=albedo[k+3];
                        if(coverage<0.f||coverage>1.0001f||std::abs(coverage-normal[k+3])>1.e-5f)throw std::runtime_error("RW_GAS_FINAL_QA_GUIDE_COVERAGE");
                        if(coverage<1.e-6f){++sky;for(unsigned c=0;c<3;++c)if(std::abs(albedo[k+c])+std::abs(normal[k+c])>1.e-5f)throw std::runtime_error("RW_GAS_FINAL_QA_GUIDE_SKY");}
                        if(coverage>.9999f){++surface;if(std::abs(normal[k])>1.e-4f||std::abs(normal[k+1])>1.e-4f||std::abs(normal[k+2]-1.f)>1.e-4f)throw std::runtime_error("RW_GAS_FINAL_QA_GUIDE_NORMAL");
                            if(albedo[k]>.79f&&albedo[k]<.81f&&std::abs(albedo[k+1]-.15f)<.01f&&std::abs(albedo[k+2]-.1f)<.01f&&x<draw.width/2u)++left;
                            if(x>=draw.width/2u&&std::abs(albedo[k+1]-.05f)<.01f)++right;
                        }
                    }
                    if(!sky||surface<16u||left<4u||right<4u||report.find("RW_FINAL_PRIMARY_GUIDES_0.1")==std::string::npos)throw std::runtime_error("RW_GAS_FINAL_QA_GUIDE_WITNESS");
                    std::printf("[GAS QA FINAL GUIDES] surface=%zu sky=%zu point=%zu corner=%zu\n",surface,sky,left,right);
                }
                return pixels;
            };
            if(crossTarget){
                const auto before=render(original.get(),draw0,uv0,frame0,L"gas_final_cross_numeric",16u,false,true,true);
                f.equivalent_domains(false);auto first=capture();const auto a=render(first.get(),f.draw,f.uv_set,f.frame_set,L"gas_final_cross_a",16u,false,true,true,true);
                f.equivalent_domains(true);auto second=capture();const auto b=render(second.get(),f.draw,f.uv_set,f.frame_set,L"gas_final_cross_b",16u,false,true,true,true);
                rw_gas_raster_qa::verify_domain_hdr(before,a,b);
                const auto pinned=render(original.get(),draw0,uv0,frame0,L"gas_final_cross_pinned",16u,false,true,true);
                for(size_t i=0;i<before.size();++i)if(std::abs(before[i]-pinned[i])>1.e-5f*(1.f+std::abs(before[i])))throw std::runtime_error("RW_GAS_FINAL_CROSS_PIN_CHANGED");
                rw_gpu_raster_close_v1(sid);std::puts("[PASS] RW_GAS_CROSS_FINAL; domain HDR parity and captured FP32 primary guides");return 0;
            }
            const auto baseline=render(original.get(),draw0,uv0,frame0,L"gas_final_original");
            f.vary_right_corner();auto changed=capture();
            const auto pinned=render(original.get(),draw0,uv0,frame0,L"gas_final_pinned");
            const auto edited=render(changed.get(),f.draw,f.uv_set,f.frame_set,L"gas_final_edited");
            double change=0.;for(size_t i=0;i<baseline.size();++i){
                if(std::abs(baseline[i]-pinned[i])>1.e-5f*(1.f+std::abs(baseline[i])))throw std::runtime_error("RW_GAS_FINAL_QA_PIN_CHANGED");
                if(i%4u!=3u)change+=std::abs(double(edited[i])-baseline[i]);
            }
            if(change<1.)throw std::runtime_error("RW_GAS_FINAL_QA_ATTRIBUTE_NOT_EXECUTED");
            for(uint32_t depth=2u;depth<=12u;++depth){
                raw.v11.v10.v9.v8.max_indirect_depth=depth;
                const auto name=std::wstring(L"gas_final_depth_")+std::to_wstring(depth);
                const auto image=render(changed.get(),f.draw,f.uv_set,f.frame_set,name.c_str());
                double energy=0.;for(size_t i=0;i<image.size();++i)if(i%4u!=3u)energy+=std::abs(double(image[i]));
                if(energy<=1.)throw std::runtime_error("RW_GAS_FINAL_QA_DEPTH_EMPTY");
                std::printf("[GAS QA FINAL DEPTH] depth=%u spp=16 energy=%g\n",depth,energy);
            }
            // Same actual captured bank; separate long state, fixed and adaptive guide capture.
            auto guideDraw=f.draw;guideDraw.width=64u;guideDraw.height=32u;
            raw.v11.v10.v9.v8.max_indirect_depth=12u;
            render(changed.get(),guideDraw,f.uv_set,f.frame_set,L"gas_final_long_guides",16u,false,true);
            raw.v11.v10.v9.v8.max_indirect_depth=3u;
            render(changed.get(),guideDraw,f.uv_set,f.frame_set,L"gas_final_adaptive_guides",256u,true,true);
            f.transport_cavity();auto cavity=capture();
            raw.v11.v10.v9.v8.max_indirect_depth=1u;const auto shallow=render(cavity.get(),f.draw,f.uv_set,f.frame_set,L"gas_final_cavity_depth_1");
            raw.v11.v10.v9.v8.max_indirect_depth=12u;const auto deep=render(cavity.get(),f.draw,f.uv_set,f.frame_set,L"gas_final_cavity_depth_12");
            double cavityDelta=0.;for(size_t i=0;i<deep.size();++i)if(i%4u!=3u)cavityDelta+=std::abs(double(deep[i])-shallow[i]);
            std::printf("[GAS QA FINAL CAVITY] depth1_vs12=%g\n",cavityDelta);
            if(cavityDelta<1.)throw std::runtime_error("RW_GAS_FINAL_QA_CAVITY_DEPTH_NOT_EXECUTED");
            raw.v11.v10.v9.v8.max_indirect_depth=13u;auto regional=f.regional(true);RwRasterDrawInfoV1 rejected{};rejected.size=sizeof(rejected);
            if(rw_gpu_raster_final_captured_gas_workbench_v1(sid,&f.draw,&q.base,&rejected,&regional,cavity.get(),&f.uv_set,f.uv_uids,&f.frame_set)==0)throw std::runtime_error("RW_GAS_FINAL_QA_INVALID_DEPTH_ADMITTED");
            std::printf("[PASS] RW_GAS_FINAL_WORKBENCH; fixed 16 SPP; depth 1-12; adaptive 256 SPP; FP32 guides; immutable pin; change=%g; depth fence\n",change);
            rw_gpu_raster_close_v1(sid);return 0;
        }
        if(gasArg==L"--gas-residency-workbench"){
            rw_gas_raster_qa::Fixture f;f.enable_frame_lighting();f.fixed_world_normal_map();
            const auto sid=session.session;
            if(rw_gpu_raster_set_rt_progressive_v1(sid,0u)||rw_gpu_raster_set_effects_v1(sid,f.draw.mode,0u,0.f,12.f,0.f)||
               rw_gpu_raster_set_reflections_v1(sid,f.draw.mode,0u,0.f,25.f,.72f,64u)||
               rw_gpu_raster_set_shadows_v1(sid,f.draw.mode,0u,.85f))throw std::runtime_error("RW_GAS_RESIDENCY_QA_EFFECTS");
            using Handle=std::unique_ptr<void,decltype(&rw_gpu_raster_release_gas_workbench_v1)>;
            auto capture=[&](const rw_gas_raster_qa::Fixture& input){auto regional=input.regional(true);void* handle=nullptr;
                if(rw_gpu_raster_capture_gas_workbench_v1(&input.draw,&regional,&input.packet,input.gas.data(),input.gas.size(),input.pin.data(),input.instance_uids,input.mesh_uids,&handle)||!handle)throw std::runtime_error("RW_GAS_RESIDENCY_QA_CAPTURE");
                return Handle(handle,&rw_gpu_raster_release_gas_workbench_v1);
            };
            auto original=capture(f),samePinDifferentCapture=capture(f);
            const auto draw0=f.draw;const auto uv0=f.uv_set;const auto frame0=f.frame_set;
            uint64_t lastFence=0;
            auto render=[&](const rw_gas_raster_qa::Fixture& input,const void* handle,const RwRasterDrawRequestV1& draw,const RwAuthoredUvSetV1& uv,const RwAuthoredFrameSetV1& frames,const RwRasterBeautyRequestV1* beauty=nullptr){
                auto regional=input.regional(handle!=nullptr);const auto* beautyRequest=beauty?beauty:&input.beauty;RwRasterDrawInfoV1 info{};info.size=sizeof(info);
                const auto code=handle?rw_gpu_raster_draw_captured_gas_workbench_v1(sid,&draw,beautyRequest,&info,&regional,handle,&uv,input.uv_uids,&frames):
                    rw_gpu_raster_draw_regional_compiled_v1(sid,&draw,beautyRequest,&info,&regional,&input.ordinary,&uv,input.uv_uids,&frames);
                if(code||info.completed_fence<=lastFence||info.completed_fence==UINT64_MAX||info.draw_calls!=4u)throw std::runtime_error(std::string("RW_GAS_RESIDENCY_QA_DRAW:")+info.diagnostic);
                if(beauty&&(!std::strstr(info.diagnostic,"rt3dSamples=1;")||!std::strstr(info.diagnostic,"nrdGpuDispatches=0")))throw std::runtime_error("RW_GAS_RESIDENCY_QA_RAW107");
                lastFence=info.completed_fence;std::vector<uint8_t> pixels(size_t(draw.width)*draw.height*4u);
                if(rw_gpu_raster_debug_readback_v1(sid,pixels.data(),pixels.size()))throw std::runtime_error("RW_GAS_RESIDENCY_QA_READBACK");
                return pixels;
            };
            const auto a=render(f,original.get(),draw0,uv0,frame0);
            if(a!=render(f,original.get(),draw0,uv0,frame0))throw std::runtime_error("RW_GAS_RESIDENCY_QA_REPEAT");
            // Same pin and payload are not authority to alias a distinct capture.
            if(a!=render(f,samePinDifferentCapture.get(),draw0,uv0,frame0))throw std::runtime_error("RW_GAS_RESIDENCY_QA_EQUAL_CAPTURE");
            samePinDifferentCapture.reset();
            f.vary_right_corner();auto edited=capture(f);const auto b=render(f,edited.get(),f.draw,f.uv_set,f.frame_set);
            size_t changed=0;
            for(size_t p=0;p<a.size();p+=4u){int delta=0;for(size_t c=0;c<3u;++c)delta=(std::max)(delta,std::abs(int(a[p+c])-int(b[p+c])));if(delta>=4)++changed;}
            if(changed<8u)throw std::runtime_error("RW_GAS_RESIDENCY_QA_EDIT_NOT_VISIBLE");
            // Old capture can be drawn again, even after its resident GPU bank
            // is retired. A mismatched live revision must not be admitted.
            auto regional=f.regional(true);RwRasterDrawInfoV1 rejected{};rejected.size=sizeof(rejected);
            if(!rw_gpu_raster_draw_captured_gas_workbench_v1(sid,&f.draw,&f.beauty,&rejected,&regional,original.get(),&f.uv_set,f.uv_uids,&f.frame_set))throw std::runtime_error("RW_GAS_RESIDENCY_QA_STALE_ADMITTED");
            if(a!=render(f,original.get(),draw0,uv0,frame0))throw std::runtime_error("RW_GAS_RESIDENCY_QA_OLD_PIN");
            edited.reset();
            (void)render(f,nullptr,f.draw,f.uv_set,f.frame_set);
            if(a!=render(f,original.get(),draw0,uv0,frame0))throw std::runtime_error("RW_GAS_RESIDENCY_QA_REASSIGN");
            // Real RAW107 and return to Raster use the same capture without
            // publishing another bank. No alternate diagnostic SBT.
            RwRasterBeautyRequestRt6V12 raw{};auto& q=raw.v11.v10.v9.v8.v7;q.base=f.beauty;
            q.base.size=sizeof(raw);q.base.abi_version=RW_RASTER_BEAUTY_RT6_V12;
            q.base.lighting_mode=0;q.base.environment=1;q.key_size=q.fill_size=q.rim_size=1.f;
            for(auto& light:q.lights){for(float& c:light.color_linear)c=1.f;light.width_scale=light.height_scale=1.f;}
            q.quality_preset=0;q.target_spp=16;raw.v11.v10.v9.v8.max_indirect_depth=1;
            raw.v11.v10.v9.render_scale_percent=100;raw.v11.diagnostic_view=107;
            raw.smooth_angle_degrees=25.f;raw.reserved_v12=1u;
            if(rw_gpu_raster_set_rt_progressive_v1(sid,1u)||rw_gpu_raster_set_rt_render_profile_v1(sid,0u))throw std::runtime_error("RW_GAS_RESIDENCY_QA_RT_INIT");
            (void)render(f,original.get(),draw0,uv0,frame0,&q.base);
            if(rw_gpu_raster_set_rt_progressive_v1(sid,0u)||a!=render(f,original.get(),draw0,uv0,frame0))throw std::runtime_error("RW_GAS_RESIDENCY_QA_RT_RESTORE");
            original.reset();
            // Actual production Reflection RayQuery, not isolated two-hop AOV.
            // Same receiver/target capture with OFF/ON/OFF target transitions.
            rw_gas_raster_qa::Fixture reflected;reflected.reflection_scene();
            reflected.draw.scene_revision=f.draw.scene_revision+1u;reflected.uv_set.scene_revision=reflected.frame_set.scene_revision=reflected.draw.scene_revision;
            auto reflectionCapture=capture(reflected);
            auto reflectionFrame=[&](bool enabled){
                if(rw_gpu_raster_set_reflections_v1(sid,reflected.draw.mode,enabled?1u:0u,.95f,25.f,.72f,64u))throw std::runtime_error("RW_GAS_RESIDENCY_QA_REFLECTION_POLICY");
                return render(reflected,reflectionCapture.get(),reflected.draw,reflected.uv_set,reflected.frame_set);
            };
            const auto off=reflectionFrame(false),on=reflectionFrame(true),offAgain=reflectionFrame(false);
            size_t reflectedPixels=0;
            for(uint32_t y=0;y<reflected.draw.height;++y)for(uint32_t x=0;x<reflected.draw.width/2u;++x){const size_t p=(size_t(y)*reflected.draw.width+x)*4u;
                int delta=0;for(size_t c=0;c<3u;++c)delta=(std::max)(delta,std::abs(int(off[p+c])-int(on[p+c])));if(delta>=4)++reflectedPixels;
            }
            if(off!=offAgain||reflectedPixels<8u)throw std::runtime_error("RW_GAS_RESIDENCY_QA_REFLECTION_RESTORE");
            reflectionCapture.reset();
            if(rw_gpu_raster_close_v1(sid))throw std::runtime_error("RW_GAS_RESIDENCY_QA_CLOSE");
            std::printf("[PASS] RW_GAS_RESIDENCY_WORKBENCH; 12 fenced draws; fixed image, exact capture, stale reject, old pin, ordinary clear, reassign, RAW107 and Reflection restore; changed=%zu reflected=%zu\n",changed,reflectedPixels);return 0;
        }
        if(gasArg==L"--gas-reflection-secondary-workbench"){
            rw_gas_raster_qa::Fixture f;f.numeric_context();for(uint32_t c=0;c<6u;++c){f.normals[3u*c+1u]=0.f;f.normals[3u*c+2u]=1.f;}
            f.reflection_scene();
            // Deliberate miss region on the receiver, while both target triangles remain visible to reflected rays.
            f.instances[1].model_column_major[5]=.5f;f.advance_material_revision();
            f.activate_coat(true);f.reflection_target_owner();f.world_base_normal({-.8f,.6f,0.f,0.f},2u);f.world_coat_normal({-.8f,0.f,.6f,0.f},2u);
            const auto sid=session.session;
            if(rw_gpu_raster_set_rt_progressive_v1(sid,0u)||rw_gpu_raster_set_effects_v1(sid,f.draw.mode,0u,0.f,12.f,0.f)||rw_gpu_raster_set_shadows_v1(sid,f.draw.mode,0u,.85f)||rw_gpu_raster_set_reflections_v1(sid,f.draw.mode,1u,.95f,25.f,.72f,64u))throw std::runtime_error("RW_GAS_PRODUCTION_REFLECTION_POLICY");
            using Handle=std::unique_ptr<void,decltype(&rw_gpu_raster_release_gas_workbench_v1)>;
            auto capture=[&](){auto regional=f.regional(true);void* handle=nullptr;if(rw_gpu_raster_capture_gas_workbench_v1(&f.draw,&regional,&f.packet,f.gas.data(),f.gas.size(),f.pin.data(),f.instance_uids,f.mesh_uids,&handle)||!handle)throw std::runtime_error("RW_GAS_PRODUCTION_REFLECTION_CAPTURE");return Handle(handle,&rw_gpu_raster_release_gas_workbench_v1);};
            auto old=capture();const auto draw0=f.draw;const auto uv0=f.uv_set;const auto frame0=f.frame_set;
            std::vector<uint32_t> words(size_t(rw_gas_reflection_aov::byte_count(f.draw.width,f.draw.height)/4u),0xdeadbeefu);
            uint64_t lastFence=0;
            auto render=[&](const void* handle,const RwRasterDrawRequestV1& draw,const RwAuthoredUvSetV1& uv,const RwAuthoredFrameSetV1& frames,bool aov,bool edited){
                if(!SetEnvironmentVariableW(L"RW_GPU_GAS_REFLECTION_AOV",aov?L"1":L"0"))throw std::runtime_error("RW_GAS_PRODUCTION_REFLECTION_ENV");
                auto regional=f.regional(true);RwRasterDrawInfoV1 info{};info.size=sizeof(info);
                if(rw_gpu_raster_draw_captured_gas_workbench_v1(sid,&draw,&f.beauty,&info,&regional,handle,&uv,f.uv_uids,&frames)||info.completed_fence<=lastFence||info.completed_fence==UINT64_MAX||info.draw_calls!=4u)throw std::runtime_error(std::string("RW_GAS_PRODUCTION_REFLECTION_DRAW:")+info.diagnostic);
                const auto read=[&](uint64_t rev,uint64_t fence,uint64_t count){return rw_gpu_raster_read_gas_reflection_workbench_v1(sid,rev,fence,words.data(),count);};
                std::fill(words.begin(),words.end(),0xdeadbeefu);
                if(!read(draw.scene_revision+1u,info.completed_fence,words.size())||!read(draw.scene_revision,info.completed_fence,words.size()-1u)||(lastFence&&!read(draw.scene_revision,lastFence,words.size())))throw std::runtime_error("RW_GAS_PRODUCTION_REFLECTION_NEGATIVE");
                if(!aov){if(!read(draw.scene_revision,info.completed_fence,words.size()))throw std::runtime_error("RW_GAS_PRODUCTION_REFLECTION_DISABLED");}
                if(!std::all_of(words.begin(),words.end(),[](uint32_t w){return w==0xdeadbeefu;}))throw std::runtime_error("RW_GAS_PRODUCTION_REFLECTION_NEGATIVE_OUTPUT");
                if(aov){
                    if(!SetEnvironmentVariableW(L"RW_GPU_GAS_REFLECTION_AOV",L"0"))throw std::runtime_error("RW_GAS_PRODUCTION_REFLECTION_ENV");
                    const auto denied=read(draw.scene_revision,info.completed_fence,words.size());
                    if(!SetEnvironmentVariableW(L"RW_GPU_GAS_REFLECTION_AOV",L"1")||!denied||!std::all_of(words.begin(),words.end(),[](uint32_t w){return w==0xdeadbeefu;}))throw std::runtime_error("RW_GAS_PRODUCTION_REFLECTION_ENV_FENCE");
                    if(read(draw.scene_revision,info.completed_fence,words.size()))throw std::runtime_error("RW_GAS_PRODUCTION_REFLECTION_READBACK");
                    std::vector<uint16_t> receiverWeights(size_t(draw.width)*draw.height*2u);
                    if(rw_gpu_raster_read_gas_primary_workbench_v1(sid,draw.scene_revision,info.completed_fence,2u,receiverWeights.data(),receiverWeights.size()))throw std::runtime_error("RW_GAS_REFLECTION_RECEIVER_READBACK");
                    std::string receiverError;try{rw_gas_raster_qa::verify_reflection_receiver_support(f,receiverWeights,words);}catch(const std::runtime_error& e){receiverError=e.what();}
                    rw_gas_raster_qa::verify_reflection_witness(words,draw.width,draw.height,edited);
                    if(!receiverError.empty())throw std::runtime_error(receiverError);
                }
                lastFence=info.completed_fence;std::vector<uint8_t> pixels(size_t(draw.width)*draw.height*4u);
                if(rw_gpu_raster_debug_readback_v1(sid,pixels.data(),pixels.size()))throw std::runtime_error("RW_GAS_PRODUCTION_REFLECTION_DISPLAY");
                return pixels;
            };
            const auto ordinary=render(old.get(),draw0,uv0,frame0,false,false);
            const auto a=render(old.get(),draw0,uv0,frame0,true,false);const auto originalWords=words;
            if(a!=ordinary)throw std::runtime_error("RW_GAS_PRODUCTION_REFLECTION_CAPTURE_CHANGES_DISPLAY");
            f.vary_right_corner();auto changed=capture();const auto b=render(changed.get(),f.draw,f.uv_set,f.frame_set,true,true);
            if(a==b||words==originalWords)throw std::runtime_error("RW_GAS_PRODUCTION_REFLECTION_EDIT");
            if(a!=render(old.get(),draw0,uv0,frame0,true,false)||words!=originalWords)throw std::runtime_error("RW_GAS_PRODUCTION_REFLECTION_OLD_PIN");
            if(!SetEnvironmentVariableW(L"RW_GPU_GAS_REFLECTION_AOV",L"0")||rw_gpu_raster_set_reflections_v1(sid,f.draw.mode,0u,.95f,25.f,.72f,64u))throw std::runtime_error("RW_GAS_PRODUCTION_REFLECTION_RESTORE");
            (void)render(old.get(),draw0,uv0,frame0,false,false);if(rw_gpu_raster_close_v1(sid))throw std::runtime_error("RW_GAS_PRODUCTION_REFLECTION_CLOSE");
            std::puts("[PASS] RW_GAS_PRODUCTION_REFLECTION_AOV; actual per-lobe RayQuery FP32 hit and miss, independent analytic reference, capture parity, revision/fence/extent negatives, edit and old pin");return 0;
        }
        if(gasArg==L"--gas-reflection-workbench"||gasArg==L"--gas-reflection-cross"){
            rw_gas_raster_qa::Fixture f;f.reflection_scene();const auto sid=session.session;
            const bool crossTarget=gasArg==L"--gas-reflection-cross";
            if(crossTarget){f.activate_coat();f.reflection_target_owner();f.world_base_normal();f.world_coat_normal({0.f,.6f,.8f,0.f});}
            if(rw_gpu_raster_set_rt_progressive_v1(sid,0u)||rw_gpu_raster_set_effects_v1(sid,f.draw.mode,0u,0.f,12.f,0.f)||
               rw_gpu_raster_set_shadows_v1(sid,f.draw.mode,0u,.85f))throw std::runtime_error("RW_GAS_REFLECTION_QA_EFFECTS");
            std::filesystem::create_directories(argv[2]);
            auto capture_scene=[&](rw_gas_raster_qa::Fixture& f,bool enabled,const wchar_t* name,bool contextual=true,bool guides=false){
                std::printf("[GAS QA CAPTURE] %ls\n",name);std::fflush(stdout);
                if(rw_gpu_raster_set_reflections_v1(sid,f.draw.mode,enabled?1u:0u,.95f,25.f,.72f,64u))throw std::runtime_error("RW_GAS_REFLECTION_QA_POLICY");
                auto regional=f.regional(contextual);RwRasterDrawInfoV1 frame{};frame.size=sizeof(frame);
                const auto code=contextual?rw_gpu_raster_draw_gas_workbench_v2(sid,&f.draw,&f.beauty,&frame,&regional,&f.packet,f.gas.data(),f.gas.size(),f.pin.data(),f.instance_uids,f.mesh_uids,&f.uv_set,f.uv_uids,&f.frame_set):
                    rw_gpu_raster_draw_regional_compiled_v1(sid,&f.draw,&f.beauty,&frame,&regional,&f.ordinary,&f.uv_set,f.uv_uids,&f.frame_set);
                if(code||!frame.completed_fence||frame.draw_calls!=4u)throw std::runtime_error(std::string("RW_GAS_REFLECTION_QA_DRAW:")+frame.diagnostic);
                if(guides)primary_qa(sid,f,frame,true);
                std::vector<uint8_t> pixels(size_t(f.draw.width)*f.draw.height*4u);
                if(rw_gpu_raster_debug_readback_v1(sid,pixels.data(),pixels.size()))throw std::runtime_error("RW_GAS_REFLECTION_QA_READBACK");
                save_bmp(std::filesystem::path(argv[2])/name,pixels,f.draw.width,f.draw.height);return pixels;
            };
            if(crossTarget){const auto before=capture_scene(f,true,L"GAS_reflection_cross_before.bmp");f.equivalent_domains(false);const auto a=capture_scene(f,true,L"GAS_reflection_cross_a.bmp",true,true);f.equivalent_domains(true);const auto b=capture_scene(f,true,L"GAS_reflection_cross_b.bmp",true,true);rw_gas_raster_qa::verify_domain_display(before,a,b);rw_gpu_raster_close_v1(sid);std::puts("[PASS] RW_GAS_CROSS_REFLECTION; domain parity and receiver Base/Coat/geometry guides");return 0;}
            auto capture=[&](bool enabled,const wchar_t* name,bool contextual=true){return capture_scene(f,enabled,name,contextual);};
            const auto off=capture(false,L"GAS_reflection_off.bmp");const auto on=capture(true,L"GAS_reflection_on.bmp");
            f.vary_right_corner();const auto changed_off=capture(false,L"GAS_reflection_changed_off.bmp");
            const auto changed_on=capture(true,L"GAS_reflection_changed_on.bmp");
            const auto restored=capture(false,L"GAS_reflection_restored_off.bmp");
            const auto ordinary=capture(false,L"GAS_reflection_ordinary_restore.bmp",false);
            size_t reflected=0,attribute=0;
            auto delta=[](const auto& a,const auto& b,size_t at){int d=0;for(size_t c=0;c<3u;++c)d=(std::max)(d,std::abs(int(a[at+c])-int(b[at+c])));return d;};
            // The receiver occupies the left half, while the changed target
            // is edge-on on the right. Only actual reflected contribution may vary here.
            for(uint32_t y=0;y<f.draw.height;++y)for(uint32_t x=0;x<f.draw.width/2u;++x){const size_t at=(size_t(y)*f.draw.width+x)*4u;
                if(delta(off,changed_off,at)>1||delta(changed_off,restored,at)>1||delta(off,ordinary,at)>1)throw std::runtime_error("RW_GAS_REFLECTION_QA_PRIMARY_OR_RESTORE_MISMATCH");
                if(delta(off,on,at)>=4)++reflected;
                if(delta(on,changed_on,at)>=4)++attribute;
            }
            if(reflected<8u||attribute<8u)throw std::runtime_error("RW_GAS_REFLECTION_QA_HIT_NOT_OBSERVED");
            f.reflection_target_owner();const auto split_off=capture(false,L"GAS_reflection_split_off.bmp");
            const auto split_on=capture(true,L"GAS_reflection_split_on.bmp");
            f.world_base_normal({-.8f,0.f,.6f,0.f},2u);const auto world_off=capture(false,L"GAS_reflection_base_world_off.bmp");
            const auto world_on=capture(true,L"GAS_reflection_base_world_on.bmp");
            size_t world_changed=0;
            for(uint32_t y=0;y<f.draw.height;++y)for(uint32_t x=0;x<f.draw.width/2u;++x){const size_t at=(size_t(y)*f.draw.width+x)*4u;
                if(delta(split_off,changed_off,at)>1||delta(split_on,changed_on,at)>1||delta(split_off,world_off,at)>1)
                    throw std::runtime_error("RW_GAS_REFLECTION_QA_BASE_OWNER_ISOLATION");
                if(delta(split_on,world_on,at)>=4)++world_changed;
            }
            if(world_changed<8u)throw std::runtime_error("RW_GAS_REFLECTION_QA_BASE_FRAME_NOT_EXECUTED");
            f.fixed_world_normal_map(2u);const auto mapped_off=capture(false,L"GAS_reflection_base_world_map_off.bmp");
            const auto mapped_on=capture(true,L"GAS_reflection_base_world_map_on.bmp");size_t map_changed=0;
            for(uint32_t y=0;y<f.draw.height;++y)for(uint32_t x=0;x<f.draw.width/2u;++x){const size_t at=(size_t(y)*f.draw.width+x)*4u;
                if(delta(world_off,mapped_off,at)>1)throw std::runtime_error("RW_GAS_REFLECTION_QA_WORLD_MAP_OWNER_ISOLATION");
                if(delta(world_on,mapped_on,at)>=4)++map_changed;}
            if(map_changed<8u)throw std::runtime_error("RW_GAS_REFLECTION_QA_WORLD_MAP_NOT_EXECUTED");
            // Independent receiver vs secondary-hit layer witnesses. Each fixture
            // changes one MAS owner only. Compare ON-OFF to remove primary shading.
            uint64_t next_revision=f.draw.scene_revision+1u;
            auto coat_case=[&](bool receiver){
                rw_gas_raster_qa::Fixture coat;coat.reflection_scene();coat.reflection_target_owner(receiver);coat.reflection_owner_coat(2u);
                coat.draw.scene_revision=next_revision;coat.uv_set.scene_revision=coat.frame_set.scene_revision=next_revision;
                const auto before_off=capture_scene(coat,false,receiver?L"GAS_coat_receiver_context_off.bmp":L"GAS_coat_target_context_off.bmp");
                const auto before_on=capture_scene(coat,true,receiver?L"GAS_coat_receiver_context_on.bmp":L"GAS_coat_target_context_on.bmp");
                coat.world_coat_normal(receiver?std::array<float,4>{0.f,0.f,1.f,0.f}:std::array<float,4>{-.8f,0.f,.6f,0.f},2u);
                const auto after_off=capture_scene(coat,false,receiver?L"GAS_coat_receiver_world_off.bmp":L"GAS_coat_target_world_off.bmp");
                const auto after_on=capture_scene(coat,true,receiver?L"GAS_coat_receiver_world_on.bmp":L"GAS_coat_target_world_on.bmp");
                size_t changed=0,diagnostic=0;
                for(uint32_t y=0;y<coat.draw.height;++y)for(uint32_t x=0;x<coat.draw.width/2u;++x){const size_t at=(size_t(y)*coat.draw.width+x)*4u;
                    if(!receiver&&delta(before_off,after_off,at)>1)throw std::runtime_error("RW_GAS_REFLECTION_QA_COAT_TARGET_OWNER_ISOLATION");
                    int contribution=0;for(size_t c=0;c<3u;++c)contribution=(std::max)(contribution,std::abs((int(after_on[at+c])-int(after_off[at+c]))-(int(before_on[at+c])-int(before_off[at+c]))));
                    if(contribution>=4)++changed;
                    for(const auto* pixels:{&before_on,&after_on})if((*pixels)[at]>220u&&(*pixels)[at+1u]<20u&&(*pixels)[at+2u]>220u)++diagnostic;
                }
                std::printf("[GAS QA REFLECTION COAT] receiver=%u changed=%zu diagnostic=%zu\n",unsigned(receiver),changed,diagnostic);
                if(changed<8u||diagnostic)throw std::runtime_error(receiver?"RW_GAS_REFLECTION_QA_COAT_RECEIVER_NOT_EXECUTED":"RW_GAS_REFLECTION_QA_COAT_TARGET_NOT_EXECUTED");
                next_revision=coat.draw.scene_revision+1u;
            };
            coat_case(true);coat_case(false);
            std::printf("[PASS] RW_GAS_REFLECTION_WORKBENCH; reflected=%zu attribute=%zu; primary/ordinary restore; independent receiver and hit Coat\n",reflected,attribute);
            rw_gpu_raster_close_v1(sid);return 0;
        }
        if(argc==4&&(gasArg==L"--gas-raster-workbench"||gasArg==L"--gas-dxr-workbench"||gasArg==L"--gas-raster-cross"||gasArg==L"--gas-dxr-cross"||dxrProbe)){
            const bool dxr=gasArg==L"--gas-dxr-workbench"||gasArg==L"--gas-dxr-cross"||dxrProbe!=0u;
            const bool crossTarget=gasArg==L"--gas-raster-cross"||gasArg==L"--gas-dxr-cross";
            rw_gas_raster_qa::Fixture f;
            if(dxrProbe>=11u)f.secondary_context();else if(dxrProbe>=6u||crossTarget)f.numeric_context();
            if(crossTarget){f.activate_coat(true);f.world_base_normal();f.world_coat_normal({0.f,.6f,.8f,0.f});}
            if(dxrProbe==4u)f.activate_coat(); // exercise active Coat in the batched resolver
            if(dxrProbe==5u){f.draw.width=64u;f.draw.height=32u;} // full transport, smaller dispatch only
            if(!dxr)f.enable_frame_lighting(); // Same directional rig for ordinary and GAS captures.
            RwRasterBeautyRequestRt6V12 raw{};
            auto& q=raw.v11.v10.v9.v8.v7;q.base=f.beauty;
            q.base.size=sizeof(raw);q.base.abi_version=RW_RASTER_BEAUTY_RT6_V12;
            q.base.lighting_mode=0;q.base.environment=1;q.key_size=q.fill_size=q.rim_size=1.f;
            for(auto& light:q.lights){for(float& c:light.color_linear)c=1.f;light.width_scale=light.height_scale=1.f;}
            q.quality_preset=0;q.target_spp=16;raw.v11.v10.v9.v8.max_indirect_depth=1;
            raw.v11.v10.v9.render_scale_percent=100;raw.v11.diagnostic_view=107;
            raw.smooth_angle_degrees=25.f;raw.reserved_v12=1u;
            const auto* beauty_request=dxr?&q.base:&f.beauty;
            std::printf("[GAS QA LIGHT] target=%s lighting_mode=%u key=%.3f fill=%.3f rim=%.3f ambient=%.3f environment=%.3f\n",dxr?"DXR_HDRI":"RASTER",beauty_request->lighting_mode,beauty_request->key,beauty_request->fill,beauty_request->rim,beauty_request->ambient,beauty_request->environment);
            RwRasterEmissionColorV1 emissions[2]{};
            const auto sid=session.session;
            if(rw_gpu_raster_set_effects_v1(sid,f.draw.mode,0u,0.f,12.f,0.f)||
               rw_gpu_raster_set_reflections_v1(sid,f.draw.mode,0u,0.f,25.f,.72f,64u)||
               rw_gpu_raster_set_shadows_v1(sid,f.draw.mode,0u,.85f))throw std::runtime_error("RW_GAS_QA_EFFECTS");
            std::filesystem::create_directories(argv[2]);
            auto capture=[&](bool gas,const wchar_t* name,bool guides=false){
                std::printf("[GAS QA CAPTURE] %ls\n",name);std::fflush(stdout);
                auto regional=f.regional(gas);RwRasterDrawInfoV1 frame{};frame.size=sizeof(frame);
                if(dxr&&(rw_gpu_raster_set_rt_progressive_v1(sid,0u)||rw_gpu_raster_set_rt_progressive_v1(sid,1u)||rw_gpu_raster_set_rt_render_profile_v1(sid,0u)))throw std::runtime_error("RW_GAS_QA_RT_INIT");
                RwRasterRegionalV2 v2{regional,emissions};v2.base.size=sizeof(v2);v2.base.abi_version=RW_RASTER_REGIONAL_ABI_V2;
                const auto code=gas?rw_gpu_raster_draw_gas_workbench_v2(sid,&f.draw,beauty_request,&frame,&regional,&f.packet,f.gas.data(),f.gas.size(),f.pin.data(),f.instance_uids,f.mesh_uids,&f.uv_set,f.uv_uids,&f.frame_set):
                    (dxr?rw_gpu_raster_draw_regional_scene_v2(sid,&f.draw,beauty_request,&frame,&v2,&f.ordinary,&f.uv_set,f.uv_uids,&f.frame_set,f.draw.scene_revision):
                    rw_gpu_raster_draw_regional_compiled_v1(sid,&f.draw,beauty_request,&frame,&regional,&f.ordinary,&f.uv_set,f.uv_uids,&f.frame_set));
                if(dxr&&(!std::strstr(frame.diagnostic,"rt3dSamples=1;")||!std::strstr(frame.diagnostic,"nrdGpuDispatches=0")))throw std::runtime_error(std::string("RW_GAS_QA_RAW107:")+frame.diagnostic);
                if(code||!frame.completed_fence||frame.draw_calls!=4u||frame.triangles!=4u)throw std::runtime_error(std::string("RW_GAS_QA_DRAW:")+frame.diagnostic);
                if(guides)primary_qa(sid,f,frame,false);
                std::vector<uint8_t> pixels(size_t(f.draw.width)*f.draw.height*4u);
                if(rw_gpu_raster_debug_readback_v1(sid,pixels.data(),pixels.size()))throw std::runtime_error("RW_GAS_QA_READBACK");
                save_bmp(std::filesystem::path(argv[2])/name,pixels,f.draw.width,f.draw.height);return pixels;
            };
            if(crossTarget){const auto before=capture(true,L"GAS_cross_before.bmp");f.equivalent_domains(false);const auto a=capture(true,L"GAS_cross_a.bmp",!dxr);f.equivalent_domains(true);const auto b=capture(true,L"GAS_cross_b.bmp",!dxr);rw_gas_raster_qa::verify_domain_display(before,a,b);rw_gpu_raster_close_v1(sid);std::puts(dxr?"[PASS] RW_GAS_CROSS_DXR; domain display parity":"[PASS] RW_GAS_CROSS_RASTER; domain parity and native primary guide");return 0;}
            if(dxrProbe>=6u){
                const auto dir=std::filesystem::absolute(argv[2]);
                auto env=[](const wchar_t* key,const wchar_t* value){if(!SetEnvironmentVariableW(key,value))throw std::runtime_error("RW_GAS_NUMERIC_ENV");};
                env(L"RW_GPU_PFC2B_CAPTURE_DIR",dir.c_str());env(L"RW_GPU_PFC2B_CAPTURE_SPP",L"1");env(L"RW_GPU_PFC2B_CAPTURE_TOKEN",L"gas_numeric");
                env(L"RW_GPU_PFC2B_CAPTURE_FULL_HDR",L"1");env(L"RW_GPU_PFC2B_CAPTURE_BEAUTY",L"0");
                const auto hdr=dir/"viewer_full_spp1_qa107_gas_numeric.f32le",receipt=dir/"viewer_full_spp1_qa107.json";
                std::filesystem::remove(hdr);std::filesystem::remove(receipt);
                capture(true,L"GAS_numeric.bmp");
                const size_t count=size_t(f.draw.width)*f.draw.height*4u;
                if(!std::filesystem::is_regular_file(receipt)||std::filesystem::file_size(hdr)!=count*sizeof(float))throw std::runtime_error("RW_GAS_NUMERIC_READBACK_MISSING");
                std::ifstream meta(receipt);const std::string report((std::istreambuf_iterator<char>(meta)),std::istreambuf_iterator<char>());
                if(report.find("\"gasNumericProbe\":"+std::to_string(dxrProbe))==std::string::npos||report.find("diagnostic-FP32")==std::string::npos)throw std::runtime_error("RW_GAS_NUMERIC_RECEIPT");
                std::vector<float> pixels(count);std::ifstream data(hdr,std::ios::binary);
                if(!data.read(reinterpret_cast<char*>(pixels.data()),static_cast<std::streamsize>(count*sizeof(float))))throw std::runtime_error("RW_GAS_NUMERIC_READBACK");
                for(float value:pixels)if(!std::isfinite(value)||value==-99.f)throw std::runtime_error("RW_GAS_NUMERIC_INVALID");
                size_t groups[4]{},sky=0;float maximum=0.f;
                for(uint32_t y=0;y<f.draw.height;++y)for(uint32_t x=0;x<f.draw.width;++x){
                    const auto p=(size_t(y)*f.draw.width+x)*4u;
                    if(x>f.draw.width/2u-8u&&x<f.draw.width/2u+8u){for(uint32_t c=0;c<4;++c)if(pixels[p+c]!=0.f)throw std::runtime_error("RW_GAS_NUMERIC_MISS");++sky;}
                    rw_gas_raster_qa::NumericReference ref;
                    if(dxrProbe>=11u){if(!rw_gas_raster_qa::secondary_reference(x,y,f.draw.width,f.draw.height,dxrProbe-11u,ref))continue;}
                    else if(!rw_gas_raster_qa::numeric_reference(x,y,f.draw.width,f.draw.height,dxrProbe-6u,ref))continue;
                    ++groups[2u*ref.instance+ref.owner];
                    for(uint32_t c=0;c<4;++c)maximum=std::max(maximum,std::abs(pixels[p+c]-ref.value[c]));
                }
                std::printf("[GAS NUMERIC] mode=%u max_error=%g groups=%zu,%zu,%zu,%zu sky=%zu\n",dxrProbe,maximum,groups[0],groups[1],groups[2],groups[3],sky);
                if(!sky||*std::min_element(groups+(dxrProbe>=11u?2u:0u),groups+4)<64u||maximum>2.e-4f)throw std::runtime_error("RW_GAS_NUMERIC_CPU_PARITY");
                rw_gpu_raster_close_v1(sid);std::puts(dxrProbe>=11u?"[PASS] RW_GAS_DXR_SECONDARY_AOV; actual two-hop diagnostic; independent analytical interior reference; signed FP32":"[PASS] RW_GAS_DXR_NUMERIC_AOV; independent analytical interior reference; signed FP32");return 0;
            }
            if(dxrProbe&&dxrProbe<5u){
                const auto pixels=capture(true,L"GAS_probe_constant.bmp");
                size_t red=0,green=0,magenta=0;
                for(size_t p=0;p<pixels.size();p+=4u){
                    const int r=pixels[p],g=pixels[p+1u],b=pixels[p+2u];
                    if(r>g+15&&r>b+15)++red;
                    if(g>r+15&&g>b+15)++green;
                    if(r>g+40&&b>g+40)++magenta;
                }
                std::printf("[GAS DXR PROBE PIXELS] mode=%u red=%zu green=%zu diagnostic=%zu\n",dxrProbe,red,green,magenta);
                if(red<64u||green<64u||magenta)throw std::runtime_error("RW_GAS_DXR_QA_PROBE_PIXEL_WITNESS");
                if(dxrProbe>1u){
                    f.vary_right_corner();const auto changed=capture(true,L"GAS_probe_changed.bmp");
                    size_t right=0,left=0;
                    for(uint32_t y=0;y<f.draw.height;++y)for(uint32_t x=0;x<f.draw.width;++x){
                        const size_t p=(size_t(y)*f.draw.width+x)*4u;
                        const int delta=std::max({std::abs(int(pixels[p])-int(changed[p])),std::abs(int(pixels[p+1u])-int(changed[p+1u])),std::abs(int(pixels[p+2u])-int(changed[p+2u]))});
                        if(delta>4){if(x<f.draw.width/2u)++left;else ++right;}
                    }
                    std::printf("[GAS DXR PROBE MUTATION] mode=%u left=%zu right=%zu\n",dxrProbe,left,right);
                    if(left||right<64u)throw std::runtime_error("RW_GAS_DXR_QA_PROBE_ATTRIBUTE_WITNESS");
                }
                rw_gpu_raster_close_v1(sid);
                std::printf("[PASS] RW_GAS_DXR_ISOLATION; mode=%u; fenced diagnostic only\n",dxrProbe);return 0;
            }
            const auto ordinary=capture(false,L"GAS_uniform_reference.bmp");
            const auto contextual=capture(true,L"GAS_context_constant.bmp");
            if(dxrProbe==5u){
                for(size_t p=0;p<ordinary.size();++p)if(std::abs(int(ordinary[p])-int(contextual[p]))>1)throw std::runtime_error("RW_GAS_DXR_QA_SMALL_PARITY");
                rw_gpu_raster_close_v1(sid);
                std::puts("[PASS] RW_GAS_DXR_ISOLATION; mode=5; small full transport parity only");return 0;
            }
            for(size_t p=0;p<ordinary.size();++p)if(std::abs(int(ordinary[p])-int(contextual[p]))>1)throw std::runtime_error("RW_GAS_QA_CONSTANT_PARITY");
            f.vary_right_corner();const auto changed=capture(true,L"GAS_context_corner_vary.bmp");
            size_t changed_right=0;
            for(uint32_t y=0;y<f.draw.height;++y)for(uint32_t x=0;x<f.draw.width;++x){const size_t p=(size_t(y)*f.draw.width+x)*4u;
                int delta=0;for(size_t c=0;c<3u;++c)delta=std::max(delta,std::abs(int(contextual[p+c])-int(changed[p+c])));
                if(!dxr&&x<f.draw.width/2u&&delta>1)throw std::runtime_error("RW_GAS_QA_INSTANCE_LEAK");
                if(x>=f.draw.width/2u&&delta>4)++changed_right;}
            if(changed_right<64u)throw std::runtime_error("RW_GAS_QA_ATTRIBUTE_NOT_EXECUTED");
            auto regional=f.regional(true);RwRasterDrawInfoV1 rejected{};rejected.size=sizeof(rejected);
            if(rw_gpu_raster_draw_regional_compiled_v1(sid,&f.draw,beauty_request,&rejected,&regional,&f.packet,nullptr,nullptr,nullptr)==0)throw std::runtime_error("RW_GAS_QA_ORDINARY_ADMITTED");
            f.spans[3].triangle_count=2;rejected.size=sizeof(rejected);
            if(rw_gpu_raster_draw_gas_workbench_v2(sid,&f.draw,beauty_request,&rejected,&regional,&f.packet,f.gas.data(),f.gas.size(),f.pin.data(),f.instance_uids,f.mesh_uids,&f.uv_set,f.uv_uids,&f.frame_set)==0)throw std::runtime_error("RW_GAS_QA_BAD_SPAN_ADMITTED");
            f.spans[3].triangle_count=1;const auto restored=capture(false,L"GAS_ordinary_after_context.bmp");
            for(size_t p=0;p<ordinary.size();++p)if(std::abs(int(ordinary[p])-int(restored[p]))>(dxr?1:0))throw std::runtime_error("RW_GAS_QA_ORDINARY_RESTORE");
            // Use identical Uniform and GAS colors and changed authored N/T.
            // Reset the prior color edit so only the authored frame changes.
            f.tilt_frame();const auto tilted_uniform=capture(false,L"GAS_tilted_uniform.bmp");
            const auto tilted_context=capture(true,L"GAS_tilted_context.bmp");
            size_t frame_changed=0,uniform_frame_changed=0,frame_parity_errors=0;
            int frame_parity_max=0;
            for(size_t p=0;p<ordinary.size();++p){
                const int parity=std::abs(int(tilted_uniform[p])-int(tilted_context[p]));
                frame_parity_max=(std::max)(frame_parity_max,parity);
                if(parity>1)++frame_parity_errors;
                if(p%4u!=3u&&std::abs(int(ordinary[p])-int(tilted_uniform[p]))>4)++uniform_frame_changed;
                if(p%4u!=3u&&std::abs(int(ordinary[p])-int(tilted_context[p]))>4)++frame_changed;
            }
            std::printf("[GAS QA FRAME] uniform_changed_rgb=%zu gas_changed_rgb=%zu parity_max=%d parity_errors=%zu\n",uniform_frame_changed,frame_changed,frame_parity_max,frame_parity_errors);
            if(frame_parity_errors)throw std::runtime_error("RW_GAS_QA_AUTHORED_FRAME_PARITY");
            if(uniform_frame_changed<64u)throw std::runtime_error("RW_GAS_QA_UNIFORM_FRAME_NOT_EXECUTED");
            if(frame_changed<64u)throw std::runtime_error("RW_GAS_QA_AUTHORED_FRAME_NOT_EXECUTED");
            // Stale authored revision must not silently fall back to auto UV/frame.
            --f.frame_set.scene_revision;rejected.size=sizeof(rejected);
            if(rw_gpu_raster_draw_gas_workbench_v2(sid,&f.draw,beauty_request,&rejected,&regional,&f.packet,f.gas.data(),f.gas.size(),f.pin.data(),f.instance_uids,f.mesh_uids,&f.uv_set,f.uv_uids,&f.frame_set)==0)throw std::runtime_error("RW_GAS_QA_STALE_FRAME_ADMITTED");
            ++f.frame_set.scene_revision;
            // Same material and geometry; only the Coat direction changes.
            // The Raster display witness uses a stronger, still admitted
            // dielectric layer and a direction near the actual Studio Key half-vector.
            // No production parameters or pixel thresholds are changed.
            f.activate_coat(!dxr);const auto coat_uniform=capture(false,L"GAS_coat_uniform_reference.bmp");
            const auto coat_context=capture(true,L"GAS_coat_context.bmp");
            size_t coat_parity_errors=0,coat_diagnostic_pixels=0;int coat_parity_max=0;
            for(size_t p=0;p<coat_uniform.size();++p){
                const int d=std::abs(int(coat_uniform[p])-int(coat_context[p]));
                coat_parity_max=(std::max)(coat_parity_max,d);if(d>1)++coat_parity_errors;
                if(p%4u==0u&&coat_context[p]>240u&&coat_context[p+1u]<16u&&coat_context[p+2u]>240u)++coat_diagnostic_pixels;
            }
            std::printf("[GAS QA COAT] parity_max=%d parity_errors=%zu diagnostic_pixels=%zu\n",coat_parity_max,coat_parity_errors,coat_diagnostic_pixels);
            if(coat_parity_errors)throw std::runtime_error("RW_GAS_QA_COAT_CONTEXT_PARITY");
            if(dxr)f.world_coat_normal();else f.world_coat_normal(rw_gas_raster_qa::Fixture::coat_witness_direction());
            const auto coat_world=capture(true,L"GAS_coat_world_normal.bmp");
            size_t coat_changed_left=0,coat_changed_right=0,coat_world_diagnostic=0;int coat_delta_max=0;
            for(uint32_t y=0;y<f.draw.height;++y)for(uint32_t x=0;x<f.draw.width;++x){const size_t p=(size_t(y)*f.draw.width+x)*4u;
                int delta=0;for(size_t c=0;c<3u;++c)delta=std::max(delta,std::abs(int(coat_context[p+c])-int(coat_world[p+c])));
                // Owner 1 is shared by both instances; material-owned direction changes both.
                coat_delta_max=(std::max)(coat_delta_max,delta);
                if(coat_world[p]>240u&&coat_world[p+1u]<16u&&coat_world[p+2u]>240u)++coat_world_diagnostic;
                if(delta>4){if(x<f.draw.width/2u)++coat_changed_left;else ++coat_changed_right;}
            }
            std::printf("[GAS QA COAT WORLD] left=%zu right=%zu delta_max=%d diagnostic_pixels=%zu\n",coat_changed_left,coat_changed_right,coat_delta_max,coat_world_diagnostic);
            if(coat_world_diagnostic)throw std::runtime_error("RW_GAS_QA_COAT_WORLD_DIAGNOSTIC");
            if(coat_changed_right<64u||(!dxr&&coat_changed_left<64u))throw std::runtime_error("RW_GAS_QA_COAT_FRAME_NOT_EXECUTED");
            f.world_base_normal();const auto base_world=capture(true,L"GAS_base_world_normal.bmp");
            size_t base_changed=0;for(size_t p=0;p<base_world.size();++p)if(p%4u!=3u&&std::abs(int(base_world[p])-int(coat_world[p]))>4)++base_changed;
            if(base_changed<64u)throw std::runtime_error("RW_GAS_QA_BASE_FRAME_NOT_EXECUTED");
            f.fixed_world_normal_map();const auto base_mapped=capture(true,L"GAS_base_world_fixed_normal.bmp");
            size_t map_changed=0;for(size_t p=0;p<base_mapped.size();++p)if(p%4u!=3u&&std::abs(int(base_mapped[p])-int(base_world[p]))>4)++map_changed;
            if(map_changed<64u)throw std::runtime_error("RW_GAS_QA_WORLD_NORMAL_MAP_NOT_EXECUTED");
            std::printf("[PASS] RW_GAS_%s_WORKBENCH; constant parity <=1; changed_right=%zu; ordinary fence/restore; actual GPU readback\n",dxr?"DXR":"RASTER",changed_right);
            rw_gpu_raster_close_v1(sid);return 0;
        }
#endif
        // S117: real existing shared-device RAW107 scene execution, explicit hardware-only.
        if(argc==4&&(std::wstring(argv[3])==L"--optical-scene"||std::wstring(argv[3])==L"--integration-optical"||std::wstring(argv[3])==L"--integration-sss"||std::wstring(argv[3])==L"--integration-final-sss")){
            const bool finalSss=std::wstring(argv[3])==L"--integration-final-sss";
            const bool shortRun=std::wstring(argv[3])==L"--integration-optical";
            namespace fix=rw_optical_qa;
            const RwRasterMeshV1 cube{fix::xyz,8,fix::indices,36};
            RwRasterInstanceV1 pair[]={instance,instance};
            for(int j=0;j<3;++j)pair[1].model_column_major[j*5]=.5f;
            request.meshes=&cube;request.instances=pair;request.instance_count=2;
            request.mode=RW_RASTER_MODE_BEAUTY;request.width=96;request.height=96;
            // Straight orthographic rays along -Z. The center traverses outer
            // medium 1mm total and inner medium 1mm total, both IOR=1.
            std::fill(request.view_projection_column_major,request.view_projection_column_major+16,0.f);
            auto* vp=request.view_projection_column_major;vp[0]=vp[5]=.5f;vp[10]=-1.f/30.f;vp[14]=5.f/30.f;vp[15]=1.f;
            RwRasterBeautyMaterialV1 owners[2]{};for(auto& m:owners){m.base_color_linear[0]=.6f;m.roughness=.5f;m.opacity=1.f;}
            RwRasterEmissionColorV1 colors[2]{};
            rw_regional_material_plan::InstanceRow rows[]={{0,12,0,1,0,0},{0,12,1,1,0,0}};
            rw_regional_material_plan::Span spans[]={{0,12,0},{0,12,1}};
            RwPbrUniformRowV1 optical[]={fix::coverage(0),fix::coverage(0)};
            RwRasterRegionalV3 v3={{{sizeof(v3),RW_RASTER_REGIONAL_ABI_V3,2,2,2,0,rows,spans,owners},colors},optical};
            RwRasterBeautyRequestRt6V12 raw{};auto& q=raw.v11.v10.v9.v8.v7;
            q.base.size=sizeof(raw);q.base.abi_version=RW_RASTER_BEAUTY_RT6_V12;q.base.material_count=2;q.base.materials=owners;
            q.base.camera_position_xyz[2]=5.f;q.base.lighting_mode=0;q.base.environment=1.f;q.base.exposure=1.f;
            q.key_size=q.fill_size=q.rim_size=1.f;for(auto& l:q.lights){for(auto& c:l.color_linear)c=1.f;l.width_scale=l.height_scale=1.f;}
            q.quality_preset=5u;q.target_spp=64;raw.v11.v10.custom_target_spp=64;raw.v11.v10.v9.v8.max_indirect_depth=3;
            raw.v11.v10.v9.render_scale_percent=100;raw.v11.diagnostic_view=107;raw.smooth_angle_degrees=25.f;raw.reserved_v12=1u;
            if(rw_gpu_raster_set_effects_v1(session.session,request.mode,0u,0.f,12.f,0.f)||
               rw_gpu_raster_set_reflections_v1(session.session,request.mode,0u,0.f,25.f,.72f,64u)||
               rw_gpu_raster_set_shadows_v1(session.session,request.mode,0,.85f))throw std::runtime_error("RW_PBR_QA_EFFECTS");
            std::filesystem::create_directories(argv[2]);
            uint64_t opticalFence=0u;bool opticalAdaptive=false;
            auto capture=[&](const wchar_t* name,uint32_t spp,const rw_compiled_material::Request* indexed=nullptr){
                ++request.scene_revision;
                if(rw_gpu_raster_set_rt_progressive_v1(session.session,0u)||rw_gpu_raster_set_rt_progressive_v1(session.session,1u)||rw_gpu_raster_set_rt_render_profile_v1(session.session,0u))throw std::runtime_error("RW_PBR_QA_INIT");
                for(uint32_t i=0;i<spp;++i){RwRasterDrawInfoV1 frame{};frame.size=sizeof(frame);
                    const int32_t rc=finalSss?rw_gpu_raster_final_sss_scene_v2(session.session,&request,&q.base,&frame,&v3.v2,indexed,nullptr,nullptr,nullptr,indexed?request.scene_revision:0u,opticalAdaptive?1u:0u):rw_gpu_raster_draw_regional_scene_v2(session.session,&request,&q.base,&frame,&v3.v2,indexed,nullptr,nullptr,nullptr,indexed?request.scene_revision:0u);
                    if(rc||frame.completed_fence<=opticalFence||frame.completed_fence==UINT64_MAX||!std::strstr(frame.diagnostic,"nrdGpuDispatches=0"))throw std::runtime_error(std::string("RW_PBR_QA_DRAW:")+frame.diagnostic);
                    opticalFence=frame.completed_fence;
                }
                if(finalSss)return std::vector<uint8_t>{}; // FINAL owns HDR only, no stale SDR readback.
                std::vector<uint8_t> pixels(size_t(request.width)*request.height*4);
                if(rw_gpu_raster_debug_readback_v1(session.session,pixels.data(),pixels.size()))throw std::runtime_error("RW_PBR_QA_READBACK");
                save_bmp(std::filesystem::path(argv[2])/name,pixels,request.width,request.height);
                return pixels;
            };
            if(finalSss||std::wstring(argv[3])==L"--integration-sss"){
                // Constant environment and analytic absorbing slab, then the
                // same actual spatial walk mixed with EON diffuse. No CPU pixels.
                const auto directory=std::filesystem::absolute(std::filesystem::path(argv[2]));
                const auto asset=directory/"unit_sss.rwib";
                std::ifstream input(std::filesystem::path(argv[1])/"rw_kernel_gpu_raster_studio_ibl.rwib",std::ios::binary);
                std::vector<uint8_t> bytes(std::istreambuf_iterator<char>{input},std::istreambuf_iterator<char>{});
                if(bytes.size()!=353656u)throw std::runtime_error("SSS_RWIB_SIZE");
                for(size_t k=32;k+1u<bytes.size();k+=2u){bytes[k]=0u;bytes[k+1u]=0x3cu;}
                {std::ofstream out(asset,std::ios::binary);if(!out.write(reinterpret_cast<const char*>(bytes.data()),static_cast<std::streamsize>(bytes.size())))throw std::runtime_error("SSS_RWIB_WRITE");}
                if(rw_gpu_raster_set_environment_asset_v1(session.session,asset.wstring().c_str()))throw std::runtime_error("SSS_RWIB_ACTIVATE");
                optical[1]=fix::coverage(0.f); // the nested fixture is explicitly invisible
                const auto env=[](const wchar_t* name,const wchar_t* value){if(!SetEnvironmentVariableW(name,value))throw std::runtime_error("SSS_QA_ENV");};
                env(L"RW_GPU_OPTICAL_QA_HDR",finalSss?L"0":L"1");env(L"RW_GPU_PFC2B_CAPTURE_FULL_HDR",L"1");env(L"RW_GPU_PFC2B_CAPTURE_BEAUTY",L"0");env(L"RW_GPU_PFC2B_CAPTURE_SPP",L"64");
                env(L"RW_GPU_FINAL_GUIDES",L"0");env(L"RW_GPU_FINAL_LIVE_PREVIEW",L"0");
                std::array<double,3> prior{};std::vector<float> indexedBaseline,adaptiveBaseline;
                if(finalSss){raw.v11.diagnostic_view=0u;raw.v11.v10.v9.v8.max_indirect_depth=5u;}
                std::vector<float> ordinaryBaseline,smoothBaseline;std::array<double,3> finitePrior{};
                const float octXyz[]={1,0,0,-1,0,0,0,1,0,0,-1,0,0,0,1,0,0,-1};
                const uint32_t octIndices[]={4,0,2,4,2,1,4,1,3,4,3,0,5,2,0,5,1,2,5,3,1,5,0,3};
                const RwRasterMeshV1 oct{octXyz,6,octIndices,24};
                for(unsigned c=0;c<(finalSss?19u:8u);++c){
                    const bool production=finalSss?c>=13u:c>=6u;
                    const bool finiteMixture=finalSss?(c==15u||c==16u):production;
                    const bool normalCase=finalSss&&(c==17u||c==18u);
                    const bool ordinaryEmitter=finalSss&&(c==13u||c==14u);
                    opticalAdaptive=finalSss&&(c==8u||c==9u);const uint32_t spp=(opticalAdaptive||c==10u)?256u:64u;
                    q.target_spp=spp;raw.v11.v10.custom_target_spp=spp;
                    env(L"RW_GPU_PFC2B_CAPTURE_SPP",std::to_wstring(spp).c_str());
                    const float radius=c==1u?4.f:2.f;
                    pair[0].model_column_major[10]=c==2u?.5f:1.f;
                    // Shift the invisible nested object out of the solid to
                    // keep the shell validator's ownership independent.
                    pair[1].model_column_major[12]=10.f;
                    const bool mixed=(c>=3u&&c<=10u&&!production)||finiteMixture,scatter=c==5u||c==9u||c==10u;
                    if(finalSss)raw.v11.v10.v9.v8.max_indirect_depth=c==7u||c==9u||c==10u||c==14u?12u:5u;
                    if(!mixed)optical[0]=fix::subsurface(1.f,0.f,radius,0.f,0.f,0.f,0.f);
                    else{optical[0]=fix::surface(1.f,0.f,0.f,0.f,.5f);optical[0].header[1]|=8u;
                        optical[0].values[3][0]=c==3u?0.f:.8f;optical[0].values[18][0]=radius;
                        for(unsigned ch=0;ch<3u;++ch){optical[0].values[1][ch]=1.f;optical[0].values[17][ch]=scatter?.6f:0.f;}
                    }
                    optical[1]=fix::coverage(0.f);pair[1].model_column_major[14]=0.f;
                    if(c==11u||c==12u){
                        for(unsigned k=0;k<3u;++k)pair[1].model_column_major[5u*k]=1.f;
                        pair[1].model_column_major[12]=0.f;
                        pair[1].model_column_major[14]=c==11u?-3.f:2.5f;
                        if(c==11u)optical[1]=fix::glass(1.f,0.f,false,.5f,.75f,1.f);
                        else{optical[1]=fix::surface(1.f,0.f,0.f,0.f,0.f);optical[1].values[4][0]=0.f;}
                    }
                    if(production){
                        optical[1]={};optical[1].header[0]=0x00010001u; // actual ordinary BSDF, not optical event profile
                        for(unsigned k=0;k<3u;++k)pair[1].model_column_major[5u*k]=1.f;
                        pair[1].model_column_major[12]=0.f;pair[1].model_column_major[14]=-3.f;
                        owners[1].reserved=0.f;colors[1]={};owners[1].metallic=0.f;owners[1].roughness=.85f;
                        if(ordinaryEmitter){
                            for(float& x:owners[1].base_color_linear)x=0.f;
                            owners[1].reserved=1.f;colors[1]={{.6f,0.f,0.f},1u};
                        }else if(finiteMixture){
                            const bool high=finalSss?c==16u:c==7u;
                            optical[0]=fix::surface(1.5f,.4f,0.f,0.f,high?.75f:.25f);optical[0].header[1]|=8u;optical[0].values[3][0]=.6f;
                            for(unsigned ch=0;ch<3u;++ch){optical[0].values[1][ch]=1.f;optical[0].values[17][ch]=0.f;owners[1].base_color_linear[ch]=float(ch+1u)*.3f;}
                            owners[1].metallic=1.f;for(unsigned k=0;k<3u;++k)pair[1].model_column_major[5u*k]=.45f;
                            pair[1].model_column_major[12]=1.55f;pair[1].model_column_major[14]=0.f;
                        }else if(normalCase){
                            optical[0]=fix::subsurface(1.5f,0.f,2.f,0.f,0.f,0.f);
                            pair[1].model_column_major[12]=10.f;
                            request.meshes=&oct;rows[0].primitive_count=rows[1].primitive_count=8u;spans[0].triangle_count=spans[1].triangle_count=8u;
                            raw.smooth_angle_degrees=c==17u?1.f:89.f;
                        }
                    }
                    const auto name=L"sss_"+std::to_wstring(c);const auto dir=directory/name;std::filesystem::create_directories(dir);
                    const auto stem=dir/("viewer_full_spp"+std::to_string(spp)+(finalSss?"_qa0":"_qa107"));std::filesystem::remove(stem.wstring()+L".json");std::filesystem::remove(stem.wstring()+L"_physical_hdr.f32le");
                    env(L"RW_GPU_PFC2B_CAPTURE_DIR",dir.wstring().c_str());env(L"RW_GPU_PFC2B_CAPTURE_TOKEN",name.c_str());
                    fix::IndexedFixture indexed(optical,owners,2u);
                    if(ordinaryEmitter){indexed.set(1u,4u,0.f);indexed.set(1u,rw_property_index::legacy_emission_color,.6f);}
                    capture((name+L".bmp").c_str(),spp,finalSss&&c==6u?nullptr:&indexed.packet);
                    std::ifstream report{std::filesystem::path(stem.wstring()+L".json")};const std::string meta((std::istreambuf_iterator<char>(report)),std::istreambuf_iterator<char>());
                    if(meta.find("FENCED_CAPTURE")==std::string::npos||meta.find("\"spp\":"+std::to_string(spp))==std::string::npos||meta.find(finalSss?"\"qa\":0":"\"qa\":107")==std::string::npos)throw std::runtime_error("SSS_HDR_RECEIPT");
                    if(finalSss){
                        const auto number=[&](const char* key){const auto field=std::string("\"")+key+"\":";const auto at=meta.find(field);if(at==std::string::npos)throw std::runtime_error("FINAL_SSS_RECEIPT_FIELD");return std::stoull(meta.substr(at+field.size()));};
                        const auto lo=number("sampleMin"),hi=number("sampleMax"),total=number("sampleTotal"),converged=number("convergedPixels");const uint64_t pixels=uint64_t(request.width)*request.height;
                        if(meta.find(opticalAdaptive?"\"adaptive\":true":"\"adaptive\":false")==std::string::npos||meta.find("finalGuides")!=std::string::npos||lo>hi||hi>spp||lo<(opticalAdaptive?224u:spp)||total<pixels*lo||total>pixels*hi||(!opticalAdaptive&&(hi!=spp||total!=pixels*spp||converged))||(opticalAdaptive&&(!converged||total>=pixels*spp||converged>pixels)))throw std::runtime_error("FINAL_SSS_SAMPLE_STATE");
                        if(opticalAdaptive)std::printf("[FINAL OPTICAL ADAPTIVE] case=%u min=%llu max=%llu total=%llu converged=%llu\n",c,static_cast<unsigned long long>(lo),static_cast<unsigned long long>(hi),static_cast<unsigned long long>(total),static_cast<unsigned long long>(converged));
                    }
                    const std::filesystem::path path=stem.wstring()+L"_physical_hdr.f32le";std::vector<float> hdr(size_t(request.width)*request.height*4u);
                    if(std::filesystem::file_size(path)!=hdr.size()*sizeof(float))throw std::runtime_error("SSS_HDR_SIZE");
                    std::ifstream in(path,std::ios::binary);if(!in.read(reinterpret_cast<char*>(hdr.data()),static_cast<std::streamsize>(hdr.size()*sizeof(float))))throw std::runtime_error("SSS_HDR_READ");
                    for(size_t k=0;k<hdr.size();++k)if(!std::isfinite(hdr[k])||hdr[k]<0.f||(k%4u==3u&&hdr[k]!=1.f))throw std::runtime_error("SSS_HDR_NONFINITE");
                    for(unsigned y=2u;y<8u;++y)for(unsigned x=2u;x<8u;++x)for(unsigned ch=0;ch<3u;++ch)if(std::abs(hdr[(size_t(y)*request.width+x)*4u+ch]-1.f)>.002f)throw std::runtime_error("SSS_HDR_SKY");
                    std::array<double,3> mean{};double maxError=0.;constexpr unsigned roi=32u;
                    for(unsigned y=32u;y<64u;++y)for(unsigned x=32u;x<64u;++x){const size_t p=(size_t(y)*request.width+x)*4u;
                        for(unsigned ch=0;ch<3u;++ch)mean[ch]+=double(hdr[p+ch])/(roi*roi);}
                    for(unsigned ch=0;ch<3u;++ch){double expected=std::exp(-(c==2u?1.:2.)/(radius*std::pow(.5,double(ch))));
                        if(c==11u)expected*=std::pow(ch==0u?.5:ch==1u?.75:1.,2.);
                        if(c==12u)expected=optical[1].values[1][ch];
                        if(ordinaryEmitter)expected*=ch==0u?.6:0.;
                        if(!scatter&&!finiteMixture&&!normalCase)maxError=std::max(maxError,std::abs(mean[ch]-(mixed?.5+.5*expected:expected)));}
                    for(double v:mean)if(v>1.025)throw std::runtime_error("SSS_HDR_ENERGY");
                    if(!scatter&&!finiteMixture&&!normalCase&&maxError>.018)throw std::runtime_error("SSS_ABSORPTION_ORACLE");
                    if(production){
                        double delta=0.;
                        if(ordinaryEmitter){if(c==13u)ordinaryBaseline=hdr;else{for(size_t k=0;k<hdr.size();++k)delta=std::max(delta,std::abs(double(hdr[k])-ordinaryBaseline[k]));if(delta>2.e-4)throw std::runtime_error("MIXED_ORDINARY_DEPTH_PARITY");}}
                        if(finiteMixture){const bool high=finalSss?c==16u:c==7u;if(!high)finitePrior=mean;else{for(unsigned ch=0;ch<3u;++ch)delta=std::max(delta,finitePrior[ch]-mean[ch]);if(delta<.025)throw std::runtime_error("MIXED_SSS_WEIGHT_NOT_VISIBLE");}}
                        if(normalCase){if(c==17u)smoothBaseline=hdr;else{double sum=0.;size_t count=0u;for(size_t k=0;k<hdr.size();++k)if(k%4u!=3u){sum+=std::abs(double(hdr[k])-smoothBaseline[k]);++count;}delta=sum/double(count);if(delta<.0005)throw std::runtime_error("OPTICAL_SHADING_NORMAL_NOT_VISIBLE");}}
                        std::printf("[PRODUCTION SSS] target=%s case=%u error=%g delta=%g fence=%llu\n",finalSss?"FINAL":"RAW107",c,maxError,delta,static_cast<unsigned long long>(opticalFence));
                    }
                    double delta=0.;if(scatter&&c!=10u){for(unsigned ch=0;ch<3u;++ch)delta=std::max(delta,mean[ch]-prior[ch]);if(delta<.02)throw std::runtime_error("SSS_SCATTER_NOT_EXECUTED");}
                    if(finalSss&&!production){
                        if(c==4u)indexedBaseline=hdr;
                        if(c==9u)adaptiveBaseline=hdr;
                        if(c==10u){double maxDelta=0.,sumDelta=0.;size_t rgbCount=0u;
                            for(size_t k=0;k<hdr.size();++k)if(k%4u!=3u){const double difference=std::abs(double(hdr[k])-adaptiveBaseline[k])/std::max({1.,double(hdr[k]),double(adaptiveBaseline[k])});maxDelta=std::max(maxDelta,difference);sumDelta+=difference;++rgbCount;}
                            if(maxDelta>.02||sumDelta/double(rgbCount)>.001)throw std::runtime_error("FINAL_OPTICAL_ADAPTIVE_UNIFORM_MISMATCH");
                            std::printf("[FINAL OPTICAL ADAPTIVE PARITY] max=%g mean=%g\n",maxDelta,sumDelta/double(rgbCount));
                        }
                        if(c==6u||c==7u){double parity=0.;for(size_t k=0;k<hdr.size();++k)parity=std::max(parity,std::abs(double(hdr[k])-indexedBaseline[k]));
                            if(parity>2.e-4)throw std::runtime_error("FINAL_SSS_DEPTH_OR_UNIFORM_PARITY");
                            std::printf("[FINAL SSS PARITY] case=%u delta=%g\n",c,parity);}
                        std::printf("[FINAL SSS HDR] case=%u indexed=%u depth=%u error=%g delta=%g fence=%llu\n",c,unsigned(c!=6u),raw.v11.v10.v9.v8.max_indirect_depth,maxError,delta,static_cast<unsigned long long>(opticalFence));
                    }
                    prior=mean;if(!production)std::printf("[SSS HDR] case=%u radius=%g thickness=%g mixed=%u scatter=%u mean=%g,%g,%g error=%g delta=%g fence=%llu\n",c,radius,c==2u?1.:2.,unsigned(mixed),unsigned(scatter),mean[0],mean[1],mean[2],maxError,delta,static_cast<unsigned long long>(opticalFence));
                }
                env(L"RW_GPU_OPTICAL_QA_HDR",L"0");env(L"RW_GPU_PFC2B_CAPTURE_DIR",L"");
                if(rw_gpu_raster_set_environment_asset_v1(session.session,nullptr)||rw_gpu_raster_close_v1(session.session))throw std::runtime_error("SSS_CLOSE");
                std::printf("[PASS] CLOS_I4_PRODUCTION_SSS; target=%s; real ordinary owner, finite SSS weight%s\n",finalSss?"FINAL":"RAW107",finalSss?", depth and smooth-normal A/B":"");
                if(finalSss)std::puts("[PASS] CLOS_I4_FINAL_MIXED_OPTICAL; five additional fenced jobs, adaptive RGB/Uniform parity and matched transmission/reflector transport");
                std::puts(finalSss?"[PASS] CLOS_I4_FINAL_SPATIAL_SSS; thirteen actual FINAL jobs, FP32 absorption oracle, active scattering, indexed/unindexed and depth 5/12 parity":"[PASS] CLOS_I4_RAW107_SPATIAL_SSS; indexed absorbing slab thickness/radius FP32 oracle, matched rough diffuse mixture, active scattering edit");return 0;
            }

            auto sky=capture(L"MG02S_coverage_zero.bmp",1);
            optical[0]=fix::glass(1.f,0,true);optical[1]=fix::glass(1.f,0,true);
            auto sheet=capture(L"MG02S_thin_null.bmp",1);
            for(size_t p=0;p<sky.size();++p)if(std::abs(int(sky[p])-int(sheet[p]))>1)throw std::runtime_error("RW_PBR_QA_NULL_SHEET_PARITY");
            optical[0]=fix::glass(1.f,0,false,.25f,1.f,1.f);optical[1]=fix::glass(1.f,0,false,1.f,.25f,1.f);
            auto nested=capture(L"MG02S_nested_absorption.bmp",1);
            const fix::IndexedFixture indexedNested(optical,owners,2u);
            auto nestedIndexed=capture(L"MG02S_indexed_nested_absorption.bmp",1,&indexedNested.packet);
            for(size_t p=0;p<nested.size();++p)if(std::abs(int(nested[p])-int(nestedIndexed[p]))>1)throw std::runtime_error("RW_PBR_QA_INDEXED_NESTED_PARITY");
            for(uint32_t y=44;y<52;++y)for(uint32_t x=44;x<52;++x){size_t p=(size_t(y)*96+x)*4;
                if(sky[p]<16||sky[p+1]<16||int(sky[p])-int(nested[p])<4||int(sky[p+1])-int(nested[p+1])<4||std::abs(int(sky[p+2])-int(nested[p+2]))>2)throw std::runtime_error("RW_PBR_QA_NESTED_ABSORPTION");
            }
            optical[0]=fix::coverage(1.f);optical[1]=fix::coverage(0.f);
            auto opaque=capture(L"MG02S_coverage_one.bmp",1);if(opaque==sky)throw std::runtime_error("RW_PBR_QA_OPAQUE_VISIBILITY");
            optical[0]=fix::glass(1.5f,.25f,false);optical[1]=fix::glass(1.33f,0,false);
            auto rough=capture(L"MG02S_rough_nested.bmp",shortRun?4u:32u);if(rough==sky)throw std::runtime_error("RW_PBR_QA_ROUGH_VISIBILITY");
            // The ordinary owner and coverage-zero owner share the same packet.
            optical[0]={};optical[0].header[0]=0x10001u;optical[1]=fix::coverage(0.f);
            auto mixedOrdinary=capture(L"MG02S_ordinary_coverage_reference.bmp",1);
            const fix::IndexedFixture indexedOrdinary(optical,owners,2u);
            auto mixedIndexed=capture(L"MG02S_indexed_ordinary_coverage.bmp",1,&indexedOrdinary.packet);
            if(mixedOrdinary.size()!=mixedIndexed.size())throw std::runtime_error("RW_PBR_QA_INDEXED_ORDINARY_SIZE");
            unsigned maxDifference=0;size_t mismatchCount=0,firstMismatch=mixedOrdinary.size();
            for(size_t p=0;p<mixedOrdinary.size();++p){const unsigned delta=unsigned(std::abs(int(mixedOrdinary[p])-int(mixedIndexed[p])));maxDifference=std::max(maxDifference,delta);if(delta>1u){++mismatchCount;firstMismatch=std::min(firstMismatch,p);}}
            std::printf("[OPTICAL PARITY] bytes=%zu max_delta=%u mismatches_gt_1=%zu first_byte=%zu\n",mixedOrdinary.size(),maxDifference,mismatchCount,firstMismatch);
            if(mismatchCount)throw std::runtime_error("RW_PBR_QA_INDEXED_ORDINARY_PARITY");
            if(shortRun){
                // S218 follow-up: identical authored materials, deliberately
                // oblique front face (70 degrees) to excite F82, plus smooth
                // and rough paths. Same exposure and >1 RGB byte criterion.
                // Rotation maps the front face to x=[.598,1.282] on the
                // orthographic [-2,2] viewport, central interior ROI below.
                const float cs=.3420201433256687f,sn=.9396926207859084f;
                auto* m=pair[0].model_column_major;
                m[0]=cs;m[2]=-sn;m[8]=sn;m[10]=cs;
                optical[1]=fix::coverage(0.f);
                auto compare=[&](const char* label,const auto& a,const auto& b,bool oblique){
                    if(a.size()!=b.size()||a.size()!=size_t(request.width)*request.height*4u)throw std::runtime_error("CLOS_ANGLE_SIZE");
                    unsigned maxDelta=0,roiMax=0;size_t changed=0,roiChanged=0,magenta=0;
                    for(uint32_t y=0;y<request.height;++y)for(uint32_t x=0;x<request.width;++x){
                        const size_t p=(size_t(y)*request.width+x)*4u;
                        const bool roi=x>=65u&&x<77u&&y>=32u&&y<64u;
                        for(const auto* im:{&a,&b})if((*im)[p]>200&&(*im)[p+1]<20&&(*im)[p+2]>200)++magenta;
                        unsigned delta=0;for(size_t c=0;c<3u;++c)delta=std::max(delta,unsigned(std::abs(int(a[p+c])-int(b[p+c]))));
                        maxDelta=std::max(maxDelta,delta);if(delta>1u)++changed;
                        if(roi){roiMax=std::max(roiMax,delta);if(delta>1u)++roiChanged;}
                    }
                    std::printf("[ANGLE PAIR] %s max_delta=%u pixels_gt_1=%zu roi_max=%u roi_pixels_gt_1=%zu diagnostic_pixels=%zu\n",label,maxDelta,changed,roiMax,roiChanged,magenta);
                    return magenta==0u&&changed>0u&&(!oblique||roiChanged>0u);
                };
                optical[0]=fix::surface(1.5f,0.f,1,0,0);optical[0].header[1]|=8u;
                auto smooth=capture(L"ANGLE_F82_smooth_neutral.bmp",1);
                optical[0].values[5][0]=.4f;optical[0].values[5][1]=.7f;
                auto smoothTint=capture(L"ANGLE_F82_smooth_tint.bmp",1);
                const bool smoothPass=compare("F82_SMOOTH",smooth,smoothTint,true);
                optical[0]=fix::surface(1.5f,.25f,1,0,0);optical[0].header[1]|=8u;
                auto conductor=capture(L"ANGLE_F82_rough_neutral.bmp",8);
                optical[0].values[5][0]=.4f;optical[0].values[5][1]=.7f;
                auto tint=capture(L"ANGLE_F82_rough_tint.bmp",8);
                const bool roughPass=compare("F82_ROUGH",conductor,tint,true);
                optical[0]=fix::surface(1.5f,0,0,0,0);
                auto diffuse=capture(L"ANGLE_diffuse.bmp",8);
                optical[0]=fix::surface(1.5f,0,.2f,.4f,.5f);
                auto mixture=capture(L"ANGLE_substrate_mix.bmp",8);
                const bool mixPass=compare("DIFFUSE_MIX",diffuse,mixture,false);
                const bool conductorMixPass=compare("CONDUCTOR_MIX",conductor,mixture,false);
                if(rw_gpu_raster_close_v1(session.session))throw std::runtime_error("RW_PBR_QA_CLOSE");
                std::printf("[ANGLE CLOSED] smooth=%d rough=%d diffuse_mix=%d conductor_mix=%d; all captures fenced and session closed\n",int(smoothPass),int(roughPass),int(mixPass),int(conductorMixPass));
                if(!smoothPass||!roughPass||!mixPass||!conductorMixPass)throw std::runtime_error("CLOS_ANGLE_VISIBILITY");
                std::puts("[PASS] CLOS_OPTICAL_EVENT_BRANCH_SMOKE; oblique F82 smooth/rough, diffuse and mixed substrate; visibility only");
                std::puts("[PASS] CLOS_OPTICAL_FRAME");return 0;
            }
            // S119 advanced optics: exact zero-effect parity and actual scene dispatch/readback.
            // Difference checks are smoke only, not a spectral/white-furnace qualification.
            optical[0]=fix::glass(1.5f,0,false);optical[1]=fix::glass(1.33f,0,false);
            auto advancedBaseline=capture(L"MG02S_advanced_baseline.bmp",64);
            fix::dispersion(optical[0],0);fix::film(optical[0],0);fix::scatter(optical[0],0,0,0);
            auto advancedZero=capture(L"MG02S_advanced_zero.bmp",64);
            for(size_t p=0;p<advancedZero.size();++p)if(std::abs(int(advancedZero[p])-int(advancedBaseline[p]))>1)throw std::runtime_error("RW_PBR_QA_ADVANCED_ZERO_PARITY");
            optical[0]=fix::glass(1.5f,0,false);fix::dispersion(optical[0],1,9);
            auto dispersive=capture(L"MG02S_dispersion.bmp",64);if(dispersive==advancedBaseline)throw std::runtime_error("RW_PBR_QA_DISPERSION_VISIBILITY");
            optical[0]=fix::glass(1.5f,0,false);fix::film(optical[0],1,.18f,1.4f);
            auto filmImage=capture(L"MG02S_film.bmp",64);if(filmImage==advancedBaseline)throw std::runtime_error("RW_PBR_QA_FILM_VISIBILITY");
            optical[0]=fix::glass(1.5f,0,false,.8f,.9f,1.f);auto volumeBaseline=capture(L"MG02S_volume_baseline.bmp",64);fix::scatter(optical[0],.4f,.2f,.1f,.5f);
            auto volume=capture(L"MG02S_volume.bmp",64);if(volume==volumeBaseline)throw std::runtime_error("RW_PBR_QA_VOLUME_VISIBILITY");
            fix::dispersion(optical[0],1,20);fix::film(optical[0],.8f,.5f,1.4f);
            capture(L"MG02S_combined_advanced.bmp",64);
            optical[0]=fix::subsurface(1.5f,0,2,.8f,.4f,.2f,.3f);optical[1]=fix::glass(1.33f,0,false);
            capture(L"MG02S_subsurface.bmp",64);
            // S120: exact endpoint comparison on actual scene, followed by mixed captures.
            optical[1]=fix::coverage(0.f);optical[0]=fix::glass(1.5f,0,false,.8f,.9f,1.f);
            auto pureT=capture(L"MG02S_surface_transmission_reference.bmp",64);optical[0]=fix::surface(1.5f,0,0,1,0);
            auto surfaceT=capture(L"MG02S_surface_transmission_endpoint.bmp",64);
            for(size_t p=0;p<pureT.size();++p)if(std::abs(int(pureT[p])-int(surfaceT[p]))>1)throw std::runtime_error("RW_PBR_QA_SURFACE_TRANSMISSION_PARITY");
            optical[0]=fix::subsurface(1.5f,0,2,.8f,.4f,.2f,.3f);auto pureS=capture(L"MG02S_surface_sss_reference.bmp",64);
            optical[0]=fix::surface(1.5f,0,0,0,1);auto surfaceS=capture(L"MG02S_surface_sss_endpoint.bmp",64);
            for(size_t p=0;p<pureS.size();++p)if(std::abs(int(pureS[p])-int(surfaceS[p]))>1)throw std::runtime_error("RW_PBR_QA_SURFACE_SSS_PARITY");
            optical[0]=fix::surface(1.5f,0,0,0,0);auto diffuse=capture(L"MG02S_surface_diffuse.bmp",64);
            optical[0]=fix::surface(1.5f,0,1,0,0);auto metal=capture(L"MG02S_surface_metal.bmp",64);if(metal==diffuse)throw std::runtime_error("RW_PBR_QA_SURFACE_METAL_VISIBILITY");
            optical[0]=fix::surface(1.5f,0,.2f,.4f,.5f);auto mixed=capture(L"MG02S_surface_four_lobes.bmp",64);if(mixed==diffuse||mixed==metal||mixed==pureT||mixed==pureS)throw std::runtime_error("RW_PBR_QA_SURFACE_MIX_VISIBILITY");
            optical[0]=fix::surface(1.5f,.25f,.2f,.4f,1.f);fix::scatter(optical[0],.1f,.2f,.3f,.4f);capture(L"MG02S_surface_rough_mixed_volume.bmp",64);
            // S121: same authoring shape for all endpoints; private diagnostics retain old masks.
            optical[0]=fix::surface(1.5f,0,0,0,0);optical[0].header[1]|=8u;optical[0].values[35][0]=0.f;
            auto coverageSurfaceZero=capture(L"MG02S_unified_coverage_zero.bmp",64);optical[0]=fix::coverage(0.f);auto coverageReference=capture(L"MG02S_unified_coverage_reference.bmp",64);
            for(size_t p=0;p<coverageReference.size();++p)if(std::abs(int(coverageReference[p])-int(coverageSurfaceZero[p]))>1)throw std::runtime_error("RW_PBR_QA_UNIFIED_COVERAGE_ZERO");
            optical[0]=fix::surface(1.5f,.25f,1,0,0);optical[0].header[1]|=8u;auto neutralTint=capture(L"MG02S_f82_neutral.bmp",64);
            optical[0].values[5][0]=.4f;optical[0].values[5][1]=.7f;auto tinted=capture(L"MG02S_f82_tint.bmp",64);if(tinted==neutralTint)throw std::runtime_error("RW_PBR_QA_F82_TINT_VISIBILITY");
            optical[0]=fix::surface(1.5f,0,0,0,0);optical[0].header[1]|=8u;optical[0].values[4][0]=0.f;auto matte=capture(L"MG02S_matte_smooth.bmp",64);
            optical[0].values[3][0]=.9f;auto roughMatte=capture(L"MG02S_matte_eon.bmp",64);if(roughMatte==matte)throw std::runtime_error("RW_PBR_QA_EON_VISIBILITY");
            optical[0].values[3][0]=0.f;optical[0].header[1]|=0x07e00000u;optical[0].values[21][0]=1.f;for(int c=0;c<3;++c)optical[0].values[22][c]=1.f;optical[0].values[25][0]=1.6f;optical[0].values[26][0]=1.f;
            auto coated=capture(L"MG02S_clear_coat.bmp",64);if(coated==matte)throw std::runtime_error("RW_PBR_QA_COAT_VISIBILITY");
            // The camera is BELOW the overhead blocker: changes at the floor
            // cannot be attributed to primary coverage of the roof.
            for(int j=0;j<3;++j)pair[0].model_column_major[j*5]=j==2?.05f:10.f;
            pair[0].model_column_major[14]=-.05f;
            for(int j=0;j<3;++j)pair[1].model_column_major[j*5]=j==2?.05f:10.f;
            pair[1].model_column_major[14]=1.f;
            q.base.camera_position_xyz[2]=.5f;vp[14]=.5f/30.f;
            for(float& c:owners[0].base_color_linear)c=.6f;
            optical[0]={};optical[0].header[0]=0x10001u;
            optical[1]=fix::coverage(0.f);auto openFloor=capture(L"MG02S_shadow_open.bmp",32);
            optical[1]=fix::coverage(1.f);auto darkFloor=capture(L"MG02S_shadow_blocked.bmp",32);
            double delta=0;for(uint32_t y=40;y<56;++y)for(uint32_t x=40;x<56;++x){size_t p=(size_t(y)*96+x)*4;for(int c=0;c<3;++c)delta+=int(openFloor[p+c])-int(darkFloor[p+c]);}
            if(delta<=2.*16.*16.*3.)throw std::runtime_error("RW_PBR_QA_SHADOW_VISIBILITY");
            raw.v11.diagnostic_view=158;RwRasterDrawInfoV1 rejected{};rejected.size=sizeof(rejected);
            if(!rw_gpu_raster_draw_regional_scene_v2(session.session,&request,&q.base,&rejected,&v3.v2,nullptr,nullptr,nullptr,nullptr,0u))throw std::runtime_error("RW_PBR_QA_RECONSTRUCTION_ADMITTED");
            if(rw_gpu_raster_close_v1(session.session))throw std::runtime_error("RW_PBR_QA_CLOSE");
            std::puts("[PASS] MG02S RAW107 actual scene smoke; coverage endpoints, null sheet, nested absorption, rough capture, advanced zero parity/dispersion/film/volume/combined/SSS captures, mixed Surface endpoint parity and captures, shadow visibility, reconstruction rejection");return 0;
        }
        // D25: explicit isolated regional GPU QA. Same raster DLL, real
        // draw/readback, no split mesh, no CPU replacement pixels.
        if(argc==4&&std::wstring(argv[3])==L"--regional-material"){
            request.mode=RW_RASTER_MODE_BEAUTY;
            if(rw_gpu_raster_set_effects_v1(session.session,request.mode,0u,0.f,12.f,0.f)!=0||
               rw_gpu_raster_set_reflections_v1(session.session,request.mode,0u,0.f,25.f,.72f,64u)!=0||
               rw_gpu_raster_set_shadows_v1(session.session,request.mode,0,.85f)!=0)
                throw std::runtime_error("MG_REGIONAL_QA_EFFECTS");
            RwRasterInstanceV1 pair[]={instance,instance};
            pair[0].model_column_major[12]=-1.45f;pair[1].model_column_major[12]=1.45f;
            request.instances=pair;request.instance_count=2;
            RwRasterBeautyMaterialV1 owners[3]{};
            for(auto& material:owners){material.opacity=1.f;material.roughness=.65f;}
            owners[0].base_color_linear[0]=.45f;owners[0].base_color_linear[1]=.45f;owners[0].base_color_linear[2]=.45f;
            owners[1].base_color_linear[0]=.85f;owners[1].base_color_linear[1]=.02f;owners[1].base_color_linear[2]=.02f;
            owners[2].base_color_linear[0]=.02f;owners[2].base_color_linear[1]=.65f;owners[2].base_color_linear[2]=.12f;
            RwRasterBeautyMaterialV1 defaults[]={owners[0],owners[0]};
            RwRasterBeautyRequestV1 beauty{};beauty.size=sizeof(beauty);beauty.abi_version=RW_RASTER_BEAUTY_ABI_V1;
            beauty.material_count=2;beauty.materials=defaults;beauty.lighting_mode=1;
            beauty.camera_position_xyz[0]=4.f;beauty.camera_position_xyz[1]=-6.f;beauty.camera_position_xyz[2]=4.f;
            beauty.exposure=1.f;beauty.ambient=.38f;beauty.environment=.9f;beauty.key=2.2f;beauty.fill=.95f;beauty.rim=1.35f;
            using namespace rw_regional_material_plan;
            InstanceRow rows[]={{0,12,0,3,0,0},{0,12,3,3,0,0}};
            Span spans[]={{0,2,0},{2,2,0},{4,8,0},{0,2,0},{2,2,0},{4,8,0}};
            RwRasterRegionalUniformV1 regional{sizeof(RwRasterRegionalUniformV1),RW_RASTER_REGIONAL_UNIFORM_ABI_V1,2,6,3,0,rows,spans,owners};
            std::filesystem::create_directories(argv[2]);
            auto capture=[&](bool segmented,const wchar_t* name){
                RwRasterDrawInfoV1 frame{};frame.size=sizeof(frame);
                const auto code=segmented?rw_gpu_raster_draw_regional_uniform_v1(session.session,&request,&beauty,&frame,&regional):
                    rw_gpu_raster_draw_beauty_v1(session.session,&request,&beauty,&frame);
                if(code!=0||!frame.completed_fence||frame.draw_calls!=(segmented?6u:2u)||frame.triangles!=24u)
                    throw std::runtime_error(std::string("MG_REGIONAL_QA_DRAW:")+frame.diagnostic);
                std::vector<uint8_t> pixels(size_t(request.width)*request.height*4);
                if(rw_gpu_raster_debug_readback_v1(session.session,pixels.data(),pixels.size())!=0)throw std::runtime_error("MG_REGIONAL_QA_READBACK");
                save_bmp(std::filesystem::path(argv[2])/name,pixels,request.width,request.height);
                std::printf("[MG01R] hardwareD3D12=1; calls=%u triangles=%u checksum=%llu\n",frame.draw_calls,frame.triangles,static_cast<unsigned long long>(checksum(pixels)));
                ++request.scene_revision;return pixels;
            };
            const auto baseline=capture(false,L"MG01R_uniform.bmp");
            const auto segmented=capture(true,L"MG01R_segmented_same.bmp");
            if(baseline!=segmented)throw std::runtime_error("MG_REGIONAL_QA_BASELINE_PARITY");
            spans[1].owner_index=1;
            const auto first=capture(true,L"MG01R_instance_A.bmp");
            spans[4].owner_index=2;
            const auto both=capture(true,L"MG01R_instances_AB.bmp");
            spans[1].owner_index=0;
            const auto second=capture(true,L"MG01R_instance_B.bmp");
            if(first==baseline||second==baseline||both==first||both==second)throw std::runtime_error("MG_REGIONAL_QA_INDEPENDENT_OWNERS");
            // No shadow or reflection dependencies in this diagnostic. Every
            // changed visible pixel must belong to exactly one override.
            for(size_t p=0;p<baseline.size();p+=4){
                const bool changed_a=std::memcmp(first.data()+p,baseline.data()+p,4)!=0;
                const bool changed_b=std::memcmp(second.data()+p,baseline.data()+p,4)!=0;
                const auto& expected=changed_a?first:changed_b?second:baseline;
                if((changed_a&&changed_b)||std::memcmp(both.data()+p,expected.data()+p,4)!=0)
                    throw std::runtime_error("MG_REGIONAL_QA_OWNER_PIXEL_ISOLATION");
            }
            spans[4].owner_index=0;
            if(capture(true,L"MG01R_restored.bmp")!=baseline)throw std::runtime_error("MG_REGIONAL_QA_RESTORE");
            // Corrupt a span and check that native admission refuses to draw.
            spans[4].first_triangle=3;
            RwRasterDrawInfoV1 rejected{};rejected.size=sizeof(rejected);
            if(rw_gpu_raster_draw_regional_uniform_v1(session.session,&request,&beauty,&rejected,&regional)==0)
                throw std::runtime_error("MG_REGIONAL_QA_INVALID_SPAN_ACCEPTED");
            if(rw_gpu_raster_close_v1(session.session)!=0)throw std::runtime_error("MG_REGIONAL_QA_CLOSE");
            std::puts("[PASS] MG01R real opaque raster uniform regions; shared mesh; baseline parity; independent overrides; invalid span rejected");return 0;
        }
        // D25 RELAY: same mesh generator as the ordinary Material Preview.
        if(argc==4&&(std::wstring(argv[3])==L"--relay-material"||std::wstring(argv[3])==L"--relay-rt"||std::wstring(argv[3])==L"--integration-raster"||std::wstring(argv[3])==L"--integration-rt")){
            const bool shortRun=std::wstring(argv[3]).find(L"--integration-")==0;
            if(shortRun){request.width=160;request.height=90;}
            rw_relay_qa::Fixture f;
            const RwRasterMeshV1 relay_mesh{f.model.xyz.data(),uint32_t(f.model.xyz.size()/3),f.model.indices.data(),uint32_t(f.model.indices.size())};
            RwRasterInstanceV1 pair[]={instance,instance};
            pair[0].model_column_major[12]=-145.f;pair[1].model_column_major[12]=145.f;
            request.meshes=&relay_mesh;request.instances=pair;request.instance_count=2;
            for(int i=0;i<12;++i)request.view_projection_column_major[i]*=.01f;
            request.mode=RW_RASTER_MODE_BEAUTY;
            if(rw_gpu_raster_set_effects_v1(session.session,request.mode,0u,0.f,12.f,0.f)!=0||
               rw_gpu_raster_set_reflections_v1(session.session,request.mode,0u,0.f,25.f,.72f,64u)!=0||
               rw_gpu_raster_set_shadows_v1(session.session,request.mode,0,.85f)!=0)
                throw std::runtime_error("RELAY_QA_EFFECTS");
            RwRasterBeautyMaterialV1 defaults[]={f.owners[0],f.owners[0]};
            RwRasterBeautyRequestV1 beauty{};beauty.size=sizeof(beauty);beauty.abi_version=RW_RASTER_BEAUTY_ABI_V1;
            beauty.material_count=2;beauty.materials=defaults;beauty.lighting_mode=1;
            beauty.camera_position_xyz[0]=400.f;beauty.camera_position_xyz[1]=-600.f;beauty.camera_position_xyz[2]=400.f;
            beauty.exposure=1.f;beauty.ambient=.38f;beauty.environment=.9f;beauty.key=2.2f;beauty.fill=.95f;beauty.rim=1.35f;
            auto uv=f.model.corner_uv_mm;for(auto& x:uv)x*=.001f;
            const uint64_t uid=1;
            uint64_t instance_mesh_uids[]={uid,uid};
            const RwAuthoredUvMeshV1 uv_mesh{0,0,uid,uint32_t(f.model.indices.size()),1000.f,uv.data()};
            RwAuthoredUvSetV1 uv_set{sizeof(uv_set),RW_AUTHORED_UV_ABI_V1,1,0,request.scene_revision,&uv_mesh};
            std::filesystem::create_directories(argv[2]);
            if(std::wstring(argv[3])==L"--relay-rt"||std::wstring(argv[3])==L"--integration-rt"){
                // Canonical existing Progressive RAW107 (real DXR, no NRD/RR).
                RwRasterBeautyRequestRt6V12 raw{};
                auto& q=raw.v11.v10.v9.v8.v7;q.base=beauty;
                q.base.size=sizeof(raw);q.base.abi_version=RW_RASTER_BEAUTY_RT6_V12;
                q.key_size=q.fill_size=q.rim_size=1.f;
                for(auto& light:q.lights){for(float& c:light.color_linear)c=1.f;light.width_scale=light.height_scale=1.f;}
                q.quality_preset=0;q.target_spp=16;raw.v11.v10.v9.v8.max_indirect_depth=3;
                raw.v11.v10.v9.render_scale_percent=100;raw.v11.diagnostic_view=107;
                raw.smooth_angle_degrees=25.f;raw.reserved_v12=1u;
                RwRasterEmissionColorV1 emissions[3]{};
                const auto capture_rt=[&](bool compiled,bool ordinary,const wchar_t* name){
                    // Each comparison starts from the same stochastic sample;
                    // no comparison of a one-sample frame with a running mean.
                    if(rw_gpu_raster_set_rt_progressive_v1(session.session,0u)||
                       rw_gpu_raster_set_rt_progressive_v1(session.session,1u)||
                       rw_gpu_raster_set_rt_render_profile_v1(session.session,0u))throw std::runtime_error("RELAY_RT_INIT");
                    auto base=f.regional();auto poison=f.owners;
                    if(compiled)for(size_t j=1;j<poison.size();++j){poison[j].base_color_linear[0]=1.f;poison[j].base_color_linear[1]=0.f;poison[j].base_color_linear[2]=1.f;}
                    base.size=sizeof(RwRasterRegionalV2);base.abi_version=RW_RASTER_REGIONAL_ABI_V2;base.owners=poison.data();
                    RwRasterRegionalV2 v2{base,emissions};uv_set.scene_revision=request.scene_revision;
                    RwRasterDrawInfoV1 frame{};frame.size=sizeof(frame);
                    const auto code=ordinary?rw_gpu_raster_draw_beauty_v1(session.session,&request,&q.base,&frame):
                      rw_gpu_raster_draw_regional_scene_v2(session.session,&request,&q.base,&frame,&v2,compiled?&f.packet:nullptr,&uv_set,instance_mesh_uids,nullptr,compiled?(f.packet.indexed_size?12346u+request.scene_revision:12345u):0u);
                    if(code!=0||!frame.completed_fence||!std::strstr(frame.diagnostic,"rt3dSamples=1;")||!std::strstr(frame.diagnostic,"nrdGpuDispatches=0")||
                       (!ordinary&&frame.draw_calls!=f.spans.size()))throw std::runtime_error(std::string("RELAY_RT_DRAW:")+frame.diagnostic);
                    std::vector<uint8_t> pixels(size_t(request.width)*request.height*4);
                    if(rw_gpu_raster_debug_readback_v1(session.session,pixels.data(),pixels.size())!=0)throw std::runtime_error("RELAY_RT_READBACK");
                    save_bmp(std::filesystem::path(argv[2])/name,pixels,request.width,request.height);
                    std::printf("[RELAY_RT] compiled=%d ordinary=%d checksum=%llu %s\n",int(compiled),int(ordinary),static_cast<unsigned long long>(checksum(pixels)),frame.diagnostic);
                    ++request.scene_revision;return pixels;
                };
                const auto parity=[](const auto& a,const auto& b){
                    if(a.size()!=b.size()||a.empty())return false;
                    // Equivalent constant maps permit at most a one-code display quantization difference.
                    for(size_t p=0;p<a.size();++p)if(std::abs(int(a[p])-int(b[p]))>1)return false;
                    return true;
                };
                const auto baseline=capture_rt(false,true,L"RELAY_RT_ordinary.bmp");
                if(shortRun){
                    f.assign(true,true);f.enable_indexed({.35f,.35f,.35f});
                    const auto active=capture_rt(true,false,L"CLOS_RT_indexed.bmp");
                    for(size_t p=0;p<active.size();p+=4)if(active[p]>200&&active[p+1]<20&&active[p+2]>200)
                        throw std::runtime_error("CLOS_RT_ACTIVE_DIAGNOSTIC_MAGENTA");
                    f.enable_indexed({.15f,.22f,.85f});
                    const auto rebound=capture_rt(true,false,L"CLOS_RT_rebind.bmp");
                    if(parity(active,baseline)||parity(active,rebound))throw std::runtime_error("CLOS_RT_OWNER_NOT_VISIBLE");
                    // S224: prove actual canonical D execution by changing only the
                    // VM literal (same owner, span, resource and terminal kind).
                    const auto oldLiteral=f.instructions[1];
                    f.instructions[1].data[0]=.95f;f.instructions[1].data[1]=.05f;f.instructions[1].data[2]=.10f;
                    if(!rw_compiled_material::admit(f.packet))throw std::runtime_error("CLOS224_VM_REBIND_ADMISSION");
                    const auto vmChanged=capture_rt(true,false,L"CLOS224_vm_program_rebound.bmp");
                    if(parity(vmChanged,rebound))throw std::runtime_error("CLOS224_VM_PROGRAM_NOT_VISIBLE");
                    f.instructions[1]=oldLiteral;
                    const auto vmRestored=capture_rt(true,false,L"CLOS224_vm_program_restored.bmp");
                    if(!parity(vmRestored,rebound))throw std::runtime_error("CLOS224_VM_RESTORE_PARITY");
                    std::puts("[PASS] CLOS224_VM_REBIND_FRAME; canonical D color terminal; exact program mutation and restore; display parity only");
                    {
                        rw_s224_qa::TypedBank typed(f);
                        typed.bind(false,false,false);
                        const auto scalarU=capture_rt(true,false,L"CLOS224_scalar_uniform.bmp");
                        typed.bind(true,false,false);
                        const auto scalarD=capture_rt(true,false,L"CLOS224_scalar_dynamic.bmp");
                        if(parity(scalarU,rebound)||!parity(scalarU,scalarD))throw std::runtime_error("CLOS224_SCALAR_TYPED_PARITY");
                        typed.bind(false,true,false);
                        const auto iorU=capture_rt(true,false,L"CLOS224_ior_uniform.bmp");
                        typed.bind(true,true,true);
                        const auto iorD=capture_rt(true,false,L"CLOS224_ior_dynamic.bmp");
                        if(parity(iorU,scalarU)||!parity(iorU,iorD))throw std::runtime_error("CLOS224_SPECULAR_IOR_TYPED_PARITY");
                    }
                    std::puts("[PASS] CLOS224_VM_TYPED_FRAME; scalar and physical specular IOR Dynamic versus Uniform; endpoint display parity only");
                    // Independently exercise the still-admitted compatibility VM slot.
                    f.disable_indexed();f.assign(false,true);
                    const auto legacyU=capture_rt(false,false,L"CLOS224_legacy_uniform.bmp");
                    const auto legacyD=capture_rt(true,false,L"CLOS224_legacy_dynamic.bmp");
                    if(parity(legacyU,baseline)||!parity(legacyU,legacyD))throw std::runtime_error("CLOS224_LEGACY_DYNAMIC_PARITY");
                    f.assign(true,true);f.enable_indexed({.15f,.22f,.85f});
                    std::puts("[PASS] CLOS224_VM_LEGACY_FRAME; exact legacy slot Dynamic versus Uniform; display parity only");
                    // S221: distinct logical mesh ordinals can share byte-exact
                    // BLAS geometry but must have independent UV/corner streams.
                    RwRasterMeshV1 two_meshes[]={relay_mesh,relay_mesh};
                    request.meshes=two_meshes;request.mesh_count=2;
                    pair[1].mesh_index=1u;f.rows[1].mesh_index=1u;
                    const uint64_t uidB=2u;
                    auto uvB=uv;
                    RwAuthoredUvMeshV1 two_uv[]={uv_mesh,{1u,0u,uidB,uint32_t(f.model.indices.size()),1000.f,uvB.data()}};
                    uv_set.mesh_count=2u;uv_set.meshes=two_uv;
                    instance_mesh_uids[1]=uidB;
                    if(!parity(rebound,capture_rt(true,false,L"CLOS221_two_mesh_same.bmp")))throw std::runtime_error("CLOS221_TWO_MESH_PARITY");
                    {
                        rw_relay_qa::IndexedNormalBank normalBank(f);normalBank.bind(false,true);
                        const auto unrotated=capture_rt(true,false,L"CLOS221_two_mesh_normal.bmp");
                        for(size_t j=0;j<uvB.size();j+=2u){const float u=uvB[j];uvB[j]=-uvB[j+1u];uvB[j+1u]=u;}
                        const auto rotated=capture_rt(true,false,L"CLOS221_two_mesh_rotated_uv.bmp");
                        if(parity(unrotated,rotated))throw std::runtime_error("CLOS221_UV_CONTEXT_NOT_VISIBLE");
                        // Swap mesh ordinals and authored sidecar association,
                        // not instance IDs, owner rows or physical world geometry.
                        pair[0].mesh_index=1u;pair[1].mesh_index=0u;
                        f.rows[0].mesh_index=1u;f.rows[1].mesh_index=0u;
                        two_uv[0].mesh_index=1u;two_uv[1].mesh_index=0u;
                        const auto permuted=capture_rt(true,false,L"CLOS221_mesh_ordinal_permuted.bmp");
                        if(!parity(rotated,permuted))throw std::runtime_error("CLOS221_MESH_ORDINAL_PARITY");
                    }
                    if(rw_gpu_raster_close_v1(session.session))throw std::runtime_error("RELAY_RT_CLOSE");
                    std::puts("[PASS] CLOS221_HIT_BINDINGS_FRAME; two meshes, independent chart, ordinal permutation; visibility/parity not numeric GPU AOV");
                    std::puts("[PASS] CLOS_RT_FRAME");return 0;
                }
                if(!parity(capture_rt(false,false,L"RELAY_RT_baseline.bmp"),baseline)||
                   !parity(capture_rt(true,false,L"RELAY_RT_compiled_baseline.bmp"),baseline))throw std::runtime_error("RELAY_RT_BASELINE_PARITY");
                f.assign(true,false);const auto a=capture_rt(false,false,L"RELAY_RT_A_uniform.bmp");
                if(!parity(a,capture_rt(true,false,L"RELAY_RT_A_direct.bmp"))||parity(a,baseline))throw std::runtime_error("RELAY_RT_DIRECT_OWNER");
                f.assign(false,true);const auto b=capture_rt(false,false,L"RELAY_RT_B_uniform.bmp");
                if(!parity(b,capture_rt(true,false,L"RELAY_RT_B_dynamic.bmp"))||parity(b,baseline)||parity(a,b))throw std::runtime_error("RELAY_RT_DYNAMIC_OWNER");
                f.assign(true,true);const auto both=capture_rt(false,false,L"RELAY_RT_AB_uniform.bmp");
                if(!parity(both,capture_rt(true,false,L"RELAY_RT_AB_compiled.bmp"))||parity(both,a)||parity(both,b))throw std::runtime_error("RELAY_RT_OWNER_PARITY");
                f.enable_indexed({.35f,.35f,.35f});
                if(!parity(both,capture_rt(true,false,L"RELAY_RT_AB_indexed.bmp")))throw std::runtime_error("RELAY_RT_INDEXED_FD_PARITY");
                // Prove the shader consumed an indexed Uniform rather than
                // falling through to the ordinary material value. Same F/D
                // owners, identical sampling, only owner 0 color differs.
                f.enable_indexed({.15f,.22f,.85f});
                const auto indexed_color=capture_rt(true,false,L"RELAY_RT_indexed_uniform.bmp");
                if(parity(indexed_color,both))throw std::runtime_error("RELAY_RT_INDEXED_UNIFORM_NOT_READ");
                f.disable_indexed();const auto original=f.owners[0];
                f.owners[0].base_color_linear[0]=.15f;f.owners[0].base_color_linear[1]=.22f;f.owners[0].base_color_linear[2]=.85f;
                if(!parity(indexed_color,capture_rt(true,false,L"RELAY_RT_indexed_uniform_reference.bmp")))throw std::runtime_error("RELAY_RT_INDEXED_UNIFORM_PARITY");
                f.owners[0]=original;
                // Do not demand disjoint pixel deltas: real secondary paths can
                // carry the changed radiance into other parts of the scene.
                f.owners[1].reserved=2.f;emissions[1]={{1.f,0.f,0.f},1u};f.owners[2].reserved=1.f;
                const auto emitting=capture_rt(false,false,L"RELAY_RT_emission_uniform.bmp");
                if(parity(emitting,both)||!parity(emitting,capture_rt(true,false,L"RELAY_RT_emission_compiled.bmp")))throw std::runtime_error("RELAY_RT_EMISSION_PARITY");
                f.owners[1].reserved=f.owners[2].reserved=0.f;emissions[1]={};f.assign(false,false);
                if(!parity(baseline,capture_rt(true,false,L"RELAY_RT_restored.bmp")))throw std::runtime_error("RELAY_RT_RESTORE");
                auto base=f.regional();base.size=sizeof(RwRasterRegionalV2);base.abi_version=RW_RASTER_REGIONAL_ABI_V2;
                RwRasterRegionalV2 v2{base,emissions};RwRasterDrawInfoV1 rejected{};rejected.size=sizeof(rejected);
                raw.v11.diagnostic_view=158;uv_set.scene_revision=request.scene_revision;
                if(rw_gpu_raster_draw_regional_scene_v2(session.session,&request,&q.base,&rejected,&v2,nullptr,&uv_set,instance_mesh_uids,nullptr,0u)==0)throw std::runtime_error("RELAY_RT_UNSUPPORTED_RECONSTRUCTION");
                raw.v11.diagnostic_view=107;f.spans[0].first_triangle=1;
                if(rw_gpu_raster_draw_regional_scene_v2(session.session,&request,&q.base,&rejected,&v2,nullptr,&uv_set,instance_mesh_uids,nullptr,0u)==0)throw std::runtime_error("RELAY_RT_INVALID_SPAN");
                if(rw_gpu_raster_close_v1(session.session)!=0)throw std::runtime_error("RELAY_RT_CLOSE");
                std::puts("[PASS] RELAY real RAW107 DXR: material owner / direct / Dynamic / emission parity and rejection");return 0;
            }
            auto capture=[&](bool compiled,const wchar_t* name){
                auto regional=f.regional();auto poison=f.owners;
                // Distinct fallback: accepting a missing direct/dynamic owner binding
                // cannot accidentally pass by rendering the expected uniform color.
                for(size_t j=1;j<poison.size();++j){poison[j].base_color_linear[0]=1.f;poison[j].base_color_linear[1]=0.f;poison[j].base_color_linear[2]=1.f;}
                if(compiled)regional.owners=poison.data();
                uv_set.scene_revision=request.scene_revision;
                RwRasterDrawInfoV1 frame{};frame.size=sizeof(frame);
                const auto code=compiled?rw_gpu_raster_draw_regional_compiled_v1(session.session,&request,&beauty,&frame,&regional,&f.packet,&uv_set,instance_mesh_uids,nullptr):
                    rw_gpu_raster_draw_regional_uniform_v1(session.session,&request,&beauty,&frame,&regional);
                if(code!=0||!frame.completed_fence||frame.draw_calls!=f.spans.size()||frame.triangles!=2*f.model.indices.size()/3)
                    throw std::runtime_error(std::string("RELAY_QA_DRAW:")+frame.diagnostic);
                std::vector<uint8_t> pixels(size_t(request.width)*request.height*4);
                if(rw_gpu_raster_debug_readback_v1(session.session,pixels.data(),pixels.size())!=0)throw std::runtime_error("RELAY_QA_READBACK");
                save_bmp(std::filesystem::path(argv[2])/name,pixels,request.width,request.height);
                std::printf("[RELAY] compiled=%d calls=%u triangles=%u checksum=%llu\n",int(compiled),frame.draw_calls,frame.triangles,static_cast<unsigned long long>(checksum(pixels)));
                ++request.scene_revision;return pixels;
            };
            if(shortRun){
                RwRasterDrawInfoV1 first{};first.size=sizeof(first);
                if(rw_gpu_raster_draw_beauty_v1(session.session,&request,&beauty,&first)!=0||!first.completed_fence)
                    throw std::runtime_error(std::string("CLOS_ORDINARY_RASTER_DRAW:")+first.diagnostic);
                ++request.scene_revision;
            }
            const auto baseline=capture(false,L"RELAY_uniform.bmp");
            if(shortRun){
                f.assign(true,true);f.enable_indexed({.35f,.35f,.35f});
                const auto active=capture(true,L"CLOS_Raster_indexed.bmp");
                for(size_t p=0;p<active.size();p+=4)if(active[p]>200&&active[p+1]<20&&active[p+2]>200)
                    throw std::runtime_error("CLOS_RASTER_ACTIVE_DIAGNOSTIC_MAGENTA");
                f.enable_indexed({.15f,.22f,.85f});
                if(active==baseline||active==capture(true,L"CLOS_Raster_rebind.bmp"))throw std::runtime_error("CLOS_RASTER_OWNER_NOT_VISIBLE");
                if(rw_gpu_raster_close_v1(session.session))throw std::runtime_error("RELAY_QA_CLOSE");
                std::puts("[PASS] CLOS_RASTER_FRAME");return 0;
            }
            if(capture(true,L"RELAY_compiled_baseline.bmp")!=baseline)throw std::runtime_error("RELAY_QA_BASELINE");
            f.assign(true,false);const auto a=capture(false,L"RELAY_A_reference.bmp");
            if(capture(true,L"RELAY_A_direct.bmp")!=a)throw std::runtime_error("RELAY_QA_DIRECT_OWNER");
            f.assign(false,true);const auto b=capture(false,L"RELAY_B_reference.bmp");
            if(capture(true,L"RELAY_B_dynamic.bmp")!=b)throw std::runtime_error("RELAY_QA_DYNAMIC_OWNER");
            f.assign(true,true);const auto both=capture(true,L"RELAY_AB_compiled.bmp");
            if(a==baseline||b==baseline||both==a||both==b)throw std::runtime_error("RELAY_QA_VISIBLE_OVERRIDES");
            for(size_t p=0;p<baseline.size();p+=4){
                const bool ca=std::memcmp(a.data()+p,baseline.data()+p,4)!=0,cb=std::memcmp(b.data()+p,baseline.data()+p,4)!=0;
                const auto& expected=ca?a:cb?b:baseline;
                if((ca&&cb)||std::memcmp(both.data()+p,expected.data()+p,4)!=0)throw std::runtime_error("RELAY_QA_OWNER_ISOLATION");
            }
            f.enable_indexed({.35f,.35f,.35f});
            if(capture(true,L"RELAY_indexed_FD.bmp")!=both)throw std::runtime_error("RELAY_QA_INDEXED_FD_PARITY");
            // Fixed base and NormalTS use different actual images. Reversing
            // image order must not affect pixels, and disabling indexed rows
            // must still exercise the legacy per-draw bindings.
            {
                rw_relay_qa::IndexedNormalBank bank(f);
                bank.bind(false,false);const auto normal_reference=capture(true,L"RELAY_normal_legacy.bmp");
                if(normal_reference==both)throw std::runtime_error("RELAY_QA_NORMAL_NOT_READ");
                bank.bind(false,true);if(capture(true,L"RELAY_normal_indexed.bmp")!=normal_reference)throw std::runtime_error("RELAY_QA_NORMAL_INDEXED_PARITY");
                bank.bind(true,true);if(capture(true,L"RELAY_normal_indexed_reorder.bmp")!=normal_reference)throw std::runtime_error("RELAY_QA_INDEXED_IMAGE_REORDER");
                bank.bind(true,false);if(capture(true,L"RELAY_normal_legacy_reorder.bmp")!=normal_reference)throw std::runtime_error("RELAY_QA_LEGACY_IMAGE_REORDER");
            }

            f.enable_indexed({.15f,.22f,.85f});
            const auto indexed_raster=capture(true,L"RELAY_indexed_uniform.bmp");
            if(indexed_raster==both)throw std::runtime_error("RELAY_QA_INDEXED_UNIFORM_NOT_READ");
            f.disable_indexed();const auto saved_owner=f.owners[0];
            f.owners[0].base_color_linear[0]=.15f;f.owners[0].base_color_linear[1]=.22f;f.owners[0].base_color_linear[2]=.85f;
            if(capture(false,L"RELAY_indexed_uniform_reference.bmp")!=indexed_raster)throw std::runtime_error("RELAY_QA_INDEXED_UNIFORM_PARITY");
            f.owners[0]=saved_owner;
            f.assign(false,false);if(capture(true,L"RELAY_restored.bmp")!=baseline)throw std::runtime_error("RELAY_QA_RESTORE");
            // V2 exact resident packet, including explicit vs inherited emission.
            f.assign(true,true);auto owner_rows=f.owners;
            RwRasterEmissionColorV1 emissions[3]{};owner_rows[1].reserved=2.f;emissions[1]={{1.f,0.f,0.f},1u};
            owner_rows[2].reserved=1.f; // inherited evaluated base, not fallback RGB
            auto capture_v2=[&](bool compiled,const wchar_t* name){
                auto base=f.regional();auto poison=owner_rows;
                if(compiled)for(size_t j=1;j<poison.size();++j){poison[j].base_color_linear[0]=1.f;poison[j].base_color_linear[1]=0.f;poison[j].base_color_linear[2]=1.f;}
                base.size=sizeof(RwRasterRegionalV2);base.abi_version=RW_RASTER_REGIONAL_ABI_V2;base.owners=poison.data();
                RwRasterRegionalV2 v2{base,emissions};uv_set.scene_revision=request.scene_revision;
                RwRasterDrawInfoV1 frame{};frame.size=sizeof(frame);
                const auto code=rw_gpu_raster_draw_regional_scene_v2(session.session,&request,&beauty,&frame,&v2,compiled?&f.packet:nullptr,&uv_set,instance_mesh_uids,nullptr,compiled?12345u:0u);
                if(code!=0||!frame.completed_fence||frame.draw_calls!=f.spans.size())throw std::runtime_error(std::string("RELAY_V2_DRAW:")+frame.diagnostic);
                std::vector<uint8_t> pixels(size_t(request.width)*request.height*4);
                if(rw_gpu_raster_debug_readback_v1(session.session,pixels.data(),pixels.size())!=0)throw std::runtime_error("RELAY_V2_READBACK");
                save_bmp(std::filesystem::path(argv[2])/name,pixels,request.width,request.height);++request.scene_revision;return pixels;
            };
            const auto emitting=capture_v2(false,L"RELAY_emission_uniform.bmp");
            if(emitting==both||capture_v2(true,L"RELAY_emission_compiled.bmp")!=emitting||capture_v2(true,L"RELAY_emission_resident.bmp")!=emitting)throw std::runtime_error("RELAY_V2_EMISSION_PARITY");
            owner_rows[1].reserved=owner_rows[2].reserved=0.f;
            if(capture_v2(true,L"RELAY_emission_restored.bmp")!=both)throw std::runtime_error("RELAY_V2_RESTORE");
            f.assign(false,false);
            auto regional=f.regional();auto bad=f.packet;bad.instance_count=2;
            RwRasterDrawInfoV1 rejected{};rejected.size=sizeof(rejected);uv_set.scene_revision=request.scene_revision;
            if(rw_gpu_raster_draw_regional_compiled_v1(session.session,&request,&beauty,&rejected,&regional,&bad,&uv_set,instance_mesh_uids,nullptr)==0)
                throw std::runtime_error("RELAY_QA_BAD_OWNER_COUNT");
            f.spans[0].first_triangle=1;
            if(rw_gpu_raster_draw_regional_compiled_v1(session.session,&request,&beauty,&rejected,&regional,&f.packet,&uv_set,instance_mesh_uids,nullptr)==0)
                throw std::runtime_error("RELAY_QA_BAD_RANGE");
            if(rw_gpu_raster_close_v1(session.session)!=0)throw std::runtime_error("RELAY_QA_CLOSE");
            std::puts("[PASS] RELAY real raster: direct map / Dynamic owner parity, isolation, restore and invalid admission");return 0;
        }
        // C2B0: real BLAS/TLAS preparation on the RASTER device and QUEUE.
        // DXR is optional; unsupported adapters continue all raster tests.
        RwRasterUnifiedRtInfoV1 rt_probe{};rt_probe.size=sizeof(rt_probe);
        const int32_t rt_status=rw_gpu_raster_unified_rt_probe_v1(session.session,&rt_probe);
        if(rt_status!=0&&rt_status!=1)
            throw std::runtime_error("RW08_C2B0_RT_PROBE_FAILED");
        if(!rt_probe.same_device_queue)
            throw std::runtime_error("RW08_C2B0_RT_RUNTIME_OWNERSHIP_INVALID");
        if(rt_status==0){
            RwRasterUnifiedRtInfoV1 prepared{};prepared.size=sizeof(prepared);
            if(rw_gpu_raster_unified_rt_prepare_v1(session.session,&request,&prepared)!=0||
               prepared.completed_fence==0||prepared.prepared_blas_count!=1||
               prepared.prepared_instance_count!=1||prepared.scene_revision!=1||
               prepared.adapter_luid!=rt_probe.adapter_luid)
                throw std::runtime_error(std::string("RW08_C2B0_SAME_QUEUE_RTAS_BUILD_FAILED:")+
                    prepared.diagnostic);
            // C2B1: replace prepared RTAS with a cube moved 100 world units
            // OUTSIDE the viewport camera. Screen-space reflection cannot find
            // this object, but DXR traversal over the full-scene TLAS must.
            RwRasterInstanceV1 offscreen=instance;
            offscreen.model_column_major[12]=100.f;
            RwRasterDrawRequestV1 rt_scene=request;
            rt_scene.instances=&offscreen;
            rt_scene.scene_revision=2;
            RwRasterUnifiedRtInfoV1 offscreen_info{};offscreen_info.size=sizeof(offscreen_info);
            if(rw_gpu_raster_unified_rt_prepare_v1(session.session,&rt_scene,&offscreen_info)!=0||
               offscreen_info.scene_revision!=2||offscreen_info.completed_fence<=prepared.completed_fence)
                throw std::runtime_error("RW08_C2B1_OFFSCREEN_RTAS_PREPARE_FAILED");
            // C2B1B: changing only world transform MUST retain the BLAS and
            // update TLAS; a new revision with identical input is a zero-GPU no-op.
            RwRasterUnifiedRtCacheStatsV1 moved_stats{};moved_stats.size=sizeof(moved_stats);
            if(rw_gpu_raster_unified_rt_cache_stats_v1(session.session,&moved_stats)!=0||
               moved_stats.blas_built!=0||moved_stats.blas_reused!=1||
               moved_stats.tlas_action!=2||moved_stats.scene_revision!=2)
                throw std::runtime_error(std::string("RW08_C2B1B_TRANSFORM_ONLY_BLAS_REUSE_FAILED:")+
                    moved_stats.diagnostic);
            RwRasterUnifiedRayRequestV1 ray{};
            ray.size=sizeof(ray);ray.abi_version=RW_RASTER_UNIFIED_RAY_ABI_V1;
            ray.scene_revision=offscreen_info.scene_revision;
            ray.origin_xyz[0]=100.f;ray.origin_xyz[1]=0.f;ray.origin_xyz[2]=3.f;
            ray.direction_xyz[0]=0.f;ray.direction_xyz[1]=0.f;ray.direction_xyz[2]=-1.f;
            ray.t_min=0.01f;ray.t_max=10.f;
            RwRasterUnifiedRayResultV1 hit{};hit.size=sizeof(hit);
            const auto trace_status=rw_gpu_raster_unified_rt_trace_v1(session.session,&ray,&hit);
            if(trace_status==0){
                if(hit.hit!=1||hit.instance_id!=0||hit.primitive_id>=12||
                   !std::isfinite(hit.distance)||std::abs(hit.distance-2.f)>0.002f||
                   hit.completed_fence<=prepared.completed_fence)
                    throw std::runtime_error(std::string("RW08_C2B1_RAY_HIT_INVALID:")+hit.diagnostic);
                // A ray pointing away must miss; a stale revision must fail.
                ray.direction_xyz[2]=1.f;
                RwRasterUnifiedRayResultV1 miss{};miss.size=sizeof(miss);
                if(rw_gpu_raster_unified_rt_trace_v1(session.session,&ray,&miss)!=0||
                   miss.hit!=0||miss.instance_id!=0xffffffffu)
                    throw std::runtime_error("RW08_C2B1_RAY_MISS_FAILED");
                ray.scene_revision++;
                RwRasterUnifiedRayResultV1 stale{};stale.size=sizeof(stale);
                if(rw_gpu_raster_unified_rt_trace_v1(session.session,&ray,&stale)>=0)
                    throw std::runtime_error("RW08_C2B1_STALE_SCENE_ACCEPTED");
                std::printf("[PASS] RW08_C2B1_UNIFIED_DXR_RAY_QUERY; hitInstance=%u primitive=%u distance=%.4f fence=%llu sameDeviceQueue=1\n",
                    hit.instance_id,hit.primitive_id,hit.distance,
                    static_cast<unsigned long long>(hit.completed_fence));
            }else if(trace_status==1){
                std::puts("[SKIP] RW08_C2B1_UNIFIED_DXR_RAY_QUERY; RayQuery requires DXR Tier 1.1 + Shader Model 6.5");
            }else{
                throw std::runtime_error(std::string("RW08_C2B1_RAY_QUERY_FAILED:")+hit.diagnostic);
            }
            // Revision 3 changes no geometry or instance; it must not submit GPU
            // commands, rebuild any BLAS or refit the unchanged TLAS.
            RwRasterDrawRequestV1 unchanged_scene=rt_scene;
            unchanged_scene.scene_revision=3;
            RwRasterUnifiedRtCacheStatsV1 before_noop{};before_noop.size=sizeof(before_noop);
            if(rw_gpu_raster_unified_rt_cache_stats_v1(session.session,&before_noop)!=0)
                throw std::runtime_error("RW08_C2B1B_CACHE_METRICS_FAILED");
            RwRasterUnifiedRtInfoV1 unchanged_info{};unchanged_info.size=sizeof(unchanged_info);
            if(rw_gpu_raster_unified_rt_prepare_v1(session.session,&unchanged_scene,&unchanged_info)!=0||
               unchanged_info.completed_fence!=before_noop.completed_fence||unchanged_info.scene_revision!=3)
                throw std::runtime_error("RW08_C2B1B_NOOP_FENCE_CHANGED");
            RwRasterUnifiedRtCacheStatsV1 unchanged_stats{};unchanged_stats.size=sizeof(unchanged_stats);
            if(rw_gpu_raster_unified_rt_cache_stats_v1(session.session,&unchanged_stats)!=0||
               unchanged_stats.blas_reused!=1||unchanged_stats.blas_built!=0||
               unchanged_stats.tlas_action!=0)
                throw std::runtime_error("RW08_C2B1B_IDENTICAL_SCENE_NOT_NOOP");
            // An actual vertex change must rebuild the BLAS (and full TLAS).
            float edited_positions[sizeof(vertices)/sizeof(float)];
            std::copy(std::begin(vertices),std::end(vertices),edited_positions);
            edited_positions[2]+=0.25f;
            RwRasterMeshV1 edited_mesh{edited_positions,8,indices,36};
            RwRasterDrawRequestV1 edited_scene=unchanged_scene;
            edited_scene.meshes=&edited_mesh;edited_scene.scene_revision=4;
            RwRasterUnifiedRtInfoV1 edited_info{};edited_info.size=sizeof(edited_info);
            if(rw_gpu_raster_unified_rt_prepare_v1(session.session,&edited_scene,&edited_info)!=0||
               edited_info.completed_fence<=unchanged_info.completed_fence)
                throw std::runtime_error("RW08_C2B1B_EDITED_GEOMETRY_BUILD_FAILED");
            RwRasterUnifiedRtCacheStatsV1 edited_stats{};edited_stats.size=sizeof(edited_stats);
            if(rw_gpu_raster_unified_rt_cache_stats_v1(session.session,&edited_stats)!=0||
               edited_stats.blas_reused!=0||edited_stats.blas_built!=1||
               edited_stats.tlas_action!=1)
                throw std::runtime_error("RW08_C2B1B_EDITED_GEOMETRY_NOT_REBUILT");
            std::printf("[PASS] RW08_C2B1B_PERSISTENT_BLAS_CACHE; transform_reused=%u tlas_refit=%u noop_fence=%llu edited_built=%u sameDeviceQueue=1\n",
                moved_stats.blas_reused,moved_stats.tlas_action,
                static_cast<unsigned long long>(unchanged_info.completed_fence),edited_stats.blas_built);
            std::printf("[PASS] RW08_C2B0_UNIFIED_D3D12_RTAS; tier=%u blas=%u instances=%u fence=%llu bytes=%llu sameDeviceQueue=1\n",
                prepared.dxr_tier,prepared.prepared_blas_count,prepared.prepared_instance_count,
                static_cast<unsigned long long>(prepared.completed_fence),
                static_cast<unsigned long long>(prepared.allocated_bytes));
        }else{
            std::puts("[SKIP] RW08_C2B0_UNIFIED_D3D12_RTAS; current raster adapter lacks DXR");
        }
        const char* names[]={"solid","wire","depth","solid_wire"};
        std::array<uint64_t,4> hashes{};
        for(uint32_t mode=RW_RASTER_MODE_SOLID;mode<=RW_RASTER_MODE_SOLID_TRIANGLE_WIRE;++mode){
            request.mode=mode;
            RwRasterDrawInfoV1 info{};info.size=sizeof(info);
            if(rw_gpu_raster_draw_v1(session.session,&request,&info)!=0){
                std::fprintf(stderr,"[FAIL] RW08_RASTER_DRAW_%s %s\n",names[mode-1],info.diagnostic);
                rw_gpu_raster_close_v1(session.session);return 5;
            }
            const uint32_t passes=mode==RW_RASTER_MODE_SOLID_TRIANGLE_WIRE?2u:1u;
            if(info.draw_calls!=passes||info.triangles!=12*passes||info.completed_fence==0){
                std::fprintf(stderr,"[FAIL] RW08_RASTER_DRAW_COUNT\n");return 6;
            }
            std::vector<uint8_t> rgba(size_t(request.width)*request.height*4);
            if(rw_gpu_raster_debug_readback_v1(session.session,rgba.data(),rgba.size())!=0){
                std::fprintf(stderr,"[FAIL] RW08_RASTER_DEBUG_READBACK_%s\n",names[mode-1]);return 7;
            }
            const auto first=rgba[0];
            size_t changed=0;
            for(size_t i=0;i<rgba.size();i+=4)
                if(rgba[i]!=first||rgba[i+1]!=rgba[1]||rgba[i+2]!=rgba[2])++changed;
            if(changed<1000){
                std::fprintf(stderr,"[FAIL] RW08_RASTER_EMPTY_IMAGE_%s pixels=%zu\n",names[mode-1],changed);
                return 8;
            }
            hashes[mode-1]=checksum(rgba);
            const std::filesystem::path output=std::filesystem::path(argv[2]) /
                (std::string("rw08_i2_")+names[mode-1]+".ppm");
            std::ofstream file(output,std::ios::binary);
            if(!file){std::fprintf(stderr,"[FAIL] RW08_RASTER_OUTPUT_UNWRITABLE\n");return 9;}
            file<<"P6\n"<<request.width<<" "<<request.height<<"\n255\n";
            for(size_t i=0;i<rgba.size();i+=4)file.write(reinterpret_cast<const char*>(&rgba[i]),3);
            if(!file){std::fprintf(stderr,"[FAIL] RW08_RASTER_PPM_WRITE_FAILED\n");return 9;}
            file.close();
            const auto bmp=std::filesystem::path(argv[2]) /
                (std::string("rw08_i2_")+names[mode-1]+".bmp");
            save_bmp(bmp,rgba,request.width,request.height);
            std::printf("[PASS] RW08_RASTER_%s; hardwareD3D12=1; w=%u; h=%u; triangles=%u; fence=%llu; changed=%zu; checksum=%llu\n",
                        names[mode-1],info.width,info.height,info.triangles,
                        static_cast<unsigned long long>(info.completed_fence),changed,
                        static_cast<unsigned long long>(hashes[mode-1]));
        }
        // VS3: independent GPU pixel proof for OFF/AA/SSAO/contact and rollback.
        // This QA-only RGBA readback is separate from the main DComp viewport.
        request.mode=RW_RASTER_MODE_SOLID;
        // Two overlapping solids ensure an actual inter-object depth
        // discontinuity for the screen-space occlusion/shadow tests.
        RwRasterInstanceV1 effect_instances[2]{instance,instance};
        effect_instances[1].model_column_major[12]=0.65f;
        effect_instances[1].model_column_major[13]=-0.35f;
        effect_instances[1].model_column_major[14]=-0.65f;
        request.instances=effect_instances;request.instance_count=2;
        const auto effect_frame=[&](uint32_t flags)->std::vector<uint8_t>{
            if(rw_gpu_raster_set_effects_v1(session.session,request.mode,flags,.95f,12.f,.95f)!=0)
                throw std::runtime_error("RW08_VS3_EFFECT_SET_FAILED");
            RwRasterDrawInfoV1 info{};info.size=sizeof(info);
            if(rw_gpu_raster_draw_v1(session.session,&request,&info)!=0)
                throw std::runtime_error(std::string("RW08_VS3_EFFECT_DRAW:")+info.diagnostic);
            std::vector<uint8_t> pixels(size_t(request.width)*request.height*4);
            if(rw_gpu_raster_debug_readback_v1(session.session,pixels.data(),pixels.size())!=0)
                throw std::runtime_error("RW08_VS3_EFFECT_READBACK_FAILED");
            return pixels;
        };
        const auto off=effect_frame(0);
        const auto aa=effect_frame(RW_RASTER_EFFECT_FXAA);
        const auto ao=effect_frame(RW_RASTER_EFFECT_SSAO);
        // Contact is withheld until geometric shadow maps are available.
        const auto restored=effect_frame(0);
        if(off!=restored||off==aa||off==ao)
            throw std::runtime_error("RW08_VS3_GPU_PIXEL_EFFECT_NOT_DISTINCT_OR_RESTORED");
        struct Difference{size_t pixels=0;uint64_t total=0;int max_channel=0;};
        const auto compare=[&](const std::vector<uint8_t>& effect){
            Difference diff;
            for(size_t i=0;i<off.size();i+=4){
                int maximum=0;
                for(int channel=0;channel<3;++channel){
                    const int change=std::abs(int(off[i+channel])-int(effect[i+channel]));
                    maximum=std::max(maximum,change);diff.total+=uint64_t(change);
                }
                if(maximum>=3)++diff.pixels;
                diff.max_channel=std::max(diff.max_channel,maximum);
            }
            return diff;
        };
        const Difference aa_diff=compare(aa),ao_diff=compare(ao);
        // A changed checksum alone did not prove an artist-observable effect.
        // Require multiple pixels with a meaningful RGB8 amplitude.
        if(aa_diff.pixels<24||ao_diff.pixels<24||
           aa_diff.max_channel<3||ao_diff.max_channel<3)
            throw std::runtime_error("RW08_VS3_EFFECT_VISIBILITY_BELOW_PIXEL_THRESHOLD");
        for(const auto& frame:std::array<std::pair<const wchar_t*,const std::vector<uint8_t>*>,3>{
            std::pair{L"rw08_vs3_off.bmp",&off},
            std::pair{L"rw08_vs3_aa.bmp",&aa},
            std::pair{L"rw08_vs3_ao.bmp",&ao}})
            save_bmp(std::filesystem::path(argv[2])/frame.first,*frame.second,request.width,request.height);
        // Diagnostic only. Amplified absolute RGB differences are easier to
        // inspect than subtle full-resolution AA/AO changes, and NEVER enter
        // the production zero-readback viewport.
        const auto diff_bmp=[&](const wchar_t* name,const std::vector<uint8_t>& effect){
            std::vector<uint8_t> visual(off.size(),255u);
            for(size_t i=0;i<off.size();i+=4){
                for(int c=0;c<3;++c){
                    const int delta=std::abs(int(off[i+c])-int(effect[i+c]));
                    visual[i+c]=uint8_t(std::min(255,delta*8));
                }
            }
            save_bmp(std::filesystem::path(argv[2])/name,visual,request.width,request.height);
        };
        diff_bmp(L"rw08_vs3_aa_diff.bmp",aa);
        diff_bmp(L"rw08_vs3_ao_diff.bmp",ao);
        if(rw_gpu_raster_set_effects_v1(session.session,RW_RASTER_MODE_HIDDEN_LINE,
            RW_RASTER_EFFECT_FXAA,.5f,8.f,.5f)==0)
            throw std::runtime_error("RW08_VS3_UNSUPPORTED_HIDDEN_LINE_ACCEPTED");
        std::printf("[PASS] RW08_VS3_MSAA4_WORLD_AO_GPU_PIXEL_ROLLBACK; aaPixels=%zu aaMax=%d aoPixels=%zu aoMax=%d\n",
            aa_diff.pixels,aa_diff.max_channel,ao_diff.pixels,ao_diff.max_channel);
        request.instances=&instance;request.instance_count=1;
        // II3-B1: same offscreen D3D12 surface, one opaque/depth-only pass,
        // then the topology overlay. A solid or depth-only frame by itself is
        // NOT a complete proof of Crease Edges / Hidden Line.
        constexpr uint32_t box_edges[][2]={{0,1},{1,2},{2,3},{3,0},
          {4,5},{5,6},{6,7},{7,4},{0,4},{1,5},{2,6},{3,7}};
        std::array<RwRasterOverlayStrokeV1,12> feature_strokes{};
        std::array<uint64_t,2> feature_hashes{};
        for(uint32_t mode=RW_RASTER_MODE_SOLID_CREASE_EDGES;
            mode<=RW_RASTER_MODE_HIDDEN_LINE;++mode){
            request.mode=mode;
            RwRasterDrawInfoV1 info{};info.size=sizeof(info);
            if(rw_gpu_raster_draw_v1(session.session,&request,&info)!=0||
               info.draw_calls!=1||info.triangles!=12||info.completed_fence==0){
                std::fprintf(stderr,"[FAIL] RW08_II3B_DEPTH_SCENE_DRAW_%u %s\n",mode,info.diagnostic);
                return 11;
            }
            for(size_t k=0;k<feature_strokes.size();++k){
                auto& stroke=feature_strokes[k];
                stroke.semantic_id=0xB1000000ULL+k;
                for(uint32_t axis=0;axis<3;++axis){
                    stroke.start_xyz[axis]=vertices[box_edges[k][0]*3+axis];
                    stroke.end_xyz[axis]=vertices[box_edges[k][1]*3+axis];
                }
                const float c=mode==RW_RASTER_MODE_HIDDEN_LINE?0.95f:0.05f;
                stroke.rgba[0]=c;stroke.rgba[1]=c;stroke.rgba[2]=c;
                stroke.rgba[3]=1.0f;stroke.width_px=2.0f;
                stroke.kind=RW_OVERLAY_KIND_TOPOLOGY;stroke.flags=0; // depth tested
            }
            RwRasterOverlayRequestV1 overlay{};
            overlay.size=sizeof(overlay);overlay.abi_version=RW_RASTER_OVERLAY_ABI_V1;
            overlay.stroke_count=static_cast<uint32_t>(feature_strokes.size());
            overlay.strokes=feature_strokes.data();
            overlay.scene_revision=request.scene_revision;overlay.overlay_revision=mode;
            std::copy(std::begin(request.view_projection_column_major),
                      std::end(request.view_projection_column_major),overlay.view_projection_column_major);
            if(rw_gpu_raster_overlay_v1(session.session,&overlay)!=0){
                std::fprintf(stderr,"[FAIL] RW08_II3B_GPU_FEATURE_OVERLAY_%u\n",mode);return 12;
            }
            std::vector<uint8_t> rgba(size_t(request.width)*request.height*4);
            if(rw_gpu_raster_debug_readback_v1(session.session,rgba.data(),rgba.size())!=0){
                std::fprintf(stderr,"[FAIL] RW08_II3B_READBACK_%u\n",mode);return 13;
            }
            const char* name=mode==RW_RASTER_MODE_HIDDEN_LINE?"hidden_line":"solid_feature";
            const auto output=std::filesystem::path(argv[2])/(std::string("rw08_ii3b_")+name+".bmp");
            save_bmp(output,rgba,request.width,request.height);
            feature_hashes[mode-RW_RASTER_MODE_SOLID_CREASE_EDGES]=checksum(rgba);
            std::printf("[PASS] RW08_II3B_%s; depth-tested topology; edges=12; checksum=%llu\n",
                name,static_cast<unsigned long long>(feature_hashes[mode-RW_RASTER_MODE_SOLID_CREASE_EDGES]));
        }
        if(feature_hashes[0]==feature_hashes[1]||feature_hashes[0]==hashes[0]||
           feature_hashes[1]==hashes[0]||feature_hashes[1]==hashes[2]){
            std::fprintf(stderr,"[FAIL] RW08_II3B_MODES_NOT_DISTINCT\n");return 14;
        }
        if(hashes[0]==hashes[1]||hashes[0]==hashes[2]||hashes[1]==hashes[2]||
           hashes[3]==hashes[0]||hashes[3]==hashes[1]||hashes[3]==hashes[2]){
            std::fprintf(stderr,"[FAIL] RW08_RASTER_MODES_NOT_DISTINCT\n");return 10;
        }
        // II3-B2C: real hardware X-Ray/Ghost/Clay shaders, no WebGL fallback.
        // Verify three distinct GPU outputs and retained one-draw-per-instance
        // counts. X-Ray additionally uses the existing ALWAYS overlay path.
        std::array<uint64_t,3> working_hashes{};
        const char* working_names[]={"xray","ghost","clay"};
        for(uint32_t mode=RW_RASTER_MODE_XRAY;mode<=RW_RASTER_MODE_CLAY;++mode){
            request.mode=mode;
            RwRasterDrawInfoV1 info{};info.size=sizeof(info);
            if(rw_gpu_raster_draw_v1(session.session,&request,&info)!=0||
               info.draw_calls!=1||info.triangles!=12||info.completed_fence==0){
                std::fprintf(stderr,"[FAIL] RW08_II3B2C_DRAW_%u %s\n",mode,info.diagnostic);
                return 15;
            }
            if(mode==RW_RASTER_MODE_XRAY){
                for(auto& stroke:feature_strokes){
                    stroke.rgba[0]=0.45f;stroke.rgba[1]=0.78f;
                    stroke.rgba[2]=0.96f;stroke.rgba[3]=0.82f;
                    stroke.flags=RW_OVERLAY_ALWAYS_VISIBLE;
                }
                RwRasterOverlayRequestV1 overlay{};
                overlay.size=sizeof(overlay);overlay.abi_version=RW_RASTER_OVERLAY_ABI_V1;
                overlay.stroke_count=static_cast<uint32_t>(feature_strokes.size());
                overlay.strokes=feature_strokes.data();
                overlay.scene_revision=request.scene_revision;overlay.overlay_revision=mode;
                std::copy(std::begin(request.view_projection_column_major),
                          std::end(request.view_projection_column_major),overlay.view_projection_column_major);
                if(rw_gpu_raster_overlay_v1(session.session,&overlay)!=0){
                    std::fprintf(stderr,"[FAIL] RW08_II3B2C_XRAY_OVERLAY\n");return 16;
                }
            }
            std::vector<uint8_t> rgba(size_t(request.width)*request.height*4);
            if(rw_gpu_raster_debug_readback_v1(session.session,rgba.data(),rgba.size())!=0){
                std::fprintf(stderr,"[FAIL] RW08_II3B2C_READBACK_%u\n",mode);return 17;
            }
            const auto hash=checksum(rgba);
            working_hashes[mode-RW_RASTER_MODE_XRAY]=hash;
            const auto output=std::filesystem::path(argv[2])/
                (std::string("rw08_ii3b2c_")+working_names[mode-RW_RASTER_MODE_XRAY]+".bmp");
            save_bmp(output,rgba,request.width,request.height);
            std::printf("[PASS] RW08_II3B2C_%s; hardwareD3D12=1; checksum=%llu\n",
                working_names[mode-RW_RASTER_MODE_XRAY],
                static_cast<unsigned long long>(hash));
        }
        if(working_hashes[0]==working_hashes[1]||
           working_hashes[0]==working_hashes[2]||
           working_hashes[1]==working_hashes[2]||
           working_hashes[2]==hashes[0]){
            std::fprintf(stderr,"[FAIL] RW08_II3B2C_MODES_NOT_DISTINCT\n");return 18;
        }
        // II4-M1 real hardware acceptance: additive Beauty entry point, two
        // distinct materials + light rigs MUST alter D3D12 output. V1 refuses
        // Beauty so a wrong library cannot silently paint ordinary Solid.
        request.mode=RW_RASTER_MODE_BEAUTY;
        RwRasterDrawInfoV1 legacy_beauty{};legacy_beauty.size=sizeof(legacy_beauty);
        if(rw_gpu_raster_draw_v1(session.session,&request,&legacy_beauty)==0){
            std::fprintf(stderr,"[FAIL] RW08_II4_BEAUTY_V1_NOT_REJECTED\n");return 19;
        }
        RwRasterBeautyMaterialV1 mat{};
        mat.base_color_linear[0]=0.68f;mat.base_color_linear[1]=0.08f;
        mat.base_color_linear[2]=0.035f;mat.metallic=0.0f;
        mat.roughness=0.82f;mat.clearcoat=0.0f;mat.opacity=1.0f;
        RwRasterBeautyRequestV1 beauty{};beauty.size=sizeof(beauty);
        beauty.abi_version=RW_RASTER_BEAUTY_ABI_V1;beauty.material_count=1;
        beauty.materials=&mat;beauty.camera_position_xyz[0]=4.0f;
        beauty.camera_position_xyz[1]=-6.0f;beauty.camera_position_xyz[2]=4.0f;
        beauty.exposure=1.0f;beauty.ambient=0.38f;beauty.environment=0.9f;
        beauty.key=2.2f;beauty.fill=0.95f;beauty.rim=1.35f;
        std::array<uint64_t,3> beauty_hashes{};
        for(size_t step=0;step<beauty_hashes.size();++step){
            if(step==1){mat.base_color_linear[0]=0.07f;
                mat.base_color_linear[1]=0.19f;mat.base_color_linear[2]=0.64f;
                mat.metallic=1.0f;mat.roughness=0.12f;mat.clearcoat=0.35f;}
            if(step==2){beauty.lighting_mode=1;beauty.exposure=2.0f;
                beauty.ambient=0.15f;beauty.environment=0.20f;
                beauty.key=3.1f;beauty.fill=0.3f;beauty.rim=2.3f;}
            RwRasterDrawInfoV1 frame{};frame.size=sizeof(frame);
            if(rw_gpu_raster_draw_beauty_v1(session.session,&request,&beauty,&frame)!=0||
                frame.draw_calls!=1||frame.triangles!=12||frame.completed_fence==0){
                std::fprintf(stderr,"[FAIL] RW08_II4_BEAUTY_DRAW_%zu %s\n",step,frame.diagnostic);
                return 20;
            }
            std::vector<uint8_t> rgba(size_t(request.width)*request.height*4);
            if(rw_gpu_raster_debug_readback_v1(session.session,rgba.data(),rgba.size())!=0){
                std::fprintf(stderr,"[FAIL] RW08_II4_BEAUTY_READBACK_%zu\n",step);return 21;
            }
            beauty_hashes[step]=checksum(rgba);
            const auto output=std::filesystem::path(argv[2]) /
                ("rw08_ii4_beauty_step_"+std::to_string(step)+".bmp");
            save_bmp(output,rgba,request.width,request.height);
            std::printf("[PASS] RW08_II4_BEAUTY_STEP_%zu; checksum=%llu; drawCalls=1\n",
                step,static_cast<unsigned long long>(beauty_hashes[step]));
        }
        if(beauty_hashes[0]==beauty_hashes[1]||beauty_hashes[1]==beauty_hashes[2]||
           beauty_hashes[0]==beauty_hashes[2]||beauty_hashes[0]==hashes[0]){
            std::fprintf(stderr,"[FAIL] RW08_II4_BEAUTY_MATERIAL_LIGHTING_NOT_DISTINCT\n");return 22;
        }
        // II4-VS1: Solid/4/5 must consume the SAME PBR material as Beauty.
        // 4 adds the inexpensive depth-tested triangle overlay; 5's semantic
        // crease overlay is attached by the host, not this pure raster smoke.
        const uint32_t material_modes[]={RW_RASTER_MODE_SOLID,
            RW_RASTER_MODE_SOLID_TRIANGLE_WIRE,RW_RASTER_MODE_SOLID_CREASE_EDGES};
        std::array<uint64_t,3> material_hashes{};
        for(size_t k=0;k<3;++k){
            request.mode=material_modes[k];
            RwRasterDrawInfoV1 frame{};frame.size=sizeof(frame);
            const uint32_t expected_draws=k==1?2u:1u;
            if(rw_gpu_raster_draw_material_v1(session.session,&request,&beauty,&frame)!=0||
               frame.draw_calls!=expected_draws||frame.triangles!=12*expected_draws){
                std::fprintf(stderr,"[FAIL] RW08_VS1_MATERIAL_MODE_%zu %s\n",k,frame.diagnostic);
                return 24;
            }
            std::vector<uint8_t> pixels(size_t(request.width)*request.height*4);
            if(rw_gpu_raster_debug_readback_v1(session.session,pixels.data(),pixels.size())!=0){
                std::fprintf(stderr,"[FAIL] RW08_VS1_MATERIAL_READBACK_%zu\n",k);return 25;
            }
            material_hashes[k]=checksum(pixels);
            save_bmp(std::filesystem::path(argv[2])/
              ("rw08_ii4_vs1_material_"+std::to_string(k)+".bmp"),pixels,request.width,request.height);
            if(material_hashes[k]==hashes[0]){
                std::fprintf(stderr,"[FAIL] RW08_VS1_MATERIAL_SAME_AS_LEGACY_SOLID_%zu\n",k);
                return 26;
            }
        }
        if(material_hashes[0]==material_hashes[1]){
            std::fprintf(stderr,"[FAIL] RW08_VS1_TRIANGLE_WIRE_OVERLAY_INVISIBLE\n");return 27;
        }
        // VS3-B: real geometric Key shadow map. One elevated cube casts on
        // a separate floor mesh; comparison uses meaningful RGB8 pixels, not hashes alone.
        constexpr float floor_vertices[]={
             -3,-3,-1.5f,  3,-3,-1.5f,  3,3,-1.5f,  -3,3,-1.5f};
        constexpr uint32_t floor_indices[]={0,1,2,0,2,3};
        const RwRasterMeshV1 shadow_meshes[]={mesh,{floor_vertices,4,floor_indices,6}};
        RwRasterInstanceV1 shadow_instances[2]={instance,instance};
        shadow_instances[1].mesh_index=1;
        RwRasterBeautyMaterialV1 shadow_mats[2]={mat,mat};
        shadow_mats[0].base_color_linear[0]=.5f;
        shadow_mats[0].base_color_linear[1]=.27f;
        shadow_mats[0].base_color_linear[2]=.12f;
        shadow_mats[0].metallic=0.f;shadow_mats[0].roughness=.85f;
        shadow_mats[1].base_color_linear[0]=.72f;
        shadow_mats[1].base_color_linear[1]=.72f;
        shadow_mats[1].base_color_linear[2]=.72f;
        shadow_mats[1].metallic=0.f;shadow_mats[1].roughness=.95f;
        request.mode=RW_RASTER_MODE_BEAUTY;
        request.mesh_count=2;request.instance_count=2;
        request.meshes=shadow_meshes;request.instances=shadow_instances;
        beauty.materials=shadow_mats;beauty.material_count=2;
        beauty.lighting_mode=1;beauty.exposure=1.0f;beauty.ambient=.12f;
        beauty.key=3.f;beauty.fill=.15f;beauty.rim=.1f;beauty.environment=0.0f;
        const auto shadow_frame=[&](uint32_t enabled){
            if(rw_gpu_raster_set_shadows_v1(session.session,request.mode,enabled,.95f)!=0)
                throw std::runtime_error("RW08_VS3B_SHADOW_SET_FAILED");
            RwRasterDrawInfoV1 info{};info.size=sizeof(info);
            if(rw_gpu_raster_draw_beauty_v1(session.session,&request,&beauty,&info)!=0 ||
               info.draw_calls!=2)
                throw std::runtime_error(std::string("RW08_VS3B_SHADOW_DRAW:")+info.diagnostic);
            std::vector<uint8_t> rgba(size_t(request.width)*request.height*4);
            if(rw_gpu_raster_debug_readback_v1(session.session,rgba.data(),rgba.size())!=0)
                throw std::runtime_error("RW08_VS3B_SHADOW_READBACK_FAILED");
            return rgba;
        };
        const auto shadow_off=shadow_frame(0);
        const auto shadow_on=shadow_frame(1);
        const auto shadow_reset=shadow_frame(0);
        if(shadow_off!=shadow_reset)
            throw std::runtime_error("RW08_VS3B_SHADOW_OFF_RESTORE_MISMATCH");
        size_t shadow_changed=0;int shadow_max=0;
        for(size_t i=0;i<shadow_off.size();i+=4){
            int diff=0;
            for(int c=0;c<3;++c)diff=std::max(diff,
                std::abs(int(shadow_off[i+c])-int(shadow_on[i+c])));
            if(diff>=5)++shadow_changed;
            shadow_max=std::max(shadow_max,diff);
        }
        if(shadow_changed<100||shadow_max<12)
            throw std::runtime_error("RW08_VS3B_GEOMETRIC_SHADOW_VISIBILITY_BELOW_THRESHOLD");
        save_bmp(std::filesystem::path(argv[2])/L"rw08_vs3b_shadows_off.bmp",
            shadow_off,request.width,request.height);
        save_bmp(std::filesystem::path(argv[2])/L"rw08_vs3b_shadows_on.bmp",
            shadow_on,request.width,request.height);
        if(rw_gpu_raster_set_shadows_v1(session.session,RW_RASTER_MODE_HIDDEN_LINE,1,.8f)==0)
            throw std::runtime_error("RW08_VS3B_TECHNICAL_SHADOW_FALSE_CAPABILITY");
        std::printf("[PASS] RW08_VS3B_GEOMETRIC_STUDIO_KEY_SHADOW_MAP; pixels=%zu maxDelta=%d rollback=1\n",
            shadow_changed,shadow_max);
        // VS3-C1: genuine one-bounce *scene* reflection from the red cube in a
        // polished plane. A changed alpha mask alone is insufficient: only RGB
        // pixels count toward hardware acceptance. No DComp framebuffer readback.
        if(rw_gpu_raster_set_shadows_v1(session.session,request.mode,0,.85f)!=0)
            throw std::runtime_error("RW08_VS3C_DISABLE_SHADOWS_FAILED");
        shadow_mats[0].base_color_linear[0]=.8f;
        shadow_mats[0].base_color_linear[1]=.06f;
        shadow_mats[0].base_color_linear[2]=.03f;
        shadow_mats[1].metallic=1.f;
        shadow_mats[1].roughness=.08f;
        shadow_mats[1].clearcoat=.3f;
        shadow_mats[1].base_color_linear[0]=.66f;
        shadow_mats[1].base_color_linear[1]=.69f;
        shadow_mats[1].base_color_linear[2]=.72f;
        beauty.lighting_mode=2;beauty.environment=1.0f;
        request.scene_revision=5; // preceding RTAS cache acceptance reached revision 4
        const auto reflection_frame=[&](uint32_t enabled,uint32_t quality=64u,const rw_compiled_material::Request* compiled=nullptr){
            if(rw_gpu_raster_set_reflections_v1(session.session,request.mode,enabled,.95f,25.f,.72f,quality)!=0)
                throw std::runtime_error("RW08_VS3C_REFLECTION_POLICY_FAILED");
            RwRasterDrawInfoV1 rendered{};rendered.size=sizeof(rendered);
            const auto code=compiled?rw_gpu_raster_draw_compiled_material_v1(session.session,&request,&beauty,&rendered,compiled):rw_gpu_raster_draw_beauty_v1(session.session,&request,&beauty,&rendered);
            if(code!=0||!rendered.completed_fence)
                throw std::runtime_error(std::string("RW08_VS3C_DRAW_FAILED:")+rendered.diagnostic);
            std::vector<uint8_t> pixels(size_t(request.width)*request.height*4);
            if(rw_gpu_raster_debug_readback_v1(session.session,pixels.data(),pixels.size())!=0)
                throw std::runtime_error("RW08_VS3C_QA_READBACK_FAILED");
            return pixels;
        };
        const auto reflection_off=reflection_frame(0);
        const auto reflection_on=reflection_frame(1);
        const auto reflection_reset=reflection_frame(0);
        if(reflection_off!=reflection_reset)
            throw std::runtime_error("RW08_VS3C_REFLECTION_ROLLBACK_MISMATCH");
        size_t reflection_changed=0;int reflection_max=0;
        for(size_t px=0;px<reflection_off.size();px+=4){
            int delta=0;
            for(int c=0;c<3;++c)delta=std::max(delta,
                std::abs(int(reflection_off[px+c])-int(reflection_on[px+c])));
            if(delta>=4)++reflection_changed;
            reflection_max=std::max(reflection_max,delta);
            if(reflection_on[px+3]!=255u)
                throw std::runtime_error("RW08_VS3C_SSR_NONOPAQUE_DCOMP_OUTPUT");
        }
        save_bmp(std::filesystem::path(argv[2])/L"rw08_vs3c_reflections_off.bmp",
            reflection_off,request.width,request.height);
        save_bmp(std::filesystem::path(argv[2])/L"rw08_vs3c_reflections_on.bmp",
            reflection_on,request.width,request.height);
        // RC54-HF1: report isolated near-white pixels in the exact primary
        // versus DXR frames. A nonzero number is diagnostic, not by itself
        // proof of a rendering defect (genuine highlights are legal).
        const auto isolated_highlights=[&](const std::vector<uint8_t>& rgba){
            size_t count=0;
            const size_t width=request.width,height=request.height;
            for(size_t y=1;y+1<height;++y)for(size_t x=1;x+1<width;++x){
                const auto i=(y*width+x)*4;
                const int lum=int(rgba[i])+int(rgba[i+1])+int(rgba[i+2]);
                if(lum<3*235)continue;
                int neighbors=0;
                for(const auto offset : {-1,1,-int(width),int(width)}){
                    const size_t j=size_t(int(i)+offset*4);
                    const int nlum=int(rgba[j])+int(rgba[j+1])+int(rgba[j+2]);
                    if(nlum<3*175)++neighbors;
                }
                if(neighbors>=3)++count;
            }
            return count;
        };
        std::printf("[INFO] RW08_RC54_HF1_METAL_EDGE_FIREFLIES; base=%zu dxr=%zu\n",
            isolated_highlights(reflection_off),isolated_highlights(reflection_on));
        if(reflection_changed<20||reflection_max<6)
            throw std::runtime_error("RW08_VS3C_SSR_SCENE_REFLECTION_VISIBILITY_BELOW_THRESHOLD");
        if(rw_gpu_raster_set_reflections_v1(session.session,RW_RASTER_MODE_TRIANGLE_WIRE,1,.8f,10.f,.5f,32u)==0)
            throw std::runtime_error("RW08_VS3C_TECHNICAL_MODE_FALSE_SSR_SUPPORT");
        std::printf("[PASS] RW08_VS3C_BEAUTY_SSR_RGB_PIXEL_ROLLBACK; pixels=%zu maxDelta=%d alphaOpaque=1\n",
            reflection_changed,reflection_max);
        if(rt_status==0){
            RwRasterUnifiedRtCacheStatsV1 reflected_stats{};
            reflected_stats.size=sizeof(reflected_stats);
            if(rw_gpu_raster_unified_rt_cache_stats_v1(session.session,&reflected_stats)!=0||
               reflected_stats.scene_revision!=5||reflected_stats.blas_built!=2||
               reflected_stats.blas_reused!=0)
                throw std::runtime_error("RW08_C2B2_BEAUTY_RTAS_NOT_COMMITTED");
            save_bmp(std::filesystem::path(argv[2])/L"rw08_c2b2_dxr_beauty_on.bmp",
                reflection_on,request.width,request.height);
            std::printf("[PASS] RW08_C2B2_UNIFIED_DXR_BEAUTY_REFLECTION; pixels=%zu maxDelta=%d sameDeviceQueue=1 alphaOpaque=1\n",
                reflection_changed,reflection_max);
            // RC52: the same real GPU frame verifies the output (opaque) and
            // nontrivial DXR RGB contribution AFTER the FP16 Beauty HDR pass.
            std::printf("[PASS] RW08_C2B3_LINEAR_HDR_DXR_BEAUTY; pixels=%zu maxDelta=%d alphaOpaque=1\n",
                reflection_changed,reflection_max);
            // RC53 spatial ray AA: a 1-ray reflection must differ from the
            // same receiver/scene sampled with 4 deterministic subpixel rays.
            // Quality affects DXR itself, not just SSR's raymarch steps.
            const auto q1=reflection_frame(1,16u);
            const auto q4=reflection_frame(1,64u);
            if(q4!=reflection_on)
                throw std::runtime_error("RW08_C2B4_DXR_SPATIAL_AA_NONDETERMINISTIC");
            size_t aa_changed=0;int aa_max=0;
            for(size_t px=0;px<q1.size();px+=4){
                int diff=0;
                for(int c=0;c<3;++c)diff=std::max(diff,
                    std::abs(int(q1[px+c])-int(q4[px+c])));
                if(diff>=2)++aa_changed;
                aa_max=std::max(aa_max,diff);
                if(q1[px+3]!=255u||q4[px+3]!=255u)
                    throw std::runtime_error("RW08_C2B4_DXR_SPATIAL_AA_ALPHA");
            }
            save_bmp(std::filesystem::path(argv[2])/L"rw08_c2b4_dxr_1spp.bmp",
                q1,request.width,request.height);
            save_bmp(std::filesystem::path(argv[2])/L"rw08_c2b4_dxr_4spp.bmp",
                q4,request.width,request.height);
            if(aa_changed<1u)
                throw std::runtime_error("RW08_C2B4_DXR_SUBPIXEL_QUALITY_NOT_VISIBLE");
            std::printf("[PASS] RW08_C2B4_DXR_SPATIAL_AA; changed=%zu maxDelta=%d 1spp_vs_4spp=1 alphaOpaque=1\n",
                aa_changed,aa_max);
            // RC54 Beauty AA: real MSAA4 foreground coverage and secondary
            // DXR compose must coexist. No CPU readback in production.
            if(rw_gpu_raster_set_effects_v1(session.session,RW_RASTER_MODE_BEAUTY,
                RW_RASTER_EFFECT_FXAA,0.f,8.f,0.f)!=0)
                throw std::runtime_error("RW08_RC54_BEAUTY_AA_ENABLE_FAILED");
            const auto coverage_aa=reflection_frame(1,64u);
            if(rw_gpu_raster_set_effects_v1(session.session,RW_RASTER_MODE_BEAUTY,
                0,0.f,8.f,0.f)!=0)
                throw std::runtime_error("RW08_RC54_BEAUTY_AA_DISABLE_FAILED");
            const auto aa_rollback=reflection_frame(1,64u);
            if(aa_rollback!=q4)
                throw std::runtime_error("RW08_RC54_BEAUTY_AA_ROLLBACK_MISMATCH");
            size_t coverage_changed=0;int coverage_max=0;
            for(size_t px=0;px<coverage_aa.size();px+=4){
                int delta=0;
                for(int c=0;c<3;++c)delta=std::max(delta,
                    std::abs(int(q4[px+c])-int(coverage_aa[px+c])));
                if(delta>=3)++coverage_changed;
                coverage_max=std::max(coverage_max,delta);
                if(coverage_aa[px+3]!=255u)
                    throw std::runtime_error("RW08_RC54_BEAUTY_AA_ALPHA_NONOPAQUE");
            }
            save_bmp(std::filesystem::path(argv[2])/L"rw08_rc54_beauty_aa_off.bmp",
                q4,request.width,request.height);
            save_bmp(std::filesystem::path(argv[2])/L"rw08_rc54_beauty_aa_on.bmp",
                coverage_aa,request.width,request.height);
            if(coverage_changed<10u||coverage_max<4)
                throw std::runtime_error("RW08_RC54_BEAUTY_AA_NOT_VISIBLY_APPLIED");
            std::printf("[PASS] RW08_RC54_BEAUTY_COVERAGE_AA; changed=%zu maxDelta=%d rollback=1 alphaOpaque=1 sameDeviceQueue=1\n",
                coverage_changed,coverage_max);
            // Same physical scene and independent constant reference. Poison
            // only the CPU base color, so the reflected shader cannot pass by
            // reading ReflectionMaterials instead of the bound indexed row.
            const auto original_cube=shadow_mats[0];
            shadow_mats[0].base_color_linear[0]=.08f;shadow_mats[0].base_color_linear[1]=.65f;shadow_mats[0].base_color_linear[2]=.18f;
            const rw_relay_qa::IndexedReflectionFixture indexed_reflection(shadow_mats[0]);
            const auto new_off=reflection_frame(0),new_on=reflection_frame(1);
            shadow_mats[0]=original_cube;
            const auto indexed_off=reflection_frame(0,64u,&indexed_reflection.packet),indexed_on=reflection_frame(1,64u,&indexed_reflection.packet);
            const auto equivalent=[](const auto& a,const auto& b){if(a.size()!=b.size()||a.empty())return false;for(size_t i=0;i<a.size();++i)if(std::abs(int(a[i])-int(b[i]))>1)return false;return true;};
            if(!equivalent(new_off,indexed_off)||!equivalent(new_on,indexed_on))throw std::runtime_error("RW_REFLECTION_INDEXED_UNIFORM_PARITY");
            size_t reflected_only=0;
            for(size_t px=0;px<new_on.size();px+=4){
                int primary_delta=0,reflected_delta=0;
                for(int c=0;c<3;++c){primary_delta=std::max(primary_delta,std::abs(int(reflection_off[px+c])-int(new_off[px+c])));reflected_delta=std::max(reflected_delta,std::abs(int(reflection_on[px+c])-int(indexed_on[px+c])));}
                if(primary_delta<=1&&reflected_delta>=4)++reflected_only;
            }
            if(!reflected_only)throw std::runtime_error("RW_REFLECTION_INDEXED_NO_REFLECTED_ONLY_DELTA");
            if(!equivalent(reflection_on,reflection_frame(1)))throw std::runtime_error("RW_REFLECTION_INDEXED_ROLLBACK");
            save_bmp(std::filesystem::path(argv[2])/L"RW_indexed_reflection.bmp",indexed_on,request.width,request.height);
            std::printf("[PASS] RW_REFLECTION_INDEXED_UNIFORM_PARITY; reflectedOnly=%zu\n",reflected_only);
        }
        request.meshes=&mesh;request.instances=&instance;
        request.mesh_count=1;request.instance_count=1;
        beauty.materials=&mat;beauty.material_count=1;
        // New route is opt-in and must reject technical modes and Beauty.
        request.mode=RW_RASTER_MODE_GHOST;
        RwRasterDrawInfoV1 invalid_route{};invalid_route.size=sizeof(invalid_route);
        if(rw_gpu_raster_draw_material_v1(session.session,&request,&beauty,&invalid_route)==0){
            std::fprintf(stderr,"[FAIL] RW08_VS1_TECHNICAL_PBR_ROUTE_ACCEPTED\n");return 28;
        }
        request.mode=RW_RASTER_MODE_BEAUTY;
        if(rw_gpu_raster_draw_material_v1(session.session,&request,&beauty,&invalid_route)==0){
            std::fprintf(stderr,"[FAIL] RW08_VS1_BEAUTY_WRONG_ENTRY_ACCEPTED\n");return 29;
        }
        std::puts("[PASS] RW08_II4_VS1_MATERIAL_SOLID_WIRE_CREASE_DISTINCT");
        // VS2 hardware acceptance: only environment intensity differs. This
        // proves native HDR/IBL contributes to the material path, separately
        // from the three direct lights, and produces a real pixel difference.
        request.mode=RW_RASTER_MODE_BEAUTY;
        beauty.lighting_mode=0;beauty.exposure=1.0f;
        beauty.ambient=0.38f;beauty.key=1.4f;
        beauty.fill=0.7f;beauty.rim=0.6f;
        std::array<uint64_t,2> ibl_hashes{};
        for(size_t step=0;step<2;++step){
            beauty.environment=step==0?0.0f:1.0f;
            RwRasterDrawInfoV1 ibl_frame{};ibl_frame.size=sizeof(ibl_frame);
            if(rw_gpu_raster_draw_beauty_v1(session.session,&request,&beauty,&ibl_frame)!=0){
                std::fprintf(stderr,"[FAIL] RW08_VS2_STUDIO_IBL_DRAW_%zu %s\n",step,
                    ibl_frame.diagnostic);return 30;
            }
            std::vector<uint8_t> rgba(size_t(request.width)*request.height*4);
            if(rw_gpu_raster_debug_readback_v1(session.session,rgba.data(),rgba.size())!=0){
                std::fprintf(stderr,"[FAIL] RW08_VS2_STUDIO_IBL_READBACK_%zu\n",step);return 31;
            }
            ibl_hashes[step]=checksum(rgba);
            save_bmp(std::filesystem::path(argv[2])/
                ("rw08_ii4_vs2_ibl_"+std::to_string(step)+".bmp"),rgba,request.width,request.height);
        }
        if(ibl_hashes[0]==ibl_hashes[1]){
            std::fprintf(stderr,"[FAIL] RW08_VS2_STUDIO_IBL_NOT_VISIBLE\n");return 32;
        }
        std::puts("[PASS] RW08_VS2_STUDIO_IBL_ENVIRONMENT_CONTRIBUTION");
        // VS2-L2A: changing the native environment angle changes actual PBR
        // pixels without modifying geometry, camera or light intensities.
        // The 0-degree draw must remain byte-identical across identical frames.
        if(rw_gpu_raster_set_environment_rotation_v1(session.session,-1.0f)==0||
           rw_gpu_raster_set_environment_rotation_v1(session.session,361.0f)==0){
            std::fprintf(stderr,"[FAIL] RW08_VS2_IBL_ROTATION_RANGE_ACCEPTED\n");return 39;
        }
        std::array<uint64_t,3> rotation_hashes{};
        for(size_t step=0;step<rotation_hashes.size();++step){
            const float degrees=step==1?90.f:0.f;
            if(rw_gpu_raster_set_environment_rotation_v1(session.session,degrees)!=0){
                std::fprintf(stderr,"[FAIL] RW08_VS2_IBL_ROTATION_SET\n");return 40;
            }
            RwRasterDrawInfoV1 rotated{};rotated.size=sizeof(rotated);
            if(rw_gpu_raster_draw_beauty_v1(session.session,&request,&beauty,&rotated)!=0){
                std::fprintf(stderr,"[FAIL] RW08_VS2_IBL_ROTATION_DRAW %s\n",rotated.diagnostic);return 41;
            }
            std::vector<uint8_t> pixels(size_t(request.width)*request.height*4);
            if(rw_gpu_raster_debug_readback_v1(session.session,pixels.data(),pixels.size())!=0){
                std::fprintf(stderr,"[FAIL] RW08_VS2_IBL_ROTATION_READBACK\n");return 42;
            }
            rotation_hashes[step]=checksum(pixels);
        }
        if(rotation_hashes[0]==rotation_hashes[1]||rotation_hashes[0]!=rotation_hashes[2]){
            std::fprintf(stderr,"[FAIL] RW08_VS2_IBL_ROTATION_NOT_DISTINCT_OR_UNSTABLE\n");return 43;
        }
        std::puts("[PASS] RW08_VS2_IBL_ROTATION_0_90_0_GPU_PIXEL_PARITY");
        // RC40: hardware proof that each lighting mode uses ONLY its sources.
        // Studio must be invariant under HDRI intensity/rotation; HDRI must be
        // invariant under analytic Key/Fill/Rim/Ambient; combined must differ.
        mat.base_color_linear[0]=0.62f;mat.base_color_linear[1]=0.36f;
        mat.base_color_linear[2]=0.16f;mat.metallic=0.25f;
        mat.roughness=0.47f;mat.clearcoat=0.05f;
        beauty.exposure=1.f;beauty.ambient=0.6f;beauty.environment=1.f;
        beauty.key=2.8f;beauty.fill=1.1f;beauty.rim=1.6f;
        const auto source_hash=[&](uint32_t mode)->uint64_t{
            beauty.lighting_mode=mode;
            RwRasterDrawInfoV1 info{};info.size=sizeof(info);
            if(rw_gpu_raster_draw_beauty_v1(session.session,&request,&beauty,&info)!=0)
                throw std::runtime_error(std::string("RC40_LIGHTING_DRAW:")+info.diagnostic);
            std::vector<uint8_t> rgba(size_t(request.width)*request.height*4);
            if(rw_gpu_raster_debug_readback_v1(session.session,rgba.data(),rgba.size())!=0)
                throw std::runtime_error("RC40_LIGHTING_READBACK");
            return checksum(rgba);
        };
        rw_gpu_raster_set_environment_rotation_v1(session.session,0.f);
        const auto pure_studio=source_hash(1);
        beauty.environment=2.f;
        rw_gpu_raster_set_environment_rotation_v1(session.session,90.f);
        if(source_hash(1)!=pure_studio){
            std::fprintf(stderr,"[FAIL] RC40_STUDIO_DEPENDS_ON_HDRI\n");return 44;
        }
        beauty.environment=1.f;
        rw_gpu_raster_set_environment_rotation_v1(session.session,0.f);
        const auto pure_hdri=source_hash(0);
        beauty.ambient=0.f;beauty.key=0.f;beauty.fill=0.f;beauty.rim=0.f;
        if(source_hash(0)!=pure_hdri){
            std::fprintf(stderr,"[FAIL] RC40_HDRI_DEPENDS_ON_STUDIO\n");return 45;
        }
        beauty.ambient=0.6f;beauty.key=2.8f;beauty.fill=1.1f;beauty.rim=1.6f;
        const auto combined=source_hash(2);
        if(combined==pure_hdri||combined==pure_studio){
            std::fprintf(stderr,"[FAIL] RC40_COMBINED_NOT_DISTINCT\n");return 46;
        }
        std::puts("[PASS] RW08_RC40_STUDIO_COMBINED_HDRI_HARDWARE_SOURCE_ISOLATION");
        // VS2-L2B2: a separate user RWIB replaces Studio in the SAME GPU
        // session. Failure never destroys the last accepted environment.
        {
            const auto source=std::filesystem::path(argv[1])/"rw_kernel_gpu_raster_studio_ibl.rwib";
            const auto custom=std::filesystem::path(argv[2])/"rw08_artist_test.rwib";
            std::ifstream file(source,std::ios::binary);
            if(!file){std::fprintf(stderr,"[FAIL] RW08_HDRI_SOURCE_MISSING\n");return 47;}
            std::vector<uint8_t> bytes(std::istreambuf_iterator<char>{file},
                                       std::istreambuf_iterator<char>{});
            if(bytes.size()!=353656){std::fprintf(stderr,"[FAIL] RW08_HDRI_SOURCE_SIZE\n");return 47;}
            // Constant, valid low-frequency RGB HDRI. All color channels differ
            // from Studio; alpha stays 1.0. Header and pixel counts are exact.
            for(size_t k=32;k+7<bytes.size();k+=8){
                for(int c=0;c<3;c++){bytes[k+c*2]=0;bytes[k+c*2+1]=0x34;}
            }
            {std::ofstream output(custom,std::ios::binary);
             output.write(reinterpret_cast<const char*>(bytes.data()),bytes.size());}
            beauty.environment=1.f;
            const auto baseline=source_hash(0);
            if(rw_gpu_raster_set_environment_asset_v1(session.session,custom.wstring().c_str())!=0){
                std::fprintf(stderr,"[FAIL] RW08_HDRI_HOT_SWAP_ACTIVATE\n");return 47;
            }
            const auto changed=source_hash(0);
            if(changed==baseline){
                std::fprintf(stderr,"[FAIL] RW08_HDRI_HOT_SWAP_PIXEL_UNCHANGED\n");return 48;
            }
            if(rw_gpu_raster_set_environment_asset_v1(
                session.session,(std::filesystem::path(argv[2])/"absent.rwib").wstring().c_str())==0||
               source_hash(0)!=changed){
                std::fprintf(stderr,"[FAIL] RW08_HDRI_HOT_SWAP_ROLLBACK\n");return 49;
            }
            if(rw_gpu_raster_set_environment_asset_v1(session.session,nullptr)!=0||
               source_hash(0)!=baseline){
                std::fprintf(stderr,"[FAIL] RW08_HDRI_HOT_SWAP_STUDIO_RESTORE\n");return 50;
            }
            std::puts("[PASS] RW08_RC41_ARTIST_HDRI_HOT_SWAP_PIXEL_ROLLBACK_RESTORE");
        }
        // MAT-1H.1 real GPU A/B: a uniform red image must reproduce the
        // corresponding legacy constant; green must change physical pixels.
        // Detach restores the original constant, never a CPU-baked color.
        {
            mat.base_color_linear[0]=1.f;mat.base_color_linear[1]=0.f;mat.base_color_linear[2]=0.f;
            mat.metallic=0.f;mat.roughness=.82f;mat.clearcoat=0.f;beauty.lighting_mode=1u;
            beauty.exposure=1.f;beauty.ambient=.38f;beauty.key=2.2f;beauty.fill=.95f;beauty.rim=1.35f;
            std::vector<uint8_t> bytes(256u,0u);const float red[4]={1.f,0.f,0.f,1.f},green[4]={0.f,1.f,0.f,1.f};
            std::memcpy(bytes.data(),red,sizeof(red));
            RwRasterBaseColorImageV1 tex{1,1,1,0,uint64_t(bytes.size()),bytes.data()};
            RwRasterBaseColorMapV1 map{0,1.f};
            RwRasterBaseColorSetV1 set{sizeof(set),RW_RASTER_BASE_COLOR_ABI_V1,1,1,&tex,&map};
            const auto hash_frame=[&](bool textured){
                RwRasterDrawInfoV1 frame{};frame.size=sizeof(frame);++request.scene_revision;
                int rc=textured?rw_gpu_raster_draw_beauty_textured_v1(session.session,&request,&beauty,&frame,&set):rw_gpu_raster_draw_beauty_v1(session.session,&request,&beauty,&frame);
                if(rc!=0||!frame.completed_fence)throw std::runtime_error(std::string("RW_MAT139_GPU_DRAW:")+frame.diagnostic);
                std::vector<uint8_t> rgba(size_t(request.width)*request.height*4);
                if(rw_gpu_raster_debug_readback_v1(session.session,rgba.data(),rgba.size())!=0)throw std::runtime_error("RW_MAT139_GPU_READBACK");
                return checksum(rgba);
            };
            const auto constant_red=hash_frame(false),texture_red=hash_frame(true);
            std::memcpy(bytes.data(),green,sizeof(green));const auto texture_green=hash_frame(true),detached_red=hash_frame(false);
            if(constant_red!=texture_red||texture_red==texture_green||detached_red!=constant_red)
                throw std::runtime_error("RW_MAT139_GPU_TEXTURE_PIXEL_PARITY");
            std::puts("[PASS] RW_MAT139_GPU_TEXTURE_RED_GREEN_DETACH_PARITY");
            if(rw_gpu_raster_set_reflections_v1(session.session,request.mode,0,.95f,25.f,.72f,64u)!=0)
                throw std::runtime_error("RW_MAT140_SMOKE_DISABLE_REFLECTIONS");
            const auto scalar_detached=hash_frame(false);
            // S140: packed DATA channels must equal their corresponding
            // constants, independent repeat, simultaneous bindings and detach.
            const float packed[4]={.25f,.75f,.5f,1.f};std::memcpy(bytes.data(),packed,sizeof(packed));
            RwRasterMaterialInstanceV2 multi{};
            for(auto& slot:multi.slots)slot={RW_RASTER_BASE_COLOR_NONE,0.f,0u};
            RwRasterMaterialSetV2 set2{sizeof(set2),RW_RASTER_MATERIAL_ABI_V2,1,1,&tex,&multi};
            const auto mapped_hash=[&](){
                RwRasterDrawInfoV1 frame{};frame.size=sizeof(frame);++request.scene_revision;
                if(rw_gpu_raster_draw_beauty_textured_v2(session.session,&request,&beauty,&frame,&set2)!=0||!frame.completed_fence)
                    throw std::runtime_error(std::string("RW_MAT140_GPU_DRAW:")+frame.diagnostic);
                std::vector<uint8_t> rgba(size_t(request.width)*request.height*4);
                if(rw_gpu_raster_debug_readback_v1(session.session,rgba.data(),rgba.size())!=0)throw std::runtime_error("RW_MAT140_GPU_READBACK");
                return checksum(rgba);
            };
            float* const fields[]={&mat.metallic,&mat.roughness,&mat.clearcoat};
            const float original[]={mat.metallic,mat.roughness,mat.clearcoat};
            for(uint32_t j=0;j<3;++j){
                for(uint32_t c=0;c<4;++c){
                    *fields[j]=packed[c];const auto expected=hash_frame(false);*fields[j]=original[j];
                    multi.slots[j+1]={0,100.f+float(j)*50.f,c};
                    if(mapped_hash()!=expected)throw std::runtime_error("RW_MAT140_SCALAR_CHANNEL_PARITY");
                    multi.slots[j+1]={RW_RASTER_BASE_COLOR_NONE,0.f,0u};
                }
            }
            mat.metallic=packed[0];mat.roughness=packed[1];mat.clearcoat=packed[2];const auto combinedScalar=hash_frame(false);
            for(uint32_t j=0;j<3;++j){*fields[j]=original[j];multi.slots[j+1]={0,100.f+float(j)*50.f,j};}
            if(mapped_hash()!=combinedScalar||hash_frame(false)!=scalar_detached)throw std::runtime_error("RW_MAT140_PACKED_MAP_DETACH_PARITY");
            std::puts("[PASS] RW_MAT140_GPU_SCALAR_CHANNEL_PACKED_DETACH_PARITY");
            // S141 native normal-only map: exact neutral float parity,
            // directional X/Y maps change shaded pixels, detach restores.
            RwRasterMaterialInstanceV3 normalMaps{};
            for(auto& slot:normalMaps.slots)slot={RW_RASTER_BASE_COLOR_NONE,0.f,0u};
            normalMaps.slots[4]={0,100.f,0u};
            RwRasterMaterialSetV3 set3{sizeof(set3),RW_RASTER_MATERIAL_ABI_V3,1,1,&tex,&normalMaps};
            const auto normal_hash=[&](){
                RwRasterDrawInfoV1 frame{};frame.size=sizeof(frame);++request.scene_revision;
                if(rw_gpu_raster_draw_beauty_textured_v3(session.session,&request,&beauty,&frame,&set3)!=0||!frame.completed_fence)
                    throw std::runtime_error(std::string("RW_MAT141_GPU_DRAW:")+frame.diagnostic);
                std::vector<uint8_t> rgba(size_t(request.width)*request.height*4);
                if(rw_gpu_raster_debug_readback_v1(session.session,rgba.data(),rgba.size())!=0)throw std::runtime_error("RW_MAT141_GPU_READBACK");
                return checksum(rgba);
            };
            const float flat[4]={.5f,.5f,1.f,1.f},tiltX[4]={.8f,.5f,.9f,1.f},tiltY[4]={.5f,.8f,.9f,1.f};
            std::memcpy(bytes.data(),flat,sizeof(flat));const auto neutral=normal_hash();
            std::memcpy(bytes.data(),tiltX,sizeof(tiltX));const auto tiltedX=normal_hash();
            std::memcpy(bytes.data(),tiltY,sizeof(tiltY));const auto tiltedY=normal_hash();
            if(neutral!=scalar_detached||tiltedX==neutral||tiltedY==neutral||tiltedX==tiltedY||hash_frame(false)!=scalar_detached)
                throw std::runtime_error("RW_MAT141_GPU_NORMAL_NEUTRAL_DIRECTION_DETACH");
            std::puts("[PASS] RW_MAT141_GPU_NORMAL_NEUTRAL_DIRECTION_DETACH");
            // S159 V4: one packed source, independent direct GPU coefficients.
            RwRasterMaterialInstanceV4 v4{};for(auto& slot:v4.slots)slot={UINT32_MAX,0.f,0u};
            RwRasterMaterialSetV4 set4{sizeof(set4),RW_RASTER_MATERIAL_ABI_V4,1,1,&tex,&v4};
            const auto v4_hash=[&](bool newImage){
                RwRasterDrawInfoV1 frame{};frame.size=sizeof(frame);if(newImage)++request.scene_revision;
                if(rw_gpu_raster_draw_beauty_textured_v4(session.session,&request,&beauty,&frame,&set4)!=0||!frame.completed_fence)
                    throw std::runtime_error(std::string("RW_MAT159_GPU_DRAW:")+frame.diagnostic);
                std::vector<uint8_t> rgba(size_t(request.width)*request.height*4);
                if(rw_gpu_raster_debug_readback_v1(session.session,rgba.data(),rgba.size())!=0)throw std::runtime_error("RW_MAT159_GPU_READBACK");
                return checksum(rgba);
            };
            std::memcpy(bytes.data(),packed,sizeof(packed));
            mat.metallic=.375f;mat.roughness=.375f;const auto affine_expected=hash_frame(false);
            mat.metallic=original[0];mat.roughness=original[1];
            v4.slots[1]={0,100.f,0,.5f,.25f};v4.slots[2]={0,100.f,1,-.5f,.75f};
            if(v4_hash(true)!=affine_expected)throw std::runtime_error("RW_MAT159_GPU_AFFINE_PARITY");
            v4.slots[1].factor=.25f;if(v4_hash(false)==affine_expected)throw std::runtime_error("RW_MAT159_GPU_MAP_CACHE_STALE");
            v4.slots[1]={UINT32_MAX,0.f,0u};v4.slots[2]={UINT32_MAX,0.f,0u};
            std::memcpy(bytes.data(),tiltY,sizeof(tiltY));v4.slots[4]={0,100.f,0u,1.f,0.f};
            if(v4_hash(true)!=tiltedY)throw std::runtime_error("RW_MAT159_GPU_NORMAL_IDENTITY");
            v4.slots[4].factor=0.f;if(v4_hash(false)!=neutral)throw std::runtime_error("RW_MAT159_GPU_NORMAL_ZERO");
            std::puts("[PASS] RW_MAT159_GPU_SHARED_IMAGE_AFFINE_STRENGTH_PARITY");
            std::vector<RwRasterMaterialInstanceV5> v5Records;auto set5=rw_base_color::upgrade(set4,v5Records);
            auto& rotated=v5Records[0].slots[4];rotated.factor=1.f;rotated.cos_rotation=0.f;rotated.sin_rotation=1.f;
            RwRasterDrawInfoV1 mappedFrame{};mappedFrame.size=sizeof(mappedFrame);
            if(rw_gpu_raster_draw_beauty_textured_v5(session.session,&request,&beauty,&mappedFrame,&set5)!=0||!mappedFrame.completed_fence)
                throw std::runtime_error("RW_MAT160_GPU_MAPPING_DRAW");
            std::vector<uint8_t> mappedPixels(size_t(request.width)*request.height*4);
            if(rw_gpu_raster_debug_readback_v1(session.session,mappedPixels.data(),mappedPixels.size())!=0||checksum(mappedPixels)==tiltedY||checksum(mappedPixels)==neutral)
                throw std::runtime_error("RW_MAT160_GPU_MAPPING_NORMAL_ROTATION");
            std::puts("[PASS] RW_MAT160_GPU_MAPPING_NORMAL_ROTATION");
            // Two horizontal texels, complete 2x1 -> 1x1 mip chain. Change
            // offset only with same scene revision, so the map cache is exercised.
            std::vector<uint8_t> patternBytes(768u,0u);
            const float average[4]={.5f,.5f,0.f,1.f};
            std::memcpy(patternBytes.data(),red,sizeof(red));std::memcpy(patternBytes.data()+16,green,sizeof(green));
            std::memcpy(patternBytes.data()+512,average,sizeof(average));
            RwRasterBaseColorImageV1 pattern{2,1,2,0,uint64_t(patternBytes.size()),patternBytes.data()};
            set5.images=&pattern;rotated={UINT32_MAX,0.f,0u};
            auto& color=v5Records[0].slots[0];color={0,10000.f,0u,1.f,0.f,1.f,0.f,.25f,0.f};
            const auto v5PatternHash=[&](){
                RwRasterDrawInfoV1 frame{};frame.size=sizeof(frame);
                if(rw_gpu_raster_draw_beauty_textured_v5(session.session,&request,&beauty,&frame,&set5)!=0||!frame.completed_fence)
                    throw std::runtime_error("RW_MAT160_GPU_MAPPING_OFFSET_DRAW");
                if(rw_gpu_raster_debug_readback_v1(session.session,mappedPixels.data(),mappedPixels.size())!=0)
                    throw std::runtime_error("RW_MAT160_GPU_MAPPING_OFFSET_READBACK");
                return checksum(mappedPixels);
            };
            ++request.scene_revision;const auto offsetA=v5PatternHash();color.offset_u=.75f;const auto offsetB=v5PatternHash();
            color.offset_u=.25f;if(offsetA==offsetB||v5PatternHash()!=offsetA)throw std::runtime_error("RW_MAT160_GPU_MAPPING_OFFSET_CACHE");
            std::puts("[PASS] RW_MAT160_GPU_MAPPING_OFFSET_CACHE");
            // S162 native V6: three samplers on the same immutable image and
            // scene revision. Tiny box/repeat gives UV near -0.4 on every chart.
            std::vector<RwRasterMaterialInstanceV6> v6Records;auto set6=rw_base_color::upgrade(set5,v6Records);
            auto& wrap=v6Records[0].slots[0];wrap.offset_u=-.4f;
            const auto addressHash=[&](){
                RwRasterDrawInfoV1 frame{};frame.size=sizeof(frame);
                if(rw_gpu_raster_draw_beauty_textured_v6(session.session,&request,&beauty,&frame,&set6)!=0||!frame.completed_fence)
                    throw std::runtime_error("RW_MAT162_GPU_ADDRESS_DRAW");
                if(rw_gpu_raster_debug_readback_v1(session.session,mappedPixels.data(),mappedPixels.size())!=0)
                    throw std::runtime_error("RW_MAT162_GPU_ADDRESS_READBACK");
                return checksum(mappedPixels);
            };
            const auto repeatHash=addressHash();wrap.address_mode=1u;const auto clampHash=addressHash();
            wrap.address_mode=2u;const auto mirrorHash=addressHash();wrap.address_mode=0u;
            if(repeatHash==clampHash||repeatHash==mirrorHash||clampHash==mirrorHash||addressHash()!=repeatHash)
                throw std::runtime_error("RW_MAT162_GPU_ADDRESS_MODE_CACHE");
            wrap.address_mode=3u;RwRasterDrawInfoV1 rejectedAddress{};rejectedAddress.size=sizeof(rejectedAddress);
            if(rw_gpu_raster_draw_beauty_textured_v6(session.session,&request,&beauty,&rejectedAddress,&set6)==0)
                throw std::runtime_error("RW_MAT162_GPU_INVALID_ADDRESS_ACCEPTED");
            std::puts("[PASS] RW_MAT162_GPU_ADDRESS_MODE_CACHE");


        }
        mat.roughness=-1.f;
        RwRasterDrawInfoV1 invalid_beauty{};invalid_beauty.size=sizeof(invalid_beauty);
        if(rw_gpu_raster_draw_beauty_v1(session.session,&request,&beauty,&invalid_beauty)==0){
            std::fprintf(stderr,"[FAIL] RW08_II4_BEAUTY_NEGATIVE_MATERIAL_NOT_REJECTED\n");return 23;
        }
        std::puts("[PASS] RW08_II4_M1_BEAUTY_HARDWARE_MATERIAL_LIGHTING_DISTINCT");
        // Blank scene is a valid clear-only native frame (e.g. delete last object).
        request.mode=RW_RASTER_MODE_SOLID;
        request.mesh_count=0;request.instance_count=0;
        request.meshes=nullptr;request.instances=nullptr;
        RwRasterDrawInfoV1 empty{};empty.size=sizeof(empty);
        if(rw_gpu_raster_draw_v1(session.session,&request,&empty)!=0||
           empty.draw_calls!=0||empty.triangles!=0||empty.completed_fence==0){
            std::fprintf(stderr,"[FAIL] RW08_RASTER_EMPTY_SCENE_DRAW %s\n",empty.diagnostic);return 10;
        }
        std::puts("[PASS] RW08_RASTER_EMPTY_SCENE_CLEAR_ONLY");
        request.mesh_count=1;request.instance_count=1;
        request.meshes=&mesh;request.instances=&instance;
        request.mode=999;
        RwRasterDrawInfoV1 invalid{};invalid.size=sizeof(invalid);
        if(rw_gpu_raster_draw_v1(session.session,&request,&invalid)==0){
            std::fprintf(stderr,"[FAIL] RW08_RASTER_INVALID_MODE_NOT_REJECTED\n");return 11;
        }
        if(rw_gpu_raster_close_v1(session.session)!=0){
            std::fprintf(stderr,"[FAIL] RW08_RASTER_CLOSE\n");return 12;
        }
        std::puts("[PASS] RW08_I2_HARDWARE_RASTER_SMOKE: SOLID + TRIANGLE_WIRE + DEPTH + SOLID_WIRE");
        return 0;
    } catch (const std::exception& e){
        std::fprintf(stderr,"[FAIL] RW08_I2_RASTER_SMOKE %s\n",e.what());return 13;
    }
}
