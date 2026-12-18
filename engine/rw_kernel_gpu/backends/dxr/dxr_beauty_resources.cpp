// RW_KERNEL_GPU R6-RC19: preview PBR/Studio HDR asset in independent DXR DLL.
// The same offline original Studio HDR (specular GGX + diffuse irradiance)
// used by WebGL/WebGPU ships as a binary. No JS or editor resources at runtime.
#include "dxr_beauty_resources.h"
#include "dxr_corner_normals.h"
#include <algorithm>
#include <array>
#include <cmath>
#include <cstring>
#include <cwchar>
#include <limits>
#include <set>
using Microsoft::WRL::ComPtr;
namespace {
ComPtr<ID3D12Resource> uploadBuffer(ID3D12Device5* device,const void* data,
    size_t size,std::string& error){
    ComPtr<ID3D12Resource> output;
    if(!device||!data||size==0||size>256ull*1024ull*1024ull){
        error="RW_GPU_BEAUTY_BUFFER_BUDGET";return {};
    }
    D3D12_RESOURCE_DESC desc{};desc.Dimension=D3D12_RESOURCE_DIMENSION_BUFFER;
    desc.Width=size;desc.Height=1;desc.DepthOrArraySize=1;desc.MipLevels=1;
    desc.SampleDesc.Count=1;desc.Layout=D3D12_TEXTURE_LAYOUT_ROW_MAJOR;
    D3D12_HEAP_PROPERTIES heap{};heap.Type=D3D12_HEAP_TYPE_UPLOAD;
    heap.CreationNodeMask=1;heap.VisibleNodeMask=1;
    if(FAILED(device->CreateCommittedResource(&heap,D3D12_HEAP_FLAG_NONE,&desc,
        D3D12_RESOURCE_STATE_GENERIC_READ,nullptr,IID_PPV_ARGS(&output)))){
        error="RW_GPU_BEAUTY_BUFFER_ALLOCATION_FAILED";return {};
    }
    void* mapped=nullptr;D3D12_RANGE empty{0,0};
    if(FAILED(output->Map(0,&empty,&mapped))||!mapped){
        error="RW_GPU_BEAUTY_BUFFER_MAP_FAILED";return {};
    }
    std::memcpy(mapped,data,size);
    D3D12_RANGE written{0,size};output->Unmap(0,&written);
    return output;
}
#pragma pack(push,1)
struct RWIBHeader {
    char magic[4];uint32_t version,specWidth,specHeight,specLevels;
    uint32_t diffWidth,diffHeight,specBytes;
};
#pragma pack(pop)
static_assert(sizeof(RWIBHeader)==32,"RW native Studio HDR header mismatch");
bool readStudio(std::vector<uint8_t>& bytes,std::string& error){
    HMODULE self=nullptr;
    if(!GetModuleHandleExW(GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS|
        GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
        reinterpret_cast<LPCWSTR>(&rw_gpu_backend_abi_version),&self)){
        error="RW_GPU_BEAUTY_MODULE_PATH_UNAVAILABLE";return false;
    }
    wchar_t path[MAX_PATH]{};
    const DWORD length=GetModuleFileNameW(self,path,MAX_PATH);
    if(!length||length>=MAX_PATH-50){error="RW_GPU_BEAUTY_MODULE_PATH_INVALID";return false;}
    wchar_t* slash=std::wcsrchr(path,L'\\');
    if(!slash){error="RW_GPU_BEAUTY_MODULE_DIRECTORY_INVALID";return false;}
    *(slash+1)=L'\0';
    if(wcscat_s(path,L"rw_kernel_gpu_dxr_studio_ibl.rwib")!=0){
        error="RW_GPU_BEAUTY_ASSET_PATH_INVALID";return false;
    }
    HANDLE file=CreateFileW(path,GENERIC_READ,FILE_SHARE_READ,nullptr,OPEN_EXISTING,
        FILE_ATTRIBUTE_NORMAL,nullptr);
    if(file==INVALID_HANDLE_VALUE){error="RW_GPU_BEAUTY_STUDIO_HDR_ASSET_MISSING";return false;}
    LARGE_INTEGER total{};
    if(!GetFileSizeEx(file,&total)||total.QuadPart<32||total.QuadPart>1024*1024){
        CloseHandle(file);error="RW_GPU_BEAUTY_STUDIO_HDR_ASSET_SIZE";return false;
    }
    std::vector<uint8_t> fileBytes(static_cast<size_t>(total.QuadPart));DWORD read=0;
    const bool ok=ReadFile(file,fileBytes.data(),static_cast<DWORD>(fileBytes.size()),
        &read,nullptr)!=FALSE;
    CloseHandle(file);
    if(!ok||read!=fileBytes.size()){error="RW_GPU_BEAUTY_STUDIO_HDR_READ_FAILED";return false;}
    RWIBHeader header{};std::memcpy(&header,fileBytes.data(),sizeof(header));
    constexpr uint32_t expectedSpec=349528u;
    constexpr uint32_t expectedDiff=32u*16u*8u;
    if(std::memcmp(header.magic,"RWIB",4)!=0||header.version!=1||
       header.specWidth!=256||header.specHeight!=128||header.specLevels!=9||
       header.diffWidth!=32||header.diffHeight!=16||header.specBytes!=expectedSpec||
       fileBytes.size()!=32u+expectedSpec+expectedDiff){
        error="RW_GPU_BEAUTY_STUDIO_HDR_CONTRACT_MISMATCH";return false;
    }
    bytes.assign(fileBytes.begin()+32,fileBytes.end());
    return true;
}
}

bool RwDxrBeautyResources::prepare(const RwGpuSceneBuildRequestV1& scene,
    std::string& error){
    // Retains no pointers to caller-owned vertex/index data after return.
    if(!scene.mesh_count||!scene.instance_count||!scene.meshes||!scene.instances){
        error="RW_GPU_BEAUTY_NO_SCENE";return false;
    }
    std::map<uint64_t,uint32_t> first;
    triangleNormals.clear();surfaces.clear();idSlots.clear();
    for(uint32_t m=0;m<scene.mesh_count;m++){
        const RwGpuMeshV1& mesh=scene.meshes[m];
        const uint32_t triCount=mesh.index_count/3;
        if(triangleNormals.size()+size_t(triCount)*3u>8'000'000u){
            error="RW_GPU_BEAUTY_NORMALS_BUDGET";return false;
        }
        first.emplace(mesh.geometry_key,static_cast<uint32_t>(triangleNormals.size()));
        // GEOM-NORMALS-1: identical angle-weighted, edge-connected corner
        // normals as Raster and RT Beauty Progressive. A single 25-degree
        // working crease preserves hard cylinder cap edges.
        auto corners=rw_dxr_normals::build(mesh.positions_xyz,mesh.vertex_count,
                                          mesh.indices,mesh.index_count);
        triangleNormals.insert(triangleNormals.end(),corners.begin(),corners.end());
    }
    uint32_t maxId=0;
    for(uint32_t i=0;i<scene.instance_count;i++){
        maxId=(std::max)(maxId,scene.instances[i].instance_id);
    }
    // A sparse 24-bit instance ID is allowed for geometry diagnostics but
    // rejected by this bounded PBR table, avoiding attacker-sized GPU buffers.
    if(maxId>8191){error="RW_GPU_BEAUTY_INSTANCE_ID_BUDGET";return false;}
    surfaces.resize(size_t(maxId)+1);
    for(auto& surface:surfaces){
        surface.baseMetal[0]=0.72f;surface.baseMetal[1]=0.74f;
        surface.baseMetal[2]=0.76f;surface.baseMetal[3]=0.0f;
        surface.roughCoat[0]=0.48f;surface.roughCoat[1]=0.0f;
        surface.normalStart=0;
    }
    for(uint32_t i=0;i<scene.instance_count;i++){
        const auto& instance=scene.instances[i];
        const auto location=first.find(instance.geometry_key);
        if(location==first.end()||!idSlots.emplace(instance.instance_id,i).second){
            error="RW_GPU_BEAUTY_INSTANCE_MESH_MISMATCH";return false;
        }
        surfaces[instance.instance_id].normalStart=location->second;
    }
    return true;
}

bool RwDxrBeautyResources::apply(ID3D12Device5* device,
    const RwGpuAppearanceRequestV1& request,std::string& error){
    if(!device||request.instance_count!=idSlots.size()||!request.surfaces||
        request.lighting_mode>1||!request.appearance_revision||
        request.appearance_revision<=appearanceRevision){
        error="RW_GPU_BEAUTY_APPEARANCE_REQUEST_INVALID";return false;
    }
    const float lighting[]={request.exposure,request.environment,request.key,
        request.fill,request.rim,request.ambient};
    for(float value:lighting)if(!std::isfinite(value)||value<0.0f||value>8.0f){
        error="RW_GPU_BEAUTY_LIGHTING_INVALID";return false;
    }
    std::vector<RwDxrSurfaceGPU> pending=surfaces;
    std::set<uint32_t> seen;
    for(uint32_t i=0;i<request.instance_count;i++){
        const RwGpuSurfaceV1& item=request.surfaces[i];
        if(item.reserved||idSlots.find(item.instance_id)==idSlots.end()||
            !seen.insert(item.instance_id).second||!std::isfinite(item.metallic)||
            item.metallic<0.0f||item.metallic>1.0f||!std::isfinite(item.roughness)||
            item.roughness<0.04f||item.roughness>1.0f||
            !std::isfinite(item.clearcoat)||item.clearcoat<0.0f||item.clearcoat>1.0f){
            error="RW_GPU_BEAUTY_MATERIAL_INVALID";return false;
        }
        for(float c:item.base_color_linear)if(!std::isfinite(c)||c<0.0f||c>1.0f){
            error="RW_GPU_BEAUTY_BASE_COLOR_INVALID";return false;
        }
        auto& target=pending[item.instance_id];
        for(uint32_t j=0;j<3;j++)target.baseMetal[j]=item.base_color_linear[j];
        target.baseMetal[3]=item.metallic;
        target.roughCoat[0]=item.roughness;target.roughCoat[1]=item.clearcoat;
    }
    // Prepared offline image is a real GGX-filtered HDR texture, not an
    // analytic approximation. It is loaded relative to the DXR module itself.
    if(!normalsGPU||!surfacesGPU||!studioGPU){
        std::vector<uint8_t> studio;
        if(!readStudio(studio,error))return false;
        auto n=uploadBuffer(device,triangleNormals.data(),
            triangleNormals.size()*sizeof(triangleNormals[0]),error);
        if(!n)return false;
        auto s=uploadBuffer(device,pending.data(),pending.size()*sizeof(pending[0]),error);
        if(!s)return false;
        auto e=uploadBuffer(device,studio.data(),studio.size(),error);
        if(!e)return false;
        normalsGPU=std::move(n);surfacesGPU=std::move(s);studioGPU=std::move(e);
    }else{
        void* mapped=nullptr;D3D12_RANGE empty{0,0};
        if(FAILED(surfacesGPU->Map(0,&empty,&mapped))||!mapped){
            error="RW_GPU_BEAUTY_SURFACE_UPDATE_MAP_FAILED";return false;
        }
        const size_t bytes=pending.size()*sizeof(pending[0]);
        std::memcpy(mapped,pending.data(),bytes);
        D3D12_RANGE written{0,bytes};surfacesGPU->Unmap(0,&written);
    }
    surfaces=std::move(pending);
    lights[0]=static_cast<float>(request.lighting_mode);
    lights[1]=request.exposure;lights[2]=request.environment;lights[3]=request.ambient;
    lights[4]=request.key;lights[5]=request.fill;lights[6]=request.rim;lights[7]=0.0f;
    appearanceRevision=request.appearance_revision;
    ready=true;
    return true;
}

RwDxrBeautyBindings RwDxrBeautyResources::bindings() const {
    RwDxrBeautyBindings out{};
    if(ready){out.surfaceBuffer=surfacesGPU.Get();out.normalBuffer=normalsGPU.Get();
        out.studioBuffer=studioGPU.Get();
        std::memcpy(out.lighting,lights,sizeof(lights));}
    return out;
}
