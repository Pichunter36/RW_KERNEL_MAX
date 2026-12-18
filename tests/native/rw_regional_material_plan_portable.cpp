#include "../../engine/rw_kernel_gpu/backends/shared/rw_regional_material_plan.h"
#include "../../engine/rw_kernel_gpu/runtime/dcomp/rw_owned_regional_material.h"
#include "../../engine/rw_kernel_gpu/backends/rt_beauty/rw_rt_regional_surfaces.h"
#include "../../engine/rw_kernel_gpu/backends/d3d12_raster/tests/rw_optical_scene_qa.h"
#include "../../engine/rw_kernel_gpu/adapters/raster_dcomp/rw08_material_preview_geometry.h"
#include <cassert>
#include <iostream>
#include "rw_advanced_optics_oracle.h"
#include "rw_mixed_surface_oracle.h"
#include "rw_surface_layer_oracle.h"
#include "../../engine/rw_kernel_gpu/backends/d3d12_raster/tests/rw_relay_material_qa.h"
using namespace rw_regional_material_plan;
template<class F> void rejects(F f){bool caught=false;try{f();}catch(const std::runtime_error&){caught=true;}assert(caught);}
int main(){
 RwRasterBeautyMaterialV1 reflection_cube{};reflection_cube.roughness=.85f;reflection_cube.base_color_linear[0]=.08f;reflection_cube.base_color_linear[1]=.65f;reflection_cube.base_color_linear[2]=.18f;
 const rw_relay_qa::IndexedReflectionFixture reflection_fixture(reflection_cube);
 assert(rw_compiled_material::admit(reflection_fixture.packet));
 assert(rw_property_index::has_owner(reflection_fixture.bytes.data(),reflection_fixture.bytes.size(),0u));
 assert(!rw_property_index::has_owner(reflection_fixture.bytes.data(),reflection_fixture.bytes.size(),1u));
 assert(!rw_compiled_material::has_maps(reflection_fixture.packet,0u));

 const uint32_t meshes[]={12};
 const InstanceRow rows[]={{0,12,0,2,0,1},{0,12,2,2,1,1}};
 const Span spans[]={{0,2,0},{2,10,1},{0,2,2},{2,10,1}};
 validate(rows,2,spans,4,meshes,1,3,2);
 for(uint32_t p=0;p<12;++p){assert(resolve(rows[0],spans,4,0,0,12,p)==(p<2?0u:1u));assert(resolve(rows[1],spans,4,0,0,12,p)==(p<2?2u:1u));}
 assert(resolve(rows[1],spans,4,0,2,10,0)==1);
 const auto first=indexed_draw(rows[0],spans,4,0);assert(first.first_index==0&&first.index_count==6&&first.owner_index==0);
 const auto second=indexed_draw(rows[1],spans,4,0);assert(second.first_index==0&&second.index_count==6&&second.owner_index==2);
 const auto rest=indexed_draw(rows[1],spans,4,1);assert(rest.first_index==6&&rest.index_count==30&&rest.owner_index==1);
 rejects([&]{indexed_draw(rows[0],spans,4,2);});
 const InstanceRow overflow={0,UINT32_MAX,0,1,0,0};const Span too_large={UINT32_MAX-1,1,0};
 rejects([&]{indexed_draw(overflow,&too_large,1,0);});
 rejects([&]{resolve(rows[0],spans,4,0,11,2,0);});rejects([&]{resolve(rows[0],spans,4,1,0,2,0);});
 rejects([&]{resolve(rows[0],spans,4,0,UINT32_MAX,2,1);});
 Span invalid_spans[]={{0,2,0},{3,9,1},{0,2,2},{2,10,1}};rejects([&]{validate(rows,2,invalid_spans,4,meshes,1,3,2);});
 invalid_spans[1]={2,10,3};rejects([&]{validate(rows,2,invalid_spans,4,meshes,1,3,2);});
 invalid_spans[1]={2,10,1};InstanceRow invalid[]={rows[0],rows[1]};invalid[1].first_span=1;rejects([&]{validate(invalid,2,invalid_spans,4,meshes,1,3,2);});
 invalid[1]=rows[1];invalid[1].first_attribute=0;rejects([&]{validate(invalid,2,invalid_spans,4,meshes,1,3,2);});
 validate(nullptr,0,nullptr,0,nullptr,0,0,0);
 // Exact V2 snapshot owns all borrowed tables, including emission sidecar.
 RwRasterMeshV1 mesh{};mesh.index_count=36;RwRasterInstanceV1 instances[2]{};
 RwRasterDrawRequestV1 draw{};draw.mode=RW_RASTER_MODE_BEAUTY;draw.mesh_count=1;draw.instance_count=2;draw.meshes=&mesh;draw.instances=instances;
 InstanceRow v2rows[]={{0,12,0,2,0,0},{0,12,2,2,0,0}};
 Span v2spans[]={{0,2,0},{2,10,1},{0,2,2},{2,10,1}};
 RwRasterBeautyMaterialV1 owners[3]{};for(auto& m:owners){m.roughness=.5f;m.opacity=1.f;}
 owners[1].reserved=2.f;owners[2].reserved=3.f;
 RwRasterEmissionColorV1 colors[3]={{},{ {0.f,0.f,0.f},1u },{{0.f,0.f,0.f},0u}};
 RwRasterRegionalV2 v2={{sizeof(RwRasterRegionalV2),RW_RASTER_REGIONAL_ABI_V2,2,4,3,0,v2rows,v2spans,owners},colors};
 auto owned=rw_owned_regional_material::Snapshot::capture(v2,draw);auto stable=owned->view();
 v2spans[0].owner_index=2;owners[1].reserved=0.f;colors[1].enabled=0;
 assert(stable.base.spans[0].owner_index==0&&stable.base.owners[1].reserved==2.f&&stable.emission_colors[1].enabled==1);
 assert(rw_final_material::raster_emission(stable.base.owners[1].reserved,&stable.emission_colors[1]).signed_strength==2.f);
 assert(rw_final_material::raster_emission(stable.base.owners[2].reserved,&stable.emission_colors[2]).signed_strength==-3.f);
 colors[1].enabled=2;rejects([&]{rw_owned_regional_material::Snapshot::capture(v2,draw);});colors[1].enabled=0;
 owners[1].reserved=17.f;rejects([&]{rw_owned_regional_material::Snapshot::capture(v2,draw);});owners[1].reserved=0.f;
 v2rows[0].attribute_count=1;rejects([&]{rw_owned_regional_material::Snapshot::capture(v2,draw);});v2rows[0].attribute_count=0;
 v2spans[1].first_triangle=3;rejects([&]{rw_owned_regional_material::Snapshot::capture(v2,draw);});
 assert(rw_owned_regional_material::effects_supported(RW_RASTER_MODE_BEAUTY,0,0));
 assert(!rw_owned_regional_material::effects_supported(RW_RASTER_MODE_BEAUTY,RW_RASTER_EFFECT_NVIDIA_DLAA,0));
 assert(!rw_owned_regional_material::effects_supported(RW_RASTER_MODE_BEAUTY,0,1));
 // The actual DXR t1 upload uses the same integer spans. NormalStart remains
 // shared between two instances; material rows and maps use the selected owner.
 namespace rt=rw_rt_regional_surfaces;
 std::vector<rt::Surface> rt_rows(2);rt_rows[0].normalStart=rt_rows[1].normalStart=90u;
 rt::append(rt_rows,stable,draw);
 assert(rt_rows.size()==9&&rt_rows[0].normalStart==90u&&rt_rows[1].normalStart==90u);
 for(uint32_t p=0;p<12;++p){auto a=rt::resolve(rt_rows,0,0,p),b=rt::resolve(rt_rows,1,0,p);
  assert(a.corner==90u+p*3u&&b.corner==a.corner);
  assert(a.owner==(p<2?0u:1u)&&b.owner==(p<2?2u:1u));
  assert(a.material_row==6u+a.owner&&b.material_row==6u+b.owner);
 }
 assert(rt_rows[7].roughCoat[2]==2.f&&rt_rows[7].roughCoat[3]==1.f);
 assert(rt_rows[8].roughCoat[2]==3.f&&rt_rows[8].roughCoat[3]==0.f);
 rejects([&]{rt::resolve(rt_rows,0,1,0);});rejects([&]{rt::resolve(rt_rows,0,0,12);});
 auto tampered=rt_rows;tampered[0].padding[1]=0;rejects([&]{rt::resolve(tampered,0,0,0);});
 tampered=rt_rows;tampered[2].normalStart=1;rejects([&]{rt::resolve(tampered,0,0,0);});
 // Fewer owners than objects is legal: one shared logical material, separate
 // geometry offsets, no accidental read indexed by instance into owner tables.
 Span shared_spans[]={{0,12,0},{0,12,0}};
 InstanceRow shared_rows[]={{0,12,0,1,0,0},{0,12,1,1,0,0}};
 RwRasterRegionalV2 shared={{sizeof(RwRasterRegionalV2),RW_RASTER_REGIONAL_ABI_V2,2,2,1,0,shared_rows,shared_spans,stable.base.owners},stable.emission_colors};
 std::vector<rt::Surface> shared_rt(2);shared_rt[0].normalStart=12;shared_rt[1].normalStart=48;
 rt::append(shared_rt,shared,draw);assert(shared_rt.size()==5);
 for(uint32_t p=0;p<12;++p){auto a=rt::resolve(shared_rt,0,0,p),b=rt::resolve(shared_rt,1,0,p);assert(a.owner==0&&b.owner==0&&a.material_row==4&&b.material_row==4&&a.corner==12+p*3&&b.corner==48+p*3);}
 auto legacy=std::vector<rt::Surface>(1);legacy[0].normalStart=30;legacy[0].roughCoat[3]=1;
 auto ordinary=rt::resolve(legacy,0,0,2);assert(ordinary.corner==36&&ordinary.owner==0&&ordinary.material_row==0);
 draw.mode=RW_GPU_DCOMP_MODE_BEAUTY_PROGRESSIVE;
 assert(rw_owned_regional_material::Snapshot::capture(stable,draw));
 assert(rw_owned_regional_material::effects_supported(draw.mode,0,0));
 assert(rw_owned_regional_material::rt_supported(0,107,100));
 assert(!rw_owned_regional_material::rt_supported(1,107,100));
 assert(!rw_owned_regional_material::rt_supported(0,158,100));
 assert(!rw_owned_regional_material::rt_supported(0,107,75));
 // S117: actual V3 admission, snapshot ownership, GPU t1 owner sidecar and legacy rejection.
 namespace opt=rw_optical_scene;namespace fix=rw_optical_qa;
 RwRasterMeshV1 cube{fix::xyz,8,fix::indices,36};draw.meshes=&cube;
 for(auto& inst:instances)for(int j=0;j<4;++j)inst.model_column_major[5*j]=1.f;
 RwRasterBeautyMaterialV1 plain[2]{};for(auto& m:plain){m.opacity=1.f;m.roughness=.5f;}
 RwRasterEmissionColorV1 black[2]{};
 Span os[]={{0,12,0},{0,12,1}};InstanceRow ir[]={{0,12,0,1,0,0},{0,12,1,1,0,0}};
 RwPbrUniformRowV1 props[]={fix::glass(1.5f,.25f,false,.25f,.5f,1.f),fix::coverage(0.f)};
 RwRasterRegionalV3 v3={{{sizeof(v3),RW_RASTER_REGIONAL_ABI_V3,2,2,2,0,ir,os,plain},black},props};
 auto snap=rw_owned_regional_material::Snapshot::capture(v3.v2,draw);assert(snap->optical());rejects([&]{snap->view();});
 props[0].values[8][0]=2.f;const auto sv=snap->optical_view();assert(sv.optics[0].values[8][0]==1.5f);
 std::vector<rt::Surface> optRows(2);optRows[0].normalStart=12;optRows[1].normalStart=48;
 rt::append(optRows,sv.v2,draw);assert(optRows.size()==8);
 auto h=rt::resolve(optRows,0,0,4);assert(h.corner==24&&h.material_row==6&&optRows[h.material_row].normalStart==4);
 assert(optRows[4].normalStart==opt::Dielectric&&optRows[4].baseMetallic[3]==1.5f&&optRows[4].roughCoat[0]==.25f);
 assert(optRows[5].normalStart==opt::Coverage&&optRows[5].roughCoat[1]==0.f);
 // S119: all three independent advanced groups, packed and resolved by owner.
 auto advanced=fix::glass(1.5f,0,false,.8f,.9f,1.f);fix::dispersion(advanced,1);fix::film(advanced,1);fix::scatter(advanced,.1f,.2f,.3f,.5f);
 const auto advancedProfile=opt::decode(advanced);assert(advancedProfile.advanced==7u);
 assert(advancedProfile.spectralIor[0]<1.5f&&advancedProfile.spectralIor[1]==1.5f&&advancedProfile.spectralIor[2]>1.5f);
 assert(std::abs((advancedProfile.spectralIor[2]-advancedProfile.spectralIor[0])-.025f)<1e-6f);
 props[0]=advanced;auto advancedSnap=rw_owned_regional_material::Snapshot::capture(v3.v2,draw);auto advancedView=advancedSnap->optical_view();
 std::vector<rt::Surface> advancedRows(2);advancedRows[0].normalStart=12;advancedRows[1].normalStart=48;rt::append(advancedRows,advancedView.v2,draw);
 assert(advancedRows.size()==9);const auto aHit=rt::resolve(advancedRows,0,0,4);assert(aHit.material_row==7&&advancedRows[aHit.material_row].normalStart==4&&advancedRows[4].padding[0]==6);
 // The same optical sidecar must be byte-exact from the indexed owner table.
 fix::IndexedFixture indexed_advanced(advancedView.optics,advancedView.v2.base.owners,2u);
 assert(opt::indexed_scope(&advancedView.v2,&indexed_advanced.packet));
 std::vector<rt::Surface> indexedRows(2);indexedRows[0].normalStart=12;indexedRows[1].normalStart=48;
 rt::append(indexedRows,advancedView.v2,draw,&indexed_advanced.packet);
 assert(indexedRows.size()==advancedRows.size()&&!std::memcmp(indexedRows.data(),advancedRows.data(),advancedRows.size()*sizeof(rt::Surface)));
 auto canonical_optics=indexed_advanced.packet;canonical_optics.maps=nullptr;
 const rw_compiled_material::HostIngress optical_ingress(&canonical_optics);
 assert(opt::indexed_scope(&advancedView.v2,optical_ingress.get()));
 std::vector<rt::Surface> hostRows(2);hostRows[0].normalStart=12;hostRows[1].normalStart=48;
 rt::append(hostRows,advancedView.v2,draw,optical_ingress.get());
 assert(hostRows.size()==advancedRows.size()&&!std::memcmp(hostRows.data(),advancedRows.data(),advancedRows.size()*sizeof(rt::Surface)));
 indexed_advanced.set(0u,8u,1.7f);assert(!opt::indexed_scope(&advancedView.v2,&indexed_advanced.packet));
 indexed_advanced.set(0u,8u,1.5f);indexed_advanced.set(1u,35u,.5f);assert(!opt::indexed_scope(&advancedView.v2,&indexed_advanced.packet));
 indexed_advanced.set(1u,35u,0.f);assert(opt::indexed_scope(&advancedView.v2,&indexed_advanced.packet));
 auto incorrect_count=indexed_advanced.packet;incorrect_count.instance_count=1;assert(!opt::indexed_scope(&advancedView.v2,&incorrect_count));
 const auto& a=advancedRows[6];assert(a.normalStart==7&&a.baseMetallic[0]==advancedProfile.spectralIor[0]&&a.baseMetallic[3]==1&&a.roughCoat[0]==.5f&&a.roughCoat[1]==1.4f&&a.roughCoat[2]==.5f);
 float scatterChannel=0;std::memcpy(&scatterChannel,&a.padding[2],4);assert(scatterChannel==.3f);
 const auto bHit=rt::resolve(advancedRows,1,0,4);assert(bHit.material_row==8&&advancedRows[5].padding[0]==0);
 props[0]=fix::glass(1.5f,0,false);fix::dispersion(props[0],0);fix::film(props[0],0);fix::scatter(props[0],0,0,0);assert(opt::decode(props[0]).advanced==0);
 std::vector<rt::Surface> zeroRows(2);rt::append(zeroRows,v3.v2,draw);assert(zeroRows.size()==8&&zeroRows[4].padding[0]==0);
 for(uint32_t i:{12u,13u,14u,15u,32u,33u,34u}){auto missing_advanced_property=advanced;missing_advanced_property.header[1+i/32]&=~(1u<<(i%32));for(float& v:missing_advanced_property.values[i])v=0;rejects([&]{opt::decode(missing_advanced_property);});}
 auto badAdvanced=advanced;badAdvanced.values[8][0]=3;rejects([&]{opt::decode(badAdvanced);});badAdvanced=advanced;badAdvanced.values[13][0]=1;rejects([&]{opt::decode(badAdvanced);});badAdvanced=advanced;badAdvanced.values[6][0]=.4f;rejects([&]{opt::decode(badAdvanced);});badAdvanced=advanced;badAdvanced.values[33][0]=6;rejects([&]{opt::decode(badAdvanced);});
 // Pure SSS uses the same dielectric boundary and directly prepared volume coefficients.
 auto sss=fix::subsurface(1.5f,.2f,10,.8f,.5f,1.f,.5f);auto sp=opt::decode(sss);
 assert(sp.kind==opt::Dielectric&&sp.advanced==4u&&!sp.thin&&sp.anisotropy==.5f);
 for(int c=0;c<3;++c){assert(sp.sigmaA[c]>=0&&sp.sigmaS[c]>=0);assert(std::abs(sp.sigmaA[c]+sp.sigmaS[c]-(.1f*float(1u<<c)))<1e-6f);}
 assert(sp.sigmaA[2]==0&&std::abs(sp.sigmaS[2]-.4f)<1e-6f);
 auto dark=fix::subsurface(1,0,10,0,0,0);auto darkProfile=opt::decode(dark);assert(darkProfile.sigmaS[0]==0&&std::abs(darkProfile.sigmaA[0]-.1f)<1e-6f);
 props[0]=sss;std::vector<rt::Surface> sssRows(2);rt::append(sssRows,v3.v2,draw);assert(sssRows.size()==9&&sssRows[4].padding[0]==6&&sssRows[6].normalStart==4);
 assert(sssRows[4].baseMetallic[0]==sp.sigmaA[0]);float sssRate=0;std::memcpy(&sssRate,&sssRows[6].padding[2],4);assert(sssRate==sp.sigmaS[2]);
 for(uint32_t i:{16u,17u,18u,19u,20u}){auto missing_sss_property=sss;missing_sss_property.header[1]&=~(1u<<i);for(float& v:missing_sss_property.values[i])v=0;rejects([&]{opt::decode(missing_sss_property);});}
 auto badSss=sss;badSss.values[16][0]=.5f;rejects([&]{opt::decode(badSss);});badSss=sss;badSss.values[19][1]=0;rejects([&]{opt::decode(badSss);});badSss=sss;badSss.values[36][0]=1;rejects([&]{opt::decode(badSss);});
 for(double color:{.1,.3,.5,.8,.99})for(double g:{-.5,0.,.5}){const double alpha=opt::subsurface_albedo(color,g);const double s=std::sqrt((1-alpha)/(1-alpha*g));const double reconstructed=(1-s)*(1-.139*s)/(1+1.17*s);assert(std::abs(reconstructed-color)<1e-4);}
 // S201 actual production decode: physical-scale invariance, exact band
 // identities and nonnegative shifted coefficients, no invented GPU claim.
 unsigned scaleCases=0,dispersionCases=0;
 for(float radius:{.04f,.4f,4.f,40.f,400.f})for(float anisotropy:{-.95f,-.5f,0.f,.5f,.95f}){
  auto small=fix::subsurface(1.5f,0,radius,.2f,.6f,1.f,anisotropy);auto large=small;large.values[18][0]*=2.f;
  const auto lo=opt::decode(small),hi=opt::decode(large);
  for(int c=0;c<3;++c){
   assert(std::abs(double(lo.sigmaA[c])+lo.sigmaS[c]-1.0/(double(radius)*small.values[19][c]))<1e-5*double(lo.sigmaA[c]+lo.sigmaS[c]));
   assert(hi.sigmaA[c]*2.f==lo.sigmaA[c]&&hi.sigmaS[c]*2.f==lo.sigmaS[c]);
   assert(std::abs(std::exp(-double(lo.sigmaA[c])*radius)-std::exp(-double(hi.sigmaA[c])*radius*2.0))<1e-7);
   ++scaleCases;
  }
 }
 for(float ior:{1.1f,1.3f,1.5f,2.f,2.7f})for(float scale:{0.f,.2f,.5f,1.f})for(float abbe:{9.f,20.f,50.f,91.f}){
  auto spectral=fix::glass(ior,0,false);fix::dispersion(spectral,scale,abbe);const auto spBand=opt::decode(spectral);
  assert(spBand.spectralIor[1]==ior);
  assert(std::abs(double(spBand.spectralIor[2])-spBand.spectralIor[0]-(double(ior)-1.0)*scale/abbe)<3e-7);
  assert((spBand.advanced&1u)==(scale==0.f?0u:1u));++dispersionCases;
 }
 for(float depth:{.001f,.01f,1.f,100.f,1000.f}){
  auto v=fix::glass(1.5f,0,false,.8f,.9f,1.f);v.values[11][0]=depth;fix::scatter(v,.1f,.2f,.3f,.95f);
  const auto volume=opt::decode(v);double gray=-1;
  for(int c=0;c<3;++c){assert(volume.sigmaA[c]>=0&&volume.sigmaS[c]>=0);
   const double shift=(double(volume.sigmaA[c])+volume.sigmaS[c])*depth+std::log(double(v.values[10][c]));
   if(c==0)gray=shift;else assert(std::abs(gray-shift)<1e-6);
  }
  assert(std::abs(gray-.3)<1e-6);
 }
 std::cout<<"S201 actual optical owner decode: SSS scale="<<scaleCases<<" dispersion="<<dispersionCases<<" gray shift=15 PASS\n";
 // S120 exact unified profile and independent owner/medium addresses.
 auto zeroDepth=fix::surface(1.5f,0,0,1,0);zeroDepth.values[11][0]=0;for(int c=0;c<3;++c)zeroDepth.values[10][c]=1;assert(opt::decode(zeroDepth).depth==0);zeroDepth.values[10][0]=.8f;rejects([&]{opt::decode(zeroDepth);});
 auto mixed=fix::surface(1.5f,0,.2f,.3f,.4f);mixed.values[0][0]=.5f;
 auto mix=opt::decode(mixed);assert(mix.mixed&&mix.metalness==.2f&&mix.transmission==.3f&&mix.subsurface==.4f&&mix.diffuseColor[0]==.3f&&mix.advanced==0);
 props[0]=mixed;std::vector<rt::Surface> mixedRows(2);rt::append(mixedRows,v3.v2,draw);
 fix::IndexedFixture indexed_mixed(props,plain,2u);
 assert(opt::indexed_scope(&v3.v2,&indexed_mixed.packet));
 std::vector<rt::Surface> indexedMixed(2);rt::append(indexedMixed,v3.v2,draw,&indexed_mixed.packet);
 assert(indexedMixed.size()==mixedRows.size()&&!std::memcmp(indexedMixed.data(),mixedRows.data(),mixedRows.size()*sizeof(rt::Surface)));
 indexed_mixed.set(0u,27u,.5f);assert(!opt::indexed_scope(&v3.v2,&indexed_mixed.packet));indexed_mixed.set(0u,27u,0.f);
 indexed_mixed.set(0u,21u,.5f);assert(!opt::indexed_scope(&v3.v2,&indexed_mixed.packet));indexed_mixed.set(0u,21u,0.f);
 indexed_mixed.set(0u,14u,.5f);assert(!opt::indexed_scope(&v3.v2,&indexed_mixed.packet));indexed_mixed.set(0u,14u,0.f);
 assert(opt::indexed_scope(&v3.v2,&indexed_mixed.packet));
 assert(mixedRows.size()==11);const auto mh=rt::resolve(mixedRows,0,0,4);assert(mh.material_row==9&&mixedRows[mh.material_row].normalStart==4);
 const auto& boundary=mixedRows[4];assert(boundary.padding[1]==6&&boundary.padding[0]==0);
 const auto& meta=mixedRows[6];assert(meta.baseMetallic[3]==.2f&&meta.roughCoat[0]==.3f&&meta.roughCoat[1]==.4f&&meta.padding[0]==7);
 const auto& sssMedium=mixedRows[7];assert(sssMedium.padding[0]==8&&sssMedium.padding[1]==0&&sssMedium.baseMetallic[0]==mix.sssA[0]);
 float sssSigma=0;std::memcpy(&sssSigma,&mixedRows[8].padding[0],4);assert(sssSigma==mix.sssS[0]&&mixedRows[8].normalStart==4);
 assert(rt::resolve(mixedRows,1,0,4).material_row==10&&mixedRows[5].padding[1]==0);
 for(uint32_t i:{1u,16u,17u,18u,19u,20u}){auto missing_mixed_property=mixed;missing_mixed_property.header[1]&=~(1u<<i);for(float& v:missing_mixed_property.values[i])v=0;rejects([&]{opt::decode(missing_mixed_property);});}
 auto badMix=mixed;badMix.values[6][0]=.3f;rejects([&]{opt::decode(badMix);});badMix=mixed;badMix.values[2][0]=1.01f;rejects([&]{opt::decode(badMix);});badMix=mixed;badMix.values[35][0]=.5f;rejects([&]{opt::decode(badMix);});
 badMix=mixed;fix::dispersion(badMix,1);rejects([&]{opt::decode(badMix);});badMix=mixed;fix::film(badMix,1);rejects([&]{opt::decode(badMix);});
 auto roughMix=fix::surface(1.5f,.3f,.2f,.5f,1);assert(opt::decode(roughMix).mixed);fix::scatter(roughMix,.1f,.2f,.3f,.4f);assert(opt::decode(roughMix).advanced==4u);
 auto advMix=fix::surface(1.5f,0,.2f,.5f,1);fix::scatter(advMix,.1f,.2f,.3f,.4f);fix::dispersion(advMix,1);fix::film(advMix,1);props[0]=advMix;
 std::vector<rt::Surface> advMixRows(2);rt::append(advMixRows,v3.v2,draw);assert(advMixRows.size()==12&&advMixRows[4].padding[0]==9&&advMixRows[4].padding[1]==6);
 assert(advMixRows[8].normalStart==7&&advMixRows[9].normalStart==7&&advMixRows[8].baseMetallic[0]==advMixRows[9].baseMetallic[0]);
 float sssMediumRate=0,transMediumRate=0;std::memcpy(&sssMediumRate,&advMixRows[8].padding[0],4);std::memcpy(&transMediumRate,&advMixRows[9].padding[0],4);assert(sssMediumRate!=transMediumRate);
 // S121 canonical Surface: reflective-only / thin / bounded layers, no legacy authoring selector.
 auto reflective=fix::surface(1.5f,0,0,0,0);reflective.header[1]|=8u;reflective.values[35][0]=.35f;
 assert(opt::decode(reflective).reflectiveOnly);props[0]=reflective;
 {RwRasterMeshV1 open{fix::xyz,8,fix::indices,3};draw.meshes=&open;for(auto& x:ir)x.primitive_count=1;for(auto& x:os)x.triangle_count=1;
 auto openSnapshot=rw_owned_regional_material::Snapshot::capture(v3.v2,draw);assert(openSnapshot->optical());
 auto bulk=reflective;bulk.values[35][0]=1;bulk.values[9][0]=1;props[0]=bulk;rejects([&]{rw_owned_regional_material::Snapshot::capture(v3.v2,draw);});
 props[0]=reflective;draw.meshes=&cube;for(auto& x:ir)x.primitive_count=12;for(auto& x:os)x.triangle_count=12;}
 auto thinSurface=reflective;thinSurface.values[36][0]=1;thinSurface.values[9][0]=1;for(int c=0;c<3;++c)thinSurface.values[10][c]=1;assert(opt::decode(thinSurface).thin&&!opt::decode(thinSurface).mixed);
 auto tinted=reflective;tinted.values[2][0]=1;tinted.values[4][0]=.4f;tinted.values[5][0]=.5f;tinted.values[6][0]=.25f;assert(opt::decode(tinted).specularWeight==.4f);props[0]=tinted;
 std::vector<rt::Surface> extraRows(2);rt::append(extraRows,v3.v2,draw);assert(extraRows.size()==12&&extraRows[4].padding[2]==1);const auto& ex=extraRows[extraRows[extraRows[4].padding[1]].padding[1]];assert(ex.baseMetallic[0]==.5f&&ex.baseMetallic[3]==.4f);
 auto matte=reflective;matte.values[4][0]=0;matte.values[3][0]=.8f;matte.values[0][0]=.6f;assert(opt::decode(matte).diffuseRoughness==.8f);props[0]=matte;std::vector<rt::Surface> eonRows(2);rt::append(eonRows,v3.v2,draw);const auto& er=eonRows[eonRows[eonRows[4].padding[1]].padding[1]];assert(er.roughCoat[0]==.8f&&er.roughCoat[3]==.6f);
 auto coat=matte;coat.values[3][0]=0;coat.header[1]|=0x07e00000u;coat.values[21][0]=.8f;for(int c=0;c<3;++c)coat.values[22][c]=1;coat.values[25][0]=1.6f;coat.values[26][0]=1;assert(opt::decode(coat).coatWeight==.8f);props[0]=coat;std::vector<rt::Surface> coatRows(2);rt::append(coatRows,v3.v2,draw);const auto& cr=coatRows[coatRows[coatRows[4].padding[1]].padding[1]];assert(cr.roughCoat[1]==.8f&&cr.roughCoat[2]==1.6f);
 auto invalidCoat=coat;invalidCoat.values[23][0]=.1f;rejects([&]{opt::decode(invalidCoat);});invalidCoat=coat;invalidCoat.values[35][0]=1;invalidCoat.values[9][0]=.2f;rejects([&]{opt::decode(invalidCoat);});
 rw_surface_layer_oracle::check();
 props[0]=fix::glass(1.5f,.25f,false);rw_advanced_optics_oracle::check();rw_mixed_surface_oracle::check();
 auto badProfile=fix::glass(1.5f,.25f,true);rejects([&]{opt::decode(badProfile);});
 badProfile=fix::glass(1.5f,0,true,.25f);rejects([&]{opt::decode(badProfile);});
 badProfile=fix::glass(1.5f,.01f,false);rejects([&]{opt::decode(badProfile);});
 badProfile=fix::coverage(.5f);badProfile.values[1][0]=1.f;rejects([&]{opt::decode(badProfile);});
 badProfile=fix::glass(1.5f,0,false);badProfile.values[35][0]=.5f;rejects([&]{opt::decode(badProfile);});
 cube.index_count=33;rejects([&]{opt::validate_shell(cube,instances[0]);});cube.index_count=36;
 uint32_t reversed[36];for(int j=0;j<36;j+=3){reversed[j]=fix::indices[j];reversed[j+1]=fix::indices[j+2];reversed[j+2]=fix::indices[j+1];}cube.indices=reversed;rejects([&]{opt::validate_shell(cube,instances[0]);});cube.indices=fix::indices;
 instances[0].model_column_major[0]=-1.f;rejects([&]{rw_owned_regional_material::Snapshot::capture(v3.v2,draw);});instances[0].model_column_major[0]=1.f;
 plain[0].metallic=1.f;rejects([&]{rw_owned_regional_material::Snapshot::capture(v3.v2,draw);});plain[0].metallic=0.f;
 v3.optics=nullptr;rejects([&]{rw_owned_regional_material::Snapshot::capture(v3.v2,draw);});
 // Exact authored preview sphere and model transform; CPU topology only.
 const auto sphere=rw08_preview::sphere();RwRasterMeshV1 previewMesh{sphere.xyz.data(),uint32_t(sphere.xyz.size()/3),sphere.indices.data(),uint32_t(sphere.indices.size())};
 RwRasterInstanceV1 previewInstance{};float previewVp[16]{};rw08_preview::matrices(.42f,.28f,1.f,128,128,previewInstance.model_column_major,previewVp,105.f);
 opt::validate_shell(previewMesh,previewInstance);assert(previewMesh.vertex_count==922u&&previewMesh.index_count==5520u);
 std::cout<<"S118 preview sphere topology PASS\n";
 std::cout<<"S117 V3 scene admission, closed shell, owner row, immutable copy, exact rejects PASS\n";
 std::cout<<"Regional owner addressing: shared mesh, independent owners, descriptor offsets, DXR t1 and strict table coverage PASS\n";
}
