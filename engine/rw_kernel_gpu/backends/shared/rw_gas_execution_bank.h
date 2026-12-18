#pragma once
// S236 private immutable upload candidate. Exact source geometry, MAS spans,
// per-owner program demand and GAS payload are admitted together. No public
// renderer ABI or live descriptor binding is introduced by this class.
#include "rw_regional_material_plan.h"
#include "../d3d12_raster/rw_raster_backend_abi.h"
#include "rw_property_index_table.h"
#include "../../runtime/dcomp/rw_owned_compiled_material.h"
#include "../../runtime/dcomp/rw_immutable_scene_payload.h"
#include <array>
#include <map>
#include <set>
#include <memory>
#include <utility>
#include <limits>
#include <string>
#include <cmath>
namespace rw_gas_execution {
struct MeshView {const uint32_t* indices;uint32_t index_count,point_count;};
struct PropertyProgram {uint32_t owner,property,program;};
// Trusted managed Host supplies the exact revision and semantic GAS identity
// from the same borrowed RegionalScenePlan. This is a private cache pin, not
// authentication of an arbitrary caller or a substitute for payload checks.
struct ScenePin {
 uint64_t revision{};std::array<uint8_t,32> context{};
 bool valid()const noexcept {for(auto b:context)if(b)return true;return false;}
 bool operator==(const ScenePin& b)const noexcept{return revision==b.revision&&context==b.context;}
};
using Demand=std::map<uint32_t,std::pair<uint32_t,uint32_t>>; // ordinal -> domain,semantic
inline void require(bool b){if(!b)throw std::runtime_error("RW_GAS_CONTEXT_BANK_INVALID");}
class Snapshot {
 std::vector<uint32_t> gas_,vm_,sources_;
 std::vector<PropertyProgram> properties_; // staging-only witness, never GPU authority
 std::vector<uint8_t> indexed_;
 // Shared copies of the existing immutable geometry buffers, not a second
 // geometry allocation. Only the scene-bound capture may reach D3D12 staging.
 std::vector<rw_immutable_scene_payload::Mesh> geometry_;
 std::vector<rw_regional_material_plan::InstanceRow> rows_;
 std::vector<rw_regional_material_plan::Span> spans_;
 ScenePin pin_{};
 struct NativeInstance {uint32_t mesh;std::array<float,16> model;};
 std::vector<NativeInstance> native_instances_;
 std::vector<std::string> native_instance_uids_,native_mesh_uids_;
 bool native_geometry_matches(const RwRasterDrawRequestV1& draw)const{
  if(draw.size!=sizeof(draw)||draw.abi_version!=RW_RASTER_ABI_V1||draw.scene_revision!=pin_.revision||draw.mesh_count!=geometry_.size()||draw.instance_count!=rows_.size()||!draw.meshes||!draw.instances)return false;
  for(size_t i=0;i<geometry_.size();++i){const auto& m=draw.meshes[i];const auto& g=geometry_[i];
   if(!m.positions_xyz||!m.indices||size_t(m.vertex_count)*3u!=g.xyz.size()||m.index_count!=g.triangles.size()||std::memcmp(m.positions_xyz,g.xyz.data(),g.xyz.size()*sizeof(float))||std::memcmp(m.indices,g.triangles.data(),g.triangles.size()*sizeof(uint32_t)))return false;
  }
  for(size_t i=0;i<rows_.size();++i){const auto& d=draw.instances[i];if(d.mesh_index!=rows_[i].mesh_index)return false;for(float v:d.model_column_major)if(!std::isfinite(v))return false;}
  return true;
 }
 static bool valid_uids(const std::vector<std::string>& ids,size_t count){if(ids.size()!=count)return false;std::set<std::string> seen;for(const auto& id:ids)if(id.empty()||id.size()>1024u||!seen.insert(id).second)return false;return true;}
 template<class T> static bool exact(const std::vector<T>& a,const std::vector<T>& b){return a.size()==b.size()&&(a.empty()||std::memcmp(a.data(),b.data(),a.size()*sizeof(T))==0);}
 template<class T> static bool same_buffer(const rw_immutable_scene_payload::Buffer<T>& a,const rw_immutable_scene_payload::Buffer<T>& b){return a.size()==b.size()&&(a.data()==b.data()||(!a.empty()&&std::memcmp(a.data(),b.data(),a.size()*sizeof(T))==0));}
 std::vector<std::shared_ptr<const rw_owned_compiled_material::OwnedImage>> images_;
 static std::shared_ptr<Snapshot> capture_impl(const std::vector<uint32_t>& gas,const rw_material_execution::Request& vm,
  const std::vector<PropertyProgram>& props,const std::vector<rw_regional_material_plan::InstanceRow>& rows,
  const std::vector<rw_regional_material_plan::Span>& spans,const std::vector<MeshView>& meshes,uint32_t owner_count,
  const std::vector<rw_material_execution::RootReference>* canonical_refs){
  using namespace rw_material_execution;
  require(!rows.empty()&&!meshes.empty()&&rows.size()<=20000u&&meshes.size()<=20000u&&owner_count&&owner_count<=20000u&&!props.empty()&&props.size()<=20000u);
  require(vm.owner_count==0u&&vm.slots==nullptr);
  std::vector<RootReference> refs;std::set<std::pair<uint32_t,uint32_t>> keys;
  for(const auto& p:props){require(p.owner<owner_count&&p.property<43u&&rw_property_index::target_spatial(p.property)&&!(p.property>=27u&&p.property<=29u)&&keys.emplace(p.owner,p.property).second);const auto k=rw_property_index::program_kind(p.property);require(k!=0u);refs.push_back({p.program,k});}
  require(structure_context_bank(vm,canonical_refs?*canonical_refs:refs));
  std::map<uint32_t,Demand> demands;
  for(const auto& p:props){const auto s=vm.spans[p.program];bool has_gas=false;
   for(uint32_t j=0;j<s.count;++j){const auto& rec=vm.records[s.first+j];if(rec.meta[0]!=13u)continue;has_gas=true;
    const uint32_t ordinal=rec.meta[5],packed=rec.meta[6];const auto type=std::make_pair(packed&1u,(packed>>1)==5u?1u:0u);
    auto& d=demands[p.owner];const auto existing=d.emplace(ordinal,type);require(existing.second||existing.first->second==type);
   }require(has_gas);
  }
  for(const auto& d:demands){uint32_t next=0;for(const auto& v:d.second){require(v.first==next++);}}
  std::vector<uint32_t> mesh_triangles;size_t attr_count=0;
  for(const auto& m:meshes){require(m.indices&&m.index_count&&m.index_count%3u==0u&&m.point_count);mesh_triangles.push_back(m.index_count/3u);}
  for(const auto& r:rows){require(r.attribute_count<=2048u-attr_count);attr_count+=r.attribute_count;}
  rw_regional_material_plan::validate(rows.data(),rows.size(),spans.data(),spans.size(),mesh_triangles.data(),meshes.size(),owner_count,attr_count);
  require(gas.size()>=8u&&gas.size()<=4u*1024u*1024u&&gas[0]==0x47415301u&&gas[1]==rows.size()&&gas[2]==meshes.size()&&gas[3]&&gas[3]<=65536u&&gas[4]<=2097152u&&gas[5]<=262144u&&!gas[6]&&!gas[7]);
  const uint32_t ni=gas[1],nm=gas[2],nb=gas[3],nx=gas[4],nv=gas[5];
  const size_t mb=8u+4u*ni,bb=mb+4u*nm,ib=bb+8u*nb,vb=ib+nx;
  require(vb+nv==gas.size());
  std::set<uint32_t> seen_owners,point_meshes;
  // Value blocks may be reused only within the same instance and with
  // identical extent/type; no partial overlap or unreferenced payload.
  struct ValueRange {uint32_t end,instance,domain,semantic;};
  std::map<uint32_t,ValueRange> value_ranges;
  uint32_t next_binding=0;
  for(uint32_t i=0;i<ni;++i){const auto& r=rows[i];const size_t ip=8u+4u*i;
   require(gas[ip]==r.mesh_index&&gas[ip+1]==r.primitive_count&&gas[ip+2]==next_binding&&gas[ip+3]<=nb-next_binding);
   const uint32_t end=next_binding+gas[ip+3];std::set<uint32_t> owners;
   for(uint32_t j=0;j<r.span_count;++j)owners.insert(spans[r.first_span+j].owner_index);
   for(uint32_t owner:owners){const auto it=demands.find(owner);if(it==demands.end())continue;seen_owners.insert(owner);
    for(const auto& d:it->second){require(next_binding<end);const size_t bp=bb+8u*next_binding++;
     const uint32_t domain=d.second.first,semantic=d.second.second,arity=semantic==0u?4u:1u;
     const uint32_t n=domain==0u?meshes[r.mesh_index].point_count:meshes[r.mesh_index].index_count;
     const uint32_t first=gas[bp+4];require(gas[bp]==owner&&gas[bp+1]==d.first&&gas[bp+2]==domain&&gas[bp+3]==semantic&&gas[bp+5]==n&&!gas[bp+6]&&!gas[bp+7]&&first<=nv&&n<=(nv-first)/arity);
     if(domain==0u)point_meshes.insert(r.mesh_index);
     const uint32_t last=first+n*arity;const auto added=value_ranges.emplace(first,ValueRange{last,i,domain,semantic});
     if(!added.second){const auto& old=added.first->second;require(old.end==last&&old.instance==i&&old.domain==domain&&old.semantic==semantic);}
     else for(uint32_t k=0;k<n*arity;++k){const float v=rwGasFloat(gas[vb+first+k]);require(rwGasFinite(v)&&v>=0.f&&((semantic==0u&&k%4u!=3u)||v<=1.f));}
    }
   }
   require(next_binding==end);
  }
  require(next_binding==nb&&seen_owners.size()==demands.size());
  uint32_t next_index=0;
  for(uint32_t m=0;m<nm;++m){const auto& mesh=meshes[m];const size_t mp=mb+4u*m;const uint32_t n=point_meshes.count(m)?mesh.index_count:0u;
   require(gas[mp]==next_index&&gas[mp+1]==n&&gas[mp+2]==mesh.point_count&&!gas[mp+3]&&n<=nx-next_index);
   for(uint32_t k=0;k<n;++k){require(mesh.indices[k]<mesh.point_count&&gas[ib+next_index+k]==mesh.indices[k]);}next_index+=n;
  }
  require(next_index==nx);uint32_t next_value=0;
  for(const auto& v:value_ranges){require(v.first==next_value);next_value=v.second.end;}require(next_value==nv);
  auto result=std::make_shared<Snapshot>();result->gas_=gas;result->vm_=gpu_words(&vm,true);result->properties_=props;
  if(vm.source_count)result->sources_.assign(vm.sources,vm.sources+vm.source_count);
  return result;
 }
public:
 // The old staging entry is retained for isolated numeric tests only.
 static std::shared_ptr<const Snapshot> capture(const std::vector<uint32_t>& gas,const rw_material_execution::Request& vm,
  const std::vector<PropertyProgram>& props,const std::vector<rw_regional_material_plan::InstanceRow>& rows,
  const std::vector<rw_regional_material_plan::Span>& spans,const std::vector<MeshView>& meshes,uint32_t owner_count){
  return capture_impl(gas,vm,props,rows,spans,meshes,owner_count,nullptr);
 }
 /// Real contextual candidate: canonical property rows are the sole program
 /// authority. All ordinary Fixed/Dynamic and GAS programs share the same
 /// validated resources. No legacy slots, independent property dispatch, or
 /// context-free fallback. Does NOT grant ordinary renderer admission.
 static std::shared_ptr<const Snapshot> capture_indexed(const std::vector<uint32_t>& gas,const rw_compiled_material::Request& packet,
  const std::vector<rw_regional_material_plan::InstanceRow>& rows,const std::vector<rw_regional_material_plan::Span>& spans,
  const std::vector<MeshView>& meshes,const Snapshot* previous=nullptr,const rw_owned_compiled_material::Snapshot* ordinary_previous=nullptr){
  namespace pi=rw_property_index;namespace cm=rw_compiled_material;namespace ex=rw_material_execution;
  constexpr uint64_t total=512ull*1024u*1024u;
  require(packet.max_total_tight<=total&&packet.max_total_copy<=total&&packet.execution&&packet.indexed_size&&!packet.maps&&cm::image_bank_admitted(packet));
  const auto& vm=*packet.execution;require(vm.owner_count==0u&&!vm.slots);
  cm::ImageUse used{};std::vector<ex::RootReference> refs;
  require(cm::collect_indexed_references(packet,used,refs,true)&&ex::structure_context_bank(vm,refs)&&cm::execution_sources(packet,used)&&cm::all_images_used(packet,used));
  // Ordinary admission stays unchanged; the private GAS route admits World Coat and bounded neutral/Fixed-TS World Base.
  std::vector<PropertyProgram> props;
  const auto* bytes=packet.indexed;const auto len=size_t(packet.indexed_size);
  std::array<bool,ex::max_programs> contextual{};
  for(uint32_t p=0;p<vm.program_count;++p){const auto s=vm.spans[p];for(uint32_t j=0;j<s.count;++j)contextual[p]=contextual[p]||vm.records[s.first+j].meta[0]==13u;}
  for(uint32_t owner=0;owner<packet.instance_count;++owner){cm::OwnerProjection projection;
   require(cm::project_indexed_owner(bytes,len,owner,true,projection,true)==cm::OwnerProjectionState::active);
   for(uint32_t id=0;id<pi::count;++id){pi::Record record{};require(pi::lookup(bytes,len,owner,id,record)==pi::Lookup::present);
    if(record.tag==3u&&contextual[record.index])props.push_back({owner,id,record.index});}
  }
  auto out=capture_impl(gas,vm,props,rows,spans,meshes,packet.instance_count,&refs);
  out->indexed_.assign(bytes,bytes+len);out->properties_.clear(); // canonical bank alone
  out->rows_=rows;out->spans_=spans;
  for(uint32_t i=0;i<packet.image_count;++i){const auto& im=packet.images[i];const auto& a=im.artifact;
   require(a.max_tight<=96ull*1024u*1024u&&a.max_copy<=100ull*1024u*1024u&&a.max_texture_allocation<=128ull*1024u*1024u&&a.max_upload_allocation<=128ull*1024u*1024u);
   std::shared_ptr<const rw_owned_compiled_material::OwnedImage> hit;
   if(previous)for(const auto& old:previous->images_)if(old->matches(im)){hit=old;break;}
   if(!hit&&ordinary_previous)for(const auto& old:ordinary_previous->images)if(old->matches(im)){hit=old;break;}
   out->images_.push_back(hit?hit:std::make_shared<const rw_owned_compiled_material::OwnedImage>(im));
  }
  return out;
 }
 // Use the existing scene's exact immutable payloads. Capturing the
 // buffers shares storage; no tessellation, remesh or additional vertex copy.
 static std::shared_ptr<const Snapshot> capture_scene_indexed(const std::vector<uint32_t>& gas,const rw_compiled_material::Request& packet,
  const std::vector<rw_regional_material_plan::InstanceRow>& rows,const std::vector<rw_regional_material_plan::Span>& spans,
  const std::vector<rw_immutable_scene_payload::Mesh>& geometry,const ScenePin& pin,const Snapshot* previous=nullptr,const rw_owned_compiled_material::Snapshot* ordinary_previous=nullptr){
  require(pin.valid());
  std::vector<MeshView> views;views.reserve(geometry.size());
  for(const auto& m:geometry){require(m.xyz.size()%3u==0u&&m.xyz.size()/3u<=UINT32_MAX&&m.triangles.size()<=UINT32_MAX);
   views.push_back({m.triangles.data(),uint32_t(m.triangles.size()),uint32_t(m.xyz.size()/3u)});}
  // capture_indexed returns immutable ownership; only this constructor can
  // add the exact geometry proof before exposing the new candidate.
  auto out=std::const_pointer_cast<Snapshot>(capture_indexed(gas,packet,rows,spans,views,previous,ordinary_previous));
  out->geometry_=geometry;out->pin_=pin;return out;
 }
 // Exact native draw correspondence, in addition to the trusted semantic pin.
 static std::shared_ptr<const Snapshot> capture_native_indexed(const std::vector<uint32_t>& gas,const rw_compiled_material::Request& packet,
  const std::vector<rw_regional_material_plan::InstanceRow>& rows,const std::vector<rw_regional_material_plan::Span>& spans,
  const std::vector<rw_immutable_scene_payload::Mesh>& geometry,const ScenePin& pin,const RwRasterDrawRequestV1& draw,
  const std::vector<std::string>& instance_uids,const std::vector<std::string>& mesh_uids,const Snapshot* previous=nullptr,const rw_owned_compiled_material::Snapshot* ordinary_previous=nullptr){
  auto out=std::const_pointer_cast<Snapshot>(capture_scene_indexed(gas,packet,rows,spans,geometry,pin,previous,ordinary_previous));
  require(out->native_geometry_matches(draw)&&valid_uids(instance_uids,rows.size())&&valid_uids(mesh_uids,geometry.size()));
  out->native_instance_uids_=instance_uids;out->native_mesh_uids_=mesh_uids;
  for(size_t i=0;i<rows.size();++i){NativeInstance n{};n.mesh=draw.instances[i].mesh_index;std::memcpy(n.model.data(),draw.instances[i].model_column_major,sizeof(float)*16u);out->native_instances_.push_back(n);}
  return out;
 }
 bool native_bound()const noexcept{return scene_bound()&&!native_instances_.empty();}
 bool matches_native_draw(const RwRasterDrawRequestV1& draw,const std::vector<std::string>& instance_uids,const std::vector<std::string>& mesh_uids)const{
  if(!native_bound()||native_instance_uids_!=instance_uids||native_mesh_uids_!=mesh_uids||!native_geometry_matches(draw))return false;
  for(size_t i=0;i<native_instances_.size();++i){const auto& d=draw.instances[i];const auto& n=native_instances_[i];if(n.mesh!=d.mesh_index||std::memcmp(n.model.data(),d.model_column_major,16u*sizeof(float)))return false;}
  return true;
 }
 bool scene_bound()const noexcept{return canonical()&&!geometry_.empty()&&pin_.valid();}
 const ScenePin& pin()const noexcept{return pin_;}
 size_t attribute_count()const noexcept{size_t count=0;for(const auto& row:rows_)count+=row.attribute_count;return count;}
 bool matches_regional(const rw_regional_material_plan::InstanceRow* rows,size_t row_count,const rw_regional_material_plan::Span* spans,size_t span_count,size_t owner_count)const noexcept{
  return native_bound()&&rows&&spans&&row_count==rows_.size()&&span_count==spans_.size()&&owner_count==rw_property_index::word(indexed_.data(),2u)&&
   std::memcmp(rows,rows_.data(),rows_.size()*sizeof(rows_[0]))==0&&std::memcmp(spans,spans_.data(),spans_.size()*sizeof(spans_[0]))==0;
 }
 // Resolve real source hit against captured MAS, never the caller's claimed
 // owner alone. Range comes from the actual admitted draw or original BLAS.
 RWGasHit hit(uint32_t instance,uint32_t mesh,uint32_t first,uint32_t count,uint32_t primitive,uint32_t owner,float b0,float b1,float b2)const{
  require(scene_bound()&&instance<rows_.size());const auto& row=rows_[instance];
  require(rw_regional_material_plan::resolve(row,spans_.data(),spans_.size(),mesh,first,count,primitive)==owner);
  const float sum=b0+b1+b2;require(rwGasFinite(b0)&&rwGasFinite(b1)&&rwGasFinite(b2)&&b0>=0.f&&b1>=0.f&&b2>=0.f&&b0<=1.f&&b1<=1.f&&b2<=1.f&&sum>=.999998f&&sum<=1.000002f);
  return {instance,mesh,first+primitive,owner,b0,b1,b2};
 }
 bool matches_scene(const std::vector<rw_regional_material_plan::InstanceRow>& rows,const std::vector<rw_regional_material_plan::Span>& spans,const std::vector<rw_immutable_scene_payload::Mesh>& geometry,const ScenePin& pin)const{
  if(!scene_bound()||!(pin_==pin)||!exact(rows_,rows)||!exact(spans_,spans)||geometry_.size()!=geometry.size())return false;
  for(size_t i=0;i<geometry.size();++i)if(!same_buffer(geometry_[i].xyz,geometry[i].xyz)||!same_buffer(geometry_[i].triangles,geometry[i].triangles))return false;
  return true;
 }
 bool canonical()const noexcept{return !indexed_.empty();}
 const std::vector<uint8_t>& indexed()const noexcept{return indexed_;}
 const std::vector<std::shared_ptr<const rw_owned_compiled_material::OwnedImage>>& images()const noexcept{return images_;}
 const std::vector<uint32_t>& gas()const noexcept{return gas_;}
 const std::vector<uint32_t>& vm()const noexcept{return vm_;}
 const std::vector<uint32_t>& sources()const noexcept{return sources_;}
 const std::vector<PropertyProgram>& properties()const noexcept{return properties_;}
};
}
