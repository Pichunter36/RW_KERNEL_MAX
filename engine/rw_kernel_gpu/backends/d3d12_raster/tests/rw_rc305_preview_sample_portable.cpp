#include "../../../runtime/dcomp/rw_owned_compiled_material.h"
#include "../../../adapters/raster_dcomp/rw08_material_preview_geometry.h"
#include "../../../adapters/raster_dcomp/rw08_preview_material_mapping.h"
#include "../rw_authored_material_mesh.h"
#include "../rw_raster_backend_abi.h"
#include "rw_relay_material_qa.h"
#include <cassert>
#include <iostream>
#include <limits>
#include <map>
#include <string>
using namespace rw08_preview;
static bool near(float a,float b){return std::abs(a-b)<1.e-4f;}
static void prove(uint32_t shape,uint32_t mode,float u,float v){
 auto s=sample(shape,mode,u,v);
 assert(s.corner_uv.size()==2*s.face.indices.size());
 auto p=rw_authored_material_mesh::build(s.face.xyz.data(),uint32_t(s.face.xyz.size()/3),s.face.indices.data(),uint32_t(s.face.indices.size()),{s.corner_uv.data(),s.face.indices.size(),rw_authored_material_mesh::Units::MetricMetres,1000.f});
 assert(p.gradients.size()==s.face.indices.size()/3);
 for(size_t i=0;i<p.raster.vertices.size();++i){const auto& vert=p.raster.vertices[i];
   assert(near(vert.uv_metric[0],s.corner_uv[2*i]));assert(near(vert.uv_metric[1],s.corner_uv[2*i+1]));
   assert(vert.uv_metric[0]>=-1.e-6f&&vert.uv_metric[1]>=-1.e-6f);
   if(mode==1){assert(vert.uv_metric[0]<=u*.001f+1.e-6f&&vert.uv_metric[1]<=v*.001f+1.e-6f);}
   for(float a:vert.material_frame.tangent)assert(std::isfinite(a));
   for(float a:vert.material_frame.bitangent)assert(std::isfinite(a));
 }
 if(shape==4||shape==5){
   const float factor=mode==1?1.f:2.f;
   assert(near(s.face.xyz[3]-s.face.xyz[0],u*factor));assert(near(s.face.xyz[7]-s.face.xyz[1],v*factor));
   assert(near(s.corner_uv[0],0)&&near(s.corner_uv[1],v*.001f*factor));
   assert(near(s.corner_uv[2],u*.001f*factor)&&near(s.corner_uv[3],v*.001f*factor));
   assert(near(s.corner_uv[4],u*.001f*factor)&&near(s.corner_uv[5],0));
   assert(p.raster.vertices[0].normal[2]>.99f);
   assert(p.raster.vertices[0].material_frame.tangent[0]>.99f);
   assert(p.raster.vertices[0].material_frame.bitangent[1]<-.99f);
 }
 if(shape==5){assert(s.backing.indices.size()==30);auto b=rw_raster_autosmooth::build(s.backing.xyz.data(),uint32_t(s.backing.xyz.size()/3),s.backing.indices.data(),uint32_t(s.backing.indices.size()));assert(b.vertices.size()==30);}else assert(s.backing.indices.empty());
 // Fit at arbitrary orbit, default zoom; check all positions project inside clip.
 for(float angle:{0.f,.42f,1.5f,3.14f})for(float pitch:{-1.f,0.f,.28f,1.f})for(auto extent:{std::pair<uint32_t,uint32_t>{768,384},{384,768},{384,384}}){
  float model[16],vp[16];matrices(angle,pitch,1.f,extent.first,extent.second,model,vp,s.radius);
  for(const auto* m:{&s.face,&s.backing})for(size_t i=0;i<m->xyz.size();i+=3){float q[3]{};for(int a=0;a<3;++a)for(int b=0;b<3;++b)q[a]+=model[b*4+a]*m->xyz[i+b];assert(std::abs(q[0]*vp[0])<=.811f);assert(std::abs(q[1]*vp[5])<=.811f);assert(q[2]*vp[10]+vp[14]>=0&&q[2]*vp[10]+vp[14]<=1);}
 }
}
static void scene_sample(uint32_t shape){
 auto m=make(shape);assert(!m.xyz.empty()&&!m.indices.empty());
 auto p=rw_raster_autosmooth::build(m.xyz.data(),uint32_t(m.xyz.size()/3),m.indices.data(),uint32_t(m.indices.size()));
 assert(p.vertices.size()==m.indices.size());
 if(shape==4||shape==5){
  float lo[3]={1.e6f,1.e6f,1.e6f},hi[3]={-1.e6f,-1.e6f,-1.e6f};
  for(size_t i=0;i<m.xyz.size();++i){lo[i%3]=std::min(lo[i%3],m.xyz[i]);hi[i%3]=std::max(hi[i%3],m.xyz[i]);}
  assert(near(hi[0]-lo[0],150.f)&&near(hi[1]-lo[1],150.f));assert(near(hi[2]-lo[2],shape==4?0.f:10.f));
  assert(near(hi[0]+lo[0],0.f)&&near(hi[1]+lo[1],0.f)&&near(hi[2]+lo[2],0.f));
  for(const auto& v:p.vertices)for(float n:v.normal)assert(std::isfinite(n));
 }
}
static void relay_topology(){
 for(uint32_t density=1;density<=3;++density){
  auto m=rw_relay::build(density);auto repeat=rw_relay::build(density);
  assert(m.xyz==repeat.xyz&&m.indices==repeat.indices&&m.corner_uv_mm==repeat.corner_uv_mm);
  assert(m.regions.size()==9&&m.indices.size()==m.corner_uv_mm.size()/2);
  assert(m.chart_u_mm==rw_relay::build(1).chart_u_mm&&m.chart_v_mm==rw_relay::build(1).chart_v_mm);
  std::map<std::pair<uint32_t,uint32_t>,std::pair<unsigned,int>> edges;
  for(size_t i=0;i<m.indices.size();i+=3)for(size_t j=0;j<3;++j){auto a=m.indices[i+j],b=m.indices[i+(j+1)%3];assert(a!=b&&a<m.xyz.size()/3&&b<m.xyz.size()/3);auto& e=edges[std::minmax(a,b)];++e.first;e.second+=a<b?1:-1;}
  for(const auto& e:edges)assert(e.second.first==2&&e.second.second==0);
  assert(m.xyz.size()/3+ m.indices.size()/3==edges.size()); // genus one, no caps over the bore
  uint32_t first=0;for(size_t i=0;i<m.regions.size();++i){auto r=m.regions[i];assert(std::string(r.role)==rw_relay::roles[i]&&r.first_triangle==first&&r.triangle_count>0);first+=r.triangle_count;}assert(first==m.indices.size()/3);
  auto smooth=rw_raster_autosmooth::build(m.xyz.data(),uint32_t(m.xyz.size()/3),m.indices.data(),uint32_t(m.indices.size()));
  assert(smooth.closed_outward&&smooth.indices.size()==m.indices.size());
  auto normal_dot=[&](size_t a,size_t b){double sum=0;for(int k=0;k<3;++k)sum+=double(smooth.vertices[a].normal[k])*smooth.vertices[b].normal[k];return sum;};
  const auto shared_dot=[&](uint32_t ta,uint32_t tb){for(size_t a=3u*ta;a<3u*ta+3u;++a)for(size_t b=3u*tb;b<3u*tb+3u;++b)if(m.indices[a]==m.indices[b])return normal_dot(a,b);throw std::runtime_error("RELAY_QA_SHARED_VERTEX");};
  const uint32_t sectors=48*density;
  assert(shared_dot(m.regions[1].first_triangle-2u*sectors+1u,m.regions[1].first_triangle)<.96); // hard bottom/chamfer
  assert(shared_dot(m.regions[2].first_triangle+2u*sectors+1u,m.regions[2].first_triangle+4u*sectors)>.999); // smooth waist
  assert(m.corner_uv_mm[0]==0&&m.corner_uv_mm[(2u*sectors-2u)*6u+2u]>float(m.chart_u_mm*.99)); // periodic U seam
  std::cout<<"[PASS] RELAY density="<<density<<" vertices="<<m.xyz.size()/3<<" triangles="<<m.indices.size()/3<<" regions="<<m.regions.size()<<" closed genus-1, hard/smooth and chart seams\n";
 }
 bool bad=false;try{rw_relay::build(4);}catch(...){bad=true;}assert(bad);
}
static void relay_material_owners(){
 rw_relay_qa::Fixture f(1);f.assign(true,true);const auto r=f.regional();
 const uint32_t mesh_triangles[]={uint32_t(f.model.indices.size()/3)};
 rw_regional_material_plan::validate(r.instances,r.instance_count,r.spans,r.span_count,mesh_triangles,1,r.owner_count,0);
 const auto layout=rw_compiled_binding_layout::build(f.packet.maps,f.packet.instance_count);
 assert(layout.owner_to_table.size()==3&&layout.owner_to_table[0]==layout.owner_to_table[2]&&layout.owner_to_table[0]!=layout.owner_to_table[1]);
 for(uint32_t i=0;i<2;++i)for(uint32_t j=0;j<f.model.regions.size();++j){
  const auto d=rw_regional_material_plan::indexed_draw(r.instances[i],r.spans,r.span_count,j);
  assert(d.first_index==f.model.regions[j].first_triangle*3&&d.index_count==f.model.regions[j].triangle_count*3);
  assert(d.owner_index==(j==3?i+1:0));
  assert(rw_material_execution::has_owner(f.packet.execution,d.owner_index)==(j==3&&i==1));
  assert(rw_compiled_material::has_maps(f.packet,d.owner_index)==(j==3));
 }
 auto bad=f.packet;bad.instance_count=2;assert(!rw_compiled_material::admit(bad));
 // Actual packet admission checks owner addressing as well as wire bounds.
 f.enable_indexed({.35f,.35f,.35f});assert(rw_compiled_material::admit(f.packet));
 const auto snapshot=rw_owned_compiled_material::Snapshot::capture(f.packet);
 rw_owned_compiled_material::View full(snapshot.get()),live(snapshot.get(),false);
 assert(full.get()->indexed_size==f.indexed.size()&&std::memcmp(full.get()->indexed,f.indexed.data(),f.indexed.size())==0);
 assert(live.get()->indexed&&live.get()->indexed_size&&rw_compiled_material::admit(*live.get()));
 auto corrupt=f.indexed;auto rejected=f.packet;rejected.indexed=corrupt.data();
 corrupt[4u*9u]=2u;corrupt[4u*10u]=1u; // valid wire, but swapped F/D owner rows
 assert(rw_property_index::validate(corrupt.data(),corrupt.size(),1u,1u));assert(!rw_compiled_material::admit(rejected));
 corrupt=f.indexed;rejected.indexed=corrupt.data();corrupt[corrupt.size()-4u]=0u;corrupt[corrupt.size()-3u]=0u;corrupt[corrupt.size()-2u]=0x20u;corrupt[corrupt.size()-1u]=0x42u; // repeat V 40 mm, valid but not exact
 assert(rw_property_index::validate(corrupt.data(),corrupt.size(),1u,1u));assert(!rw_compiled_material::admit(rejected));
 // A structurally valid generic property source must not bypass V8 target admission.
 for(const auto id:{0u,3u,23u,28u,35u}){
  corrupt=f.indexed;rejected=f.packet;rejected.indexed=corrupt.data();
  const size_t at=11u+4u*(size_t(rw_property_index::word(corrupt.data(),9u))*rw_property_index::count+id);
  for(uint32_t b=0;b<4u;++b){corrupt[4u*(at+2u)+b]=uint8_t((2u>>(8u*b)));corrupt[4u*(at+3u)+b]=0u;}
  assert(rw_property_index::validate(corrupt.data(),corrupt.size(),1u,1u));assert(!rw_compiled_material::admit(rejected));
 }
 rejected=f.packet;--rejected.indexed_size;assert(!rw_compiled_material::admit(rejected));
 f.disable_indexed();assert(full.get()->indexed_size>0&&rw_compiled_material::admit(*full.get()));
 std::cout<<"[PASS] Indexed packet: exact F/D owners, mismatched mapping rejected, immutable full snapshot and explicit live projection\n";
 std::cout<<"[PASS] RELAY region -> one exact owner -> direct map table / Dynamic row (2 instances, 3 owners)\n";
}
static void indexed_projection_resources(){
 namespace pi=rw_property_index;
 namespace cm=rw_compiled_material;
 rw_relay_qa::Fixture f(1);f.enable_indexed({.35f,.35f,.35f});
 const size_t records=11u,uniforms=records+3u*4u*pi::count;
 const auto set=[&](size_t at,uint32_t v){for(uint32_t b=0;b<4u;++b)f.indexed[4u*at+b]=uint8_t(v>>(8u*b));};
 const auto record=[&](uint32_t owner,uint32_t id,uint32_t tag,uint32_t index){const size_t at=records+4u*(size_t(owner)*pi::count+id);set(at+2u,tag);set(at+3u,index);};
 // Image 0 is used only by the disabled emission lane, image 1 by base.
 auto emission_header=f.header;emission_header.source_identity[0]=2u;
 auto emission_key=f.key;emission_key[0]=2u;
 std::array<cm::Image,2> images{{f.image,f.image}};
 images[0].semantic=3u;images[0].artifact.header=&emission_header;images[0].artifact.compile_key=emission_key.data();
 f.maps[1].slots[0].v7.image_index=1u;
 f.maps[0].slots[5]=f.maps[1].slots[0];f.maps[0].slots[5].v7.image_index=0u;
 // Program 0 is emission-only, program 1 remains base. Both sample image 1.
 std::array<rw_material_execution::Instruction,6> instructions{};
 std::copy(f.instructions.begin(),f.instructions.end(),instructions.begin());
 std::copy(f.instructions.begin(),f.instructions.end(),instructions.begin()+3);
 instructions[1].data[1]=.5f;
 std::array<rw_material_execution::Span,2> programs{{{0,3},{3,3}}};
 f.source=1u;f.slots[1].programs[5]=0u;f.slots[2].programs[0]=1u;
 f.execution={6,2,1,3,instructions.data(),programs.data(),f.slots.data(),&f.source};
 set(5u,2u);set(6u,2u);set(7u,2u);record(0u,pi::legacy_emission_color,2u,1u);record(1u,pi::legacy_emission_color,3u,0u);record(2u,1u,3u,1u);
 f.indexed.resize(4u*(uniforms+7u*4u));
 for(const auto* m:{&f.maps[1].slots[0],&f.maps[0].slots[5]}){const auto* bytes=reinterpret_cast<const uint8_t*>(m);f.indexed.insert(f.indexed.end(),bytes,bytes+sizeof(*m));}
 f.packet.images=images.data();f.packet.image_count=2u;f.packet.indexed=f.indexed.data();f.packet.indexed_size=f.indexed.size();
 assert(cm::admit(f.packet));
 assert(cm::property_source(f.packet,0u,pi::legacy_emission_color)==cm::PropertySource::fixed);
 assert(cm::property_source(f.packet,1u,pi::legacy_emission_color)==cm::PropertySource::dynamic);
 assert(cm::property_source(f.packet,2u,1u)==cm::PropertySource::dynamic);
 assert(!cm::property_spatial(f.packet,2u,pi::legacy_emission_color));
 const auto snap=rw_owned_compiled_material::Snapshot::capture(f.packet);
 rw_owned_compiled_material::View full(snap.get()),live(snap.get(),false);
 assert(full.get()->image_count==2u&&full.get()->execution->program_count==2u);
 const auto* reduced=live.get();assert(reduced&&cm::admit(*reduced));
 assert(reduced->image_count==1u&&reduced->execution->program_count==1u&&reduced->execution->sources[0]==0u);
 assert(reduced->maps[1].slots[0].v7.image_index==0u&&reduced->maps[0].slots[5].v7.image_index==UINT32_MAX);
 assert(reduced->execution->slots[2].programs[0]==0u&&reduced->execution->slots[1].programs[5]==UINT32_MAX);
 assert(std::memcmp(full.get()->indexed,f.indexed.data(),f.indexed.size())==0);
 const auto* wire=reduced->indexed;for(uint32_t owner=0;owner<3u;++owner){const size_t first=11u+4u*(size_t(pi::word(wire,8u+owner))*pi::count+pi::legacy_emission_color);assert(pi::word(wire,first+2u)==1u);}
 std::cout<<"[PASS] Reduced indexed projection: actual image/program remap, neutral emission, immutable full snapshot\n";
 // Reuse a single uniform row for all owners; no textures or programs exist.
 rw_relay_qa::Fixture uniform(1);uniform.enable_indexed({.35f,.35f,.35f});
 std::vector<uint8_t> bytes;const auto put=[&](uint32_t v){for(uint32_t b=0;b<4u;++b)bytes.push_back(uint8_t(v>>(8u*b)));};
 for(uint32_t v:{pi::abi,pi::count,3u,1u,7u,0u,0u,0u,0u,0u,0u})put(v);
 bytes.insert(bytes.end(),uniform.indexed.begin()+4u*records,uniform.indexed.begin()+4u*(records+4u*pi::count));
 bytes.insert(bytes.end(),uniform.indexed.begin()+4u*uniforms,uniform.indexed.begin()+4u*(uniforms+28u));
 for(auto& row:uniform.maps)row=rw_material_repeat_axes::gpu_disabled();
 auto request=uniform.packet;request.image_count=0;request.images=nullptr;request.execution=nullptr;request.indexed=bytes.data();request.indexed_size=bytes.size();assert(cm::admit(request));
 const auto uniform_snap=rw_owned_compiled_material::Snapshot::capture(request);
 rw_owned_compiled_material::View uniform_full(uniform_snap.get()),uniform_live(uniform_snap.get(),false);
 for(const auto* view:{uniform_full.get(),uniform_live.get()}){assert(view&&view->image_count==0u&&cm::admit(*view));assert(pi::word(view->indexed,3u)==1u);}
 // Uniform-only canonical Host request has no owner arrays or images.
 auto canonical=request;canonical.maps=nullptr;const cm::HostIngress ingress(&canonical);assert(ingress.get()&&cm::admit(*ingress.get()));
 const auto canonical_snap=rw_owned_compiled_material::Snapshot::capture(canonical);assert(canonical_snap->owner_count==3u&&canonical_snap->legacy_rows.empty()&&canonical_snap->images.empty());
 // Shared zero-image row must obey the same direction policy as F/D owners.
 auto explicit_direction=bytes;const auto set_direction=[&](size_t at,uint32_t v){for(uint32_t k=0;k<4u;++k)explicit_direction[4u*at+k]=uint8_t(v>>(8u*k));};
 set_direction(11u+4u*37u+2u,1u);set_direction(11u+4u*37u+3u,4u);
 assert(pi::validate(explicit_direction.data(),explicit_direction.size(),0u,0u));
 auto explicit_request=canonical;explicit_request.indexed=explicit_direction.data();bool explicit_rejected=false;
 try{const cm::HostIngress rejected_direction(&explicit_request);(void)rejected_direction;}catch(const std::runtime_error& e){explicit_rejected=std::string(e.what())=="RW_TX_PROPERTY_TARGET_UNSUPPORTED";}
 assert(explicit_rejected);
 request.indexed=nullptr;request.indexed_size=0u;assert(!cm::admit(request));
 std::cout<<"[PASS] Indexed-only packet: zero images/programs, shared uniform row, full/reduced admission\n";
 // A mixed packet can contain indexed Uniform owners and genuinely unbound
 // legacy owners. The canonical selection is empty, but unbound legacy F/D
 // references must keep their actual resources alive in a reduced view.
 rw_relay_qa::Fixture mixed(1);mixed.enable_indexed({.35f,.35f,.35f});
 std::vector<uint8_t> mixed_wire;const auto mixput=[&](uint32_t v){for(uint32_t b=0;b<4u;++b)mixed_wire.push_back(uint8_t(v>>(8u*b)));};
 for(uint32_t v:{pi::abi,pi::count,3u,1u,7u,0u,1u,1u,0u,pi::none,pi::none})mixput(v);
 mixed_wire.insert(mixed_wire.end(),mixed.indexed.begin()+4u*records,mixed.indexed.begin()+4u*(records+4u*pi::count));
 mixed_wire.insert(mixed_wire.end(),mixed.indexed.begin()+4u*uniforms,mixed.indexed.begin()+4u*(uniforms+28u));
 mixed.packet.indexed=mixed_wire.data();mixed.packet.indexed_size=mixed_wire.size();assert(cm::admit(mixed.packet));
 assert(cm::property_source(mixed.packet,0u,1u)==cm::PropertySource::uniform);
 assert(cm::property_source(mixed.packet,1u,1u)==cm::PropertySource::fixed);
 assert(cm::property_source(mixed.packet,2u,1u)==cm::PropertySource::dynamic);
 // Bound owner cannot acquire a resource through a disagreeing compatibility row.
 auto saved_bound=mixed.maps[0];mixed.maps[0]=mixed.maps[1];assert(!cm::admit(mixed.packet));mixed.maps[0]=saved_bound;
 assert(cm::admit(mixed.packet));
 assert(!cm::canonical_owners(mixed.packet));assert(cm::gpu_execution_words(mixed.packet)==rw_material_execution::gpu_words(mixed.packet.execution));
 const auto disabled_map=rw_material_repeat_axes::gpu_disabled();
 const auto mixed_gpu=cm::gpu_binding_maps(mixed.packet);
 assert(mixed_gpu.size()==3u&&std::memcmp(&mixed_gpu[0],&disabled_map,sizeof(disabled_map))==0);
 assert(std::memcmp(&mixed_gpu[1],&mixed.maps[1],sizeof(disabled_map))==0&&std::memcmp(&mixed_gpu[2],&mixed.maps[2],sizeof(disabled_map))==0);
 // Bind either Fixed or Dynamic in a mixed bank, retaining the Uniform row.
 for(uint32_t bound:{1u,2u}){
  const uint32_t unbound=3u-bound;
  std::vector<uint8_t> binding_wire;
  const auto emit=[&](uint32_t v){for(uint32_t b=0;b<4u;++b)binding_wire.push_back(uint8_t(v>>(8u*b)));};
  for(uint32_t v:{pi::abi,pi::count,3u,2u,7u,bound==1u?1u:0u,1u,1u,0u,bound==1u?1u:pi::none,bound==2u?1u:pi::none})emit(v);
  binding_wire.insert(binding_wire.end(),mixed.indexed.begin()+4u*records,mixed.indexed.begin()+4u*(records+4u*pi::count));
  binding_wire.insert(binding_wire.end(),mixed.indexed.begin()+4u*(records+4u*pi::count*bound),mixed.indexed.begin()+4u*(records+4u*pi::count*(bound+1u)));
  binding_wire.insert(binding_wire.end(),mixed.indexed.begin()+4u*uniforms,mixed.indexed.begin()+4u*(uniforms+28u));
  if(bound==1u)binding_wire.insert(binding_wire.end(),mixed.indexed.begin()+4u*(uniforms+28u),mixed.indexed.end());
  auto request_mixed=mixed.packet;request_mixed.indexed=binding_wire.data();request_mixed.indexed_size=binding_wire.size();assert(cm::admit(request_mixed));
  const auto gpu_maps=cm::gpu_binding_maps(request_mixed);
  assert(std::memcmp(&gpu_maps[bound],&disabled_map,sizeof(disabled_map))==0);
  assert(std::memcmp(&gpu_maps[unbound],&mixed.maps[unbound],sizeof(disabled_map))==0);
  const auto gpu_words=cm::gpu_execution_words(request_mixed),old_words=rw_material_execution::gpu_words(request_mixed.execution);
  assert(gpu_words.size()==old_words.size()&&gpu_words[0]==3u);
  for(uint32_t lane=0;lane<6u;++lane){assert(gpu_words[4u+6u*bound+lane]==pi::none);assert(gpu_words[4u+6u*unbound+lane]==old_words[4u+6u*unbound+lane]);}
  assert(std::equal(gpu_words.begin()+22u,gpu_words.end(),old_words.begin()+22u));
  assert(cm::admit(request_mixed));
 }
 std::cout<<"[PASS] Canonical GPU binding: mixed Fixed/VM rows neutralized; unbound rows and program bank exact\n";

 const auto selected=pi::select_resources(mixed_wire,pi::reduced_exclusions);assert(!selected.images[0]&&!selected.programs[0]);
 const auto mixed_snap=rw_owned_compiled_material::Snapshot::capture(mixed.packet);
 assert(mixed_snap->owner_count==3u&&mixed_snap->legacy_rows.size()==2u&&mixed_snap->execution.slots.empty());
 assert(mixed_snap->legacy_rows[0].ordinal==1u&&mixed_snap->legacy_rows[1].ordinal==2u);
 rw_owned_compiled_material::View mixed_full(mixed_snap.get());
 assert(cm::admit(*mixed_full.get()));
 assert(std::memcmp(mixed_full.get()->maps,mixed.packet.maps,3u*sizeof(*mixed.packet.maps))==0);
 assert(std::memcmp(mixed_full.get()->execution->slots,mixed.packet.execution->slots,3u*sizeof(*mixed.packet.execution->slots))==0);
 std::cout<<"[PASS] Sparse snapshot: bound rows retired, exact mixed full projection and legacy ordinals\n";
 auto bad_mixed=mixed.packet;auto missing_slots=*bad_mixed.execution;missing_slots.slots=nullptr;bad_mixed.maps=nullptr;bad_mixed.execution=&missing_slots;
 bool mixed_rejected=false;try{const cm::HostIngress mixed_ingress(&bad_mixed);(void)mixed_ingress;}catch(const std::runtime_error& e){mixed_rejected=std::string(e.what())=="RW_TX_CANONICAL_INGRESS_UNBOUND_OWNER";}assert(mixed_rejected);
 rw_owned_compiled_material::View mixed_live(mixed_snap.get(),false);const auto* m=mixed_live.get();
 assert(m&&cm::admit(*m)&&m->image_count==1u&&m->execution&&m->execution->program_count==1u);
 assert(m->maps[1].slots[0].v7.image_index==0u&&m->execution->slots[2].programs[0]==0u);
 assert(pi::has_owner(m->indexed,m->indexed_size,0u)&&!pi::has_owner(m->indexed,m->indexed_size,1u)&&!pi::has_owner(m->indexed,m->indexed_size,2u));
 // A mixed request admits an opaque tangent, but cannot bypass normal or RAW107 context admission.
 auto mixed_direction=mixed_wire;
 mixed_direction[4u*(11u+4u*38u+2u)]=1u;
 mixed_direction[4u*(11u+4u*38u+3u)]=4u;
 assert(pi::validate(mixed_direction.data(),mixed_direction.size(),1u,1u));
 auto mixed_override=mixed.packet;mixed_override.indexed=mixed_direction.data();assert(cm::admit(mixed_override));
 assert(!pi::target_context_admitted(mixed_direction.data(),mixed_direction.size(),0u));
 mixed_direction[4u*(11u+4u*37u+2u)]=1u;mixed_direction[4u*(11u+4u*37u+3u)]=4u;
 assert(!cm::admit(mixed_override));
 std::cout<<"[PASS] Mixed indexed/legacy reduction: unbound fixed and VM resources retained\n";

 rw_relay_qa::Fixture normal_fixture(1);
 {rw_relay_qa::IndexedNormalBank bank(normal_fixture);
  for(bool reversed:{false,true})for(bool indexed:{false,true}){bank.bind(reversed,indexed);
   const auto snapshot=rw_owned_compiled_material::Snapshot::capture(normal_fixture.packet);
   rw_owned_compiled_material::View view(snapshot.get(),false);const auto* packet=view.get();assert(packet&&cm::admit(*packet));
   assert(packet->image_count==2u&&packet->maps[2].slots[4].v7.image_index==(reversed?0u:1u)&&packet->execution->sources[0]==(reversed?1u:0u));
   if(indexed){pi::Record normal_record{};assert(pi::lookup(packet->indexed,packet->indexed_size,2u,pi::normal_ts,normal_record)==pi::Lookup::present&&normal_record.tag==2u);}
  }
 }
 assert(cm::admit(normal_fixture.packet)&&normal_fixture.packet.image_count==1u);
 std::cout<<"[PASS] Raster image bank: NormalTS and color, exact two-image permutation, legacy/indexed parity admission\n";

}
// Exercise exactly the Host ingress used by managed scenes and foreground
// Preview. The renderer ABI still takes fully materialized V8 rows.
static void canonical_host_ingress(){
 namespace cm=rw_compiled_material;namespace pi=rw_property_index;
 rw_relay_qa::Fixture f(1);rw_relay_qa::IndexedNormalBank bank(f);
 const auto reject=[](const cm::Request& r){try{const cm::HostIngress ingress(&r);(void)ingress;return false;}catch(const std::runtime_error&){return true;}};
 for(bool reverse:{false,true}){
  bank.bind(reverse,true);
  const auto legacy=f.packet;auto execution=*legacy.execution;execution.slots=nullptr;
  auto canonical=legacy;canonical.maps=nullptr;canonical.execution=&execution;
  assert(!cm::admit(canonical)); // low-level renderer never accepts absent V8 pointers
  const cm::HostIngress ingress(&canonical);const auto* normalized=ingress.get();assert(normalized&&cm::admit(*normalized));
  assert(std::memcmp(normalized->maps,legacy.maps,legacy.instance_count*sizeof(*legacy.maps))==0);
  assert(std::memcmp(normalized->execution->slots,legacy.execution->slots,legacy.instance_count*sizeof(*legacy.execution->slots))==0);
  // S227: independent pre-existing V8 fixtures must match the one native
  // projection directly, not just another consumer of that projection.
  for(uint32_t owner=0;owner<legacy.instance_count;++owner){
   cm::OwnerProjection projected;
   assert(cm::project_indexed_owner(legacy.indexed,size_t(legacy.indexed_size),owner,true,projected)==cm::OwnerProjectionState::active);
   assert(std::memcmp(&projected.maps,&legacy.maps[owner],sizeof(projected.maps))==0);
   assert(std::memcmp(&projected.slots,&legacy.execution->slots[owner],sizeof(projected.slots))==0);
   const uint32_t semantic_ids[]={1u,2u,6u,21u,pi::normal_ts,pi::legacy_emission_color};
   for(uint32_t slot=0;slot<6u;++slot){
    const auto expected=legacy.maps[owner].slots[slot].v7.image_index!=pi::none?cm::PropertySource::fixed:legacy.execution->slots[owner].programs[slot]!=pi::none?cm::PropertySource::dynamic:cm::PropertySource::uniform;
    assert(cm::property_source(*normalized,owner,semantic_ids[slot])==expected);
   }
   assert(cm::property_source(*normalized,owner,37u)==cm::PropertySource::context);
  }
  cm::OwnerProjection invalid_projection;
  assert(cm::project_indexed_owner(legacy.indexed,size_t(legacy.indexed_size),legacy.instance_count,true,invalid_projection)==cm::OwnerProjectionState::invalid);
  assert(cm::project_indexed_owner(nullptr,0,0,true,invalid_projection)==cm::OwnerProjectionState::invalid);

  const auto binding=cm::gpu_binding_maps(*normalized);
  const auto neutral=rw_material_repeat_axes::gpu_disabled();
  for(const auto& map:binding)assert(std::memcmp(&map,&neutral,sizeof(neutral))==0);
  const auto binding_layout=rw_compiled_binding_layout::build(binding.data(),uint32_t(binding.size()));
  assert(binding_layout.representatives.size()==1u&&binding_layout.owner_to_table==std::vector<uint32_t>(binding.size(),0u));
  const auto compact=cm::gpu_execution_words(*normalized),expanded=rw_material_execution::gpu_words(normalized->execution);
  assert(compact[0]==0u&&expanded[0]==legacy.instance_count&&expanded.size()==compact.size()+6u*legacy.instance_count);
  assert(std::equal(compact.begin()+1,compact.begin()+4,expanded.begin()+1));
  assert(std::equal(compact.begin()+4,compact.end(),expanded.begin()+4+6u*legacy.instance_count));
  assert(normalized->images==legacy.images&&normalized->execution->records==legacy.execution->records&&normalized->indexed==legacy.indexed);
  const auto old=rw_owned_compiled_material::Snapshot::capture(legacy),now=rw_owned_compiled_material::Snapshot::capture(canonical,old.get());
  assert(now->images==old->images&&now->owner_count==old->owner_count&&now->legacy_rows.empty()&&old->legacy_rows.empty()&&now->execution.slots.empty()&&old->execution.slots.empty());
  for(bool full:{false,true}){rw_owned_compiled_material::View a(old.get(),full),b(now.get(),full);const auto* x=a.get();const auto* y=b.get();assert(x&&y&&cm::admit(*y));
   assert(cm::gpu_execution_words(*x)==cm::gpu_execution_words(*y));
   assert(x->indexed_size==y->indexed_size&&std::memcmp(x->indexed,y->indexed,x->indexed_size)==0);
   assert(std::memcmp(x->maps,y->maps,x->instance_count*sizeof(*x->maps))==0);
   assert(std::memcmp(x->execution->slots,y->execution->slots,x->instance_count*sizeof(*x->execution->slots))==0);}
  auto bad=canonical;bad.execution=legacy.execution;assert(reject(bad)); // one redundant array is not canonical mode
  bad=legacy;bad.execution=&execution;assert(reject(bad));
  bad=canonical;bad.indexed=nullptr;assert(reject(bad));
  bad=canonical;--bad.indexed_size;assert(reject(bad));
  bad=canonical;--bad.instance_count;assert(reject(bad));
  auto wire=f.indexed;const auto set=[&](size_t at,uint32_t v){for(uint32_t k=0;k<4u;++k)wire[4u*at+k]=uint8_t(v>>(8u*k));};
  // Unbound owner or unsupported property may not silently recover legacy data.
  set(8u,pi::none);bad=canonical;bad.indexed=wire.data();assert(reject(bad));
  wire=f.indexed;set(8u,pi::word(wire.data(),3u));auto invalid_query=legacy;invalid_query.indexed=wire.data();
  bool query_rejected=false;try{(void)cm::property_source(invalid_query,0u,1u);}catch(const std::runtime_error&){query_rejected=true;}assert(query_rejected);
  wire=f.indexed;const auto row=pi::word(wire.data(),9u);const size_t at=11u+4u*(size_t(row)*pi::count+0u);set(at+2u,2u);set(at+3u,0u);bad.indexed=wire.data();assert(reject(bad));
  // A valid typed row with wrong actual image semantic is rejected even when
  // there is no duplicate map array available for parity comparison.
  wire=f.indexed;const size_t fixed=11u+4u*pi::word(wire.data(),3)*pi::count+4u*pi::word(wire.data(),4);
  set(fixed,reverse?0u:1u);bad.indexed=wire.data();assert(reject(bad));
  // Valid wire/counts, but a color VM root cannot implement scalar roughness.
  wire=f.indexed;const size_t dynamic_row=11u+4u*size_t(pi::word(wire.data(),10u))*pi::count;
  set(dynamic_row+4u*1u+2u,1u);set(dynamic_row+4u*1u+3u,3u);
  set(dynamic_row+4u*6u+2u,3u);set(dynamic_row+4u*6u+3u,0u);
  assert(pi::validate(wire.data(),wire.size(),2u,1u));bad.indexed=wire.data();assert(reject(bad));
  // Normal overrides remain unsupported; world tangents are executable in opaque.
  // RAW107 retains the previous strict context-only rule.
  const auto direction_case=[&](uint32_t semantic,uint32_t coat_tag,uint32_t coat_index,bool expected){
   wire=f.indexed;const size_t first=11u+4u*size_t(pi::word(wire.data(),8u))*pi::count;
   set(first+4u*semantic+2u,1u);set(first+4u*semantic+3u,4u);
   set(first+4u*21u+2u,coat_tag);set(first+4u*21u+3u,coat_index);
   assert(pi::validate(wire.data(),wire.size(),2u,1u));
   assert(pi::target_context_admitted(wire.data(),wire.size(),0u)==expected);
   const bool opaque_expected=expected||semantic==38u||semantic==40u;
   assert(pi::target_opaque_context_admitted(wire.data(),wire.size(),0u)==opaque_expected);
   // The synthetic F/D gate deliberately points at a non-coat resource;
   // passing context does not bypass role/projection validation.
   const bool packet_expected=opaque_expected&&coat_tag==1u;
   auto typed=canonical;typed.indexed=wire.data();assert(reject(typed)!=packet_expected);
   typed=legacy;typed.indexed=wire.data();assert(cm::admit(typed)==packet_expected);
  };
  direction_case(37u,1u,0u,false);direction_case(38u,1u,0u,false);
  direction_case(39u,1u,0u,true);direction_case(40u,1u,0u,true);
  direction_case(39u,1u,1u,false);direction_case(40u,1u,1u,false);
  direction_case(39u,2u,0u,false);direction_case(40u,3u,0u,false);
  // Valid context is independent of the coat source rate. This checks the
  // context policy alone; resource semantic/type admission is separate.
  for(uint32_t tag:{2u,3u}){wire=f.indexed;const size_t first=11u+4u*size_t(pi::word(wire.data(),8u))*pi::count;
   set(first+4u*21u+2u,tag);set(first+4u*21u+3u,0u);
   assert(pi::validate(wire.data(),wire.size(),2u,1u));assert(pi::target_context_admitted(wire.data(),wire.size(),0u));}

  bad=canonical;bad.abi=0u;assert(reject(bad));bad=canonical;bad.size=8u;assert(reject(bad));
 }
 std::cout<<"[PASS] Canonical Host ingress: omitted map/VM rows, exact legacy parity, resource reuse, full/reduced and fail-closed negatives\n";
 std::cout<<"[PASS] Context target admission: base directions, inactive/active U/F/D coat, canonical/compatibility, zero-image and mixed owners\n";
}
static void canonical_preview_mapping(){
 namespace pm=rw08_preview_mapping;namespace cm=rw_compiled_material;namespace pi=rw_property_index;
 rw_relay_qa::Fixture f(1);
 auto spec_header=f.header;spec_header.source_identity[0]=2u;
 auto spec_key=f.key;spec_key[0]=2u;
 auto spec_image=f.image;spec_image.semantic=2u;spec_image.artifact.header=&spec_header;spec_image.artifact.compile_key=spec_key.data();
 const auto reject=[](auto fn){try{fn();}catch(const std::runtime_error&){return true;}return false;};
 for(uint32_t variant:{0u,1u,2u,3u}){ // base only, specular only, both, mismatched tiles
  const bool base=variant!=1u,spec=variant!=0u;
  std::vector<cm::Image> images;if(base)images.push_back(f.image);if(spec)images.push_back(spec_image);
  auto maps=rw_material_repeat_axes::gpu_disabled();if(base)maps.slots[0]=f.maps[1].slots[0];
  std::vector<uint8_t> bank;const auto put=[&](uint32_t x){for(uint32_t b=0;b<4u;++b)bank.push_back(uint8_t(x>>(8u*b)));};
  for(uint32_t x:{pi::abi,pi::count,1u,1u,6u,uint32_t(images.size()),0u,uint32_t(images.size()),0u})put(x);
  for(uint32_t id=0;id<pi::count;++id){uint32_t tag=1u,index=0u;
   if(id==0u||id==4u||id==15u||id==25u||id==34u||id==35u)index=1u;
   if(id==6u)index=2u;
   if(id==1u||id==5u)index=4u;
   if(id==8u)index=5u;
   if(id==pi::normal_ts)index=3u;
   if(pi::context(id)!=pi::none){tag=4u;index=pi::context(id);}
   if(id==1u&&base){tag=2u;index=0u;}
   if(id==5u&&spec){tag=2u;index=base?1u:0u;}
   // Keep the white Uniform live even when both base and specular are Fixed.
   if(id==22u)index=4u;
   for(uint32_t x:{id,pi::kinds[id],tag,index})put(x);
  }
  for(float v:{0.f,0.f,0.f,0.f,1.f,0.f,0.f,0.f,.45f,0.f,0.f,0.f,0.f,0.f,1.f,0.f,1.f,1.f,1.f,0.f,1.5f,0.f,0.f,0.f}){uint32_t x;std::memcpy(&x,&v,4u);put(x);}
  for(uint32_t i=0;i<images.size();++i){auto m=f.maps[1].slots[0];m.v7.image_index=i;if(variant==3u&&i==1u)m.repeat_v_mm=51.f;const auto* p=reinterpret_cast<const uint8_t*>(&m);bank.insert(bank.end(),p,p+sizeof(m));}
  const auto original=bank;const auto original_map=maps;
  cm::Request r{sizeof(r),cm::version,uint32_t(images.size()),1u,images.data(),&maps,1ull<<20,1ull<<20,nullptr,bank.data(),bank.size()};
  assert(cm::admit(r));
  if(variant==3u){assert(reject([&]{(void)pm::tile(r);}));continue;}
  assert(pm::tile(r)==std::make_pair(72.f,50.f));
  for(uint32_t mode:{1u,2u})for(uint32_t owners:{1u,2u}){
   pm::MappedPacket p(r,mode,owners);const auto* mapped=p.get();assert(cm::admit(*mapped));
   assert(mapped->instance_count==owners&&mapped->images==r.images&&mapped->image_count==r.image_count);
   assert(mapped->indexed_size==r.indexed_size+4u*(owners-1u));
   assert(cm::gpu_owner_bound(*mapped,0u));if(owners==2u)assert(!cm::gpu_owner_bound(*mapped,1u));
   const auto neutral=rw_material_repeat_axes::gpu_disabled();const auto gpu=cm::gpu_binding_maps(*mapped);for(const auto& row:gpu)assert(std::memcmp(&row,&neutral,sizeof(row))==0);
   auto restored=std::vector<uint8_t>(mapped->indexed,mapped->indexed+mapped->indexed_size);
   const auto first=pm::fixed_start(restored.data());for(uint32_t i=0;i<images.size();++i){const auto at=first+11u*i+9u;assert(pi::word(restored.data(),at)==(mode==1u?1u:0u));restored[4u*at]=0u;}
   if(owners==2u){assert(pi::word(restored.data(),9u)==pi::none);restored.erase(restored.begin()+36u,restored.begin()+40u);restored[8]=1u;}
   assert(restored==original&&bank==original&&std::memcmp(&maps,&original_map,sizeof(maps))==0);
   assert(cm::property_source(*mapped,0u,5u)==(spec?cm::PropertySource::fixed:cm::PropertySource::uniform));
  }
  assert(reject([&]{pm::MappedPacket p(r,0u,1u);}));assert(reject([&]{pm::MappedPacket p(r,1u,3u);}));
 }
 auto legacy=f.packet;legacy.instance_count=1u;legacy.maps=&f.maps[1];legacy.execution=nullptr;assert(cm::admit(legacy));
 for(uint32_t mode:{1u,2u}){pm::MappedPacket p(legacy,mode,2u);assert(cm::admit(*p.get())&&!p.get()->indexed&&p.get()->maps[0].slots[0].v7.address_mode==(mode==1u?1u:0u));}
 assert(reject([&]{(void)pm::tile(f.packet);}));
 std::cout<<"[PASS] Canonical preview mapping: Fixed base/specular, exact immutable bank, explicit backing, Single/Repeat, mismatch and legacy\n";
}
int main(){canonical_preview_mapping();relay_topology();relay_material_owners();indexed_projection_resources();canonical_host_ingress();for(uint32_t shape=1;shape<=6;++shape)scene_sample(shape);for(uint32_t shape=1;shape<=6;++shape)for(uint32_t mode=1;mode<=2;++mode)for(auto tile:{std::pair<float,float>{300.f,200.f},{400.f,50.f},{1.f,1.f},{10000.f,10000.f}})prove(shape,mode,tile.first,tile.second);
 bool bad=false;try{sample(4,1,0,100);}catch(...){bad=true;}assert(bad);
 std::cout<<"[PASS] 48 authored + 6 scene sample/UV/metric fit cases through authored mesh provider\n";
}
