// GPU header owner count is compatibility rows only; zero for canonical-only scenes.
// Program spans and instructions follow that variable-size prefix.
#ifndef RW_MATERIAL_EXECUTION_DYNAMIC_HLSLI
#define RW_MATERIAL_EXECUTION_DYNAMIC_HLSLI
// S209: shared read-side VM envelope / span / typed terminal checks.
#include "rw_material_execution_ids.h"
#ifdef __cplusplus
#include <cstdint>
using uint = std::uint32_t;
#define RW_VM_INLINE inline
#else
#define RW_VM_INLINE
#endif
static const uint RW_VM_ABSENT=0u,RW_VM_ACTIVE=1u,RW_VM_INVALID=2u;
RW_VM_INLINE uint rwDynamicHeaderState(uint bytes,uint owners,uint programs,uint records,uint images){
    if(bytes==0u)return RW_VM_ABSENT;
    if(bytes==16u&&(owners|programs|records|images)==0u)return RW_VM_ABSENT;
    if(owners>RW_A15_MAX_OWNERS||programs==0u||programs>RW_A15_MAX_PROGRAMS||records<programs||records>RW_A15_MAX_RECORDS*programs||images==0u||images>RW_A15_MAX_IMAGES)return RW_VM_INVALID;
    return bytes==16u+owners*24u+programs*8u+records*64u?RW_VM_ACTIVE:RW_VM_INVALID;
}
RW_VM_INLINE bool rwDynamicSpanValid(uint first,uint count,uint records){
    return count>0u&&count<=RW_A15_MAX_RECORDS&&first<records&&count<=records-first;
}
RW_VM_INLINE uint rwDynamicExpectedKind(uint semantic,uint indexedKind){
    if(semantic==8u)return indexedKind==1u?RW_A15_KIND_SPECULAR_IOR:0u;
    if(semantic==25u)return indexedKind==1u?RW_A15_KIND_COAT_IOR:0u;
    return indexedKind==1u?RW_A15_KIND_SCALAR:(indexedKind==2u||indexedKind==6u?RW_A15_KIND_COLOR:0u);
}
RW_VM_INLINE bool rwDynamicRootValid(uint expectedPrograms,uint actualPrograms,uint expectedKind,uint actualKind){
    return expectedPrograms>0u&&expectedPrograms==actualPrograms&&
        (expectedKind==RW_A15_KIND_SCALAR||expectedKind==RW_A15_KIND_COLOR||expectedKind==RW_A15_KIND_COAT_IOR||expectedKind==RW_A15_KIND_SPECULAR_IOR)&&expectedKind==actualKind;
}
#undef RW_VM_INLINE
#ifndef __cplusplus
// Production resource names are route-local bindings with identical layout.
#include "../rw_material_normal_frame.hlsli"
#define RW_EXEC_TYPES_ONLY
#include "rw_material_execution_core.hlsli"
#undef RW_EXEC_TYPES_ONLY
// Caller declares RW_DynamicData and RW_DynamicImages[8], and defines the
// three sampler macros. UV is metres; dx/dy are physical millimetres.
uint rwDynamicReadHeader(out uint4 h){
    h=0u;uint bytes;RW_DynamicData.GetDimensions(bytes);
    if(bytes==0u)return RW_VM_ABSENT;
    if(bytes<16u)return RW_VM_INVALID;
    h=RW_DynamicData.Load4(0u);
    return rwDynamicHeaderState(bytes,h.x,h.y,h.z,h.w);
}
RW_A15_Instruction rwDynamicFetch(uint i){
    uint4 h=RW_DynamicData.Load4(0u);uint offset=16u+h.x*24u+h.y*8u+i*64u;
    RW_A15_Instruction r;r.head=RW_DynamicData.Load4(offset);r.tail=RW_DynamicData.Load4(offset+16u);
    r.data=asfloat(RW_DynamicData.Load4(offset+32u));r.mapping=asfloat(RW_DynamicData.Load4(offset+48u));return r;
}
float4 rwDynamicSample(RW_A15_Instruction r,float2 uv,float2 dx,float2 dy,bool coarse,bool secondary){
    RW_MaterialMapV8 m=(RW_MaterialMapV8)0;
    m.repeatMM=r.data.x;m.repeatVMM=r.data.y;m.cosRotation=r.data.z;m.sinRotation=r.data.w;m.offset=r.mapping.xy;
    if(!all(isfinite(r.data))||!all(isfinite(r.mapping))||any(r.data.xy<1.0f)||any(r.data.xy>10000.0f)||abs(dot(r.data.zw,r.data.zw)-1.0f)>1.0e-5f||any(abs(r.mapping.xy)>1.0f)||any(r.mapping.zw!=0.0f))return float4(0,0,0,-1);
    float2 q=rwMaterialRepeatUV(uv,m)+m.offset;if(!all(isfinite(q)))return float4(0,0,0,-1);
    uint i=r.tail.y,w,h,levels;RW_DynamicImages[NonUniformResourceIndex(i)].GetDimensions(0,w,h,levels);
    if(w==0u||h==0u||levels==0u)return float4(0,0,0,-1);
    float2 texels=rwMaterialRepeatTexelScale(float2(w,h),m);
    float2 x=rwMaterialRotateUV(dx,m.cosRotation,m.sinRotation)*texels,y=rwMaterialRotateUV(dy,m.cosRotation,m.sinRotation)*texels;
    float rho=max(length(x),length(y));
    if(secondary){const float scale=max(max(abs(x.x),abs(x.y)),max(abs(y.x),abs(y.y)));
        if(isfinite(scale)&&scale>0.0f){const float2 a=x/scale,b=y/scale;const float aa=dot(a,a),bb=dot(b,b),ab=dot(a,b);rho=scale*sqrt(0.5f*(aa+bb+sqrt((aa-bb)*(aa-bb)+4.0f*ab*ab)));}}
    const float last=float(max(1u,levels)-1u);float lod=coarse||!isfinite(rho)?last:clamp(log2(max(1.0f,rho)),0.0f,last);
    float4 v;
    if(r.tail.z==1u)v=RW_DynamicImages[NonUniformResourceIndex(i)].SampleLevel(RW_EXEC_CLAMP,q,lod);
    else if(r.tail.z==2u)v=RW_DynamicImages[NonUniformResourceIndex(i)].SampleLevel(RW_EXEC_MIRROR,q,lod);
    else v=RW_DynamicImages[NonUniformResourceIndex(i)].SampleLevel(RW_EXEC_WRAP,q,lod);
    return r.head.y==RW_A15_KIND_COLOR?float4(v.xyz,0):float4(v.x,0,0,0);
}
#define RW_EXEC_FETCH(i) rwDynamicFetch(i)
#define RW_EXEC_SAMPLE(r,uv,mip,dx,dy,coarse,secondary) rwDynamicSample(r,uv,dx,dy,coarse,secondary)
#include "rw_material_execution_core.hlsli"
// Only a renderer that has bound and validated the complete hit context may
// opt in. Ordinary production entrypoints remain texture-only.
#ifdef RW_EXEC_ENABLE_GAS_CONTEXT
#include "../../shared/rw_gas_read.hlsli"
float4 rwDynamicGasSample(RW_A15_Instruction r,ByteAddressBuffer bank,RWGasHit hit){
    RWGasSample q=rwGasInstructionSample(bank,hit,r.head.x,r.head.y,r.head.z,r.head.w,r.tail.x,r.tail.y,r.tail.z,r.tail.w,all(r.data==0.0f)&&all(r.mapping==0.0f));
    return q.status==RW_GAS_ACTIVE?float4(q.x,q.y,q.z,0):float4(0,0,0,-1);
}
#define RW_EXEC_GAS(r,bank,hit) rwDynamicGasSample(r,bank,hit)
#define rwExecutionEvaluateSpan rwExecutionEvaluateGasSpan
#include "rw_material_execution_core.hlsli"
#undef rwExecutionEvaluateSpan
#undef RW_EXEC_GAS
// The context-bearing program header permits zero texture sources. The
// ordinary header does not: no weakening of texture-only admission.
bool rwDynamicEvaluateGasProgram(uint p,uint expectedPrograms,uint expectedKind,float2 uv,float2 dx,float2 dy,bool coarse,bool secondary,ByteAddressBuffer bank,RWGasHit hit,out float4 value){
    value=float4(1,0,1,-1);uint bytes;RW_DynamicData.GetDimensions(bytes);
    if(bytes<16u)return true;
    uint4 h=RW_DynamicData.Load4(0u);
    if(h.x!=0u||h.y==0u||h.y>RW_A15_MAX_PROGRAMS||h.z<h.y||h.z>RW_A15_MAX_RECORDS*h.y||h.w>RW_A15_MAX_IMAGES||bytes!=16u+h.y*8u+h.z*64u||p>=h.y||h.y!=expectedPrograms)return true;
    uint2 span=RW_DynamicData.Load2(16u+h.x*24u+p*8u);
    if(!rwDynamicSpanValid(span.x,span.y,h.z))return true;
    RW_A15_Instruction terminal=rwDynamicFetch(span.x+span.y-1u);
    if(!rwDynamicRootValid(expectedPrograms,h.y,expectedKind,terminal.head.y))return true;
    value=rwExecutionEvaluateGasSpan(span,uv,0u,dx,dy,coarse,secondary,h.z,h.w,bank,hit);
    if(value.w<0.0f)value=float4(1,0,1,-1);
    return true;
}
#endif
#undef RW_EXEC_FETCH
#undef RW_EXEC_SAMPLE
// False means unbound, not execution failure. Admission rejects invalid
// programs before draw. Unexpected GPU invalidity returns a diagnostic value,
// never the authored fallback; full hardware error telemetry remains a gate.
// The fixed texture record is not an authority for sampled execution.
// A dynamic-only owner still needs its real UV and derivatives in RT.
bool rwDynamicOwnerHasPrograms(uint owner){
    if(owner==0xffffffffu)return false;
    uint4 h;if(rwDynamicReadHeader(h)!=RW_VM_ACTIVE||owner>=h.x)return false;
    uint offset=16u+owner*24u;
    return any(RW_DynamicData.Load4(offset)!=0xffffffffu)||any(RW_DynamicData.Load2(offset+16u)!=0xffffffffu);
}
// A canonical Dynamic record is an expected binding: missing/invalid bank,
// count mismatch, bad span or wrong terminal kind is an active error, not absent.
bool rwDynamicEvaluateProgram(uint p,uint expectedPrograms,uint expectedKind,float2 uv,float2 dx,float2 dy,bool coarse,bool secondary,out float4 value){
    value=float4(1,0,1,-1);uint4 h;
    if(rwDynamicReadHeader(h)!=RW_VM_ACTIVE||p>=h.y||expectedPrograms!=h.y)return true;
    uint2 span=RW_DynamicData.Load2(16u+h.x*24u+p*8u);
    if(!rwDynamicSpanValid(span.x,span.y,h.z))return true;
    RW_A15_Instruction terminal=rwDynamicFetch(span.x+span.y-1u);
    if(!rwDynamicRootValid(expectedPrograms,h.y,expectedKind,terminal.head.y))return true;
    value=rwExecutionEvaluateSpan(span,uv,0u,dx,dy,coarse,secondary,h.z,h.w);
    if(value.w<0.0f)value=float4(1,0,1,-1);
    return true;
}
bool rwDynamicEvaluate(uint owner,uint slot,float2 uv,float2 dx,float2 dy,bool coarse,bool secondary,out float4 value){
    value=0;if(owner==0xffffffffu||slot>=6u)return false;
    uint4 h;uint state=rwDynamicReadHeader(h);
    if(state==RW_VM_ABSENT)return false;
    if(state!=RW_VM_ACTIVE){value=float4(1,0,1,-1);return true;}
    if(owner>=h.x)return false;
    uint p=RW_DynamicData.Load(16u+owner*24u+slot*4u);
    if(p==0xffffffffu)return false;
    return rwDynamicEvaluateProgram(p,h.y,(slot==0u||slot==5u)?RW_A15_KIND_COLOR:RW_A15_KIND_SCALAR,uv,dx,dy,coarse,secondary,value);
}
#endif // HLSL
#endif
