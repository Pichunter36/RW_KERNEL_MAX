#ifndef RW_MATERIAL_EXECUTION_POC_HLSLI
#define RW_MATERIAL_EXECUTION_POC_HLSLI
// Private fixed-op proof only. No user shader source, no production entry point.
#include "../rw_material_normal_frame.hlsli"
#include "rw_material_execution_ids.h"
#define RW_EXEC_TYPES_ONLY
#include "rw_material_execution_core.hlsli"
#undef RW_EXEC_TYPES_ONLY
// head: opcode, kind, a, b; tail: c, image, address, reserved.
Texture2D<float4> A15Images[RW_A15_MAX_IMAGES] : register(t0);
StructuredBuffer<RW_A15_Instruction> A15Records : register(t8);
StructuredBuffer<uint2> A15Spans : register(t9);
StructuredBuffer<uint> A15Owners : register(t10);
SamplerState A15Wrap : register(s0);
SamplerState A15Clamp : register(s1);
SamplerState A15Mirror : register(s2);
float4 rwA15Sample(RW_A15_Instruction r,float2 uv,uint mip) {
    RW_MaterialMapV8 m=(RW_MaterialMapV8)0;
    m.repeatMM=r.data.x;m.repeatVMM=r.data.y;m.cosRotation=r.data.z;m.sinRotation=r.data.w;m.offset=r.mapping.xy;
    float2 q=rwMaterialRepeatUV(uv,m)+m.offset;
    if(!all(isfinite(q)))return float4(0,0,0,-1);
    uint image=r.tail.y;
    uint w,h,levels;A15Images[NonUniformResourceIndex(image)].GetDimensions(0,w,h,levels);
    if(mip>=levels)return float4(0,0,0,-1);
    float4 v;
    if(r.tail.z==0u)v=A15Images[NonUniformResourceIndex(image)].SampleLevel(A15Wrap,q,float(mip));
    else if(r.tail.z==1u)v=A15Images[NonUniformResourceIndex(image)].SampleLevel(A15Clamp,q,float(mip));
    else v=A15Images[NonUniformResourceIndex(image)].SampleLevel(A15Mirror,q,float(mip));
    return r.head.y==RW_A15_KIND_COLOR?float4(v.xyz,0):float4(v.x,0,0,0);
}
#define RW_EXEC_FETCH(i) A15Records[i]
#define RW_EXEC_SAMPLE(r,uv,mip,dx,dy,coarse,secondary) rwA15Sample(r,uv,mip)
#include "rw_material_execution_core.hlsli"
#undef RW_EXEC_FETCH
#undef RW_EXEC_SAMPLE
// Caller has validated the whole table, kinds and operand arity; guards still
// bound shader reads. Error sentinel is never a substitute material.
float4 rwA15Evaluate(uint owner,float2 uv,uint mip,uint recordCount,uint programCount,uint ownerCount,uint imageCount) {
    const float4 bad=float4(0,0,0,-1);
    if(owner>=ownerCount||!all(isfinite(uv)))return bad;
    uint p=A15Owners[owner];if(p>=programCount)return bad;
    uint2 span=A15Spans[p];if(span.y==0u||span.y>RW_A15_MAX_RECORDS||span.x>=recordCount||span.y>recordCount-span.x)return bad;
    return rwExecutionEvaluateSpan(span,uv,mip,0.0f,0.0f,false,false,recordCount,imageCount);
}
#endif
