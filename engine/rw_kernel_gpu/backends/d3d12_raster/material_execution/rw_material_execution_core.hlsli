// Shared bounded interpreter; callers supply record fetch and sampling.
// No resource bindings or authoring state in this include.
#ifndef RW_MATERIAL_EXECUTION_CORE_TYPES
#define RW_MATERIAL_EXECUTION_CORE_TYPES
#include "rw_material_execution_ids.h"
struct RW_A15_Instruction { uint4 head; uint4 tail; float4 data; float4 mapping; };
#endif
#ifndef RW_EXEC_TYPES_ONLY
float4 rwExecutionEvaluateSpan(uint2 span,float2 uv,uint mip,float2 dx,float2 dy,bool coarse,bool secondary,uint recordCount,uint imageCount
#ifdef RW_EXEC_GAS
    ,ByteAddressBuffer gasBank,RWGasHit gasHit
#endif
) {
    const float4 bad=float4(0,0,0,-1);
    if(!all(isfinite(uv))||span.y==0u||span.y>RW_A15_MAX_RECORDS||span.x>=recordCount||span.y>recordCount-span.x)return bad;
    float4 values[RW_A15_MAX_RECORDS];
    [loop] for(uint i=0;i<span.y;++i){
        RW_A15_Instruction r=RW_EXEC_FETCH(span.x+i);
        uint op=r.head.x;float4 v=0;
        if(op==RW_A15_OP_PHYSICAL_IOR){
            // Physical result is terminal, never fed into normalized arithmetic.
            if(i+1u!=span.y||(r.head.y!=RW_A15_KIND_COAT_IOR&&r.head.y!=RW_A15_KIND_SPECULAR_IOR)||r.head.z>=i||r.head.w!=0xffffffffu||any(r.tail!=uint4(0xffffffffu,0xffffffffu,0u,0u)))return bad;
            RW_A15_Instruction operand=RW_EXEC_FETCH(span.x+r.head.z);
            if(operand.head.y!=RW_A15_KIND_SCALAR||!all(isfinite(r.data.xy))||any(r.data.xy<1.0f)||any(r.data.xy>3.0f)||any(r.data.zw!=0)||any(r.mapping!=0))return bad;
            float t=values[r.head.z].x;
            float n=t==0.0f?r.data.x:t==1.0f?r.data.y:lerp(r.data.x,r.data.y,t);
            if(!isfinite(n))return bad;
            // Convex interpolation of admitted endpoints; bound only FP32 rounding.
            return float4(clamp(n,min(r.data.x,r.data.y),max(r.data.x,r.data.y)),0,0,0);
        }
        if(r.head.y<RW_A15_KIND_SCALAR||r.head.y>RW_A15_KIND_COLOR)return bad;
        if(op==RW_A15_OP_LITERAL)v=float4(r.data.xyz,0);
        else if(op==RW_A15_OP_SAMPLE){if(r.tail.y>=imageCount||r.tail.y>=RW_A15_MAX_IMAGES||r.tail.z>2u)return bad;v=RW_EXEC_SAMPLE(r,uv,mip,dx,dy,coarse,secondary);}
#ifdef RW_EXEC_GAS
        else if(op==13u){
            v=RW_EXEC_GAS(r,gasBank,gasHit);
        }
#endif
        else {
            if(r.head.z>=i)return bad;
            float4 a=values[r.head.z];
            if(op==RW_A15_OP_AFFINE){
                // Normalized scalar or linear RGB, applied after filtering.
                // Unused channels remain zero, including the diagnostic W lane.
                if(r.head.y!=RW_A15_KIND_SCALAR&&r.head.y!=RW_A15_KIND_COLOR)return bad;
                if(!isfinite(r.data.x)||!isfinite(r.data.y)||r.data.y<0||r.data.y>1||r.data.x+r.data.y < -1e-7||r.data.x+r.data.y > 1.0000001)return bad;
                v=float4(saturate(a.xyz*r.data.x+r.data.y),0);
                if(r.head.y==RW_A15_KIND_SCALAR)v.yz=0;
            }
            else if(op==RW_A15_OP_INVERT)v=float4(1-a.x,0,0,0);
            else {
                if(r.head.w>=i)return bad;
                float4 b=values[r.head.w];
                switch(op){
                    case RW_A15_OP_INTERSECTION:v=float4(min(a.x,b.x),0,0,0);break;
                    case RW_A15_OP_PRODUCT:v=float4(a.x*b.x,0,0,0);break;
                    case RW_A15_OP_UNION:v=float4(max(a.x,b.x),0,0,0);break;
                    case RW_A15_OP_DIFFERENCE:v=float4(max(a.x-b.x,0),0,0,0);break;
                    case RW_A15_OP_XOR:v=float4(abs(a.x-b.x),0,0,0);break;
                    case RW_A15_OP_ADD:v=float4(min(a.x+b.x,1),0,0,0);break;
                    case RW_A15_OP_BLEND:{if(r.tail.x>=i)return bad;float m=values[r.tail.x].x;v=m==0?a:m==1?b:lerp(a,b,m);break;}
                    case RW_A15_OP_MULTIPLY:v=a*b;break;
                    default:return bad;
                }
            }
        }
        if(!all(isfinite(v))||any(v<0)||any(v>1)||v.w!=0)return bad;
        values[i]=v;
    }
    return values[span.y-1u];
}
#endif
