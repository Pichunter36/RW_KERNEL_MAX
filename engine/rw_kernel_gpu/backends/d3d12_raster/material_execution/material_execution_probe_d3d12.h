#pragma once
// Included by the existing typed texture hardware probe after its helpers.
// This diagnostic branch reuses device selection, upload, buffer and error
// handling. Never linked into the managed runtime or a fallback renderer.
#include "rw_material_execution_transport.h"
static ComPtr<ID3D12RootSignature> material_execution_root_signature(ID3D12Device* dev) {
    D3D12_DESCRIPTOR_RANGE range{};range.RangeType=D3D12_DESCRIPTOR_RANGE_TYPE_SRV;range.NumDescriptors=rw_material_execution_poc::max_images;
    D3D12_ROOT_PARAMETER params[7]{};
    params[0].ParameterType=D3D12_ROOT_PARAMETER_TYPE_DESCRIPTOR_TABLE;params[0].DescriptorTable.NumDescriptorRanges=1;params[0].DescriptorTable.pDescriptorRanges=&range;
    for(UINT i=1;i<=4;++i){params[i].ParameterType=D3D12_ROOT_PARAMETER_TYPE_SRV;params[i].Descriptor.ShaderRegister=i+7;}
    params[5].ParameterType=D3D12_ROOT_PARAMETER_TYPE_UAV;
    params[6].ParameterType=D3D12_ROOT_PARAMETER_TYPE_32BIT_CONSTANTS;params[6].Constants.Num32BitValues=5;
    D3D12_STATIC_SAMPLER_DESC samplers[3]{};
    const D3D12_TEXTURE_ADDRESS_MODE modes[]={D3D12_TEXTURE_ADDRESS_MODE_WRAP,D3D12_TEXTURE_ADDRESS_MODE_CLAMP,D3D12_TEXTURE_ADDRESS_MODE_MIRROR};
    for(UINT i=0;i<3;++i){auto& s=samplers[i];s.Filter=D3D12_FILTER_MIN_MAG_LINEAR_MIP_POINT;s.AddressU=s.AddressV=s.AddressW=modes[i];s.MaxAnisotropy=1;s.ComparisonFunc=D3D12_COMPARISON_FUNC_ALWAYS;s.MaxLOD=D3D12_FLOAT32_MAX;s.ShaderRegister=i;}
    D3D12_ROOT_SIGNATURE_DESC desc{};desc.NumParameters=7;desc.pParameters=params;desc.NumStaticSamplers=3;desc.pStaticSamplers=samplers;
    ComPtr<ID3DBlob> blob,errors;const auto hr=D3D12SerializeRootSignature(&desc,D3D_ROOT_SIGNATURE_VERSION_1,blob.GetAddressOf(),errors.GetAddressOf());
    if(FAILED(hr)&&errors)std::fprintf(stderr,"%.*s\n",static_cast<int>(errors->GetBufferSize()),static_cast<const char*>(errors->GetBufferPointer()));
    check(hr,"A1.5 serialize root signature");ComPtr<ID3D12RootSignature> root;check(dev->CreateRootSignature(0,blob->GetBufferPointer(),blob->GetBufferSize(),IID_PPV_ARGS(root.GetAddressOf())),"A1.5 create root signature");return root;
}
template<typename T> static ComPtr<ID3D12Resource> a15_upload_buffer(ID3D12Device* dev,const std::vector<T>& data){
    const auto bytes=data.size()*sizeof(T);auto result=make_buffer(dev,bytes,D3D12_HEAP_TYPE_UPLOAD,D3D12_RESOURCE_STATE_GENERIC_READ);
    void* ptr=nullptr;const D3D12_RANGE no_read{0,0};check(result->Map(0,&no_read,&ptr),"A1.5 table map");if(!ptr)fail("A1.5 null table map");std::memcpy(ptr,data.data(),bytes);const D3D12_RANGE written{0,bytes};result->Unmap(0,&written);return result;
}
static void dispatch_material_execution_probe(ID3D12Device* dev,ID3D12CommandQueue* queue,ID3D12RootSignature* root,ID3D12PipelineState* pso,
    const rw_material_execution_poc::Fixture& f,const std::vector<rw_material_execution_poc::Pixel>& reference,
    const std::vector<rw_artifact_stage::Packet>* stages=nullptr){
    using namespace rw_material_execution_poc;
    const uint32_t image_count=stages?static_cast<uint32_t>(stages->size()):2u;
    if(!valid(f.records,f.spans,f.owners,image_count)||reference.size()!=f.queries.size()||reference.empty())fail("A1.5 fixture admission");
    auto records=a15_upload_buffer(dev,f.records),spans=a15_upload_buffer(dev,f.spans),owners=a15_upload_buffer(dev,f.owners),queries=a15_upload_buffer(dev,f.queries);
    D3D12_DESCRIPTOR_HEAP_DESC hd{};hd.Type=D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV;hd.NumDescriptors=max_images;hd.Flags=D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE;
    ComPtr<ID3D12DescriptorHeap> descriptors;check(dev->CreateDescriptorHeap(&hd,IID_PPV_ARGS(descriptors.GetAddressOf())),"A1.5 descriptor heap");
    hd.Flags=D3D12_DESCRIPTOR_HEAP_FLAG_NONE;
    ComPtr<ID3D12DescriptorHeap> cpuDescriptors;check(dev->CreateDescriptorHeap(&hd,IID_PPV_ARGS(cpuDescriptors.GetAddressOf())),"A1.5 CPU descriptor heap");
    ComPtr<ID3D12CommandAllocator> allocator;check(dev->CreateCommandAllocator(D3D12_COMMAND_LIST_TYPE_DIRECT,IID_PPV_ARGS(allocator.GetAddressOf())),"A1.5 allocator");
    ComPtr<ID3D12GraphicsCommandList> list;check(dev->CreateCommandList(0,D3D12_COMMAND_LIST_TYPE_DIRECT,allocator.Get(),pso,IID_PPV_ARGS(list.GetAddressOf())),"A1.5 list");
    const auto start=cpuDescriptors->GetCPUDescriptorHandleForHeapStart();const auto stride=dev->GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV);
    constexpr uint64_t budget=8ull*1024*1024;Layout layout{};if(!plan_layout(10,2,2,budget,budget,layout))fail("A1.5 texture layout");
    std::vector<UploadResult> uploads(image_count);
    for(uint32_t image=0;image<image_count;++image){
        D3D12_CPU_DESCRIPTOR_HANDLE srv{start.ptr+SIZE_T(image)*stride};
        if(stages){
            // Same sealed artifact staging and payload hash verification as TX.5A.
            check(rw_artifact_stage::d3d12::record_artifact_upload(dev,list.Get(),(*stages)[image].view(),budget,budget,budget,budget,srv,uploads[image]),"A1.5b verified artifact upload");
        }else{
            TextureHeader hdr{};hdr.version=carrier_version;hdr.struct_size=sizeof(hdr);hdr.format=10;hdr.encoding=5;hdr.width=2;hdr.height=2;hdr.mip_count=layout.count;hdr.payload_bytes=layout.tight_bytes;hdr.source_identity[0]=static_cast<uint8_t>(image+1);
            std::vector<uint8_t> bytes;
            for(uint32_t mip=0;mip<layout.count;++mip)for(uint32_t y=0;y<layout.mips[mip].height;++y)for(uint32_t x=0;x<layout.mips[mip].width;++x)for(float v:pixel(image,static_cast<int>(x),static_cast<int>(y),mip))append32(bytes,v);
            check(record_upload(dev,list.Get(),hdr,layout.mips,layout.count,bytes.data(),bytes.size(),budget,budget,budget,budget,srv,uploads[image]),"A1.5 typed upload");
        }
    }
    // Complete the fixed descriptor table with an explicitly unused SRV.
    for(uint32_t i=image_count;i<max_images;++i)dev->CopyDescriptorsSimple(1,{start.ptr+SIZE_T(i)*stride},start,D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV);
    dev->CopyDescriptorsSimple(max_images,descriptors->GetCPUDescriptorHandleForHeapStart(),start,D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV);
    const UINT64 output_bytes=reference.size()*sizeof(Pixel);
    auto output=make_buffer(dev,output_bytes,D3D12_HEAP_TYPE_DEFAULT,D3D12_RESOURCE_STATE_UNORDERED_ACCESS,D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS);
    auto readback=make_buffer(dev,output_bytes+16,D3D12_HEAP_TYPE_READBACK,D3D12_RESOURCE_STATE_COPY_DEST);
    D3D12_QUERY_HEAP_DESC qd{};qd.Type=D3D12_QUERY_HEAP_TYPE_TIMESTAMP;qd.Count=2;ComPtr<ID3D12QueryHeap> timestamps;check(dev->CreateQueryHeap(&qd,IID_PPV_ARGS(timestamps.GetAddressOf())),"A1.5 timestamps");
    UINT64 frequency=0;check(queue->GetTimestampFrequency(&frequency),"A1.5 timestamp frequency");if(!frequency)fail("A1.5 zero timestamp frequency");
    list->SetComputeRootSignature(root);ID3D12DescriptorHeap* heaps[]={descriptors.Get()};list->SetDescriptorHeaps(1,heaps);
    list->SetComputeRootDescriptorTable(0,descriptors->GetGPUDescriptorHandleForHeapStart());
    list->SetComputeRootShaderResourceView(1,records->GetGPUVirtualAddress());list->SetComputeRootShaderResourceView(2,spans->GetGPUVirtualAddress());list->SetComputeRootShaderResourceView(3,owners->GetGPUVirtualAddress());list->SetComputeRootShaderResourceView(4,queries->GetGPUVirtualAddress());
    list->SetComputeRootUnorderedAccessView(5,output->GetGPUVirtualAddress());
    const UINT args[]={static_cast<UINT>(f.queries.size()),static_cast<UINT>(f.records.size()),static_cast<UINT>(f.spans.size()),static_cast<UINT>(f.owners.size()),image_count};
    list->SetComputeRoot32BitConstants(6,5,args,0);
    list->EndQuery(timestamps.Get(),D3D12_QUERY_TYPE_TIMESTAMP,0);list->Dispatch((args[0]+63)/64,1,1);list->EndQuery(timestamps.Get(),D3D12_QUERY_TYPE_TIMESTAMP,1);
    auto barrier=transition(output.Get(),D3D12_RESOURCE_STATE_UNORDERED_ACCESS,D3D12_RESOURCE_STATE_COPY_SOURCE);list->ResourceBarrier(1,&barrier);list->CopyBufferRegion(readback.Get(),0,output.Get(),0,output_bytes);
    list->ResolveQueryData(timestamps.Get(),D3D12_QUERY_TYPE_TIMESTAMP,0,2,readback.Get(),output_bytes);
    check(list->Close(),"A1.5 close list");ComPtr<ID3D12Fence> fence;check(dev->CreateFence(0,D3D12_FENCE_FLAG_NONE,IID_PPV_ARGS(fence.GetAddressOf())),"A1.5 fence");
    HANDLE event=CreateEventW(nullptr,FALSE,FALSE,nullptr);if(!event)fail("A1.5 event");ID3D12CommandList* lists[]={list.Get()};queue->ExecuteCommandLists(1,lists);check(queue->Signal(fence.Get(),1),"A1.5 signal");check(fence->SetEventOnCompletion(1,event),"A1.5 event completion");if(WaitForSingleObject(event,30000)!=WAIT_OBJECT_0)fail("A1.5 fence timeout");CloseHandle(event);check(dev->GetDeviceRemovedReason(),"A1.5 device removed");if(fence->GetCompletedValue()!=1)fail("A1.5 incomplete fence");
    void* ptr=nullptr;const D3D12_RANGE range{0,static_cast<SIZE_T>(output_bytes+16)};check(readback->Map(0,&range,&ptr),"A1.5 readback");if(!ptr)fail("A1.5 null readback");
    float max_error=0;size_t invalid=0;
    // Compressed reference is ideal decode + f64 bilinear; allow bounded
    // BC4 decode and hardware filtering rounding, not authoring quantization.
    const float tolerance=stages ? .012f : .004f;
    for(const auto& v:reference)if(v[3]==-1.f)++invalid;
    for(size_t i=0;i<reference.size();++i){Pixel actual{};std::memcpy(actual.data(),static_cast<const uint8_t*>(ptr)+i*sizeof(Pixel),sizeof(Pixel));for(size_t c=0;c<4;++c){const float e=std::abs(actual[c]-reference[i][c]);if(!std::isfinite(e)||e>((reference[i][3]==-1.f||c==3)?0.f:tolerance)){std::fprintf(stderr,"A1.5 mismatch query=%zu lane=%zu actual=%g expected=%g\n",i,c,double(actual[c]),double(reference[i][c]));fail("A1.5 semantic parity");}max_error=std::max(max_error,e);}}
    UINT64 ticks[2]{};std::memcpy(ticks,static_cast<const uint8_t*>(ptr)+output_bytes,sizeof(ticks));const D3D12_RANGE no_write{0,0};readback->Unmap(0,&no_write);if(ticks[1]<ticks[0])fail("A1.5 reversed timestamps");
    std::printf("[PASS] %s GPU sample/compose proof records=%zu programs=%zu owners=%zu images=%u queries=%zu invalid=%zu max_error=%.8g dispatch_us=%.3f\n",stages?"A1.5b Rust/artifact":"A1.5a",f.records.size(),f.spans.size(),f.owners.size(),image_count,reference.size()-invalid,invalid,double(max_error),double(ticks[1]-ticks[0])*1e6/double(frequency));
}

static void run_material_execution_probe(ID3D12Device* dev,ID3D12CommandQueue* queue,ID3D12RootSignature* root,ID3D12PipelineState* pso){
    using namespace rw_material_execution_poc;
    auto f=fixture();std::vector<Pixel> reference;for(const auto& q:f.queries)reference.push_back(expected(f,q));
    f.queries.push_back({100,0,0,0});f.queries.push_back({0,2,0,0});f.queries.push_back({0,0,std::numeric_limits<float>::quiet_NaN(),0});
    for(int i=0;i<3;++i)reference.push_back({0,0,0,-1});
    dispatch_material_execution_probe(dev,queue,root,pso,f,reference);
}
static std::vector<uint8_t> read_material_probe_file(const std::filesystem::path& path,size_t limit){
    std::ifstream in{path,std::ios::binary|std::ios::ate};if(!in)fail("A1.5b fixture open");
    const std::streamoff n=in.tellg();if(n<=0||n>static_cast<std::streamoff>(limit))fail("A1.5b fixture length");
    std::vector<uint8_t> bytes(static_cast<size_t>(n));in.seekg(0);
    if(!in.read(reinterpret_cast<char*>(bytes.data()),static_cast<std::streamsize>(bytes.size())))fail("A1.5b fixture read");return bytes;
}
static void run_bound_material_execution_probe(ID3D12Device* dev,ID3D12CommandQueue* queue,ID3D12RootSignature* root,ID3D12PipelineState* pso,const std::filesystem::path& dir){
    using namespace rw_material_execution_poc;
    const auto bytes=read_material_probe_file(dir/"execution.bin",max_transport_bytes);BoundFixture b;
    if(!parse_bound_fixture(bytes.data(),bytes.size(),b))fail("A1.5b Rust table admission");
    // Keep borrowed stage payloads alive through the fenced GPU readback.
    std::vector<std::vector<uint8_t>> storage;storage.reserve(b.sources.size());
    std::vector<rw_artifact_stage::Packet> packets;packets.reserve(b.sources.size());
    constexpr size_t budget=8ull<<20;size_t total=0;uint64_t total_copy=0;
    for(size_t i=0;i<b.sources.size();++i){
        storage.push_back(read_material_probe_file(dir/("image-"+std::to_string(i)+".bin"),budget));
        if(storage.back().size()>budget-total)fail("A1.5b aggregate transport budget");total+=storage.back().size();
        rw_artifact_stage::Packet packet{};const auto& data=storage.back();
        if(!rw_artifact_stage::parse_packet(data.data(),data.size(),budget,budget,packet)||!exact_artifact_slot(b.sources[i],packet)||!rw_artifact_stage::d3d12::verify_payload_sha256(packet.view()))fail("A1.5b exact artifact binding");
        Layout layout{};if(!plan_layout(packet.header.format,packet.header.width,packet.header.height,budget,budget,layout)||layout.copy_bytes>budget-total_copy)fail("A1.5b copy budget");total_copy+=layout.copy_bytes;
        packets.push_back(packet);
    }
    // The Rust fixture is deliberately exactly two 32x16 mip chains, six roots,
    // 100 owners, all six mips and three explicit invalid queries.
    if(packets.size()!=2||b.fixture.owners.size()!=100||b.fixture.spans.size()!=6||b.fixture.queries.size()!=4203)fail("A1.5b incomplete fixture coverage");
    for(const auto& p:packets)if(p.header.width!=32||p.header.height!=16||p.header.mip_count!=6)fail("A1.5b fixture mip extent");
    size_t qi=0;
    for(uint32_t owner=0;owner<100;++owner)for(uint32_t mip=0;mip<6;++mip)for(float u:{-.75f,-.125f,0.f,.25f,.5f,1.f,1.25f}){
        const auto& q=b.fixture.queries[qi];const auto& e=b.reference[qi++];
        if(q.owner!=owner||q.mip!=mip||q.u!=u||q.v!=.375f-u*.5f||e[3]!=0.f)fail("A1.5b query coverage");
    }
    const auto& q0=b.fixture.queries[qi];const auto& q1=b.fixture.queries[qi+1];const auto& q2=b.fixture.queries[qi+2];
    if(q0.owner!=100||q1.owner!=0||q1.mip!=6||q2.owner!=0||std::isfinite(q2.u))fail("A1.5b invalid query coverage");
    for(size_t i=qi;i<qi+3;++i)if(b.reference[i]!=Pixel{0,0,0,-1})fail("A1.5b invalid query oracle");
    dispatch_material_execution_probe(dev,queue,root,pso,b.fixture,b.reference,&packets);
}
