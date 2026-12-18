#ifndef RW_BEAUTY_REFLECTION_MAPS_HLSLI
#define RW_BEAUTY_REFLECTION_MAPS_HLSLI
#include "rw_material_normal_frame.hlsli"
// Same V5 instance records, derived UV/frame and GPU images as primary Beauty.
struct RW_ReflectionMaps {RW_MaterialMapV8 slots[6];};
StructuredBuffer<RW_ReflectionMaps> ReflectionMaps : register(t11);
StructuredBuffer<RW_MaterialHitCorner> ReflectionMaterialCorners : register(t12);
Texture2D<float4> ReflectionMapImages[112] : register(t13);
ByteAddressBuffer RW_ReflectionPropertyIndex : register(t134);
#define RW_PROPERTY_INDEX_BUFFER RW_ReflectionPropertyIndex
#include "../shared/rw_property_index_read.hlsli"
#undef RW_PROPERTY_INDEX_BUFFER
SamplerState ReflectionMapSampler : register(s0);
SamplerState ReflectionClampSampler : register(s1);
SamplerState ReflectionMirrorSampler : register(s2);
ByteAddressBuffer RW_DynamicData : register(t125);
Texture2D<float4> RW_DynamicImages[8] : register(t126);
#define RW_EXEC_WRAP ReflectionMapSampler
#define RW_EXEC_CLAMP ReflectionClampSampler
#define RW_EXEC_MIRROR ReflectionMirrorSampler
#include "material_execution/rw_material_execution_dynamic.hlsli"
#undef RW_EXEC_WRAP
#undef RW_EXEC_CLAMP
#undef RW_EXEC_MIRROR

float4 rwReflectionSampleMap(RW_MaterialMapV8 m,float2 uv,float2 dx,float2 dy,bool coarse){
    if(m.imageIndex>=112u)return float4(1,0,1,-1);
    uint width,height,levels;
    ReflectionMapImages[NonUniformResourceIndex(m.imageIndex)].GetDimensions(0,width,height,levels);
    if(width==0u||height==0u||levels==0u)return float4(1,0,1,-1);
    float2 scale=rwMaterialRepeatTexelScale(float2(width,height),m);
    float rho=max(length(rwMaterialRotateUV(dx,m.cosRotation,m.sinRotation)*scale),length(rwMaterialRotateUV(dy,m.cosRotation,m.sinRotation)*scale));
    float last=float(max(1u,levels)-1u);
    float lod=coarse||!isfinite(rho)?last:clamp(log2(max(1.0f,rho)),0.0f,last);
    const float2 mappedUV=(rwMaterialRepeatUV(uv,m)+m.offset);
    if(!all(isfinite(mappedUV)))return float4(1,0,1,-1);
    if(m.addressMode==1u)return ReflectionMapImages[NonUniformResourceIndex(m.imageIndex)].SampleLevel(ReflectionClampSampler,mappedUV,lod);
    if(m.addressMode==2u)return ReflectionMapImages[NonUniformResourceIndex(m.imageIndex)].SampleLevel(ReflectionMirrorSampler,mappedUV,lod);
    return ReflectionMapImages[NonUniformResourceIndex(m.imageIndex)].SampleLevel(ReflectionMapSampler,mappedUV,lod);
}
// Same semantic lookup as primary Raster and RAW107. Reflection preserves its
// existing planar footprint and sampling policy; no second image upload.
#ifdef RW_EXEC_ENABLE_GAS_CONTEXT
ByteAddressBuffer RW_ReflectionGas : register(t136);
#define RW_REFLECTION_GAS_PARAM ,RWGasHit gasHit
#define RW_REFLECTION_GAS_ARG ,gasHit
#else
#define RW_REFLECTION_GAS_PARAM
#define RW_REFLECTION_GAS_ARG
#endif
bool rwReflectionIndexedEvaluate(uint owner,uint semantic,float2 uv,float2 dx,float2 dy,bool coarse,out float4 value RW_REFLECTION_GAS_PARAM){
#ifdef RW_EXEC_ENABLE_GAS_CONTEXT
    RW_INDEX_EVALUATE(owner,semantic,rwReflectionSampleMap(m,uv,dx,dy,coarse),rwDynamicEvaluateGasProgram(source.index,source.programCount,rwDynamicExpectedKind(semantic,source.kind),uv,dx,dy,coarse,false,RW_ReflectionGas,gasHit,evaluated))
#else
    RW_INDEX_EVALUATE(owner,semantic,rwReflectionSampleMap(m,uv,dx,dy,coarse),rwDynamicEvaluateProgram(source.index,source.programCount,rwDynamicExpectedKind(semantic,source.kind),uv,dx,dy,coarse,false,evaluated))
#endif
}
bool rwReflectionIndexedNormal(uint owner,out RW_MaterialMapV8 map){
    return rwIndexedNormalMap(owner,map);
}
void rwReflectionEvaluate(uint instanceId,uint corner,float3 weights,float3x3 worldToLocal,float3x3 localToWorld,
    float3 rayDirection,float3 worldDx,float3 worldDy,float3 hitView,float3 localNormal,inout float3 n,inout float4 baseMetal,inout float4 material,inout float4 emission,inout RW_OpaqueCoat coatParams,inout RW_OpaqueBaseSpec baseSpec RW_REFLECTION_GAS_PARAM
#ifdef RW_EXEC_ENABLE_GAS_CONTEXT
    ,out float2 evaluatedUv
#endif
    ){
#ifdef RW_EXEC_ENABLE_GAS_CONTEXT
    evaluatedUv=0.0f;
#endif
    uint mapCount,mapStride,cornerCount,cornerStride;
    ReflectionMaps.GetDimensions(mapCount,mapStride);ReflectionMaterialCorners.GetDimensions(cornerCount,cornerStride);
#ifdef RW_EXEC_ENABLE_GAS_CONTEXT
    // Canonical owner is independent of the legacy disabled map row.
    const uint mapRow=0u;
#else
    const uint mapRow=instanceId;
#endif
    if(mapRow>=mapCount||mapStride!=264u||cornerStride!=76u||!rwHitCornerSpanValid(cornerCount,corner)||!rwHitBaryValid(weights.x,weights.y,weights.z)||!rwHitMatrixFinite(worldToLocal)||!rwHitMatrixFinite(localToWorld)){baseSpec.valid=false;return;}
    RW_ReflectionMaps maps=ReflectionMaps[mapRow];
    RW_MaterialHitCorner a=ReflectionMaterialCorners[corner],b=ReflectionMaterialCorners[corner+1u],c=ReflectionMaterialCorners[corner+2u];
    float2 uv;float3 interpT;
    if(!rwHitInterpolateContext(a,b,c,weights,uv,interpT)){baseSpec.valid=false;return;}
#ifdef RW_EXEC_ENABLE_GAS_CONTEXT
    evaluatedUv=uv;
#endif
    float3 geom=cross(a.tangent,a.bitangent);
    float3 d=mul(worldToLocal,rayDirection),x=mul(worldToLocal,worldDx),y=mul(worldToLocal,worldDy);
    bool coarse;float2 dx,dy;
    if(!rwHitPlaneFootprint(geom,d,x,y,a,dx,dy,coarse)){baseSpec.valid=false;return;}
    float4 dv;
    if(rwReflectionIndexedEvaluate(instanceId,1u,uv,dx,dy,coarse,dv RW_REFLECTION_GAS_ARG)){if(!rwIndexedEvaluatedValid(dv)){baseSpec.valid=false;return;}baseMetal.rgb=saturate(dv.rgb);}
    else if(rwDynamicEvaluate(instanceId,0u,uv,dx,dy,coarse,false,dv)){if(!rwIndexedEvaluatedValid(dv)){baseSpec.valid=false;return;}baseMetal.rgb=saturate(dv.rgb);}
    else if(maps.slots[0].repeatMM>0.0f){float4 raw=rwReflectionSampleMap(maps.slots[0],uv,dx,dy,coarse);if(!rwHitSampleValid(raw)){baseSpec.valid=false;return;}baseMetal.rgb=saturate(raw.rgb*maps.slots[0].factor+maps.slots[0].bias);}
    if(rwReflectionIndexedEvaluate(instanceId,2u,uv,dx,dy,coarse,dv RW_REFLECTION_GAS_ARG)){if(!rwIndexedEvaluatedValid(dv)){baseSpec.valid=false;return;}baseMetal.a=saturate(dv.x);}
    else if(rwDynamicEvaluate(instanceId,1u,uv,dx,dy,coarse,false,dv)){if(!rwIndexedEvaluatedValid(dv)){baseSpec.valid=false;return;}baseMetal.a=saturate(dv.x);}
    else if(maps.slots[1].repeatMM>0.0f){float4 raw=rwReflectionSampleMap(maps.slots[1],uv,dx,dy,coarse);if(!rwHitSampleValid(raw)){baseSpec.valid=false;return;}baseMetal.a=saturate(raw[maps.slots[1].channel]*maps.slots[1].factor+maps.slots[1].bias);}
    if(rwReflectionIndexedEvaluate(instanceId,6u,uv,dx,dy,coarse,dv RW_REFLECTION_GAS_ARG)){if(!rwIndexedEvaluatedValid(dv)){baseSpec.valid=false;return;}material.x=clamp(dv.x,0.04f,1.0f);}
    else if(rwDynamicEvaluate(instanceId,2u,uv,dx,dy,coarse,false,dv)){if(!rwIndexedEvaluatedValid(dv)){baseSpec.valid=false;return;}material.x=clamp(dv.x,0.04f,1.0f);}
    else if(maps.slots[2].repeatMM>0.0f){float4 raw=rwReflectionSampleMap(maps.slots[2],uv,dx,dy,coarse);if(!rwHitSampleValid(raw)){baseSpec.valid=false;return;}material.x=clamp(raw[maps.slots[2].channel]*maps.slots[2].factor+maps.slots[2].bias,0.04f,1.0f);}
    if(rwReflectionIndexedEvaluate(instanceId,21u,uv,dx,dy,coarse,dv RW_REFLECTION_GAS_ARG)){if(!rwIndexedEvaluatedValid(dv)){baseSpec.valid=false;return;}material.y=saturate(dv.x);}
    else if(rwDynamicEvaluate(instanceId,3u,uv,dx,dy,coarse,false,dv)){if(!rwIndexedEvaluatedValid(dv)){baseSpec.valid=false;return;}material.y=saturate(dv.x);}
    else if(maps.slots[3].repeatMM>0.0f){float4 raw=rwReflectionSampleMap(maps.slots[3],uv,dx,dy,coarse);if(!rwHitSampleValid(raw)){baseSpec.valid=false;return;}material.y=saturate(raw[maps.slots[3].channel]*maps.slots[3].factor+maps.slots[3].bias);}
    if(material.y>0.0f&&rwReflectionIndexedEvaluate(instanceId,RW_INDEX_COAT_ROUGHNESS,uv,dx,dy,coarse,dv RW_REFLECTION_GAS_ARG)){
        float4 coatIor;
        if(!rwReflectionIndexedEvaluate(instanceId,RW_INDEX_COAT_IOR,uv,dx,dy,coarse,coatIor RW_REFLECTION_GAS_ARG))coatIor=float4(0,0,0,-1);
        coatParams=rwCanonicalCoat(dv,coatIor);
        float4 coatColor,coatDarkening;
        if(!rwReflectionIndexedEvaluate(instanceId,RW_INDEX_COAT_COLOR,uv,dx,dy,coarse,coatColor RW_REFLECTION_GAS_ARG)||!rwReflectionIndexedEvaluate(instanceId,RW_INDEX_COAT_DARKENING,uv,dx,dy,coarse,coatDarkening RW_REFLECTION_GAS_ARG)||!rwCoatLayerParameters(coatParams,coatColor,coatDarkening))coatParams.f0=-1.0f;
    }
    if(emission.w!=0.0f&&rwReflectionIndexedEvaluate(instanceId,RW_INDEX_LEGACY_EMISSION_COLOR,uv,dx,dy,coarse,dv RW_REFLECTION_GAS_ARG)){if(!rwIndexedEvaluatedValid(dv)){baseSpec.valid=false;return;}emission.rgb=saturate(dv.rgb);emission.w=abs(emission.w);}
    else if(emission.w!=0.0f&&rwDynamicEvaluate(instanceId,5u,uv,dx,dy,coarse,false,dv)){if(!rwIndexedEvaluatedValid(dv)){baseSpec.valid=false;return;}emission.rgb=saturate(dv.rgb);emission.w=abs(emission.w);}
    else if(emission.w!=0.0f&&maps.slots[5].repeatMM>0.0f){
        float4 raw=rwReflectionSampleMap(maps.slots[5],uv,dx,dy,coarse);
        if(!rwHitSampleValid(raw)){baseSpec.valid=false;return;}
        emission.rgb=saturate(raw.rgb*maps.slots[5].factor+maps.slots[5].bias);
        emission.w=abs(emission.w);
    }
    if(emission.w<0.0f){emission.rgb=baseMetal.rgb;emission.w=abs(emission.w);}
    if(rwReflectionIndexedEvaluate(instanceId,RW_INDEX_BASE_WEIGHT,uv,dx,dy,coarse,dv RW_REFLECTION_GAS_ARG)){if(!rwIndexedEvaluatedValid(dv)){baseSpec.valid=false;return;}baseMetal.rgb=rwIndexedWeightedBase(baseMetal.rgb,dv);}
    float4 diffuseValue,colorValue,weightValue,iorValue;
    if(rwReflectionIndexedEvaluate(instanceId,RW_INDEX_DIFFUSE_ROUGHNESS,uv,dx,dy,coarse,diffuseValue RW_REFLECTION_GAS_ARG)){
        if(!rwReflectionIndexedEvaluate(instanceId,RW_INDEX_SPECULAR_COLOR,uv,dx,dy,coarse,colorValue RW_REFLECTION_GAS_ARG)||!rwReflectionIndexedEvaluate(instanceId,RW_INDEX_SPECULAR_WEIGHT,uv,dx,dy,coarse,weightValue RW_REFLECTION_GAS_ARG)||!rwReflectionIndexedEvaluate(instanceId,RW_INDEX_SPECULAR_IOR,uv,dx,dy,coarse,iorValue RW_REFLECTION_GAS_ARG))baseSpec.valid=false;
        else {baseSpec=rwIndexedBaseSpecParameters(diffuseValue,colorValue,weightValue,iorValue);
#ifndef RW_EXEC_ENABLE_GAS_CONTEXT
    // One static VM callsite; do not evaluate inactive Fuzz properties.
    [loop] for(uint fuzzId=27u;fuzzId<=29u;++fuzzId){
        float4 fuzzValue;
        if(!rwReflectionIndexedEvaluate(instanceId,fuzzId,uv,dx,dy,coarse,fuzzValue RW_REFLECTION_GAS_ARG)||!rwFuzzSetProperty(baseSpec,fuzzId,fuzzValue)){baseSpec.valid=false;return;}
        if(fuzzId==27u&&baseSpec.fuzzWeight==0.f)break;
    }
#endif
        }
    }
#ifdef RW_EXEC_ENABLE_GAS_CONTEXT
    const float3 contextT=mul(localToWorld,a.authoredSign!=0.0f?interpT:a.tangent);
    const float3 originalN=n;
    bool worldBase;float3 explicitT=0.0f,worldGeom=0.0f;
    if(!rwIndexedExplicitBaseNormal(instanceId,worldBase)){baseSpec.valid=false;return;}
    if(worldBase||material.y>0.0f){
        worldGeom=mul(geom,worldToLocal);
        if(!rwHitDirectionValid(worldGeom)){baseSpec.valid=false;return;}
        worldGeom=normalize(worldGeom);if(dot(worldGeom,hitView)<0.0f)worldGeom=-worldGeom;
    }
    if(worldBase){
        float3 resolvedN,resolvedT;
        if(!rwIndexedIndependentBaseFrame(instanceId,originalN,contextT,worldGeom,hitView,resolvedN,resolvedT)){baseSpec.valid=false;return;}
        n=resolvedN;explicitT=resolvedT;
    }
#endif
    RW_MaterialMapV8 indexedNormal;
    const bool indexedNormalBound=rwReflectionIndexedNormal(instanceId,indexedNormal);
    if(indexedNormalBound){if(indexedNormal.repeatMM<0.0f){baseSpec.valid=false;return;}maps.slots[4]=indexedNormal;}
    if(maps.slots[4].repeatMM>0.0f){
        float4 normalSample=rwReflectionSampleMap(maps.slots[4],uv,dx,dy,coarse);
        if(!rwHitSampleValid(normalSample)){baseSpec.valid=false;return;}
        float3 sampledNormal=normalSample.rgb;
        if(indexedNormalBound&&!rwIndexedEncodedNormalValid(sampledNormal.x,sampledNormal.y,sampledNormal.z,maps.slots[4].channel)){baseSpec.valid=false;return;}
        float3 m=rwMaterialDecodeNormal(sampledNormal,maps.slots[4].channel);
        m.xy*=maps.slots[4].factor;
        m.xy*=rwMaterialAddressNormalSign((rwMaterialRepeatUV(uv,maps.slots[4])+maps.slots[4].offset),maps.slots[4].addressMode);
#ifdef RW_EXEC_ENABLE_GAS_CONTEXT
        if(worldBase){
            const float3 contextB=mul(localToWorld,a.authoredSign!=0.0f?a.authoredSign*cross(localNormal,interpT):a.bitangent);
            if(!rwMaterialComposeWorldNormal(originalN,contextT,contextB,worldGeom,hitView,m,maps.slots[4].cosRotation,maps.slots[4].sinRotation,n,explicitT)){baseSpec.valid=false;return;}
        }else
#endif
        {
        float3 mapped=n;
        if(a.authoredSign!=0.0f){
            float3 lt=interpT;
            mapped=rwMaterialApplyAuthoredNormal(n,localNormal,lt,a.authoredSign,localToWorld,m,maps.slots[4].cosRotation,maps.slots[4].sinRotation);
        }else mapped=rwMaterialApplyMappedNormal(n,mul(localToWorld,a.tangent),mul(localToWorld,a.bitangent),m,maps.slots[4].cosRotation,maps.slots[4].sinRotation);
        if(!rwHitDirectionValid(mapped)){baseSpec.valid=false;return;}
        // Preserve geometric and incident-ray hemispheres as in path tracing.
        float3 geomWorld=mul(geom,worldToLocal);
        float geomLenSq=dot(geomWorld,geomWorld);
        if(!all(isfinite(geomWorld))||!isfinite(geomLenSq)){baseSpec.valid=false;return;}
        if(isfinite(geomLenSq)&&geomLenSq>1.0e-12f){
            geomWorld*=rsqrt(geomLenSq);
            if(dot(geomWorld,hitView)<0.0f)geomWorld=-geomWorld;
            if(all(isfinite(mapped))&&dot(mapped,hitView)>1.0e-5f&&dot(mapped,geomWorld)>1.0e-5f)n=mapped;
        }
        }
    }
#ifndef RW_EXEC_ENABLE_GAS_CONTEXT
    const float3 contextT=mul(localToWorld,a.authoredSign!=0.0f?interpT:a.tangent);
#endif
    if(rwReflectionIndexedEvaluate(instanceId,RW_INDEX_SPECULAR_ANISOTROPY,uv,dx,dy,coarse,dv RW_REFLECTION_GAS_ARG)){
        if(!rwAnisoValid(dv))baseSpec.valid=false;
#ifdef RW_EXEC_ENABLE_GAS_CONTEXT
        else if(worldBase){baseSpec.tangent=explicitT;baseSpec.anisotropy=dv.x;}
#endif
        else if(!rwIndexedDirectionalTangent(instanceId,38u,n,contextT,baseSpec.tangent))baseSpec.valid=false;
        else baseSpec.anisotropy=dv.x;
    }
#ifdef RW_EXEC_ENABLE_GAS_CONTEXT
    if(material.y>0.0f){
        if(!rwIndexedIndependentCoatFrame(instanceId,originalN,contextT,worldGeom,hitView,coatParams.frameNormal,coatParams.tangent)||
           !rwReflectionIndexedEvaluate(instanceId,RW_INDEX_COAT_ANISOTROPY,uv,dx,dy,coarse,dv RW_REFLECTION_GAS_ARG)||!rwAnisoValid(dv))coatParams.f0=-1.0f;
        else coatParams.anisotropy=dv.x;
    }
#else
    if(material.y>0.0f&&rwReflectionIndexedEvaluate(instanceId,RW_INDEX_COAT_ANISOTROPY,uv,dx,dy,coarse,dv RW_REFLECTION_GAS_ARG)){
        if(!rwAnisoValid(dv)||!rwIndexedDirectionalTangent(instanceId,40u,n,contextT,coatParams.tangent))coatParams.f0=-1.0f;
        else coatParams.anisotropy=dv.x;
    }
#endif

}
#endif
