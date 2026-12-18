// Actual production read-side scalar HLSL helpers, independent native wire fixtures.
#include <iostream>
#include <cstdlib>
#include <array>
#include <limits>
#include <algorithm>
#include <cstring>
#include <stdexcept>
#include "../../engine/rw_kernel_gpu/backends/d3d12_raster/tests/rw_relay_material_qa.h"
#include "../../engine/rw_kernel_gpu/backends/d3d12_raster/material_execution/rw_material_execution_dynamic.hlsli"
#include "../../engine/rw_kernel_gpu/backends/d3d12_raster/s224_vm_typed_fixture.h"
static unsigned headers=0,spans=0,roots=0,kindsChecked=0,fixtureChecks=0;
static void req(bool v,const char* m){if(!v){std::cerr<<m<<'\n';std::exit(1);}}
static uint referenceHeader(uint bytes,uint owners,uint programs,uint records,uint images){
 if(!bytes||(bytes==16u&&!owners&&!programs&&!records&&!images))return RW_VM_ABSENT;
 if(owners>20000u||programs<1u||programs>64u||records<programs||uint64_t(records)>uint64_t(programs)*32u||images<1u||images>8u)return RW_VM_INVALID;
 return uint64_t(bytes)==16ull+24ull*owners+8ull*programs+64ull*records?RW_VM_ACTIVE:RW_VM_INVALID;
}
int main(){
 constexpr uint U=0xffffffffu;
 auto h=[&](uint b,uint o,uint p,uint r,uint i){req(rwDynamicHeaderState(b,o,p,r,i)==referenceHeader(b,o,p,r,i),"header parity");++headers;};
 for(uint o:{0u,1u,2u,19999u,20000u,20001u,U})for(uint p:{0u,1u,2u,32u,63u,64u,65u,U})for(uint r:{0u,1u,2u,31u,32u,33u,63u,64u,65u,2048u,2049u,U})for(uint i:{0u,1u,8u,9u,U}){
  const uint b=uint(16ull+24ull*o+8ull*p+64ull*r);
  for(uint n:{0u,15u,16u,b,b-1u,b+1u,U})h(n,o,p,r,i);
 }
 for(uint r:{0u,1u,2u,31u,32u,33u,63u,64u,2048u,U})for(uint f:{0u,1u,2u,31u,32u,33u,63u,64u,2047u,2048u,r,r-1u,U})for(uint c:{0u,1u,2u,31u,32u,33u,U}){
  req(rwDynamicSpanValid(f,c,r)==(c>0u&&c<=32u&&uint64_t(f)+uint64_t(c)<=r),"span parity");++spans;
 }
 for(uint e:{0u,1u,2u,63u,64u,65u,U})for(uint a:{0u,1u,2u,63u,64u,65u,U})for(uint k=0;k<8;++k)for(uint v=0;v<8;++v){
  req(rwDynamicRootValid(e,a,k,v)==(e>0u&&e==a&&(k==1u||k==3u||k==4u||k==5u)&&k==v),"root parity");++roots;
 }
 for(uint i=0;i<rw_property_index::count;++i){uint k=rw_property_index::program_kind(i);if(!k)continue;req(rwDynamicExpectedKind(i,rw_property_index::kinds[i])==k,"native semantic kind");++kindsChecked;}
 req(rwDynamicExpectedKind(8u,1u)==5u&&rwDynamicExpectedKind(25u,1u)==4u&&rwDynamicExpectedKind(8u,2u)==0u&&rwDynamicExpectedKind(25u,6u)==0u,"typed IOR");
 rw_relay_qa::Fixture f; f.assign(true,true);f.enable_indexed({.15f,.22f,.85f});
 const auto verify=[&](){
  req(rw_compiled_material::admit(f.packet),"real RELAY packet admission");++fixtureChecks;
  for(bool canonical:{false,true}){auto w=rw_material_execution::gpu_words(&f.execution,canonical);uint bytes=uint(w.size()*sizeof(uint32_t));
   req(rwDynamicHeaderState(bytes,w[0],w[1],w[2],w[3])==RW_VM_ACTIVE,"actual native bank envelope");++fixtureChecks;
   req(rwDynamicHeaderState(bytes-1u,w[0],w[1],w[2],w[3])==RW_VM_INVALID,"truncated native bank");++fixtureChecks;
   uint s=4u+6u*w[0],first=w[s],count=w[s+1u];req(rwDynamicSpanValid(first,count,w[2]),"actual native span");++fixtureChecks;
   uint terminal=4u+6u*w[0]+2u*w[1]+16u*(first+count-1u);req(rwDynamicRootValid(1u,w[1],3u,w[terminal+1u]),"actual native color terminal");++fixtureChecks;
   req(!rwDynamicRootValid(2u,w[1],3u,w[terminal+1u])&&!rwDynamicRootValid(1u,w[1],5u,w[terminal+1u]),"wrong count / kind");++fixtureChecks;
  }
 };
 verify();const auto orig=f.instructions[1];f.instructions[1].data[0]=.95f;f.instructions[1].data[1]=.05f;f.instructions[1].data[2]=.10f;verify();f.instructions[1]=orig;verify();
 {
  rw_s224_qa::TypedBank typed(f);
  for(const auto mode:std::array<std::array<bool,3>,4>{{{{false,false,false}},{{true,false,false}},{{false,true,false}},{{true,true,true}}}}){
   typed.bind(mode[0],mode[1],mode[2]);req(rw_compiled_material::admit(f.packet),"typed bank native admission");++fixtureChecks;
   const auto w=rw_compiled_material::gpu_execution_words(f.packet);
   req(rwDynamicHeaderState(uint(w.size()*4u),w[0],w[1],w[2],w[3])==RW_VM_ACTIVE,"typed native envelope");++fixtureChecks;
   req(w[0]==0u,"typed canonical compact bank");++fixtureChecks;
   for(uint p=0;p<w[1];++p){const uint first=w[4+2*p],count=w[5+2*p],at=4u+2u*w[1]+16u*(first+count-1u);req(rwDynamicSpanValid(first,count,w[2]),"typed native span");++fixtureChecks;
    const uint kind=p==0u?3u:p==1u?1u:5u;req(rwDynamicRootValid(w[1],w[1],kind,w[at+1]),"typed native terminal");++fixtureChecks;
   }
  }
 }
 req(rw_compiled_material::admit(f.packet),"typed restore native admission");++fixtureChecks;
 req(rwDynamicHeaderState(16u,0u,0u,0u,0u)==RW_VM_ABSENT,"native dummy");++fixtureChecks;
 std::cout<<"[PASS] S224 actual VM scalar boundary: headers="<<headers<<" spans="<<spans<<" roots="<<roots<<" kinds="<<kindsChecked<<" nativeFixture="<<fixtureChecks<<" total="<<headers+spans+roots+kindsChecked+fixtureChecks<<"\n";
}
