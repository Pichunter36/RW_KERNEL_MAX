// Included by the existing hardware probe executable; no second renderer.
#include "rw_optical_reference_fixture.h"
static ComPtr<ID3D12RootSignature> optical_reference_root_signature(ID3D12Device* dev){
 D3D12_ROOT_PARAMETER params[3]{};params[0].ParameterType=D3D12_ROOT_PARAMETER_TYPE_SRV;params[1].ParameterType=D3D12_ROOT_PARAMETER_TYPE_UAV;params[2].ParameterType=D3D12_ROOT_PARAMETER_TYPE_32BIT_CONSTANTS;params[2].Constants.Num32BitValues=1;
 D3D12_ROOT_SIGNATURE_DESC desc{};desc.NumParameters=3;desc.pParameters=params;
 ComPtr<ID3DBlob> blob,errors;check(D3D12SerializeRootSignature(&desc,D3D_ROOT_SIGNATURE_VERSION_1,blob.GetAddressOf(),errors.GetAddressOf()),"MG02R root serialize");ComPtr<ID3D12RootSignature> root;check(dev->CreateRootSignature(0,blob->GetBufferPointer(),blob->GetBufferSize(),IID_PPV_ARGS(root.GetAddressOf())),"MG02R root create");return root;
}
static void run_optical_reference_probe(ID3D12Device* dev,ID3D12CommandQueue* queue,ID3D12RootSignature* root,ID3D12PipelineState* pso,const std::filesystem::path& fixture_dir){
 using namespace rw_optical_reference_qa;
 auto cases=wire_cases();
 if(!fixture_dir.empty()){
  constexpr size_t native_count=8;constexpr size_t native_bytes=native_count*sizeof(UniformRow);
  const auto native=read_material_probe_file(fixture_dir/"pbr_uniform.bin",native_bytes);
  if(native.size()!=native_bytes)fail("MG02R fresh Rust property fixture size");
  for(size_t i=0;i<native_count;++i){const auto* row=native.data()+i*sizeof(UniformRow);
   if(std::memcmp(row,&cases[i].query.material,sizeof(UniformRow))!=0)fail("MG02R Rust/C++ property carrier mismatch");
   std::memcpy(&cases[i].query.material,row,sizeof(UniformRow));
  }
  std::puts("[PASS] MG02R 8 fresh Rust Uniform rows exact byte parity; uploading native bytes");
 }else std::puts("[INFO] MG02R standalone independent C++ fixture only; no Rust carrier qualification");
 const UINT count=static_cast<UINT>(cases.size());const UINT64 query_bytes=count*sizeof(WireQuery),result_bytes=count*sizeof(Result);
 auto queries=make_buffer(dev,query_bytes,D3D12_HEAP_TYPE_UPLOAD,D3D12_RESOURCE_STATE_GENERIC_READ);
 void* ptr=nullptr;const D3D12_RANGE empty{0,0};check(queries->Map(0,&empty,&ptr),"MG02R query map");if(!ptr)fail("MG02R null query map");for(UINT i=0;i<count;++i)std::memcpy(static_cast<uint8_t*>(ptr)+i*sizeof(WireQuery),&cases[i].query,sizeof(WireQuery));const D3D12_RANGE written{0,static_cast<SIZE_T>(query_bytes)};queries->Unmap(0,&written);
 auto output=make_buffer(dev,result_bytes,D3D12_HEAP_TYPE_DEFAULT,D3D12_RESOURCE_STATE_UNORDERED_ACCESS,D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS);auto readback=make_buffer(dev,result_bytes,D3D12_HEAP_TYPE_READBACK,D3D12_RESOURCE_STATE_COPY_DEST);
 ComPtr<ID3D12CommandAllocator> allocator;check(dev->CreateCommandAllocator(D3D12_COMMAND_LIST_TYPE_DIRECT,IID_PPV_ARGS(allocator.GetAddressOf())),"MG02R allocator");ComPtr<ID3D12GraphicsCommandList> list;check(dev->CreateCommandList(0,D3D12_COMMAND_LIST_TYPE_DIRECT,allocator.Get(),pso,IID_PPV_ARGS(list.GetAddressOf())),"MG02R list");
 list->SetComputeRootSignature(root);list->SetComputeRootShaderResourceView(0,queries->GetGPUVirtualAddress());list->SetComputeRootUnorderedAccessView(1,output->GetGPUVirtualAddress());list->SetComputeRoot32BitConstant(2,count,0);list->Dispatch((count+63)/64,1,1);
 auto barrier=transition(output.Get(),D3D12_RESOURCE_STATE_UNORDERED_ACCESS,D3D12_RESOURCE_STATE_COPY_SOURCE);list->ResourceBarrier(1,&barrier);list->CopyBufferRegion(readback.Get(),0,output.Get(),0,result_bytes);check(list->Close(),"MG02R close");
 ComPtr<ID3D12Fence> fence;check(dev->CreateFence(0,D3D12_FENCE_FLAG_NONE,IID_PPV_ARGS(fence.GetAddressOf())),"MG02R fence");HANDLE event=CreateEventW(nullptr,FALSE,FALSE,nullptr);if(!event)fail("MG02R event");ID3D12CommandList* lists[]={list.Get()};queue->ExecuteCommandLists(1,lists);check(queue->Signal(fence.Get(),1),"MG02R signal");check(fence->SetEventOnCompletion(1,event),"MG02R event completion");if(WaitForSingleObject(event,30000)!=WAIT_OBJECT_0)fail("MG02R fence timeout");CloseHandle(event);check(dev->GetDeviceRemovedReason(),"MG02R device removed");if(fence->GetCompletedValue()!=1)fail("MG02R incomplete fence");
 const D3D12_RANGE range{0,static_cast<SIZE_T>(result_bytes)};ptr=nullptr;check(readback->Map(0,&range,&ptr),"MG02R readback");if(!ptr)fail("MG02R null readback");float max_error=0;
 for(UINT i=0;i<count;++i){Result actual{};std::memcpy(&actual,static_cast<const uint8_t*>(ptr)+i*sizeof(Result),sizeof(Result));if(!matches(actual,cases[i].expected,max_error)){std::fprintf(stderr,"[FAIL] MG02R %s\n",cases[i].name);fail("MG02R optical reference parity");}std::printf("[PASS] MG02R %s\n",cases[i].name);}
 readback->Unmap(0,&empty);std::printf("[PASS] MG02R hardware optical arithmetic cases=%u max_error=%.8g (NOT scene/BSDF acceptance)\n",count,double(max_error));
}
