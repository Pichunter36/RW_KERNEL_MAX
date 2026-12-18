// Explicit real-hardware qualification; never a fallback renderer.
#include "rw_d3d12_typed_texture.h"
#include "rw_d3d12_artifact_stage.h"
#include "rw_bc45_probe_tolerance.h"
#include "../../../contracts/texture/rw_bc7_probe_fixtures.h"
#include "../../../contracts/texture/rw_bc7_corpus_fixture.h"
#include <dxgi1_4.h>
#include <windows.h>
#include <array>
#include <string>
#include <vector>
#include <fstream>
#include <filesystem>
#include <iterator>
#include <cmath>
#include <cstdio>
#include <cstdlib>
#include <cwchar>
#include <cerrno>
#include <climits>
#include <algorithm>
#include <limits>

using namespace rw_typed_texture;
using namespace rw_typed_texture::d3d12;
[[noreturn]] static void fail(const char* message,HRESULT hr=E_FAIL) { std::fprintf(stderr,"[FAIL] TX.1B %s HRESULT=0x%08lx\n",message,static_cast<unsigned long>(hr)); std::exit(1); }
static void check(HRESULT hr,const char* message) { if(FAILED(hr)) fail(message,hr); }
using Vec=std::array<float,4>;
static float srgb(float x) { return x<=0.04045f?x/12.92f:std::pow((x+0.055f)/1.055f,2.4f); }
static void append16(std::vector<uint8_t>& b,uint16_t v) { b.push_back(static_cast<uint8_t>(v)); b.push_back(static_cast<uint8_t>(v>>8)); }
static void append32(std::vector<uint8_t>& b,float v) { uint32_t n; std::memcpy(&n,&v,4); for(unsigned k=0;k<4;++k) b.push_back(static_cast<uint8_t>(n>>(8*k))); }
// Independent fixture, varying per channel, pixel, row and mip. Binary16
// constants are exact encodings of 0, .25, .5, .75, 1.
static Vec texel(uint32_t format,uint32_t x,uint32_t y,uint32_t level,std::vector<uint8_t>& bytes) {
    Vec value{0,0,0,1};
    const unsigned channels=format==1||format==5||format==7||format==8?1:format==2||format==6?2:4;
    const uint16_t half[]={0x0000,0x3400,0x3800,0x3a00,0x3c00};
    for(unsigned c=0;c<channels;++c) {
        const unsigned k=(x+2*y+3*level+c)%5;
        if(format<=4) { const auto q=static_cast<uint8_t>((k*255+2)/4); bytes.push_back(q); value[c]=float(q)/255.f; if(format==4&&c<3)value[c]=srgb(value[c]); }
        else if(format==5||format==6) { const auto q=static_cast<uint16_t>((k*65535+2)/4); append16(bytes,q); value[c]=float(q)/65535.f; }
        else if(format==7||format==9) { append16(bytes,half[k]); value[c]=float(k)/4.f; }
        else { value[c]=float(k)/4.f; append32(bytes,value[c]); }
    }
    return value;
}
static ComPtr<ID3D12Resource> make_buffer(ID3D12Device* dev,UINT64 bytes,D3D12_HEAP_TYPE type,D3D12_RESOURCE_STATES state,D3D12_RESOURCE_FLAGS flags=D3D12_RESOURCE_FLAG_NONE) {
    ComPtr<ID3D12Resource> result; const auto h=heap(type); const auto desc=buffer_desc(bytes,flags);
    check(dev->CreateCommittedResource(&h,D3D12_HEAP_FLAG_NONE,&desc,state,nullptr,IID_PPV_ARGS(result.GetAddressOf())),"buffer allocation"); return result;
}
static ComPtr<ID3D12RootSignature> root_signature(ID3D12Device* dev) {
    D3D12_DESCRIPTOR_RANGE range{}; range.RangeType=D3D12_DESCRIPTOR_RANGE_TYPE_SRV; range.NumDescriptors=1;
    D3D12_ROOT_PARAMETER params[3]{};
    params[0].ParameterType=D3D12_ROOT_PARAMETER_TYPE_DESCRIPTOR_TABLE; params[0].DescriptorTable.NumDescriptorRanges=1; params[0].DescriptorTable.pDescriptorRanges=&range;
    params[1].ParameterType=D3D12_ROOT_PARAMETER_TYPE_UAV;
    params[2].ParameterType=D3D12_ROOT_PARAMETER_TYPE_32BIT_CONSTANTS; params[2].Constants.Num32BitValues=4;
    D3D12_STATIC_SAMPLER_DESC samplers[2]{};
    for(UINT i=0;i<2;++i) { auto& s=samplers[i]; s.Filter=i?D3D12_FILTER_MIN_MAG_LINEAR_MIP_POINT:D3D12_FILTER_MIN_MAG_MIP_POINT; s.AddressU=s.AddressV=s.AddressW=D3D12_TEXTURE_ADDRESS_MODE_CLAMP; s.MaxAnisotropy=1; s.ComparisonFunc=D3D12_COMPARISON_FUNC_ALWAYS; s.MaxLOD=D3D12_FLOAT32_MAX; s.ShaderRegister=i; }
    D3D12_ROOT_SIGNATURE_DESC desc{}; desc.NumParameters=3; desc.pParameters=params; desc.NumStaticSamplers=2; desc.pStaticSamplers=samplers;
    ComPtr<ID3DBlob> blob,errors; const auto hr=D3D12SerializeRootSignature(&desc,D3D_ROOT_SIGNATURE_VERSION_1,blob.GetAddressOf(),errors.GetAddressOf());
    if(FAILED(hr)&&errors) std::fprintf(stderr,"%.*s\n",static_cast<int>(errors->GetBufferSize()),static_cast<const char*>(errors->GetBufferPointer()));
    check(hr,"serialize root signature"); ComPtr<ID3D12RootSignature> root; check(dev->CreateRootSignature(0,blob->GetBufferPointer(),blob->GetBufferSize(),IID_PPV_ARGS(root.GetAddressOf())),"create root signature"); return root;
}
static void run_uploaded(ID3D12Device* dev,ID3D12CommandQueue* queue,ID3D12RootSignature* root,ID3D12PipelineState* pso,const TextureHeader& hdr,const Layout& layout,const std::vector<uint8_t>& bytes,const std::vector<Vec>& expected,const std::vector<Vec>& decode_tolerance,const rw_artifact_stage::View* stage=nullptr) {
    constexpr uint64_t budget=8ull*1024*1024;
    const auto format=hdr.format,width=hdr.width,height=hdr.height;
    if(bytes.size()!=layout.tight_bytes) fail("fixture length");
    D3D12_DESCRIPTOR_HEAP_DESC hd{}; hd.Type=D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV; hd.NumDescriptors=1; hd.Flags=D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE;
    ComPtr<ID3D12DescriptorHeap> descriptors; check(dev->CreateDescriptorHeap(&hd,IID_PPV_ARGS(descriptors.GetAddressOf())),"descriptor heap");
    ComPtr<ID3D12CommandAllocator> allocator; check(dev->CreateCommandAllocator(D3D12_COMMAND_LIST_TYPE_DIRECT,IID_PPV_ARGS(allocator.GetAddressOf())),"allocator");
    ComPtr<ID3D12GraphicsCommandList> list; check(dev->CreateCommandList(0,D3D12_COMMAND_LIST_TYPE_DIRECT,allocator.Get(),pso,IID_PPV_ARGS(list.GetAddressOf())),"command list");
    UploadResult upload{};
    // Explicit rejection tests before recording valid upload.
    if(SUCCEEDED(record_upload(dev,list.Get(),hdr,layout.mips,layout.count,bytes.data(),bytes.size()-1,budget,budget,budget,budget,descriptors->GetCPUDescriptorHandleForHeapStart(),upload)) || upload.texture || upload.upload) fail("short carrier accepted");
    if(SUCCEEDED(record_upload(dev,list.Get(),hdr,layout.mips,layout.count,bytes.data(),bytes.size(),budget,budget,1,budget,descriptors->GetCPUDescriptorHandleForHeapStart(),upload)) || upload.texture || upload.upload) fail("allocation budget accepted");
    if(stage) {
        auto bad=*stage;uint8_t digest[32];std::memcpy(digest,stage->payload_sha256,32);digest[0]^=1;bad.payload_sha256=digest;
        const auto srv=descriptors->GetCPUDescriptorHandleForHeapStart();
        if(SUCCEEDED(rw_artifact_stage::d3d12::record_artifact_upload(dev,list.Get(),bad,budget,budget,budget,budget,srv,upload)) || upload.texture || upload.upload) fail("artifact hash accepted");
        check(rw_artifact_stage::d3d12::record_artifact_upload(dev,list.Get(),*stage,budget,budget,budget,budget,srv,upload),"artifact typed upload");
    } else {
        check(record_upload(dev,list.Get(),hdr,layout.mips,layout.count,bytes.data(),bytes.size(),budget,budget,budget,budget,descriptors->GetCPUDescriptorHandleForHeapStart(),upload),"typed upload");
    }
    const UINT64 output_bytes=expected.size()*32ull;
    auto output=make_buffer(dev,output_bytes,D3D12_HEAP_TYPE_DEFAULT,D3D12_RESOURCE_STATE_UNORDERED_ACCESS,D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS);
    auto readback=make_buffer(dev,output_bytes,D3D12_HEAP_TYPE_READBACK,D3D12_RESOURCE_STATE_COPY_DEST);
    list->SetComputeRootSignature(root); ID3D12DescriptorHeap* heaps[]={descriptors.Get()}; list->SetDescriptorHeaps(1,heaps);
    list->SetComputeRootDescriptorTable(0,descriptors->GetGPUDescriptorHandleForHeapStart()); list->SetComputeRootUnorderedAccessView(1,output->GetGPUVirtualAddress());
    uint32_t base=0;
    for(uint32_t i=0;i<layout.count;++i) { const auto& m=layout.mips[i]; const uint32_t args[]={m.width,m.height,i,base}; list->SetComputeRoot32BitConstants(2,4,args,0); list->Dispatch((m.width+7)/8,(m.height+7)/8,1); base+=m.width*m.height; }
    auto barrier=transition(output.Get(),D3D12_RESOURCE_STATE_UNORDERED_ACCESS,D3D12_RESOURCE_STATE_COPY_SOURCE); list->ResourceBarrier(1,&barrier); list->CopyBufferRegion(readback.Get(),0,output.Get(),0,output_bytes);
    check(list->Close(),"close list"); ComPtr<ID3D12Fence> fence; check(dev->CreateFence(0,D3D12_FENCE_FLAG_NONE,IID_PPV_ARGS(fence.GetAddressOf())),"fence");
    HANDLE event=CreateEventW(nullptr,FALSE,FALSE,nullptr); if(!event) fail("create fence event");
    ID3D12CommandList* lists[]={list.Get()}; queue->ExecuteCommandLists(1,lists); check(queue->Signal(fence.Get(),1),"signal fence"); check(fence->SetEventOnCompletion(1,event),"fence event");
    if(WaitForSingleObject(event,30000)!=WAIT_OBJECT_0) fail("fence wait timeout"); CloseHandle(event); check(dev->GetDeviceRemovedReason(),"device removed"); if(fence->GetCompletedValue()!=1) fail("fence incomplete");
    void* mapped=nullptr; const D3D12_RANGE range{0,static_cast<SIZE_T>(output_bytes)}; check(readback->Map(0,&range,&mapped),"readback map"); if(!mapped)fail("null readback");
    float max_error=0; base=0;
    for(uint32_t i=0;i<layout.count;++i) { const auto& m=layout.mips[i]; for(uint32_t y=0;y<m.height;++y)for(uint32_t x=0;x<m.width;++x) {
        const uint32_t index=base+y*m.width+x, right=base+y*m.width+std::min(x+1,m.width-1); Vec point{},linear{};
        std::memcpy(point.data(),static_cast<const uint8_t*>(mapped)+index*32ull,16); std::memcpy(linear.data(),static_cast<const uint8_t*>(mapped)+index*32ull+16,16);
        for(unsigned c=0;c<4;++c) { const float e1=std::abs(point[c]-expected[index][c]),e2=std::abs(linear[c]-(expected[index][c]+expected[right][c])*.5f); float point_limit=(format<=4||format==14)?.004f:.001f, linear_limit=point_limit;
            if(format==13 || format==14) {
                // BC7 decode is bit-accurate; normalized conversion and RGB
                // sRGB sampling have distinct tolerances from linear filtering.
                point_limit=format==14&&c<3?.004f:.00001f;
                linear_limit=.004f;
            }
            if(format==11 || format==12) {
                point_limit=decode_tolerance[index][c];
                linear_limit=rw_bc45_probe::midpoint_tolerance(point_limit,decode_tolerance[right][c],c<(format==11?1u:2u),expected[index][c],expected[right][c]);
            }
            if(!rw_bc45_probe::within(e1,point_limit)||!rw_bc45_probe::within(e2,linear_limit)) { std::fprintf(stderr,"format=%u mip=%u xy=%u,%u channel=%u point=%g linear=%g expected=%g,%g errors=%g,%g limits=%g,%g\n",format,i,x,y,c,double(point[c]),double(linear[c]),double(expected[index][c]),double((expected[index][c]+expected[right][c])*.5f),double(e1),double(e2),double(point_limit),double(linear_limit)); fail("sample parity"); } max_error=std::max(max_error,std::max(e1,e2)); }
    } base+=m.width*m.height; }
    const D3D12_RANGE no_write{0,0}; readback->Unmap(0,&no_write);
    std::printf("[PASS] %s %ux%u mips=%u tight=%llu upload=%llu texture_alloc=%llu upload_alloc=%llu max_error=%.6g\n",find_format(format)->dxgi_name,width,height,layout.count,static_cast<unsigned long long>(upload.tight_bytes),static_cast<unsigned long long>(upload.upload_bytes),static_cast<unsigned long long>(upload.texture_allocation_bytes),static_cast<unsigned long long>(upload.upload_allocation_bytes),double(max_error));
}
static void run_case(ID3D12Device* dev,ID3D12CommandQueue* queue,ID3D12RootSignature* root,ID3D12PipelineState* pso,uint32_t format,uint32_t width,uint32_t height) {
    constexpr uint64_t budget=8ull*1024*1024;
    Layout layout{}; if(!plan_layout(format,width,height,budget,budget,layout)) fail("plan fixture");
    TextureHeader hdr{}; hdr.version=carrier_version; hdr.struct_size=sizeof(hdr); hdr.format=format; hdr.encoding=format==14?2:format==11?3:format==12?4:format==4?2:format==1||format==5||format==7||format==8?3:format==2||format==6?4:5; hdr.width=width; hdr.height=height; hdr.mip_count=layout.count; hdr.payload_bytes=layout.tight_bytes;
    // Synthetic fixture identity, not a ResourceRef or hash verification test.
    hdr.source_identity[0]=static_cast<uint8_t>(format);
    std::vector<uint8_t> bytes; std::vector<Vec> expected, decode_tolerance;
    for(uint32_t i=0;i<layout.count;++i) {
        const auto& m=layout.mips[i];
        if(format==13 || format==14) {
            const auto start=expected.size(); expected.resize(start+size_t(m.width)*m.height);
            for(uint32_t by=0;by<m.row_count;++by)for(uint32_t bx=0;bx<(m.width+3)/4;++bx){
                const auto& fixture=rw_bc7_probe::fixtures[(bx+by+i)%2];
                bytes.insert(bytes.end(),fixture.wire,fixture.wire+16);
                for(unsigned k=0;k<16;++k){const auto x=bx*4+k%4,y=by*4+k/4;
                    if(x>=m.width || y>=m.height)continue;
                    auto& v=expected[start+size_t(y)*m.width+x];
                    for(unsigned c=0;c<4;++c){v[c]=float(fixture.rgba[k][c])/255.f;if(format==14&&c<3)v[c]=srgb(v[c]);}
                }
            }
            continue;
        }
        if(format!=11 && format!=12) {
            for(uint32_t y=0;y<m.height;++y)for(uint32_t x=0;x<m.width;++x) expected.push_back(texel(format,x,y,i,bytes));
            continue;
        }
        // Independent BC wire fixtures. Endpoints chosen to give integral
        // interpolation (not a copy of the Rust encoder or its decoder).
        const unsigned lanes=format==11?1:2;
        const auto start=expected.size();
        expected.resize(start+size_t(m.width)*m.height,Vec{0,0,0,1});
        decode_tolerance.resize(expected.size(),Vec{rw_bc45_probe::float_slack,rw_bc45_probe::float_slack,rw_bc45_probe::float_slack,rw_bc45_probe::float_slack});
        for(uint32_t by=0;by<m.row_count;++by)for(uint32_t bx=0;bx<(m.width+3)/4;++bx)for(unsigned c=0;c<lanes;++c) {
            const bool six=(bx+by+i+c)%2!=0;
            const unsigned phase=(bx+2*by+3*i+c)%8;
            const unsigned p8[]={210,0,180,150,120,90,60,30},p6[]={0,200,40,80,120,160,0,255};
            bytes.push_back(six?0:210);bytes.push_back(six?200:0);
            uint64_t bits=0;
            for(unsigned k=0;k<16;++k) {
                const unsigned index=(k+phase)%8;
                bits|=uint64_t(index)<<(3*k);
                const auto x=bx*4+k%4,y=by*4+k/4;
                if(x<m.width && y<m.height) {
                    const auto pos=start+size_t(y)*m.width+x;
                    expected[pos][c]=float((six?p6:p8)[index])/255.f;
                    decode_tolerance[pos][c]=rw_bc45_probe::point_tolerance(six?0:210,six?200:0,index);
                }
            }
            for(unsigned k=0;k<6;++k)bytes.push_back(static_cast<uint8_t>(bits>>(8*k)));
        }
    }
    run_uploaded(dev,queue,root,pso,hdr,layout,bytes,expected,decode_tolerance);
}

#include "../material_execution/material_execution_probe_d3d12.h"
#include "../material_execution/optical_reference_probe_d3d12.h"

int wmain(int argc,wchar_t** argv) {
    const bool material=(argc==3||argc==4) && std::wcscmp(argv[2],L"--material-execution")==0;
    const bool optical=(argc==3||argc==4) && std::wcscmp(argv[2],L"--optical-reference")==0;
    const bool corpus=argc==4 && std::wcscmp(argv[2],L"--corpus")==0;
    const bool artifact=argc==4 && std::wcscmp(argv[2],L"--artifact")==0;
    if(argc!=2 && argc!=3 && !corpus && !artifact && !material && !optical) fail("usage: typed_texture_probe.exe shader.dxil [DXGI adapter index | --corpus file | --artifact directory | --material-execution [fixture directory] | --optical-reference [fixture directory]]");
    std::puts(optical?"RW optical arithmetic MG02R hardware probe":material?"RW Material Execution A1.5a hardware probe":"RW typed texture probe RC233: BC4/BC5 HF1 bounds and BC7 independent mode-6 fixtures");
    UINT selected=UINT_MAX;
    if(argc==3 && !material && !optical) { wchar_t* end=nullptr; errno=0; const unsigned long index=std::wcstoul(argv[2],&end,10); if(errno || argv[2][0]<L'0' || argv[2][0]>L'9' || !end || *end || index>=UINT_MAX) fail("invalid adapter index"); selected=static_cast<UINT>(index); }
    std::ifstream file{std::filesystem::path(argv[1]),std::ios::binary}; std::vector<char> shader{std::istreambuf_iterator<char>(file),std::istreambuf_iterator<char>()}; if(shader.empty())fail("shader file missing");
    ComPtr<IDXGIFactory4> factory; check(CreateDXGIFactory1(IID_PPV_ARGS(factory.GetAddressOf())),"DXGI factory");
    ComPtr<ID3D12Device> dev;
    for(UINT i=0;;++i) { ComPtr<IDXGIAdapter1> adapter; const auto hr=factory->EnumAdapters1(i,adapter.GetAddressOf()); if(hr==DXGI_ERROR_NOT_FOUND)break; check(hr,"enum adapter"); DXGI_ADAPTER_DESC1 desc{}; check(adapter->GetDesc1(&desc),"adapter desc"); if((selected!=UINT_MAX && selected!=i) || (desc.Flags&DXGI_ADAPTER_FLAG_SOFTWARE))continue;
        if(SUCCEEDED(D3D12CreateDevice(adapter.Get(),D3D_FEATURE_LEVEL_11_0,IID_PPV_ARGS(dev.GetAddressOf())))) { std::printf("Adapter index=%u vendor=%04x device=%04x LUID=%08lx:%08lx\n",i,desc.VendorId,desc.DeviceId,static_cast<unsigned long>(desc.AdapterLuid.HighPart),static_cast<unsigned long>(desc.AdapterLuid.LowPart)); break; } }
    if(!dev)fail("no hardware D3D12 adapter (no WARP)");
    D3D12_FEATURE_DATA_SHADER_MODEL model{D3D_SHADER_MODEL_6_0}; check(dev->CheckFeatureSupport(D3D12_FEATURE_SHADER_MODEL,&model,sizeof(model)),"shader model"); if(model.HighestShaderModel<D3D_SHADER_MODEL_6_0)fail("SM6 required");
    auto root=optical?optical_reference_root_signature(dev.Get()):material?material_execution_root_signature(dev.Get()):root_signature(dev.Get()); D3D12_COMPUTE_PIPELINE_STATE_DESC pd{}; pd.pRootSignature=root.Get(); pd.CS={shader.data(),shader.size()}; ComPtr<ID3D12PipelineState> pso; check(dev->CreateComputePipelineState(&pd,IID_PPV_ARGS(pso.GetAddressOf())),"probe PSO");
    D3D12_COMMAND_QUEUE_DESC qd{}; qd.Type=D3D12_COMMAND_LIST_TYPE_DIRECT; ComPtr<ID3D12CommandQueue> queue; check(dev->CreateCommandQueue(&qd,IID_PPV_ARGS(queue.GetAddressOf())),"queue");
    if(optical){run_optical_reference_probe(dev.Get(),queue.Get(),root.Get(),pso.Get(),argc==4?std::filesystem::path(argv[3]):std::filesystem::path{});return 0;}
    if(material){run_material_execution_probe(dev.Get(),queue.Get(),root.Get(),pso.Get());if(argc==4)run_bound_material_execution_probe(dev.Get(),queue.Get(),root.Get(),pso.Get(),std::filesystem::path(argv[3]));return 0;}
    if(artifact) {
        const std::filesystem::path dir(argv[3]);
        for(unsigned i=0;i<43;++i) {
            const bool service=i==42;
            const std::string name=service?"service.bin":"stage-"+std::to_string(i)+".bin";
            std::ifstream input{dir/name,std::ios::binary|std::ios::ate};
            if(!input)fail("artifact open");
            const std::streamoff end=input.tellg();
            if(end<=0 || end>static_cast<std::streamoff>(8ull<<20))fail("artifact file size");
            std::vector<uint8_t> wire(static_cast<size_t>(end));input.seekg(0);
            if(!input.read(reinterpret_cast<char*>(wire.data()),static_cast<std::streamsize>(wire.size())))fail("artifact read");
            rw_artifact_stage::Packet packet{};
            if(!rw_artifact_stage::parse_packet(wire.data(),wire.size(),8ull<<20,8ull<<20,packet))fail("artifact layout");
            const auto view=packet.view();const auto& hdr=packet.header;
            const uint32_t format=service?14u:i/3+1;
            const uint32_t widths[]={7,1,257},heights[]={5,9,3},bc_widths[]={4,12,260},bc_heights[]={4,8,4};
            const uint32_t w=service?8u:format<11?widths[i%3]:bc_widths[i%3];
            const uint32_t h=service?4u:format<11?heights[i%3]:bc_heights[i%3];
            if(hdr.format!=format || hdr.width!=w || hdr.height!=h)fail("artifact fixture identity");
            Layout layout{};if(!plan_layout(format,w,h,8ull<<20,8ull<<20,layout))fail("artifact plan");
            const std::vector<uint8_t> bytes(view.payload,view.payload+static_cast<size_t>(view.payload_len));
            std::vector<Vec> expected,tolerance;
            const unsigned lanes=(format==1||format==5||format==7||format==8||format==11)?1u:(format==2||format==6||format==12)?2u:4u;
            for(uint32_t level=0;level<layout.count;++level) {
                const auto& m=layout.mips[level];
                for(uint32_t y=0;y<m.height;++y)for(uint32_t x=0;x<m.width;++x) {
                    const float v=service?1.f:float((x+y+level)%2);
                    Vec pixel{0,0,0,1};for(unsigned ch=0;ch<lanes;++ch)pixel[ch]=v;
                    expected.push_back(pixel);
                    if(format==11||format==12)tolerance.push_back(Vec{rw_bc45_probe::float_slack,rw_bc45_probe::float_slack,rw_bc45_probe::float_slack,rw_bc45_probe::float_slack});
                }
            }
            std::printf("Artifact case=%u service=%u\n",i,service?1u:0u);
            run_uploaded(dev.Get(),queue.Get(),root.Get(),pso.Get(),hdr,layout,bytes,expected,tolerance,&view);
        }
        std::puts("[PASS] TX.5A D3D12 artifact staging: 42 carrier cases + 1 compiler CAS HIT, all mips point/linear");return 0;
    }
    if(corpus) {
        std::ifstream input{std::filesystem::path(argv[3]),std::ios::binary|std::ios::ate};
        if(!input)fail("corpus open");const std::streamoff end=input.tellg();
        if(end<=0 || end>static_cast<std::streamoff>(rw_bc7_corpus::max_bytes))fail("corpus size");
        std::vector<uint8_t> wire(static_cast<size_t>(end));input.seekg(0);
        if(!input.read(reinterpret_cast<char*>(wire.data()),static_cast<std::streamsize>(wire.size())))fail("corpus read");
        std::vector<rw_bc7_corpus::Case> cases;
        if(!rw_bc7_corpus::parse(wire.data(),wire.size(),cases))fail("corpus layout");
        for(uint32_t format:{13u,14u})check(check_sample_support(dev.Get(),dxgi_format(format)),"corpus format support");
        for(const auto& c:cases){
            const std::vector<uint8_t> bytes(wire.begin()+c.block_offset,wire.begin()+c.block_offset+c.block_bytes);
            for(uint32_t format:{13u,14u}){
                Layout layout{};if(!plan_layout(format,c.width,c.height,8ull<<20,8ull<<20,layout))fail("corpus carrier layout");
                TextureHeader hdr{};hdr.version=carrier_version;hdr.struct_size=sizeof(hdr);hdr.format=format;hdr.encoding=format==14?2:5;hdr.width=c.width;hdr.height=c.height;hdr.mip_count=layout.count;hdr.payload_bytes=layout.tight_bytes;
                std::vector<Vec> expected(c.rgba_bytes/4);
                for(size_t i=0;i<expected.size();++i)for(unsigned ch=0;ch<4;++ch){float v=float(wire[c.rgba_offset+4*i+ch])/255.f;expected[i][ch]=format==14&&ch<3?srgb(v):v;}
                std::printf("Corpus case=%u format=%u\n",c.index,format);
                run_uploaded(dev.Get(),queue.Get(),root.Get(),pso.Get(),hdr,layout,bytes,expected,{});
            }
        }
        std::puts("[PASS] TX.3B.2b D3D12 external BC7 parity: 24 payloads, 48 cases, all mips point/linear");return 0;
    }
    for(const auto& f:formats) { check(check_sample_support(dev.Get(),dxgi_format(f.id)),f.dxgi_name); if(f.block==1) { run_case(dev.Get(),queue.Get(),root.Get(),pso.Get(),f.id,7,5); run_case(dev.Get(),queue.Get(),root.Get(),pso.Get(),f.id,1,9); run_case(dev.Get(),queue.Get(),root.Get(),pso.Get(),f.id,257,3); } else { run_case(dev.Get(),queue.Get(),root.Get(),pso.Get(),f.id,4,4); run_case(dev.Get(),queue.Get(),root.Get(),pso.Get(),f.id,12,8); run_case(dev.Get(),queue.Get(),root.Get(),pso.Get(),f.id,260,4); } }
    std::puts("[PASS] TX.1B/TX.3A/TX.3B.1 hardware probe: 14 formats, 42 cases, all mips point/linear sampling"); return 0;
}
