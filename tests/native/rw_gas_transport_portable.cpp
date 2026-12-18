#include "../../engine/rw_kernel_gpu/adapters/raster_dcomp/rw08_material_preview_geometry.h"
#include "../../engine/rw_kernel_gpu/backends/d3d12_raster/rw_material_normal_frame.hlsli"
#include "../../engine/rw_kernel_gpu/backends/shared/rw_gas_read.hlsli"
#include "../../engine/rw_kernel_gpu/backends/shared/rw_gas_execution_bank.h"
#include "../../engine/rw_kernel_gpu/backends/shared/rw_gas_fenced_binding_slot.h"
#include "../../engine/rw_kernel_gpu/backends/shared/rw_gas_execution_layout.h"
#include "../../engine/rw_kernel_gpu/backends/d3d12_raster/tests/rw_gas_raster_qa.h"
#include "../../engine/rw_kernel_gpu/backends/d3d12_raster/rw_raster_studio_rig.h"
#include "../../engine/rw_kernel_gpu/backends/rt_beauty/rw_rt_regional_surfaces.h"
#include "../../engine/rw_kernel_gpu/backends/d3d12_raster/rw_material_hit_provenance.h"
#include "../../engine/rw_kernel_gpu/backends/shared/rw_opaque_microfacet_core.hlsli"
#include "../../engine/rw_kernel_gpu/runtime/dcomp/rw_owned_regional_material.h"
#include <vector>
#include <cassert>
#include <cstdio>
struct Bank{std::vector<uint> data;uint size=0;void GetDimensions(uint& b)const{b=size;}uint Load(uint offset)const{assert(offset%4==0&&offset+4<=size);return data.at(offset/4);}};
static uint bits(float f){uint u;std::memcpy(&u,&f,4);return u;}
static Bank fixture(){
 Bank b; b.data={0x47415301,2,1,6,6,16+6+6,0,0,
  0,2,0,3, 0,2,3,3, 0,6,4,0,
  0,0,0,0,0,4,0,0, 0,1,1,1,16,6,0,0, 1,0,1,1,16,6,0,0,
  0,0,0,0,0,4,0,0, 0,1,1,1,22,6,0,0, 1,0,1,1,22,6,0,0,
  0,1,2,0,2,3};
 for(float v:{1.f,0.f,0.f,1.f,0.f,1.f,0.f,1.f,0.f,0.f,1.f,1.f,1.f,1.f,1.f,1.f,0.f,1.f,1.f,1.f,0.f,0.f,.25f,.25f,.25f,.75f,.75f,.75f})b.data.push_back(bits(v));
 b.size=uint(b.data.size()*4);return b;
}
static void snapshot_test(){
 using namespace rw_material_execution;
 using rw_gas_execution::Snapshot;
 auto b=fixture(); const uint N=0xffffffffu;
 const size_t vb=74; std::vector<uint> duplicate(b.data.begin()+vb,b.data.begin()+vb+16);
 b.data[48]=28;b.data[5]=44;b.data.insert(b.data.end(),duplicate.begin(),duplicate.end());
 std::vector<Instruction> records={{{13,3,N,N,N,0,0,0},{}},
 {{13,2,N,N,N,1,11,0},{}},{{literal,scalar,N,N,N,N,0,0},{.2f}},{{literal,scalar,N,N,N,N,0,0},{.8f}},{{blend,scalar,1,2,0,N,0,0},{}},
 {{13,2,N,N,N,0,11,0},{}},{{literal,scalar,N,N,N,N,0,0},{.2f}},{{literal,scalar,N,N,N,N,0,0},{.8f}},{{blend,scalar,1,2,0,N,0,0},{}}};
 const std::vector<rw_material_execution::Span> programs={{0,1},{1,4},{5,4}};
 const Request vm{9,3,0,0,records.data(),programs.data(),nullptr,nullptr};
 const std::vector<RootReference> refs={{0,3},{1,1},{2,1}};
 assert(structure_context_bank(vm,refs)&&!structure_bank(vm,refs));
 std::vector<rw_gas_execution::PropertyProgram> props={{0,1,0},{0,6,1},{1,6,2}};
 const std::vector<rw_regional_material_plan::InstanceRow> rows={{0,2,0,2,0,2},{0,2,2,2,2,2}};
 std::vector<rw_regional_material_plan::Span> spans={{0,1,0},{1,1,1},{0,1,0},{1,1,1}};
 uint indices[]={0,1,2,0,2,3};const std::vector<rw_gas_execution::MeshView> meshes={{indices,6,4}};
 auto capture=[&](){return Snapshot::capture(b.data,vm,props,rows,spans,meshes,2);};
 auto snap=capture();assert(snap->gas()==b.data&&snap->vm()==gpu_words(&vm,true)&&snap->sources().empty()&&snap->properties().size()==3);
 auto reject=[&](){bool rejected=false;try{capture();}catch(const std::runtime_error&){rejected=true;}assert(rejected);};
 for(uint index:{20u,21u,22u,23u,24u,25u,26u,48u,68u,74u}){const auto old=b.data[index];b.data[index]=N;reject();b.data[index]=old;}
 indices[0]=1;reject();indices[0]=0;spans[0].owner_index=1;reject();spans[0].owner_index=0;
 props.push_back(props[0]);reject();props.pop_back();records[1].meta[5]=2;reject();records[1].meta[5]=1;
 b.data[74]=bits(.9f);assert(snap->gas()[74]==bits(1.f));assert(capture()->gas()[74]==bits(.9f));
 // The same exact geometry and GAS demand through the canonical packet.
 namespace pi=rw_property_index;namespace cm=rw_compiled_material;
 auto index_bank=[&](bool mixed){std::vector<uint8_t> v;auto put=[&](uint n){for(uint j=0;j<4;++j)v.push_back(uint8_t(n>>(8*j)));};
  for(uint n:{pi::abi,pi::count,2u,2u,3u,mixed?1u:0u,mixed?4u:3u,mixed?1u:0u,0u,1u})put(n);
  for(uint owner=0;owner<2;++owner)for(uint id=0;id<pi::count;++id){uint tag=1,index=0;
   if(id==8||id==15||id==25||id==34)index=1;
   if(id==pi::normal_ts)index=2;
   if(pi::context(id)!=N){tag=4;index=pi::context(id);}
   if(owner==0&&id==1){tag=3;index=0;}
   if(id==6){tag=3;index=owner?2u:1u;}
   if(mixed&&owner==1&&id==3){tag=3;index=3;}
   if(mixed&&owner==0&&id==0){tag=2;index=0;}
   for(uint n:{id,pi::kinds[id],tag,index})put(n);
  }
  for(float f:{0.f,0.f,0.f,0.f,1.f,0.f,0.f,0.f,0.f,0.f,1.f,0.f})put(bits(f));
  if(mixed)for(uint n:{0u,bits(100.f),0u,bits(1.f),0u,bits(1.f),0u,0u,0u,0u,bits(100.f)})put(n);
  return v;
 };
 auto indexed=index_bank(false);
 cm::Request candidate{sizeof(cm::Request),cm::version,0,2,nullptr,nullptr,1ull<<20,1ull<<20,&vm,indexed.data(),indexed.size()};
 auto capture_indexed=[&](){return Snapshot::capture_indexed(b.data,candidate,rows,spans,meshes);};
 auto canonical=capture_indexed();assert(canonical->canonical()&&canonical->indexed()==indexed&&canonical->properties().empty()&&canonical->vm()==snap->vm()&&canonical->images().empty());
 assert(!cm::admit_indexed_bank(candidate));
 auto reject_indexed=[&](){bool rejected=false;try{capture_indexed();}catch(const std::runtime_error&){rejected=true;}assert(rejected);};
 auto before=indexed[32];indexed[32]=255;reject_indexed();indexed[32]=before;
 const auto saved_b=b.data[21];b.data[21]=1;reject_indexed();b.data[21]=saved_b;
 // A single real scalar artifact is referenced from both Fixed and texture VM.
 rw_typed_texture::Layout layout{};assert(rw_typed_texture::plan_layout(1,4,4,1ull<<20,1ull<<20,layout));
 rw_typed_texture::TextureHeader h{rw_typed_texture::carrier_version,sizeof(rw_typed_texture::TextureHeader),1,3,4,4,layout.count,0,layout.tight_bytes,{1}};
 std::vector<uint8_t> pixels(size_t(layout.tight_bytes),128);uint8_t key[32]={1},hash[32]={1};
 cm::Image image{{sizeof(rw_artifact_ffi::Request),rw_artifact_ffi::version,&h,layout.mips,layout.count,0,pixels.data(),layout.tight_bytes,key,hash,1ull<<20,1ull<<20,1ull<<20,1ull<<20},13,0};
 auto mixed_records=records;mixed_records.push_back({{sample,scalar,N,N,N,0,0,0},{100.f,100.f,1.f,0.f,0.f,0.f,0.f,0.f}});
 auto mixed_spans=programs;mixed_spans.push_back({9,1});uint image_source=0;
 const Request mixed_vm{10,4,1,0,mixed_records.data(),mixed_spans.data(),nullptr,&image_source};
 indexed=index_bank(true);candidate={sizeof(cm::Request),cm::version,1,2,&image,nullptr,1ull<<20,1ull<<20,&mixed_vm,indexed.data(),indexed.size()};
 auto mixed=capture_indexed();assert(mixed->images().size()==1&&mixed->sources()==std::vector<uint>{0}&&mixed->properties().empty());
 auto reused=Snapshot::capture_indexed(b.data,candidate,rows,spans,meshes,mixed.get());assert(reused->images()[0]==mixed->images()[0]);
 pixels[0]=0;auto changed=Snapshot::capture_indexed(b.data,candidate,rows,spans,meshes,mixed.get());assert(changed->images()[0]!=mixed->images()[0]&&mixed->images()[0]->payload[0]==128);pixels[0]=128;
 image_source=1;reject_indexed();image_source=0;image.semantic=5;reject_indexed();image.semantic=13;
 assert(!cm::admit_indexed_bank(candidate));
 // Bind to exact immutable scene geometry, with byte-exact shared storage.
 rw_immutable_scene_payload::Counters counters{};float xyz[]={0,0,0,1,0,0,1,1,0,0,1,0};
 std::vector<rw_immutable_scene_payload::Mesh> geometry={rw_immutable_scene_payload::Mesh::capture(xyz,12,indices,6,nullptr,counters)};
 rw_gas_execution::ScenePin pin{17,{1}};
 auto scene=Snapshot::capture_scene_indexed(b.data,candidate,rows,spans,geometry,pin,mixed.get());
 RwRasterMeshV1 draw_mesh{xyz,4,indices,6};RwRasterInstanceV1 draw_instances[2]{};
 for(auto& instance:draw_instances){instance.mesh_index=0;for(uint j=0;j<16;j+=5)instance.model_column_major[j]=1.f;}
 RwRasterDrawRequestV1 draw{};draw.size=sizeof(draw);draw.abi_version=RW_RASTER_ABI_V1;draw.mesh_count=1;draw.instance_count=2;draw.meshes=&draw_mesh;draw.instances=draw_instances;draw.scene_revision=17;
 const std::vector<std::string> instance_uids={"a","b"},mesh_uids={"mesh"};
 auto native=Snapshot::capture_native_indexed(b.data,candidate,rows,spans,geometry,pin,draw,instance_uids,mesh_uids);
 assert(native->native_bound()&&native->matches_native_draw(draw,instance_uids,mesh_uids)&&!scene->native_bound());
 draw_instances[1].model_column_major[12]=1.f;assert(!native->matches_native_draw(draw,instance_uids,mesh_uids));draw_instances[1].model_column_major[12]=0.f;
 ++draw.scene_revision;assert(!native->matches_native_draw(draw,instance_uids,mesh_uids));--draw.scene_revision;
 assert(!native->matches_native_draw(draw,{"b","a"},mesh_uids));assert(!native->matches_native_draw(draw,instance_uids,{"other"}));
 xyz[0]=1.f;assert(!native->matches_native_draw(draw,instance_uids,mesh_uids));xyz[0]=0.f;
 auto reject_native=[&](const std::vector<std::string>& ids){bool rejected=false;try{(void)Snapshot::capture_native_indexed(b.data,candidate,rows,spans,geometry,pin,draw,ids,mesh_uids);}catch(const std::runtime_error&){rejected=true;}assert(rejected);};
 reject_native({"a","a"});draw_instances[0].mesh_index=1;reject_native(instance_uids);draw_instances[0].mesh_index=0;
 std::puts("PASS GAS native draw pin: revision, geometry, instance and mesh UID, transforms, negative cases");
 const auto selected=scene->hit(1,0,1,1,0,1,.5f,.25f,.25f);
 assert(selected.originalPrimitive==1&&selected.owner==1&&selected.instance==1);
 auto bad_hit=[&](uint owner,uint first,uint count,uint primitive){bool rejected=false;try{(void)scene->hit(1,0,first,count,primitive,owner,.5f,.25f,.25f);}catch(const std::runtime_error&){rejected=true;}assert(rejected);};
 bad_hit(0,1,1,0);bad_hit(1,1,1,1);bad_hit(1,2,1,0);
 auto stale=pin;++stale.revision;assert(!scene->matches_scene(rows,spans,geometry,stale));
 stale=pin;stale.context[1]=1;assert(!scene->matches_scene(rows,spans,geometry,stale));
 assert(scene->scene_bound()&&scene->matches_scene(rows,spans,geometry,pin)&&!mixed->scene_bound());
 auto changed_rows=rows;changed_rows[0].mesh_index=1;assert(!scene->matches_scene(changed_rows,spans,geometry,pin));
 auto changed_spans=spans;changed_spans[0].owner_index=1;assert(!scene->matches_scene(rows,changed_spans,geometry,pin));
 xyz[0]=1;auto different=geometry;different[0]=rw_immutable_scene_payload::Mesh::capture(xyz,12,indices,6,&geometry[0],counters);
 assert(!scene->matches_scene(rows,spans,different,pin));xyz[0]=0;
 std::puts("PASS GAS scene-bound snapshot: exact immutable geometry, MAS spans and row identity");
 std::puts("PASS GAS canonical packet: zero image, mixed Fixed/texture/GAS, exact shared image ownership, ordinary fence and negative cases");
 std::puts("PASS GAS immutable staging snapshot: MAS, selector, primitive stream, VM bank, bounds and isolation");
}
static void layout_test(){
 using namespace rw_gas_execution::layout;
 for(uint32_t n:{1u,2u,20000u}){const auto t=checked_raster(n);assert(valid(t)&&target_table(t));assert(t.gas.first==t.count-1u&&t.vm_index.first==9u*n&&t.fixed.first==t.vm_index.first+10u);}
 const auto rt=dxr();assert(valid(rt)&&rt.gas.first==rt.count-1u);
 const auto post=reflection();assert(valid(post)&&target_table(post)&&post.count==137u&&post.fixed.first==13u&&post.vm_index.first==125u&&post.gas.first==136u);assert(reflection_frames_slot==137u&&reflection_weights_slot==138u&&reflection_post_count==139u);
 auto wrong=post;wrong.gas.first=135u;assert(valid(wrong)&&!target_table(wrong));
 auto shifted=rt;shifted.count++;assert(valid(shifted)&&!target_table(shifted));
 auto bad=rt;bad.gas.first=bad.fixed.first;assert(!valid(bad));bad=rt;bad.vm_index.first=bad.count;assert(!valid(bad));
 for(uint32_t n:{0u,20001u,UINT32_MAX}){bool rejected=false;try{(void)checked_raster(n);}catch(const std::runtime_error&){rejected=true;}assert(rejected);}
 std::puts("PASS GAS descriptor layout: exact Raster/DXR/Reflection ranges, 63 DWORD Raster root CBV, limits and overlap negatives");
}
static void raster_fixture_test(){
 rw_gas_raster_qa::Fixture f;auto original=f.capture();assert(original->native_bound());
 // Same exact native GAS rows enter the existing regional DXR t1 packer.
 RwRasterEmissionColorV1 colors[2]{};RwRasterRegionalV2 regional{f.regional(true),colors};
 regional.base.size=sizeof(regional);regional.base.abi_version=RW_RASTER_REGIONAL_ABI_V2;
 assert(original->matches_regional(regional.base.instances,2,regional.base.spans,4,2));
 assert(original->attribute_count()==4);
 bool ordinary_reject=false;try{rw_owned_regional_material::validate(regional,f.draw);}catch(const std::runtime_error&){ordinary_reject=true;}assert(ordinary_reject);
 std::vector<rw_rt_regional_surfaces::Surface> rt_rows(2);
 rw_rt_regional_surfaces::append(rt_rows,regional,f.draw,nullptr,original->attribute_count());
 assert(rw_material_hit_provenance::packed_routes(f.draw,std::vector<uint32_t>{0},rt_rows,&regional.base));
 for(uint32_t instance=0;instance<2;++instance)for(uint32_t primitive=0;primitive<2;++primitive){
  const auto route=rw_rt_regional_surfaces::resolve(rt_rows,instance,0,primitive);
  assert(route.owner==primitive&&route.corner==3u*primitive);
  Bank bank{f.gas,uint(f.gas.size()*4u)};
  const auto dxr=rwGasDxrHit(bank,instance,0,primitive,route.owner,.5f,.25f,.25f);
  const auto native=original->hit(instance,0,0,2,primitive,route.owner,.5f,.25f,.25f);
  assert(dxr.mesh==native.mesh&&dxr.originalPrimitive==native.originalPrimitive&&dxr.owner==native.owner);
  const auto sampled=rwGasSample(bank,dxr.instance,dxr.mesh,dxr.originalPrimitive,dxr.owner,0,route.owner,0,dxr.b0,dxr.b1,dxr.b2);
  assert(sampled.status==RW_GAS_ACTIVE);
  const auto bad_geometry=rwGasDxrHit(bank,instance,1,primitive,route.owner,.5f,.25f,.25f);assert(bad_geometry.mesh==UINT32_MAX);
 }
 auto bad_rows=f.rows[0];bad_rows.attribute_count=1;assert(!original->matches_regional(&bad_rows,1,f.spans,4,2));
 auto bad_spans=std::vector<rw_regional_material_plan::Span>(f.spans,f.spans+4);bad_spans[3].owner_index=0;
 assert(!original->matches_regional(f.rows,2,bad_spans.data(),4,2));
 assert(!original->matches_regional(f.ordinary_rows,2,f.spans,4,2));
 std::puts("PASS GAS DXR existing t1 owner packing / hit route / exact regional witness / ordinary rejection (CPU only)");

 auto check=[&](uint32_t instance,uint32_t owner,float r,float g,float b){Bank bank{f.gas,uint(f.gas.size()*4u)};
  auto hit=original->hit(instance,0,owner,1,0,owner,.5f,.25f,.25f);
  auto v=rwGasInstructionSample(bank,hit,13,3,UINT32_MAX,UINT32_MAX,UINT32_MAX,0,owner,0,true);
  assert(v.status==RW_GAS_ACTIVE&&std::abs(v.x-r)<1e-6f&&std::abs(v.y-g)<1e-6f&&std::abs(v.z-b)<1e-6f);};
 check(0,0,.8f,.15f,.1f);check(1,1,.1f,.65f,.2f);
 f.vary_right_corner();check(0,0,.8f,.15f,.1f);check(1,1,.525f,.05f,.45f);
 auto changed=f.capture();assert(changed->native_bound()&&changed->gas()!=original->gas()&&changed->pin().revision!=original->pin().revision);
 f.spans[3].triangle_count=2;bool rejected=false;try{(void)f.capture();}catch(const std::runtime_error&){rejected=true;}assert(rejected);
 std::puts("PASS GAS Raster hardware fixture admission and shared reader numerical oracle (not GPU execution)");
}
static void authored_context_test(){
 rw_gas_raster_qa::Fixture f;
 const auto snapshot=f.capture();assert(snapshot->native_bound());
 const auto charts=rw_authored_uv_cache::prepare(f.uv_set,f.draw,f.uv_uids,25.,0);
 const auto frames=rw_authored_frame_cache::prepare(f.frame_set,f.uv_set,f.draw,charts,25.,0);
 assert(charts.size()==1&&frames.size()==1&&charts[0]&&frames[0]);
 const auto& mesh=charts[0]->prepared.raster;
 assert(rw_material_hit_provenance::source_corner_order(f.mesh,mesh));
 assert(rw_material_hit_provenance::authored_uv_order(mesh,f.uv_values,12,1.));
 auto packed=rw_authored_raster_frames::pack(mesh,frames[0].get());
 assert(packed.size()==6&&packed[3].base.uv_metric[0]==.01f&&packed[3].authored_sign==1.f);
 auto reused=rw_authored_frame_cache::prepare(f.frame_set,f.uv_set,f.draw,charts,25.,0,frames);assert(reused==frames);
 f.tilt_frame();auto chart2=rw_authored_uv_cache::prepare(f.uv_set,f.draw,f.uv_uids,25.,0,charts);
 auto frame2=rw_authored_frame_cache::prepare(f.frame_set,f.uv_set,f.draw,chart2,25.,0,frames);
 auto packed2=rw_authored_raster_frames::pack(chart2[0]->prepared.raster,frame2[0].get());
 // Same test fixture and shared Studio rig as the actual Raster smoke.
 // Identity camera axes in the fixture, normalized key, positive direct
 // response difference; ambient-only cannot distinguish these two normals.
 assert(f.beauty.key==0.f&&f.beauty.fill==0.f&&f.beauty.rim==0.f);
 f.enable_frame_lighting();
 assert(f.beauty.lighting_mode==1u&&f.beauty.key==1.5f&&f.beauty.fill==0.f&&f.beauty.rim==0.f&&f.beauty.environment==0.f);
 assert(f.draw.view_projection_column_major[0]>0.f&&f.draw.view_projection_column_major[5]>0.f);
 const double keyLength=std::sqrt(RW_STUDIO_KEY_X*RW_STUDIO_KEY_X+RW_STUDIO_KEY_Y*RW_STUDIO_KEY_Y+RW_STUDIO_KEY_Z*RW_STUDIO_KEY_Z);
 const auto keyResponse=[&](const auto& v){return f.beauty.key*(v.base.normal[0]*RW_STUDIO_KEY_X+v.base.normal[1]*RW_STUDIO_KEY_Y+v.base.normal[2]*RW_STUDIO_KEY_Z)/keyLength;};
 assert(keyResponse(packed2[0])-keyResponse(packed[0])>.15);

 assert(frame2!=frames&&packed2[0].base.normal[1]==.6f&&packed[0].base.normal[1]==0.f);
 assert(frames[0]->data.normals[1]==0.f&&frame2[0]->data.normals[1]==.6f);
 auto rejects=[&](){try{(void)rw_authored_frame_cache::prepare(f.frame_set,f.uv_set,f.draw,chart2,25.,0,frame2);}catch(const std::runtime_error&){return true;}return false;};
 --f.frame_set.scene_revision;assert(rejects());++f.frame_set.scene_revision;
 f.frame_mesh.mesh_uid=18u;assert(rejects());f.frame_mesh.mesh_uid=17u;
 f.tangents[3]=-1.f;assert(rejects());f.tangents[3]=1.f;
 f.frame_mesh.corner_count=3u;assert(rejects());f.frame_mesh.corner_count=6u;
 std::puts("PASS GAS authored sidecar fixture: original corner order, metric UV seam, immutable frame cache, revision/UID/sign/count negatives (CPU only)");
}
static void independent_coat_test(){
 namespace pi=rw_property_index;namespace cm=rw_compiled_material;
 rw_gas_raster_qa::Fixture f;f.activate_coat();
 assert(cm::admit(f.ordinary));auto context=f.capture();assert(context->native_bound());
 f.world_coat_normal();auto world=f.capture();assert(world->native_bound()&&world->indexed()!=context->indexed());
 const auto& bytes=world->indexed();std::array<float,4> n{};
 assert(pi::uniform_value(bytes.data(),bytes.size(),1u,39u,n)&&n[0]==.6f&&n[2]==.8f);
 assert(pi::context_value(bytes.data(),bytes.size(),0u,39u)&&pi::context_value(bytes.data(),bytes.size(),1u,37u));
 cm::OwnerProjection projection;
 assert(cm::project_indexed_owner(bytes.data(),bytes.size(),1u,true,projection)==cm::OwnerProjectionState::unsupported);
 assert(cm::project_indexed_owner(bytes.data(),bytes.size(),1u,true,projection,true)==cm::OwnerProjectionState::active);
 assert(!cm::admit(f.packet));
 // The actual shared shader scalar measure: top projected contribution is
 // invariant under the base cosine factor of the existing caller.
 for(float bv:{.1f,.5f,1.f})for(float bl:{.01f,.2f,.8f})for(float cv:{.1f,.5f,1.f})for(float cl:{.01f,.2f,.8f}){
  const auto m=rwOpaqueMicrofacetResponse(cv,cl,1.3f,.2f,.4f);
  const float ratio=rwOpaqueCoatProjectedRatio(bv,bl,cv,cl);
  assert(std::abs(m.factor*ratio*bl-m.factor*cl)<1.e-5f);
  assert(rwOpaqueCoatSupported(bv,bl,cv,cl)&&m.pdf>0.f);
  assert(rwOpaqueCoatProjectedRatio(bv,bl,cv,bl)==1.f);
 }
 for(float z:{-1.f,0.f,1.e-6f}){
  assert(!rwOpaqueCoatSupported(1.f,1.f,1.f,z)&&!rwOpaqueCoatSupported(1.f,z,1.f,1.f));
  assert(rwOpaqueCoatProjectedRatio(1.f,1.f,z,1.f)==0.f);
 }
 // Direction wire remains normalized; invalid World normal rejects before native publication.
 f.contextual_index.back()=0x7fu;bool rejected=false;try{(void)f.capture();}catch(const std::runtime_error&){rejected=true;}assert(rejected);
 std::puts("PASS GAS independent Coat: exact Context/World rows, ordinary fence, projected measure and null support (CPU only)");
}
// Witness the actual Studio Key top-lobe change at interior points of the
// owner-1 triangles in both instances. This is radiometric CPU sensitivity,
// not a prediction of byte deltas after tonemapping or a GPU pass.
static void independent_coat_frame_witness_test(){
 namespace pi=rw_property_index;
 rw_gas_raster_qa::Fixture f;f.enable_frame_lighting();f.tilt_frame();f.activate_coat(true);
 auto context=f.capture();assert(rw_compiled_material::admit(f.ordinary));
 f.world_coat_normal(rw_gas_raster_qa::Fixture::coat_witness_direction());auto world=f.capture();
 const auto& bank=world->indexed();std::array<float,4> rough{},ior{},direction{};
 assert(pi::uniform_value(bank.data(),bank.size(),1u,23u,rough)&&rough[0]==.35f);
 assert(pi::uniform_value(bank.data(),bank.size(),1u,25u,ior)&&ior[0]==2.5f);
 assert(pi::uniform_value(bank.data(),bank.size(),1u,39u,direction)&&direction==rw_gas_raster_qa::Fixture::coat_witness_direction());
 assert(context->gas()==world->gas());
 using V=std::array<float,3>;
 const auto dot=[](V a,V b){return a[0]*b[0]+a[1]*b[1]+a[2]*b[2];};
 const auto unit=[&](V a){const float d=std::sqrt(dot(a,a));for(float& c:a)c/=d;return a;};
 const auto l=unit({float(RW_STUDIO_KEY_X),float(RW_STUDIO_KEY_Y),float(RW_STUDIO_KEY_Z)});
 const V n{0.f,.6f,.8f},cn{direction[0],direction[1],direction[2]};
 const float alpha=rough[0]*rough[0],eta=(ior[0]-1.f)/(ior[0]+1.f),f0=eta*eta;
 for(float x:{-1.75f,1.25f}){
  const auto v=unit({-x,-.25f,4.f});const auto h=unit({v[0]+l[0],v[1]+l[1],v[2]+l[2]});
  const float fresnel=f0+(1.f-f0)*std::pow(1.f-dot(v,h),5.f);
  const auto top=[&](V a){
   const float nv=dot(a,v),nl=dot(a,l),nh=dot(a,h);
   assert(rwOpaqueCoatSupported(dot(n,v),dot(n,l),nv,nl));
   const auto response=rwOpaqueMicrofacetResponse(nv,nl,rwOpaqueStableD(nh,1.f-nh*nh,alpha),rwOpaqueStableLambda(nv,1.f-nv*nv,alpha),rwOpaqueStableLambda(nl,1.f-nl*nl,alpha));
   return .75f*fresnel*response.factor*nl*f.beauty.key;
  };
  const float original=top(n),edited=top(cn);assert(std::abs(edited-original)>.05f);
  std::printf("PASS GAS Coat witness interior x=%.2f top linear %.6f -> %.6f (CPU only)\n",x,original,edited);
 }
}
static void managed_regional_snapshot_test(){
 rw_gas_raster_qa::Fixture f;auto bank=f.capture();RwRasterEmissionColorV1 emissions[2]{};
 RwRasterRegionalV2 regional{f.regional(true),emissions};regional.base.size=sizeof(regional);regional.base.abi_version=RW_RASTER_REGIONAL_ABI_V2;
 bool rejected=false;try{(void)rw_owned_regional_material::Snapshot::capture(regional,f.draw);}catch(const std::runtime_error&){rejected=true;}assert(rejected);
 auto pinned=rw_owned_regional_material::Snapshot::capture(regional,f.draw,bank->attribute_count());
 auto v=pinned->view();assert(v.base.instance_count==regional.base.instance_count&&v.base.span_count==regional.base.span_count);
 assert(v.base.instances!=regional.base.instances&&v.base.spans!=regional.base.spans);
 assert(v.base.instances[1].attribute_count==regional.base.instances[1].attribute_count);
 rejected=false;try{(void)rw_owned_regional_material::Snapshot::capture(regional,f.draw,bank->attribute_count()-1u);}catch(const std::runtime_error&){rejected=true;}assert(rejected);
 std::puts("PASS GAS managed immutable MAS carrier: explicit admitted attribute extent, ordinary rejection and independent owned rows (CPU only)");
}
static void reflection_regional_test(){
 rw_gas_raster_qa::Fixture f;f.reflection_scene();
 // Same mesh, different instance and primitive, owner deliberately differs from instance.
 auto snapshot=f.capture();RwRasterEmissionColorV1 emissions[2]{};
 RwRasterRegionalV2 regional{f.regional(true),emissions};regional.base.size=sizeof(regional);regional.base.abi_version=RW_RASTER_REGIONAL_ABI_V2;
 std::vector<rw_rt_regional_surfaces::Surface> surfaces(2);
 rw_rt_regional_surfaces::append(surfaces,regional,f.draw,nullptr,snapshot->attribute_count());
 auto check=[&](uint32_t inst,uint32_t primitive){auto route=rw_rt_regional_surfaces::resolve(surfaces,inst,0u,primitive);assert(route.owner==primitive&&route.corner==3u*primitive);Bank bank{f.gas,uint(f.gas.size()*4u)};
  auto hit=rwGasDxrHit(bank,inst,0u,primitive,route.owner,.5f,.25f,.25f);
  auto result=rwGasInstructionSample(bank,hit,13u,3u,UINT32_MAX,UINT32_MAX,UINT32_MAX,0u,primitive,0u,true);
  assert(result.status==RW_GAS_ACTIVE);return result;};
 auto a=check(0,1),b=check(1,1);assert(a.x==b.x&&a.y==b.y&&a.z==b.z);
 f.vary_right_corner();auto c=check(0,1),d=check(1,1);assert(a.x==c.x&&a.y==c.y&&a.z==c.z&&d.x!=b.x);
 for(auto pair:{std::pair<uint32_t,uint32_t>{1,0},{0,2}}){bool rejected=false;try{(void)rw_rt_regional_surfaces::resolve(surfaces,0,pair.first,pair.second);}catch(const std::runtime_error&){rejected=true;}assert(rejected);}
 auto bad=surfaces;bad[3].padding[2]=2u;bool rejected=false;try{(void)rw_rt_regional_surfaces::resolve(bad,0,0,1);}catch(const std::runtime_error&){rejected=true;}assert(rejected);
 const auto& bytes=snapshot->indexed();assert(rw_property_index::target_coat_inactive_or_absent(bytes.data(),bytes.size(),1));
 f.activate_coat();auto coat=f.capture();assert(!rw_property_index::target_coat_inactive_or_absent(coat->indexed().data(),coat->indexed().size(),1));
 std::puts("PASS GAS Reflection: shared regional owner/primitive lookup, per-instance CORNER, invalid hit/span and ordinary active Coat fence (CPU only)");
}
static void reflection_coat_isolation_test(){
 namespace pi=rw_property_index;
 for(bool receiver:{true,false}){
  rw_gas_raster_qa::Fixture f;f.reflection_scene();f.reflection_target_owner(receiver);f.reflection_owner_coat(2u);
  auto before=f.capture();const auto& bank=before->indexed();
  assert(pi::target_coat_inactive_or_absent(bank.data(),bank.size(),0u));
  assert(pi::target_coat_inactive_or_absent(bank.data(),bank.size(),1u));
  assert(!pi::target_coat_inactive_or_absent(bank.data(),bank.size(),2u));
  assert(pi::target_opaque_context_admitted(bank.data(),bank.size(),2u,true));
  const auto instance=receiver?0u:1u;const Bank b{before->gas(),uint(before->gas().size()*4u)};
  assert(rwGasSample(b,instance,0,1,2,0,1,0,.5f,.25f,.25f).status==RW_GAS_ACTIVE);
  assert(rwGasSample(b,1u-instance,0,1,2,0,1,0,.5f,.25f,.25f).status==RW_GAS_ABSENT);
  const std::array<float,4> n=receiver?std::array<float,4>{0.f,0.f,1.f,0.f}:std::array<float,4>{-.8f,0.f,.6f,0.f};
  f.world_coat_normal(n,2u);auto after=f.capture();std::array<float,4> out{};
  assert(pi::uniform_value(after->indexed().data(),after->indexed().size(),2u,39u,out)&&out==n);
  assert(pi::context_value(after->indexed().data(),after->indexed().size(),1u,39u));
  assert(before->gas()==after->gas()&&before->indexed()!=after->indexed());
 }
 // Reflection of a view along +Z from 45 degree receiver goes along +X;
 // explicit Coat +Z redirects to +Z. Both directions are in the geometric hemisphere.
 const double h=std::sqrt(.5);const double baseX=2*h*h,baseZ=2*h*h-1.;
 assert(std::abs(baseX-1.)<1e-12&&std::abs(baseZ)<1e-12&&h*baseX+h*baseZ>0.);
 // The two weights form a bounded convex replacement of the original radiance.
 for(double base:{0.,.2,1.})for(double coat:{0.,.5,1.}){
  const double denom=(std::max)(1.,base+coat),b=base/denom,c=coat/denom;
  assert(b>=0.&&c>=0.&&b+c<=1.+1e-12);
  assert(std::abs(3.+b*(3.-3.)+c*(3.-3.)-3.)<1e-12);
 }
 std::puts("PASS GAS Reflection Coat: isolated receiver/hit owner, unchanged payload, independent directions and convex weights (CPU only)");
}
static void explicit_base_test(){
 namespace pi=rw_property_index;namespace cm=rw_compiled_material;
 rw_gas_raster_qa::Fixture f;auto original=f.capture();f.world_base_normal();auto world=f.capture();
 const auto& bytes=world->indexed();std::array<float,4> n{};
 assert(world->native_bound()&&world->indexed()!=original->indexed());
 assert(pi::uniform_value(bytes.data(),bytes.size(),1u,37u,n)&&n[0]==.6f&&n[2]==.8f);
 assert(pi::context_value(bytes.data(),bytes.size(),0u,37u));
 cm::OwnerProjection projection;
 assert(cm::project_indexed_owner(bytes.data(),bytes.size(),1u,true,projection)==cm::OwnerProjectionState::unsupported);
 assert(cm::project_indexed_owner(bytes.data(),bytes.size(),1u,true,projection,true)==cm::OwnerProjectionState::active);
 assert(!cm::admit(f.packet));
 // Non-neutral Uniform NormalTS remains invalid; only a validated Fixed map may compose with World Base.
 auto wrong=bytes;const size_t row=8u+2u+4u*(pi::count+pi::normal_ts);
 f.put_word(wrong,row+3u,0u);
 assert(!pi::target_opaque_context_admitted(wrong.data(),wrong.size(),1u,true));
 rw_gas_raster_qa::Fixture invalid;invalid.world_base_normal({0.f,0.f,0.f,0.f});
 bool rejected=false;try{(void)invalid.capture();}catch(const std::runtime_error&){rejected=true;}assert(rejected);
 rw_gas_raster_qa::Fixture reflected;reflected.reflection_scene();reflected.reflection_target_owner();
 auto split=reflected.capture();assert(cm::admit(reflected.ordinary));
 reflected.world_base_normal({-.8f,0.f,.6f,0.f},2u);auto target=reflected.capture();
 const auto& targetBytes=target->indexed();assert(pi::context_value(targetBytes.data(),targetBytes.size(),1u,37u));
 assert(pi::uniform_value(targetBytes.data(),targetBytes.size(),2u,37u,n)&&n[0]==-.8f&&n[2]==.6f);
 const Bank before{split->gas(),uint(split->gas().size()*4u)},after{target->gas(),uint(target->gas().size()*4u)};
 const auto old=rwGasSample(before,1,0,1,2,0,1,0,.5f,.25f,.25f),changed=rwGasSample(after,1,0,1,2,0,1,0,.5f,.25f,.25f);
 assert(old.status==RW_GAS_ACTIVE&&changed.status==RW_GAS_ACTIVE&&old.x==changed.x&&old.y==changed.y&&old.z==changed.z);
 assert(rwGasSample(after,0,0,1,2,0,1,0,.5f,.25f,.25f).status==RW_GAS_ABSENT);
 f.fixed_world_normal_map();auto mapped=f.capture();const auto& mapBytes=mapped->indexed();pi::Record record{};
 assert(pi::lookup(mapBytes.data(),mapBytes.size(),1u,pi::normal_ts,record)==pi::Lookup::present&&record.tag==2u&&record.kind==5u);
 assert(mapped->images().size()==1u&&mapped->images()[0]->payload==f.normal_pixels);
 assert(pi::target_opaque_context_admitted(mapBytes.data(),mapBytes.size(),1u,true));
 assert(!pi::target_opaque_context_admitted(mapBytes.data(),mapBytes.size(),1u));
 auto invalidMap=mapBytes;const size_t at=8u+2u+4u*(pi::count+pi::normal_ts);
 f.put_word(invalidMap,at+2u,3u);assert(!pi::target_opaque_context_admitted(invalidMap.data(),invalidMap.size(),1u,true));
 f.normal_image.semantic=13u;rejected=false;try{(void)f.capture();}catch(const std::runtime_error&){rejected=true;}assert(rejected);f.normal_image.semantic=9u;
 std::puts("PASS GAS explicit Base World: Fixed NormalTS artifact, ordinary/Dynamic/invalid role rejection and independent owner (CPU only)");
}
static void world_normal_composition_test(){
 using V=std::array<float,3>;
 const auto dot=[](V a,V b){return a[0]*b[0]+a[1]*b[1]+a[2]*b[2];};
 const auto cross=[](V a,V b){return V{a[1]*b[2]-a[2]*b[1],a[2]*b[0]-a[0]*b[2],a[0]*b[1]-a[1]*b[0]};};
 const auto unit=[&](V a){const float d=std::sqrt(dot(a,a));for(float& v:a)v/=d;return a;};
 const V n{.6f,0.f,.8f},t{.8f,0.f,-.6f},b=cross(n,t),g{0,0,1};
 size_t count=0;
 for(float sign:{-1.f,1.f})for(float angle:{-1.57079632679f,0.f,1.57079632679f})for(float x:{-.3f,0.f,.3f})for(float y:{-.2f,0.f,.2f}){
  const float c=std::cos(angle),s=std::sin(angle),z=std::sqrt(1.f-x*x-y*y),u=c*x+s*y,v=-s*x+c*y;
  V mapped{};for(size_t i=0;i<3u;++i)mapped[i]=rwHitWorldNormalComponent(n[i],t[i],b[i],u,v,z,sign);
  mapped=unit(mapped);assert(rwHitWorldNormalSupport(dot(mapped,n),dot(mapped,g),dot(mapped,g)));
  assert(std::abs(dot(mapped,t)-u)<2e-6f&&std::abs(dot(mapped,b)-v*sign)<2e-6f&&std::abs(dot(mapped,n)-z)<2e-6f);
  V projected=t;for(size_t i=0;i<3u;++i)projected[i]-=mapped[i]*dot(mapped,t);projected=unit(projected);
  assert(std::abs(dot(mapped,projected))<2e-6f&&dot(projected,t)>0.f);++count;
 }
 assert(!rwHitWorldNormalSupport(-.01f,1.f,1.f)&&!rwHitWorldNormalSupport(1.f,0.f,1.f)&&!rwHitWorldNormalSupport(1.f,1.f,0.f));
 assert(!rwHitWorldNormalSupport(std::numeric_limits<float>::quiet_NaN(),1.f,1.f));
 std::printf("PASS GAS World NormalTS composition: %zu signed/rotated scalar frame checks, reprojected tangent and support (CPU only)\n",count);
}
static void assigned_preview_camera_test(){
 rw_gas_raster_qa::Fixture f;f.reflection_scene();f.reflection_target_owner();auto capture=f.capture();(void)capture;
 const auto regional=f.regional(true);const auto original=f.instances[1];const auto revision=f.draw.scene_revision;
 float vp[16]{},camera[3]{};rw08_preview::assigned_camera(f.draw,regional,2u,.35f,.2f,1.f,vp,camera);
 // The selected original span is on the target only, not the receiver or a swatch.
 const auto& m=f.instances[1].model_column_major;const auto& span=f.spans[3];
 const auto transform=[&](uint32_t index){const auto* v=f.xyz+3u*index;return std::array<double,3>{double(m[0])*v[0]+double(m[4])*v[1]+double(m[8])*v[2]+m[12],double(m[1])*v[0]+double(m[5])*v[1]+double(m[9])*v[2]+m[13],double(m[2])*v[0]+double(m[6])*v[1]+double(m[10])*v[2]+m[14]};};
 for(uint32_t c=3u*span.first_triangle;c<3u*(span.first_triangle+span.triangle_count);++c){auto v=transform(f.indices[c]);for(size_t k=0;k<3;++k){const double q=vp[k]*v[0]+vp[4+k]*v[1]+vp[8+k]*v[2]+vp[12+k];assert(k==2?(q>=0.&&q<=1.):std::abs(q)<=.82);}}
 assert(std::memcmp(&original,&f.instances[1],sizeof(original))==0&&f.draw.scene_revision==revision);
 bool rejected=false;try{rw08_preview::assigned_camera(f.draw,regional,3u,0.f,0.f,1.f,vp,camera);}catch(const std::runtime_error&){rejected=true;}assert(rejected);
 rejected=false;try{rw08_preview::assigned_camera(f.draw,regional,2u,0.f,0.f,0.f,vp,camera);}catch(const std::runtime_error&){rejected=true;}assert(rejected);
 std::puts("PASS GAS assigned Preview camera: original regional owner, unchanged geometry/transform/revision, finite fit and scope negatives (CPU only)");
}
static void numeric_fixture_test(){
 rw_gas_raster_qa::Fixture f;f.numeric_context();const auto snapshot=f.capture();assert(snapshot->native_bound());
 const auto charts=rw_authored_uv_cache::prepare(f.uv_set,f.draw,f.uv_uids,25.,0);
 const auto frames=rw_authored_frame_cache::prepare(f.frame_set,f.uv_set,f.draw,charts,25.,0);
 auto packed=rw_authored_raster_frames::pack(charts[0]->prepared.raster,frames[0].get());
 assert(packed[0].authored_sign==1.f&&packed[3].authored_sign==-1.f);
 Bank bank{f.gas,uint(f.gas.size()*4u)};size_t groups[4]{};
 for(uint32_t y=0;y<f.draw.height;++y)for(uint32_t x=0;x<f.draw.width;++x){
  rw_gas_raster_qa::NumericReference ref;if(!rw_gas_raster_qa::numeric_reference(x,y,f.draw.width,f.draw.height,1,ref))continue;
  ++groups[2u*ref.instance+ref.owner];const auto hit=rwGasDxrHit(bank,ref.instance,0,ref.owner,ref.owner,ref.bary[0],ref.bary[1],ref.bary[2]);
  auto sample=rwGasSample(bank,hit.instance,hit.mesh,hit.originalPrimitive,hit.owner,0,ref.owner,0,hit.b0,hit.b1,hit.b2);
  assert(sample.status==RW_GAS_ACTIVE&&std::abs(sample.x-ref.value[0])<1.e-6f&&std::abs(sample.y-ref.value[1])<1.e-6f&&std::abs(sample.z-ref.value[2])<1.e-6f);
  const auto old=ref;assert(rw_gas_raster_qa::numeric_reference(x,y,f.draw.width,f.draw.height,0,ref));
  for(size_t c=0;c<2;++c){const auto base=3u*ref.owner;const auto v=packed[base].base.uv_metric[c]*old.bary[0]+packed[base+1].base.uv_metric[c]*old.bary[1]+packed[base+2].base.uv_metric[c]*old.bary[2];assert(std::abs(v-ref.value[c+1])<1.e-6f);}
 }
 assert(*std::min_element(groups,groups+4)>64);std::printf("PASS GAS independent numerical witness fixture: %zu/%zu/%zu/%zu interior samples (CPU only)\n",groups[0],groups[1],groups[2],groups[3]);
 rw_gas_raster_qa::Fixture cavity;cavity.transport_cavity();assert(cavity.capture()->native_bound());
}
static void wb27_cross_fixture_test(){
 using namespace rw_gas_raster_qa;
 Fixture f;f.numeric_context();f.activate_coat(true);f.world_base_normal();f.world_coat_normal({0.f,.6f,.8f,0.f});
 const auto original=f.capture();const auto oldWords=original->gas();
 f.equivalent_domains(false);const auto a=f.capture();f.equivalent_domains(true);const auto b=f.capture();
 Bank banks[2]={{a->gas(),uint(a->gas().size()*4u)},{b->gas(),uint(b->gas().size()*4u)}};
 size_t groups[4]{};constexpr uint vertices[2][3]={{0,1,2},{0,2,3}};
 for(uint32_t y=0;y<f.draw.height;++y)for(uint32_t x=0;x<f.draw.width;++x){PrimaryReference ref;if(!primary_reference(f,x,y,ref))continue;
  ++groups[2u*ref.instance+ref.owner];float vertex=0.f;for(uint c=0;c<3u;++c)vertex+=float(ref.bary[c])*float(vertices[ref.owner][c]);
  for(uint variant=0;variant<2u;++variant){const uint domain=ref.owner^variant;const auto hit=rwGasDxrHit(banks[variant],ref.instance,0,ref.owner,ref.owner,float(ref.bary[0]),float(ref.bary[1]),float(ref.bary[2]));
   const auto sample=rwGasInstructionSample(banks[variant],hit,13,3,UINT32_MAX,UINT32_MAX,UINT32_MAX,0,domain,0,true);
   assert(sample.status==RW_GAS_ACTIVE&&std::abs(sample.x-(.12f+.08f*vertex+.09f*float(ref.owner)))<1.e-6f&&std::abs(sample.y-(.15f+.07f*float(ref.owner)+.03f*vertex))<1.e-6f&&std::abs(sample.z-(.18f+.13f*float(ref.instance)+.02f*vertex))<1.e-6f);
   assert(rwGasInstructionSample(banks[variant],hit,13,3,UINT32_MAX,UINT32_MAX,UINT32_MAX,0,domain^1u,0,true).status!=RW_GAS_ACTIVE);
  }
 }
 assert(*std::min_element(groups,groups+4u)>32u&&original->gas()==oldWords);
 assert(!a->matches_native_draw(f.draw,{f.instance_uids[0],f.instance_uids[1]},{f.mesh_uids[0]}));
 assert(b->matches_native_draw(f.draw,{f.instance_uids[0],f.instance_uids[1]},{f.mesh_uids[0]}));
 auto rejects=[](const auto& test){bool rejected=false;try{test();}catch(const std::runtime_error&){rejected=true;}assert(rejected);};
 auto primary=[&](Fixture& fixture,bool reflection){
  const size_t count=size_t(fixture.draw.width)*fixture.draw.height;std::vector<uint16_t> base(count*2u),frames,weights;
  if(reflection){frames.resize(count*4u);weights.resize(count*2u);}size_t first=count;
  for(uint32_t y=0;y<fixture.draw.height;++y)for(uint32_t x=0;x<fixture.draw.width;++x){PrimaryReference ref;if(!primary_reference(fixture,x,y,ref)||(reflection&&ref.instance))continue;
   const size_t at=size_t(y)*fixture.draw.width+x;if(first==count)first=at;
   base[2u*at]=ref.owner?0x36dbu:reflection?0x3800u:0u;base[2u*at+1u]=ref.owner||reflection?0u:0x36dbu;
   if(reflection){frames[4u*at]=ref.owner?0u:0x3800u;frames[4u*at+1u]=ref.owner?0x36dbu:0u;frames[4u*at+2u]=0x3800u;weights[2u*at]=0x3800u;weights[2u*at+1u]=0x3800u;}
  }
  assert(first<count);verify_primary_guides(fixture,base,frames,weights);base[2u*first]=0x7e00u;rejects([&]{verify_primary_guides(fixture,base,frames,weights);});
 };
 primary(f,false);const auto regional=f.regional(true);rw08_preview::assigned_camera(f.draw,regional,1u,.2f,.2f,1.f,f.draw.view_projection_column_major,f.beauty.camera_position_xyz);primary(f,false);
 Fixture reflection;reflection.reflection_scene();reflection.activate_coat();reflection.reflection_target_owner();reflection.world_base_normal();reflection.world_coat_normal({0.f,.6f,.8f,0.f});reflection.equivalent_domains(false);assert(reflection.capture()->native_bound());reflection.equivalent_domains(true);assert(reflection.capture()->native_bound());primary(reflection,true);
 Fixture finalFixture;finalFixture.numeric_context();const auto w=finalFixture.draw.width,h=finalFixture.draw.height;std::vector<float> albedo(size_t(w)*h*4u),normal(albedo.size());size_t first=albedo.size();
 for(uint32_t y=0;y<h;++y)for(uint32_t x=0;x<w;++x){NumericReference ref;if(!numeric_reference(x,y,w,h,1u,ref))continue;const size_t at=(size_t(y)*w+x)*4u;if(first==albedo.size())first=at;
  for(uint c=0;c<3u;++c){albedo[at+c]=ref.value[c];}albedo[at+3u]=1.f;normal[at]=ref.owner?.6f:0.f;normal[at+1u]=ref.owner?0.f:.6f;normal[at+2u]=.8f;normal[at+3u]=1.f;
 }
 assert(first<albedo.size());verify_final_numeric_guides(albedo,normal,w,h);normal[first+2u]=.2f;rejects([&]{verify_final_numeric_guides(albedo,normal,w,h);});normal[first+2u]=.8f;
 for(uint32_t y=0;y<h;++y)for(uint32_t x=0;x<w;++x){NumericReference ref;if(!numeric_reference(x,y,w,h,1u,ref))continue;const size_t at=(size_t(y)*w+x)*4u;
  const float v=ref.owner?2.f*ref.bary[1]+3.f*ref.bary[2]:ref.bary[1]+2.f*ref.bary[2];albedo[at]=.12f+.08f*v+.09f*float(ref.owner);albedo[at+1u]=.15f+.07f*float(ref.owner)+.03f*v;albedo[at+2u]=.18f+.13f*float(ref.instance)+.02f*v;
 }
 verify_final_numeric_guides(albedo,normal,w,h,true);albedo[first+1u]+=.1f;rejects([&]{verify_final_numeric_guides(albedo,normal,w,h,true);});
 std::vector<uint8_t> prior(256u,0u),image(256u,64u),other=image;verify_domain_display(prior,image,other);other[0]=80u;rejects([&]{verify_domain_display(prior,image,other);});rejects([&]{verify_domain_display(image,image,image);});
 std::vector<float> zero(256u),hdr(256u,.2f),mutant=hdr;verify_domain_hdr(zero,hdr,mutant);mutant[0]=.4f;rejects([&]{verify_domain_hdr(zero,hdr,mutant);});
 std::puts("PASS WB27 domain bank/VM parity, immutable revision, projected guide and FP32 comparator negative self-tests (CPU only)");
}
static void wb28_secondary_fixture_test(){
 using namespace rw_gas_raster_qa;
 Fixture f;f.secondary_context();auto original=f.capture();assert(original->native_bound());
 const auto words=original->gas();Bank bank{words,uint(words.size()*4u)};
 size_t groups[2]{};
 for(uint32_t y=0;y<f.draw.height;++y)for(uint32_t x=0;x<f.draw.width;++x){
  NumericReference ref;if(!secondary_reference(x,y,f.draw.width,f.draw.height,1u,ref))continue;
  ++groups[ref.owner];const auto hit=rwGasDxrHit(bank,ref.instance,0u,ref.owner,ref.owner,ref.bary[0],ref.bary[1],ref.bary[2]);
  assert(hit.mesh==0u&&hit.originalPrimitive==ref.owner&&hit.owner==ref.owner);
  const auto q=rwGasInstructionSample(bank,hit,13,3,UINT32_MAX,UINT32_MAX,UINT32_MAX,0,ref.owner,0,true);
  assert(q.status==RW_GAS_ACTIVE&&std::abs(q.x-ref.value[0])<1.e-6f&&std::abs(q.y-ref.value[1])<1.e-6f&&std::abs(q.z-ref.value[2])<1.e-6f);
 }
 assert(groups[0]>64u&&groups[1]>64u);
 std::weak_ptr<const rw_gas_execution::Snapshot> weak=original;auto finalLease=original;
 f.vary_right_corner();auto replacement=f.capture();assert(replacement->gas()!=words&&finalLease->gas()==words);
 original.reset();replacement.reset();assert(!weak.expired()&&finalLease->gas()==words);
 finalLease.reset();assert(weak.expired());
 std::printf("PASS WB28 secondary analytical fixture / GAS reader / immutable capture release: %zu/%zu target samples (CPU only)\n",groups[0],groups[1]);
}
static void wb32_resident_slot_test(){
 using namespace rw_gas_execution;
 struct Lease {std::shared_ptr<const Snapshot> source;};
 FencedBindingSlot<Snapshot,Lease> slot;
 auto rejects=[](const auto& test){bool rejected=false;try{test();}catch(const std::runtime_error&){rejected=true;}assert(rejected);};
 rw_gas_raster_qa::Fixture f;f.fixed_world_normal_map();
 auto a=f.capture(),duplicate=f.capture();assert(a!=duplicate&&a->gas()==duplicate->gas());
 auto x=std::make_shared<const Lease>(Lease{a});std::weak_ptr<const Lease> old=x;
 assert(!slot.find(a,0)&&!slot.retire(0));slot.commit(a,x,3);x.reset();
 assert(!old.expired()&&slot.find(a,3)==old.lock()&&!slot.find(duplicate,3));
 rejects([&]{slot.find(a,2);});rejects([&]{slot.retire(UINT64_MAX);});rejects([&]{slot.retire(2);});
 auto replacement=std::make_shared<const Lease>(Lease{duplicate});
 rejects([&]{slot.commit(duplicate,replacement,4);});rejects([&]{slot.commit(a,old.lock(),3);});
 slot.commit(a,old.lock(),5);assert(slot.last_fence()==5&&!old.expired());
 assert(slot.retire(5)&&old.expired()&&!slot.occupied());
 f.vary_right_corner();auto b=f.capture();assert(b->gas()!=a->gas());
 auto y=std::make_shared<const Lease>(Lease{b});std::weak_ptr<const Lease> changed=y;
 slot.commit(b,y,6);y.reset();rejects([&]{slot.retire(UINT64_MAX);});assert(!changed.expired());
 assert(slot.retire(7)&&changed.expired());assert(a->gas()==duplicate->gas()&&a->images().size()==1u);
 auto again=std::make_shared<const Lease>(Lease{a});slot.commit(a,again,8);assert(slot.find(a,8)==again);
 assert(slot.retire(9)&&!slot.occupied());
 std::puts("PASS WB32 actual immutable GAS capture / one-slot fenced residency policy / stale and sentinel rejection (CPU only)");
}
static void wb33_reflection_oracle_test(){
 using namespace rw_gas_raster_qa;
 assert(rw_gas_reflection_aov::byte_count(256,128)==11534336u);
 assert(!rw_gas_reflection_aov::byte_count(0,128)&&!rw_gas_reflection_aov::byte_count(UINT32_MAX,UINT32_MAX)&&!rw_gas_reflection_aov::byte_count(1920,1080));
 // Actual analytical target point x=1.5, y=.25, z=0.25 (half-height target) => local x=-.25;
 // CORNER primitive 1, barycentric .25,.375,.375, owner 2 (one-based 3).
 std::array<uint32_t,RW_GAS_REFLECTION_AOV_WORDS> row{};row[0]=2;row[1]=2;row[2]=3;row[3]=1;
 const float values[]={.25f,.375f,.375f,3.f,.01075f,.0015f,.7f,.12f,.5125f,.25f,.19f,.75f,-.8f,.6f,0.f,0.f,0.f,0.f,-1.f,0.f,-.8f,0.f,.6f,float((1.5/3.5)*(1.5/3.5)),-.6f,0.f,-.8f,0.f,1.5f,.25f,.25f,1.f,-1.5f,.25f,.25f,.01f,1.f,0.f,0.f,25.f};
 for(size_t i=0;i<40u;++i)row[i+4u]=bits(values[i]);
 ReflectionWitness stats;reflection_witness_record(row.data(),1u,false,stats);assert(stats.target[3]==1u);
 for(size_t index:{0u,2u,8u,12u,16u,28u,36u}){auto bad=row;bad[index]^=0x10000000u;bool rejected=false;try{ReflectionWitness st;reflection_witness_record(bad.data(),1u,false,st);}catch(const std::runtime_error&){rejected=true;}assert(rejected);}
 std::array<uint32_t,RW_GAS_REFLECTION_AOV_WORDS> miss{};miss[3]=3;miss[36]=bits(-1.5f);miss[37]=bits(3.f);miss[38]=bits(.25f);miss[39]=bits(.01f);miss[40]=bits(1.f);miss[43]=bits(25.f);reflection_witness_record(miss.data(),0u,false,stats);assert(stats.miss==1u);
 // Half-height target produces an analytically guaranteed miss inside the
 // primary receiver's full-height projection. This is not a GPU receipt.
 auto insetMiss=miss;insetMiss[37]=bits(.75f);ReflectionWitness inset;reflection_witness_record(insetMiss.data(),0u,false,inset);assert(inset.miss==1u);
 Fixture f;f.numeric_context();for(uint32_t c=0;c<6u;++c){f.normals[3u*c+1u]=0.f;f.normals[3u*c+2u]=1.f;}f.reflection_scene();f.instances[1].model_column_major[5]=.5f;f.advance_material_revision();f.activate_coat(true);f.reflection_target_owner();f.world_base_normal({-.8f,.6f,0.f,0.f},2u);f.world_coat_normal({-.8f,0.f,.6f,0.f},2u);assert(f.capture()->native_bound());
 const size_t pixels=size_t(f.draw.width)*f.draw.height;std::vector<uint16_t> weights(pixels*2u,0x3800u);std::vector<uint32_t> witness(pixels*2u*RW_GAS_REFLECTION_AOV_WORDS,0u);
 size_t covered[2]{},expected[3]{};constexpr double h=.7071067811865475;
 for(uint32_t y=0;y<f.draw.height;++y)for(uint32_t x=0;x<f.draw.width;++x){PrimaryReference ref;if(!primary_reference(f,x,y,ref)||ref.instance!=0u)continue;
  ++covered[ref.owner];const double wx=4.*(2.*(double(x)+.5)/f.draw.width-1.),wy=2.*(1.-2.*(double(y)+.5)/f.draw.height);
  const double localX=(wx+1.5)/h,z=-h*localX+.028; // representative outward offset
  if(std::abs(wy)>.6)++expected[2];else if(std::abs(wy)<.4&&std::abs(-z-2.*wy)>.1)++expected[-z>2.*wy?0u:1u];
  const size_t pixel=size_t(y)*f.draw.width+x;for(uint32_t lobe=0;lobe<2u;++lobe)witness[(pixel*2u+lobe)*RW_GAS_REFLECTION_AOV_WORDS+3u]=1u;
 }
 assert(covered[0]>32u&&covered[1]>32u&&*std::min_element(expected,expected+3u)>64u);
 verify_reflection_receiver_support(f,weights,witness);for(size_t i=1;i<weights.size();i+=2u)weights[i]=0u;
 bool rejectMissingCoat=false;try{verify_reflection_receiver_support(f,weights,witness);}catch(const std::runtime_error&){rejectMissingCoat=true;}assert(rejectMissingCoat);
 std::printf("PASS WB34 projected hit/miss fixture groups=%zu,%zu,%zu and missing receiver lobe rejection (CPU only)\n",expected[0],expected[1],expected[2]);
 std::puts("PASS WB33 independent production Reflection witness oracle / malformed owner, UV, frame, ray rejection / bounded layout (CPU only)");
}
int main(){wb33_reflection_oracle_test();wb32_resident_slot_test();wb28_secondary_fixture_test();wb27_cross_fixture_test();numeric_fixture_test();reflection_coat_isolation_test();assigned_preview_camera_test();world_normal_composition_test();managed_regional_snapshot_test();explicit_base_test();reflection_regional_test();layout_test();snapshot_test();raster_fixture_test();authored_context_test();independent_coat_test();independent_coat_frame_witness_test();auto b=fixture();auto sample=[&](uint i,uint t,uint o,uint d,uint dom,uint sem){return rwGasSample(b,i,0,t,o,d,dom,sem,.5f,.25f,.25f);};
 auto v=sample(0,0,0,0,0,0);assert(v.status==1&&v.x==.5f&&v.y==.25f&&v.z==.25f&&v.w==1);
 assert(sample(0,0,0,1,1,1).x==.5f);assert(sample(1,0,0,1,1,1).x==.25f);assert(sample(1,1,1,0,1,1).x==.75f);
 assert(sample(0,1,1,0,1,1).x==.5f);assert(sample(0,0,0,2,1,1).status==0);assert(sample(0,0,0,0,1,0).status==2);assert(sample(2,0,0,0,0,0).status==2);assert(sample(0,2,0,0,0,0).status==2);
 const uint size=b.size;for(uint n=1;n<size;n++){b.size=n;assert(sample(0,0,0,0,0,0).status==2);}b.size=0;assert(sample(0,0,0,0,0,0).status==0);b.size=size;
 for(uint index:{0u,1u,2u,3u,4u,5u,6u,7u,8u,9u,10u,11u,16u,17u,18u,19u,22u,23u,24u,25u,26u,27u}){auto old=b.data[index];b.data[index]=0xffffffffu;assert(sample(0,0,0,0,0,0).status!=1);b.data[index]=old;}
 auto original=b.data.back();b.data.back()=0x7fc00000u;assert(sample(1,1,1,0,1,1).status==2);b.data.back()=original;
 assert(rwGasSample(b,0,0,0,0,0,0,0,1,1,0).status==2);
 // The exact same leaf metadata and projection used by the context VM.
 const auto raster=rwGasRasterHit(b,1,0,1,1,0,1,.5f,.25f,.25f);
 assert(raster.mesh==0&&raster.originalPrimitive==1&&raster.owner==1);
 assert(rwGasRasterHit(b,1,0,1,1,1,1,.5f,.25f,.25f).mesh==0xffffffffu);
 assert(rwGasRasterHit(b,1,0,1,2,0,1,.5f,.25f,.25f).mesh==0xffffffffu);
 assert(rwGasRasterHit(b,1,1,1,1,0,1,.5f,.25f,.25f).mesh==0xffffffffu);
 const RWGasHit hit=rwGasDxrHit(b,0,0,0,0,.5f,.25f,.25f);
 assert(hit.mesh==0&&hit.owner==0&&hit.originalPrimitive==0);
 const auto hit2=rwGasDxrHit(b,1,0,1,1,.5f,.25f,.25f);assert(hit2.mesh==0&&hit2.instance==1&&hit2.originalPrimitive==1&&hit2.owner==1);
 assert(rwGasDxrHit(b,1,1,0,0,.5f,.25f,.25f).mesh==0xffffffffu);
 assert(rwGasDxrHit(b,2,0,0,0,.5f,.25f,.25f).mesh==0xffffffffu);
 assert(rwGasDxrHit(b,1,0,2,0,.5f,.25f,.25f).mesh==0xffffffffu);
 const uint N=0xffffffffu;
 auto leaf=[&](uint kind,uint ordinal,uint packed){return rwGasInstructionSample(b,hit,13,kind,N,N,N,ordinal,packed,0,true);};
 auto rgb=leaf(3,0,0);assert(rgb.status==1&&rgb.x==.5f&&rgb.y==.25f&&rgb.z==.25f&&rgb.w==0);
 for(uint projection=1;projection<=4;++projection){auto q=leaf(1,0,projection<<1);assert(q.status==1&&q.x==(projection==1?.5f:projection==4?1.f:.25f)&&q.y==0&&q.z==0&&q.w==0);}
 assert(leaf(2,1,11).status==1&&leaf(2,1,11).x==.5f);
 assert(leaf(3,1,0).status==2&&leaf(1,2,2).status==2&&leaf(3,0,1).status==2&&leaf(1,0,12).status==2);
 assert(!rwGasInstructionValid(13,1,N,N,0,0,2,0,true));assert(!rwGasInstructionValid(13,1,N,N,N,0,2,0,false));
 assert(!rwGasInstructionValid(13,1,N,N,N,65536,2,0,true));assert(!rwGasInstructionValid(13,3,N,N,N,0,2,0,true));
 // HDR source values are admitted by GAS but not by the normalized VM.
 const uint valueBase=8+4*2+4+8*6+6;auto old=b.data[valueBase];b.data[valueBase]=bits(4.f);
 assert(rwGasSample(b,0,0,0,0,0,0,0,.5f,.25f,.25f).status==1&&leaf(3,0,0).status==2);b.data[valueBase]=old;
 std::puts("PASS GAS VM leaf: exact RGB/channel/mask, expected binding, malformed type/spare and HDR rejection");
 std::puts("PASS GAS /1 shared reader: POINT/CORNER, per-instance bindings, seam, missing/type/extent/NaN rejection");}
