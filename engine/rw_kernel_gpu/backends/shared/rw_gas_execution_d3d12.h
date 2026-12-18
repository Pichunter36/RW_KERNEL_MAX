#pragma once
// S236 private D3D12 binding candidate. No public renderer export or target admission.
// Existing renderer residency supplies exact fenced textures; ordinary roots remain unchanged.
#include <algorithm>
#include <d3dcompiler.h>
#include "rw_gas_execution_bank.h"
#include "rw_gas_execution_layout.h"
#include "../d3d12_raster/material_execution/rw_material_execution_d3d12.h"
#include "../d3d12_raster/typed_texture/rw_d3d12_artifact_stage.h"
namespace rw_gas_execution::d3d12 {
using Microsoft::WRL::ComPtr;
using rw_typed_texture::d3d12::heap;
using rw_typed_texture::d3d12::buffer_desc;
// Derived from the actual ordinary root descriptors, not a parallel signature.
inline ComPtr<ID3D12RootSignature> serialize_root(ID3D12Device* device,const D3D12_ROOT_SIGNATURE_DESC& desc){
 ComPtr<ID3DBlob> sig,error;ComPtr<ID3D12RootSignature> root;
 if(FAILED(D3D12SerializeRootSignature(&desc,D3D_ROOT_SIGNATURE_VERSION_1,sig.GetAddressOf(),error.GetAddressOf()))||
    FAILED(device->CreateRootSignature(0,sig->GetBufferPointer(),sig->GetBufferSize(),IID_PPV_ARGS(root.GetAddressOf()))))throw std::runtime_error("RW_GAS_ROOT_CANDIDATE_FAILED");
 return root;
}
inline ComPtr<ID3D12RootSignature> raster_root(ID3D12Device* device,D3D12_ROOT_SIGNATURE_DESC desc){
 require(desc.NumParameters==4u&&desc.pParameters&&desc.pParameters[0].Constants.Num32BitValues==rw_raster_material_records::root_constant_dwords);
 D3D12_ROOT_PARAMETER p[5]{};std::copy_n(desc.pParameters,4,p);
 require(p[3].ParameterType==D3D12_ROOT_PARAMETER_TYPE_DESCRIPTOR_TABLE&&p[3].DescriptorTable.NumDescriptorRanges==1u);
 D3D12_DESCRIPTOR_RANGE range=*p[3].DescriptorTable.pDescriptorRanges;
 require(range.RangeType==D3D12_DESCRIPTOR_RANGE_TYPE_SRV&&range.BaseShaderRegister==9u&&range.NumDescriptors==layout::raster_dynamic_count(false));
 range.NumDescriptors=layout::raster_dynamic_count(true);p[3].DescriptorTable.pDescriptorRanges=&range;
 p[4].ParameterType=D3D12_ROOT_PARAMETER_TYPE_CBV;p[4].Descriptor.ShaderRegister=2u;p[4].ShaderVisibility=D3D12_SHADER_VISIBILITY_PIXEL;
 desc.NumParameters=5u;desc.pParameters=p;return serialize_root(device,desc);
}
inline ComPtr<ID3D12RootSignature> dxr_root(ID3D12Device* device,D3D12_ROOT_SIGNATURE_DESC desc){
 require(desc.NumParameters==11u&&desc.pParameters&&desc.pParameters[1].ParameterType==D3D12_ROOT_PARAMETER_TYPE_DESCRIPTOR_TABLE&&desc.pParameters[1].DescriptorTable.NumDescriptorRanges==6u);
 D3D12_ROOT_PARAMETER p[11]{};std::copy_n(desc.pParameters,11,p);
 D3D12_DESCRIPTOR_RANGE ranges[6]{};std::copy_n(p[1].DescriptorTable.pDescriptorRanges,6,ranges);
 require(ranges[5].RangeType==D3D12_DESCRIPTOR_RANGE_TYPE_SRV&&ranges[5].BaseShaderRegister==126u&&ranges[5].NumDescriptors==layout::dxr_dynamic_count(false));
 ranges[5].NumDescriptors=layout::dxr_dynamic_count(true);p[1].DescriptorTable.pDescriptorRanges=ranges;
 desc.pParameters=p;return serialize_root(device,desc);
}
struct ImageLease {
 std::shared_ptr<const rw_owned_compiled_material::OwnedImage> image;
 ComPtr<ID3D12Resource> resource;
 // A live, completed lease from existing renderer residency. The binding
 // cannot independently prove GPU contents or queue state from metadata.
 ComPtr<ID3D12Fence> fence;
 uint64_t completed_fence{};
};
class Binding {
 ComPtr<ID3D12Device> device_;
 std::shared_ptr<const Snapshot> source_;
 std::vector<ImageLease> images_;
 ComPtr<ID3D12Resource> vm_,indexed_,gas_;
 static void checked(HRESULT hr){if(FAILED(hr))throw std::runtime_error("RW_GAS_D3D12_BINDING_FAILED");}
 static bool same_device(ID3D12Device* a,ID3D12DeviceChild* b){
  ComPtr<ID3D12Device> d;ComPtr<IUnknown> x,y;
  return a&&b&&SUCCEEDED(b->GetDevice(IID_PPV_ARGS(d.GetAddressOf())))&&SUCCEEDED(a->QueryInterface(IID_PPV_ARGS(x.GetAddressOf())))&&SUCCEEDED(d.As(&y))&&x.Get()==y.Get();
 }
 static ComPtr<ID3D12Resource> upload(ID3D12Device* device,const void* bytes,size_t size,uint64_t& remaining){
  require(bytes&&size&&size%4u==0u&&size<=64u*1024u*1024u);
  const auto desc=buffer_desc(size);const auto alloc=device->GetResourceAllocationInfo(0,1,&desc);
  require(alloc.SizeInBytes&&alloc.SizeInBytes<=remaining);remaining-=alloc.SizeInBytes;
  const auto hp=heap(D3D12_HEAP_TYPE_UPLOAD);ComPtr<ID3D12Resource> out;
  checked(device->CreateCommittedResource(&hp,D3D12_HEAP_FLAG_NONE,&desc,D3D12_RESOURCE_STATE_GENERIC_READ,nullptr,IID_PPV_ARGS(out.GetAddressOf())));
  void* mapped=nullptr;const D3D12_RANGE no_read{0,0};checked(out->Map(0,&no_read,&mapped));
  std::memcpy(mapped,bytes,size);const D3D12_RANGE written{0,size};out->Unmap(0,&written);return out;
 }
 void raw_srv(ID3D12Resource* resource,D3D12_CPU_DESCRIPTOR_HANDLE cpu)const{
  D3D12_SHADER_RESOURCE_VIEW_DESC d{};d.Format=DXGI_FORMAT_R32_TYPELESS;d.ViewDimension=D3D12_SRV_DIMENSION_BUFFER;d.Shader4ComponentMapping=D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING;d.Buffer.NumElements=static_cast<UINT>(resource->GetDesc().Width/4u);d.Buffer.Flags=D3D12_BUFFER_SRV_FLAG_RAW;
  device_->CreateShaderResourceView(resource,&d,cpu);
 }
public:
 static constexpr uint32_t fixed_descriptor_count=rw_material_resources::image_limit;
 static std::shared_ptr<const Binding> create(ID3D12Device* device,std::shared_ptr<const Snapshot> source,std::vector<ImageLease> leases){
  require(device&&source&&source->native_bound()&&leases.size()==source->images().size());
  for(size_t i=0;i<leases.size();++i){const auto& lease=leases[i];const auto& expected=source->images()[i];
   require(lease.image&&lease.resource&&lease.completed_fence&&lease.fence&&lease.completed_fence!=UINT64_MAX&&expected->matches(lease.image->view())&&same_device(device,lease.resource.Get())&&same_device(device,lease.fence.Get()));
   const auto completed=lease.fence->GetCompletedValue();require(completed!=UINT64_MAX&&completed>=lease.completed_fence&&SUCCEEDED(device->GetDeviceRemovedReason()));
   const auto a=expected->view();if(!rw_artifact_stage::d3d12::verify_payload_sha256(rw_artifact_ffi::view(a.artifact)))throw std::runtime_error("RW_GAS_BINDING_IMAGE_HASH");
   const auto d=lease.resource->GetDesc();const auto& h=expected->header;
   require(d.Dimension==D3D12_RESOURCE_DIMENSION_TEXTURE2D&&d.Width==h.width&&d.Height==h.height&&d.MipLevels==h.mip_count&&d.DepthOrArraySize==1&&d.SampleDesc.Count==1&&d.Format==rw_typed_texture::d3d12::dxgi_format(h.format));
  }
  auto out=std::make_shared<Binding>();out->device_=device;out->source_=std::move(source);out->images_=std::move(leases);
  uint64_t remaining=64ull*1024u*1024u;
  const auto& vm=out->source_->vm();const auto& indexed=out->source_->indexed();const auto& gas=out->source_->gas();
  out->vm_=upload(device,vm.data(),vm.size()*4u,remaining);out->indexed_=upload(device,indexed.data(),indexed.size(),remaining);out->gas_=upload(device,gas.data(),gas.size()*4u,remaining);
  return out;
 }
 // The caller supplies a fully populated CPU-only staging heap for the
 // existing non-material descriptors. GAS uses the existing target layout.
 // Never copy FROM a shader-visible heap or overwrite an in-flight table.
 void write_tables(ID3D12DescriptorHeap* cpu_heap,layout::Table table,
  const std::vector<rw_regional_material_plan::InstanceRow>& rows,const std::vector<rw_regional_material_plan::Span>& spans,const std::vector<rw_immutable_scene_payload::Mesh>& geometry,const ScenePin& pin,const RwRasterDrawRequestV1& draw,const std::vector<std::string>& instance_uids,const std::vector<std::string>& mesh_uids)const{
  if(!source_->matches_scene(rows,spans,geometry,pin)||!source_->matches_native_draw(draw,instance_uids,mesh_uids))throw std::runtime_error("RW_GAS_BINDING_SCENE_WITNESS");
  if(!cpu_heap||!same_device(device_.Get(),cpu_heap)||!layout::target_table(table))throw std::runtime_error("RW_GAS_BINDING_HEAP_IDENTITY");
  const auto desc=cpu_heap->GetDesc();
  if(desc.Type!=D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV||desc.Flags!=D3D12_DESCRIPTOR_HEAP_FLAG_NONE||desc.NumDescriptors!=table.count)throw std::runtime_error("RW_GAS_BINDING_HEAP_LAYOUT");
  const auto step=device_->GetDescriptorHandleIncrementSize(desc.Type);const auto first=cpu_heap->GetCPUDescriptorHandleForHeapStart();
  auto at=[&](uint32_t slot){return D3D12_CPU_DESCRIPTOR_HANDLE{first.ptr+SIZE_T(slot)*step};};
  rw_material_execution::Request view{};view.source_count=static_cast<uint32_t>(source_->sources().size());view.sources=source_->sources().data();
  rw_material_execution::bind(device_.Get(),at(table.vm_index.first),vm_.Get(),&view,[&](uint32_t i){return images_[i].resource.Get();});
  raw_srv(indexed_.Get(),at(table.vm_index.first+1u+rw_material_execution::max_images));raw_srv(gas_.Get(),at(table.gas.first));
  for(uint32_t i=0;i<fixed_descriptor_count;++i){ID3D12Resource* image=i<images_.size()?images_[i].resource.Get():nullptr;
   D3D12_SHADER_RESOURCE_VIEW_DESC srv{};srv.Format=image?image->GetDesc().Format:DXGI_FORMAT_R32G32B32A32_FLOAT;srv.ViewDimension=D3D12_SRV_DIMENSION_TEXTURE2D;srv.Shader4ComponentMapping=D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING;srv.Texture2D.MipLevels=image?image->GetDesc().MipLevels:1u;
   device_->CreateShaderResourceView(image,&srv,at(table.fixed.first+i));
  }
 }
 // Publish into a fresh heap; its owner must retain the Binding and all
 // non-GAS resources through the existing renderer's confirmed submit fence.
 ComPtr<ID3D12DescriptorHeap> publish(ID3D12DescriptorHeap* staging,layout::Table table,
  const std::vector<rw_regional_material_plan::InstanceRow>& rows,const std::vector<rw_regional_material_plan::Span>& spans,const std::vector<rw_immutable_scene_payload::Mesh>& geometry,const ScenePin& pin,const RwRasterDrawRequestV1& draw,const std::vector<std::string>& instance_uids,const std::vector<std::string>& mesh_uids)const{
  write_tables(staging,table,rows,spans,geometry,pin,draw,instance_uids,mesh_uids);
  D3D12_DESCRIPTOR_HEAP_DESC desc=staging->GetDesc();desc.Flags=D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE;
  ComPtr<ID3D12DescriptorHeap> result;checked(device_->CreateDescriptorHeap(&desc,IID_PPV_ARGS(result.GetAddressOf())));
  device_->CopyDescriptorsSimple(desc.NumDescriptors,result->GetCPUDescriptorHandleForHeapStart(),staging->GetCPUDescriptorHandleForHeapStart(),desc.Type);
  if(FAILED(device_->GetDeviceRemovedReason()))throw std::runtime_error("RW_GAS_BINDING_DEVICE_REMOVED");return result;
 }
 const Snapshot& source()const noexcept{return *source_;}
};
}
