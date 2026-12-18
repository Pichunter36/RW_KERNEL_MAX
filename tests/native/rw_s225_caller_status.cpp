// Actual extracted S225 HLSL callers, with mock read-side transport and sample.
// This validates result routing/status only; not GPU compiler, texture or BSDF.
#include <algorithm>
#include <cmath>
#include <iostream>
#include <limits>
#include <stdexcept>
#include <array>
using uint=unsigned;
struct float2{float x=0,y=0;};
struct float3{float x,y,z;float3(float a=0,float b=0,float c=0):x(a),y(b),z(c){} };
struct float4{float x,y,z,w;float3 rgb;float4(float a=0,float b=0,float c=0,float d=0):x(a),y(b),z(c),w(d),rgb(a,b,c){} float operator[](uint i)const{return i==0?x:i==1?y:i==2?z:w;} };
float3 operator*(float3 v,float a){return {v.x*a,v.y*a,v.z*a};}
float3 operator+(float3 v,float a){return {v.x+a,v.y+a,v.z+a};}
bool operator<(float3 v,float a){return v.x<a||v.y<a||v.z<a;}
bool any(bool v){return v;}
float clamp(float x,float a,float b){return std::clamp(x,a,b);}
float saturate(float x){return clamp(x,0,1);}
float3 saturate(float3 v){return {saturate(v.x),saturate(v.y),saturate(v.z)};}
struct RW_MaterialMapV8{float repeatMM=0;uint channel=0;float factor=1,bias=0;};
struct RW_RT_MaterialMaps{RW_MaterialMapV8 slots[6];};
struct RW_RT_MaterialFootprint{float2 uvMetric,dx,dy;bool coarse=false,secondary=false;};
RW_RT_MaterialMaps RW_RT_Maps[1];
struct Binding{bool bound=false;float4 value;unsigned calls=0;};
Binding indexed[43],dynamic[6];unsigned sampleCalls=0;
bool rwRtIndexedEvaluate(uint,uint semantic,RW_RT_MaterialFootprint,float4& v){auto& a=indexed[semantic];++a.calls;v=a.value;return a.bound;}
bool rwDynamicEvaluate(uint,uint slot,float2,float2,float2,bool,bool,float4& v){auto& a=dynamic[slot];++a.calls;v=a.value;return a.bound;}
float4 rwRtMaterialSample(RW_MaterialMapV8,RW_RT_MaterialFootprint){++sampleCalls;return {0.6f,0.2f,0.4f,1.0f};}
constexpr uint RW_INDEX_BASE_WEIGHT=0,RW_INDEX_LEGACY_EMISSION_COLOR=42;
#include "rw_s225_actual_callers.inc"
unsigned comparisons=0;
void req(bool v,const char* why){++comparisons;if(!v)throw std::runtime_error(why);}
void eq(float a,float b,const char* why){req(a==b,why);}
void eq(float3 a,float3 b,const char* why){eq(a.x,b.x,why);eq(a.y,b.y,why);eq(a.z,b.z,why);}
void reset(){for(auto& x:indexed)x=Binding{};for(auto& x:dynamic)x=Binding{};RW_RT_Maps[0]={};sampleCalls=0;}
const float3 defaultBase(0.13f,0.27f,0.39f),fallbackEmission(0.16f,0.23f,0.52f);const float defaultMetal=0.31f,defaultRough=0.47f,defaultCoat=0.19f;
struct Values{float3 base=defaultBase;float metal=defaultMetal,rough=defaultRough,coat=defaultCoat;float3 emission=fallbackEmission;};
Values evaluate(){Values x;RW_RT_MaterialFootprint f;rwRtMaterialEvaluate(0,f,x.base,x.metal,x.rough);x.coat=rwRtMaterialCoat(0,f,x.coat);x.emission=rwRtMaterialEmission(0,f,x.emission);return x;}
void expected(Values a,Values b){eq(a.base,b.base,"base");eq(a.metal,b.metal,"metal");eq(a.rough,b.rough,"rough");eq(a.coat,b.coat,"coat");eq(a.emission,b.emission,"emission");}
void set(Values& x,uint slot,float4 value,bool invalid){switch(slot){case 0:x.base=invalid?float3(-1,-1,-1):saturate(value.rgb);break;case 1:x.metal=invalid?-1:saturate(value.x);break;case 2:x.rough=invalid?-1:clamp(value.x,0.04f,1);break;case 3:x.coat=invalid?-1:saturate(value.x);break;case 5:x.emission=invalid?float3(-1,-1,-1):saturate(value.rgb);break;default:throw std::runtime_error("unexpected slot");}}
int main(){try{
 const uint slots[]={0,1,2,3,5};const uint semantics[]={1,2,6,21,42};
 const float inf=std::numeric_limits<float>::infinity(),nan=std::numeric_limits<float>::quiet_NaN(),tiny=std::numeric_limits<float>::min();
 const float statuses[]={0.0f,-0.0f,-1.0f,1.0f,inf,-inf,nan,tiny,-tiny};
 for(uint i=0;i<5;i++)for(float w:statuses)for(float v:{0.0f,0.02f,0.04f,0.5f,1.0f})for(bool canonical:{false,true}){
  reset();const uint slot=slots[i],semantic=semantics[i];const float4 bound(v,0.3f,0.8f,w);const bool invalid=w!=0;
  RW_RT_Maps[0].slots[slot].repeatMM=1; // active fallback must not be sampled
  if(canonical){indexed[semantic]={true,bound,0};dynamic[slot]={true,float4(0.9f,0.1f,0.2f,0),0};}else dynamic[slot]={true,bound,0};
  Values expect;set(expect,slot,bound,invalid);expected(evaluate(),expect);req(indexed[semantic].calls==1,"indexed resolved once");req(dynamic[slot].calls==(canonical?0u:1u),"indexed wins; invalid never falls back");req(sampleCalls==0,"active never falls back to fixed");
 }
 for(uint i=0;i<5;i++){
  reset();expected(evaluate(),Values{});req(sampleCalls==0,"absence fallback");
  const uint slot=slots[i];auto& m=RW_RT_Maps[0].slots[slot];m.repeatMM=1;m.factor=.5f;m.bias=.1f;
  Values want;set(want,slot,float4(.6f*.5f+.1f,.2f*.5f+.1f,.4f*.5f+.1f,0),false);expected(evaluate(),want);req(sampleCalls==1,"one fixed sample after absent indexed/dynamic");
 }
 for(float w:statuses)for(float v:{0.0f,0.2f,0.5f,1.0f}){
  reset();indexed[0]={true,float4(v,0,0,w),0};const auto q=rwRtMaterialWeightedBase(0,{},defaultBase);eq(q,w==0?defaultBase*v:float3(-1,-1,-1),"weight status");
 }
 reset();eq(rwRtMaterialWeightedBase(0,{},defaultBase),defaultBase,"absent weight");
 // Actual hit-guard conditions extracted from the candidate. A zero base
 // weight cannot erase an invalid pre-weight base. Test each lane alone.
 for(unsigned mask=0;mask<128;mask++){
  const bool valid=!(mask&1);const float3 before=(mask&2)?float3(-1,0,0):defaultBase,after=(mask&4)?float3(0,-1,0):defaultBase;
  const float metal=(mask&8)?-1:defaultMetal,rough=(mask&16)?-1:defaultRough,coat=(mask&32)?-1:defaultCoat,f0=(mask&64)?-1:0.04f;
  req(baseGuard(valid,before,after,metal,rough)==bool(mask&31),"base hit guard");req(coatGuard(f0,coat)==bool(mask&96),"coat hit guard");
 }
 req(baseGuard(true,float3(-1,-1,-1),float3(-0.0f,-0.0f,-0.0f),0,0.04f),"invalid pre-weight base not erased by zero");
 req(emissionGuard(float3(-1,-1,-1)),"emission sentinel");req(!emissionGuard(float3(0,0,0)),"zero emission valid");
 std::cout<<"[PASS] S225 extracted actual caller routing and hit guards: "<<comparisons<<" comparisons; mock transport only; negative GPU NOT_RUN\n";
 }catch(const std::exception& e){std::cerr<<"[FAIL] "<<e.what()<<"\n";return 1;}}
