#include "../rw_rt_material_maps.h"
#include "../rw_rt_reconstruction_contract.h"
#include "../rw_rt_interactive_policy.h"
#include "../rt_int2_adaptive_primary_policy.h"
#include "../rt6_nrd_metric_space.h"
#include "../rt_specular_firefly0a3_policy.h"
#include <cassert>
#include <cmath>
#include <iostream>
int main(){
 using namespace rw_rt_material_maps;
 using namespace rw_rt6_nrd_metric_space;
 using namespace rw_rt_reconstruction;
 for(unsigned v=0;v<256;++v)for(bool i:{false,true})for(bool rr:{false,true}){
  const bool expected=!rr&&(i?(v>=165&&v<=168)||v==170:v==105);
  assert(reblur_coat_view(i,v,rr)==expected);
  assert(nrd_coat_view(i,v,rr)==(expected||relax_coat_view(i,v,rr)));
  if(expected){assert(rt_view(i,v));assert(from_view(v)==Backend::Reblur);assert(rw_rt_int2::vendor_pack_qa(v)==v);}
 }
 RwRasterMaterialInstanceV6 m{};for(auto& s:m.slots)s.image_index=RW_RASTER_BASE_COLOR_NONE;
 m.slots[0].image_index=0;m.slots[3].image_index=0;m.slots[3].repeat_mm=75.f;
 for(unsigned v:{105u,108u,133u,158u,165u,166u,167u,168u,170u,172u,174u,175u}){
  const bool i=v>=165;const auto p=project(m,nrd_coat_view(i,v));
  assert(p.slots[0].image_index==0);
  assert(p.slots[3].image_index==(nrd_coat_view(i,v)?0u:RW_RASTER_BASE_COLOR_NONE));
 }
 const auto interactiveProbe=rw_rt_specular_firefly0a3::baseline_probe(rw_rt_specular_firefly0a3::select_probe(true,165,0));
 assert(interactiveProbe==13u);assert(metric_matrices(interactiveProbe)&&metric_depth_and_range(interactiveProbe));
 assert(metric_matrices(9u)&&metric_depth_and_range(9u));assert(!metric_depth_and_range(0u));
 assert(denoising_range(9u)==500.f&&denoising_range(13u)==500.f);
 // Unit-invariance oracle: any dimensionless roughness-dependent scale multiplies
 // the same linear distance denominator. Not a reimplementation of NRD's curve.
 for(double z:{0.,100.,1000.,100000.})for(double hit:{0.,10.,1000.,500000.})for(double q:{.01,.18,.7,1.}){
  const double mm=hit/((kReblurHitA+kReblurHitB*z)*q);
  const double metre=(hit*.001)/((kReblurHitA*.001+kReblurHitB*z*.001)*q);
  assert(std::abs(mm-metre)<=1e-10*std::max(1.,mm));
 }
 std::cout<<"[PASS] S169 REBLUR selectors / V6 projection / normalized probes / distance dimensional invariance\n";
}
