#include "../rw_raster_material_records.h"
#include "../../rt_beauty/rw_rt_material_maps.h"
#include <algorithm>
#include <cassert>
#include <cmath>
#include <iostream>
// Independent point/linear filtering oracle: address individual texel taps,
// not a folded UV followed by a repeat sampler. No Windows GPU claimed here.
static int positive_mod(int x,int n){const int q=x%n;return q<0?q+n:q;}
static int address(int i,int n,unsigned mode){
    if(mode==1)return std::clamp(i,0,n-1);
    if(mode==2){int k=positive_mod(i,2*n);return k<n?k:2*n-1-k;}
    return positive_mod(i,n);
}
static double sample(double u,unsigned mode){
    const double pixels[]={.1,.3,.8};const double x=u*3-.5;const int i=int(std::floor(x));const double t=x-i;
    return pixels[address(i,3,mode)]*(1-t)+pixels[address(i+1,3,mode)]*t;
}
static double sign(double u){return 1-2*(2*(u*.5-std::floor(u*.5))>=1?1:0);}
static void close(double x,double y){assert(std::abs(x-y)<1.e-9);}
int main(){
 static_assert(sizeof(RwRasterMaterialMapV5)==36&&sizeof(RwRasterMaterialInstanceV5)==180);
 static_assert(sizeof(RwRasterMaterialMapV6)==40&&sizeof(RwRasterMaterialInstanceV6)==200&&sizeof(RwRasterMaterialSetV6)==32);
 std::vector<uint8_t> bytes(256);RwRasterBaseColorImageV1 img{1,1,1,0,256,bytes.data()};
 RwRasterMaterialInstanceV5 legacy{};for(auto& m:legacy.slots)m={UINT32_MAX,0.f,0u};
 legacy.slots[0]={0,250.f,0u,.5f,.25f,0.f,1.f,.25f,-.5f};legacy.slots[4]={0,250.f,0u};
 RwRasterMaterialSetV5 v5{sizeof(v5),RW_RASTER_MATERIAL_ABI_V5,1,1,&img,&legacy};assert(rw_base_color::valid(v5,1));
 std::vector<RwRasterMaterialInstanceV6> storage;auto v6=rw_base_color::upgrade(v5,storage);assert(rw_base_color::valid(v6,1));
 assert(v6.images==v5.images&&v6.images[0].bytes==bytes.data());for(const auto& m:storage[0].slots)assert(m.address_mode==0u);
 auto& color=storage[0].slots[0];auto& normal=storage[0].slots[4];assert(color.factor==.5f&&color.sin_rotation==1.f&&color.offset_v==-.5f);
 rw_raster_material_records::LegacyMapKey key;key.capture(storage.data(),1);color.address_mode=1;normal.address_mode=2;
 assert(!key.matches(storage.data(),1)&&rw_rt_material_maps::supported(v6,1));key.capture(storage.data(),1);
 auto projected=rw_rt_material_maps::project(storage[0]);assert(projected.slots[0].address_mode==1&&projected.slots[4].address_mode==2);
 color.address_mode=2;assert(!key.matches(storage.data(),1));color.address_mode=3;assert(!rw_base_color::valid(v6,1));color.address_mode=1;
 storage[0].slots[1].address_mode=1;assert(!rw_base_color::valid(v6,1));storage[0].slots[1].address_mode=0;assert(rw_base_color::valid(v6,1));
 auto wrong=v6;wrong.abi_version=RW_RASTER_MATERIAL_ABI_V5;assert(!rw_base_color::valid(wrong,1));
 for(double u:{-2.75,-1.01,-1.,-.75,-.4,-.01,0.,.01,.3,.9,1.,1.1,2.3}){
    close(sample(u,0),sample(u+1,0));close(sample(u,2),sample(u+2,2));close(sample(u,2),sample(-u,2));
    close(sample(u,2),sample(2-u,2));
    if(u<0)close(sample(u,1),.1);
    if(u>1)close(sample(u,1),.8);
    const auto tile=int(std::floor(u));close(sign(u),positive_mod(tile,2)?-1:1);
 }
 close(sample(0,0),.45);close(sample(1,0),.45);close(sample(0,2),.1);close(sample(1,2),.8);
 assert(sample(-.4,0)!=sample(-.4,1)&&sample(-.4,2)!=sample(-.4,1)&&sample(-.4,2)!=sample(-.4,0));
 // Derivative signs of triangular mirror wave away from folds, including negative tiles.
 const auto mirror=[](double u){return 1-std::abs(1-2*(u*.5-std::floor(u*.5)));};
 for(double u:{-3.25,-2.25,-1.25,-.25,.25,1.25,2.25,3.25})close((mirror(u+1.e-5)-mirror(u-1.e-5))/(2.e-5),sign(u));
 std::cout<<"MAT162 V6 legacy ABI, exact cache, address tap oracle and mirror normal parity PASS\n";
}
