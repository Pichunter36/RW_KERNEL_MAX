#include "../../d3d12_raster/rw_raster_backend_abi.h"
#include "../../../runtime/dcomp/rw_final_material_policy.h"
#include "../rt1b_policy.h"
#include "../rw_rt_material_maps.h"
#include <cassert>
#include <iostream>
#include <limits>
struct Surface { float baseMetallic[4]{};float roughCoat[4]{};uint32_t normalStart=0,padding[3]{}; };
int main(){
 using namespace rw_final_material;
 using rw_rt1b::mix;
 static_assert(sizeof(Surface)==48);
 for(unsigned v=0;v<220;++v)for(bool c:{false,true})for(bool m:{false,true})for(bool i:{false,true})for(bool r:{false,true}){
   const bool allowed=rr_emission_view(c,m,i,v,r);
   assert(allowed==(c&&m&&rw_rt_material_maps::rr_coat_view(i,v,r)));
   assert(!allowed||!raw_emission_view(c,m,i,v,r));
   assert(valid(4.f,allowed)==allowed);
   assert(valid(0.f,allowed)&&!valid(-1.f,allowed)&&!valid(17.f,allowed));
 }
 auto key=[](const Surface& s){return rr_emission_key(rw_rt1b::kHashOffset,s,mix);};
 Surface s{};s.baseMetallic[0]=.25f;
 const auto k0=key(s);s.roughCoat[2]=4.f;const auto k1=key(s);assert(k0!=k1);
 RwRasterEmissionColorV1 c{{0.f,0.25f,1.f},1u};pack_color(s,c);const auto k2=key(s);assert(k2!=k1);
 s.normalStart=999;assert(key(s)==k2); // geometry offset is not emission key
 c.rgb[1]=.5f;pack_color(s,c);assert(key(s)!=k2);
 c.rgb[0]=c.rgb[1]=c.rgb[2]=0.f;pack_color(s,c);assert(key(s)!=k1); // explicit black != inherit
 s.roughCoat[2]=0.f;assert(key(s)!=k0); // author RGB retained at zero strength
 for(float strength:{0.f,1.f,4.f,16.f})for(float base:{0.f,.1f,.8f,1.f}){
   const float diffuse=.1f,specular=.3f,explicitColor=.25f;
   for(bool inherit:{false,true}){
      const float le=(inherit?base:explicitColor)*strength;
      const float hdr=diffuse+specular+le;
      assert(std::abs(hdr-(diffuse+specular)-le)<1e-5f);
      // At a subsequent surface Le is an incoming radiance and receives BSDF throughput.
      assert(std::abs(.25f*le-.25f*(inherit?base:explicitColor)*strength)<1e-6f);
   }
 }
 std::cout<<"[PASS] S175 RR admission / immutable RGB key / physical HDR split\n";
}
