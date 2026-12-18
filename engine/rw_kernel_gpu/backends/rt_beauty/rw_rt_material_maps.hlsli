// S142: bounded, typed Progressive RT inputs. No authoring state in shader.
#include "../d3d12_raster/rw_material_normal_frame.hlsli"
struct RW_RT_MaterialMaps {RW_MaterialMapV8 slots[6];};
StructuredBuffer<RW_RT_MaterialMaps> RW_RT_Maps : register(t12);
Texture2D<float4> RW_RT_MapImages[112] : register(t13);
SamplerState RW_RT_MapSampler : register(s0);
SamplerState RW_RT_ClampSampler : register(s1);
SamplerState RW_RT_MirrorSampler : register(s2);
// S150: exact raster corner UV0 and CPU-selected triangle chart.
struct RW_RT_MaterialCorner {float2 uvMetric;uint axis;float3 tangent;float3 bitangent;float3 du;float3 dv;float3 shadingTangent;float authoredSign;};
StructuredBuffer<RW_RT_MaterialCorner> RW_RT_MaterialCorners : register(t125);
ByteAddressBuffer RW_DynamicData : register(t126);
Texture2D<float4> RW_DynamicImages[8] : register(t127);
ByteAddressBuffer RW_RT_PropertyIndex : register(t135);
// Private context-enabled RAW107 workbench only. The matched GAS State Object
// extends the existing root range through t136; ordinary DXIL is unchanged.
#ifdef RW_EXEC_ENABLE_GAS_CONTEXT
ByteAddressBuffer RW_RT_Gas : register(t136);
#endif
#define RW_EXEC_WRAP RW_RT_MapSampler
#define RW_EXEC_CLAMP RW_RT_ClampSampler
#define RW_EXEC_MIRROR RW_RT_MirrorSampler
#include "../d3d12_raster/material_execution/rw_material_execution_dynamic.hlsli"
#undef RW_EXEC_WRAP
#undef RW_EXEC_CLAMP
#undef RW_EXEC_MIRROR

// Read canonical owner liveness before deciding whether metric corners are needed.
#define RW_PROPERTY_INDEX_BUFFER RW_RT_PropertyIndex
#include "../shared/rw_property_index_read.hlsli"
#undef RW_PROPERTY_INDEX_BUFFER

// S148: primary camera-ray differential on the actual local triangle plane.
// Same pixel extent as RayGen (including RR internal resolution).
// S152: bounded isotropic pixel cone for secondary transport. Width is world
// diameter, spread is diameter growth per world-distance unit. No roughness
// or curvature broadening: this is not a full scattering differential.
float2 rwRtMaterialCone(uint depth,float2 incoming){
    if(depth==0u){
        const float2 dims=float2(DispatchRaysDimensions().xy);
        const float pixelSpan=max(length(CameraRight.xyz*(2.0f/dims.x)),
                                  length(CameraUp.xyz*(2.0f/dims.y)));
        if(CameraForward.w>0.5f)return float2(pixelSpan,0.0f);
        const float3 forward=CameraForward.xyz;
        const float spread=pixelSpan*dot(WorldRayDirection(),forward)/dot(forward,forward);
        incoming=float2(0.0f,spread);
    }
    if(!all(isfinite(incoming))||any(incoming<0.0f))return 0.0f;
    return float2(min(1.0e9f,incoming.x+max(0.0f,RayTCurrent())*incoming.y),incoming.y);
}
struct RW_RT_MaterialFootprint {float2 uvMetric;uint axis;float2 dx;float2 dy;bool coarse;bool secondary;float3 tangent;float3 bitangent;float3 shadingTangent;float authoredSign;
#ifdef RW_EXEC_ENABLE_GAS_CONTEXT
RWGasHit gasHit;
#endif
};
RW_RT_MaterialFootprint rwRtMaterialFootprint(uint instance,uint depth,float3 geom,uint corner,float3 bary,float2 cone){
    RW_RT_MaterialFootprint f;f.uvMetric=0;f.axis=2u;f.dx=0;f.dy=0;f.coarse=false;f.secondary=depth!=0u;f.tangent=0;f.bitangent=0;f.shadingTangent=0;f.authoredSign=0;
#ifdef RW_EXEC_ENABLE_GAS_CONTEXT
    f.gasHit=rwGasDxrHit(RW_RT_Gas,InstanceID(),GeometryIndex(),PrimitiveIndex(),instance,bary.x,bary.y,bary.z);
    // Context programs (including mixed texture/GAS and texture-only roots)
    // must use this actual hit and its complete original-corner stream.
    uint gasCornerCount,gasCornerStride;RW_RT_MaterialCorners.GetDimensions(gasCornerCount,gasCornerStride);
    if(f.gasHit.mesh==0xffffffffu||!rwHitBaryValid(bary.x,bary.y,bary.z)||!rwHitCornerSpanValid(gasCornerCount,corner)){
        f.gasHit.mesh=0xffffffffu;return f;
    }
#endif
    bool spatial=false;
    if(!rwIndexedOwnerSpatial(instance,spatial)){
        // Only absent canonical owners may consult the compatibility records.
        RW_RT_MaterialMaps maps=RW_RT_Maps[instance];
        spatial=maps.slots[0].repeatMM>0||maps.slots[1].repeatMM>0||
                maps.slots[2].repeatMM>0||maps.slots[3].repeatMM>0||maps.slots[4].repeatMM>0||maps.slots[5].repeatMM>0||
                rwDynamicOwnerHasPrograms(instance);
    }
    if(!spatial){
        // No mapped material: the authored frame stream may still be present.
        // Legacy untextured scenes bind a single dummy record; never index it
        // by a triangle offset without checking its element count.
        uint count,stride;RW_RT_MaterialCorners.GetDimensions(count,stride);
        if(count>=3u&&corner<=count-3u){
            RW_RT_MaterialCorner a=RW_RT_MaterialCorners[corner],b=RW_RT_MaterialCorners[corner+1u],c=RW_RT_MaterialCorners[corner+2u];
            f.authoredSign=a.authoredSign;f.tangent=a.tangent;f.bitangent=a.bitangent;
            f.shadingTangent=a.shadingTangent*bary.x+b.shadingTangent*bary.y+c.shadingTangent*bary.z;
        }
        return f;
    }
    RW_RT_MaterialCorner a=RW_RT_MaterialCorners[corner];
    RW_RT_MaterialCorner b=RW_RT_MaterialCorners[corner+1u];
    RW_RT_MaterialCorner c=RW_RT_MaterialCorners[corner+2u];
    f.uvMetric=a.uvMetric*bary.x+b.uvMetric*bary.y+c.uvMetric*bary.z;
    f.axis=a.axis;
    f.tangent=a.tangent;f.bitangent=a.bitangent; // constant for all three corners
    f.shadingTangent=a.shadingTangent*bary.x+b.shadingTangent*bary.y+c.shadingTangent*bary.z;
    f.authoredSign=a.authoredSign;
    const float2 dims=float2(DispatchRaysDimensions().xy);
    const float3 worldDir=WorldRayDirection();
    const float3x3 worldToLocal=(float3x3)WorldToObject3x4();
    const float3 d=mul(worldToLocal,worldDir);
    const float denom=dot(geom,d);
    const float dlen=length(d);
    if(!isfinite(denom)||!isfinite(dlen)||dlen<=0||abs(denom)<=1.0e-5f*dlen){f.coarse=true;return f;}
    if(depth!=0u){
        // Cross-section perpendicular to the current ray. Intersect parallel
        // displaced rays with the actual triangle plane in local space.
        if(!all(isfinite(cone))||cone.x<=0.0f)return f;
        const float3 axis=abs(worldDir.z)<0.9f?float3(0,0,1):float3(0,1,0);
        const float3 u=normalize(cross(axis,worldDir));
        const float3 w=normalize(cross(worldDir,u));
        const float3 x=mul(worldToLocal,u*cone.x);
        const float3 y=mul(worldToLocal,w*cone.x);
        f.dx=rwMaterialChartDelta(x-d*(dot(geom,x)/denom),a.axis,a.du,a.dv);
        f.dy=rwMaterialChartDelta(y-d*(dot(geom,y)/denom),a.axis,a.du,a.dv);
        if(!all(isfinite(f.dx))||!all(isfinite(f.dy)))f.coarse=true;
        return f;
    }
    float scale=1.0f;
    if(CameraForward.w<=0.5f){
        // Q = forward + x*right + y*up, with orthogonal camera axes.
        // dQ/dpixel * t/|Q|; the plane projection removes the component
        // along the ray introduced by differentiating normalize(Q).
        const float3 forward=CameraForward.xyz;
        scale=RayTCurrent()*dot(worldDir,forward)/dot(forward,forward);
    }
    const float3 x=mul(worldToLocal,CameraRight.xyz*(2.0f/dims.x)*scale);
    const float3 y=mul(worldToLocal,CameraUp.xyz*(-2.0f/dims.y)*scale);
    f.dx=rwMaterialChartDelta(x-d*(dot(geom,x)/denom),a.axis,a.du,a.dv);
    f.dy=rwMaterialChartDelta(y-d*(dot(geom,y)/denom),a.axis,a.du,a.dv);
    if(!all(isfinite(f.dx))||!all(isfinite(f.dy))||!isfinite(scale)||scale<0)f.coarse=true;
    return f;
}
float4 rwRtMaterialSample(RW_MaterialMapV8 m,RW_RT_MaterialFootprint f){
    const uint index=m.imageIndex;
    float lod=0.0f;
    if(f.coarse||any(f.dx!=0.0f)||any(f.dy!=0.0f)){
        uint width,height,levels;
        RW_RT_MapImages[NonUniformResourceIndex(index)].GetDimensions(0,width,height,levels);
        const float2 texels=rwMaterialRepeatTexelScale(float2(width,height),m);
        const float2 x=rwMaterialRotateUV(f.dx,m.cosRotation,m.sinRotation)*texels,y=rwMaterialRotateUV(f.dy,m.cosRotation,m.sinRotation)*texels;
        float rho=max(length(x),length(y));
        // Largest singular value of the projected circular cross-section;
        // independent of the arbitrary orthogonal basis around the ray.
        if(f.secondary){
            const float scale=max(max(abs(x.x),abs(x.y)),max(abs(y.x),abs(y.y)));
            if(isfinite(scale)&&scale>0.0f){
                const float2 a=x/scale,b=y/scale;
                const float aa=dot(a,a),bb=dot(b,b),ab=dot(a,b);
                rho=scale*sqrt(0.5f*(aa+bb+sqrt((aa-bb)*(aa-bb)+4.0f*ab*ab)));
            }
        }
        const float last=float(max(1u,levels)-1u);
        lod=f.coarse||!isfinite(rho)?last:clamp(log2(max(1.0f,rho)),0.0f,last);
    }
    const float2 mappedUV=(rwMaterialRepeatUV(f.uvMetric,m)+m.offset);
    if(m.addressMode==1u)return RW_RT_MapImages[NonUniformResourceIndex(index)].SampleLevel(RW_RT_ClampSampler,mappedUV,lod);
    if(m.addressMode==2u)return RW_RT_MapImages[NonUniformResourceIndex(index)].SampleLevel(RW_RT_MirrorSampler,mappedUV,lod);
    return RW_RT_MapImages[NonUniformResourceIndex(index)].SampleLevel(RW_RT_MapSampler,mappedUV,lod);
}
// Indexed descriptor reader for admitted DXR routes. Canonical semantic ordinals are
// independent of the historical six-slot carrier. An absent owner alone
// falls through; a malformed active record returns diagnostic magenta.
#include "rw_rt_property_index.hlsli"
// S225: preserve the existing VM/indexed result status before any saturation.
// A bound invalid result is a negative sentinel, never a compatibility fallback.
// Native admission and the VM core own value validity; G01 remains separate.
float rwRtCallerScalar(float v,float status){return status==0.0f?v:-1.0f;}
float3 rwRtCallerColor(float3 v,float status){return status==0.0f?v:float3(-1,-1,-1);}
void rwRtMaterialEvaluate(uint instance,RW_RT_MaterialFootprint f,inout float3 base,inout float metal,inout float rough){
    RW_RT_MaterialMaps m=RW_RT_Maps[instance];float4 dv;
    if(rwRtIndexedEvaluate(instance,1u,f,dv))base=rwRtCallerColor(saturate(dv.rgb),dv.w);
    else if(rwDynamicEvaluate(instance,0u,f.uvMetric,f.dx,f.dy,f.coarse,f.secondary,dv))base=rwRtCallerColor(saturate(dv.rgb),dv.w);
    else if(m.slots[0].repeatMM>0.0f)base=saturate(rwRtMaterialSample(m.slots[0],f).rgb*m.slots[0].factor+m.slots[0].bias);
    if(rwRtIndexedEvaluate(instance,2u,f,dv))metal=rwRtCallerScalar(saturate(dv.x),dv.w);
    else if(rwDynamicEvaluate(instance,1u,f.uvMetric,f.dx,f.dy,f.coarse,f.secondary,dv))metal=rwRtCallerScalar(saturate(dv.x),dv.w);
    else if(m.slots[1].repeatMM>0.0f)metal=saturate(rwRtMaterialSample(m.slots[1],f)[m.slots[1].channel]*m.slots[1].factor+m.slots[1].bias);
    if(rwRtIndexedEvaluate(instance,6u,f,dv))rough=rwRtCallerScalar(clamp(dv.x,0.04f,1.0f),dv.w);
    else if(rwDynamicEvaluate(instance,2u,f.uvMetric,f.dx,f.dy,f.coarse,f.secondary,dv))rough=rwRtCallerScalar(clamp(dv.x,0.04f,1.0f),dv.w);
    else if(m.slots[2].repeatMM>0.0f)rough=clamp(rwRtMaterialSample(m.slots[2],f)[m.slots[2].channel]*m.slots[2].factor+m.slots[2].bias,0.04f,1.0f);
}

// Exact same source dispatch as Raster and reflected hits. Only opaque
// shading consumes this factor; typed optical rows keep their own lowering.
float3 rwRtMaterialWeightedBase(uint instance,RW_RT_MaterialFootprint f,float3 base){
    float4 dv;if(rwRtIndexedEvaluate(instance,RW_INDEX_BASE_WEIGHT,f,dv))return rwRtCallerColor(rwIndexedWeightedBase(base,dv),dv.w);
    return base;
}
// S168: admitted FINAL / Progressive RAW / Progressive or Interactive RELAX uses the same mapped scalar sample as Beauty.
float3 rwRtMaterialEmission(uint instance,RW_RT_MaterialFootprint f,float3 fallback){
    float4 dv;if(rwRtIndexedEvaluate(instance,RW_INDEX_LEGACY_EMISSION_COLOR,f,dv))return rwRtCallerColor(saturate(dv.rgb),dv.w);
    if(rwDynamicEvaluate(instance,5u,f.uvMetric,f.dx,f.dy,f.coarse,f.secondary,dv))return rwRtCallerColor(saturate(dv.rgb),dv.w);
    const RW_MaterialMapV8 m=RW_RT_Maps[instance].slots[5];
    [branch] if(m.repeatMM<=0.0f)return fallback;
    return saturate(rwRtMaterialSample(m,f).rgb*m.factor+m.bias);
}
float rwRtMaterialCoat(uint instance,RW_RT_MaterialFootprint f,float fallback){
    float4 dv;if(rwRtIndexedEvaluate(instance,21u,f,dv))return rwRtCallerScalar(saturate(dv.x),dv.w);
    if(rwDynamicEvaluate(instance,3u,f.uvMetric,f.dx,f.dy,f.coarse,f.secondary,dv))return rwRtCallerScalar(saturate(dv.x),dv.w);
    const RW_MaterialMapV8 m=RW_RT_Maps[instance].slots[3];
    if(m.repeatMM<=0.0f)return fallback;
    return saturate(rwRtMaterialSample(m,f)[m.channel]*m.factor+m.bias);
}

RW_OpaqueBaseSpec rwRtMaterialBaseSpec(uint instance,RW_RT_MaterialFootprint f){
#ifdef RW_EXEC_ENABLE_GAS_CONTEXT
    float4 diffuseValue,colorValue,weightValue,iorValue;
    if(!rwRtIndexedEvaluate(instance,RW_INDEX_DIFFUSE_ROUGHNESS,f,diffuseValue))return rwLegacyBaseSpec();
    if(!rwRtIndexedEvaluate(instance,RW_INDEX_SPECULAR_COLOR,f,colorValue)||!rwRtIndexedEvaluate(instance,RW_INDEX_SPECULAR_WEIGHT,f,weightValue)||!rwRtIndexedEvaluate(instance,RW_INDEX_SPECULAR_IOR,f,iorValue))return rwCanonicalBaseSpec(diffuseValue,0.0f,float4(0,0,0,-1),0.0f);
    return rwIndexedBaseSpecParameters(diffuseValue,colorValue,weightValue,iorValue);
#else
    // WB42: one static indexed resolver/VM body for the seven Base/Fuzz reads.
    // Same typed IDs, order and absence semantics; no extra VM interpreter clone.
    RW_OpaqueBaseSpec p=rwLegacyBaseSpec();
    float4 diffuseValue=0.f,colorValue=0.f,weightValue=0.f;
    [loop] for(uint i=0u;i<7u;++i){
        const uint semantic=i==0u?3u:i==1u?5u:i==2u?4u:i==3u?8u:23u+i;
        float4 value;
        if(!rwRtIndexedEvaluate(instance,semantic,f,value)){
            if(i==0u)return p;
            if(i<4u)return rwCanonicalBaseSpec(diffuseValue,0.f,float4(0,0,0,-1),0.f);
            p.valid=false;return p;
        }
        if(i==0u)diffuseValue=value;
        else if(i==1u)colorValue=value;
        else if(i==2u)weightValue=value;
        else if(i==3u){p=rwIndexedBaseSpecParameters(diffuseValue,colorValue,weightValue,value);if(!p.valid)return p;}
        else {
            if(!rwFuzzSetProperty(p,semantic,value)){p.valid=false;return p;}
            if(i==4u&&p.fuzzWeight==0.f)break;
        }
    }
    return p;
#endif
}
RW_OpaqueCoat rwRtMaterialCoatParameters(uint instance,RW_RT_MaterialFootprint f,float weight){
    float4 dv;
    if(weight>0.0f&&rwRtIndexedEvaluate(instance,RW_INDEX_COAT_ROUGHNESS,f,dv)){
        float4 coatIor;
        if(!rwRtIndexedEvaluate(instance,RW_INDEX_COAT_IOR,f,coatIor))coatIor=float4(0,0,0,-1);
        RW_OpaqueCoat p=rwCanonicalCoat(dv,coatIor);
        float4 coatColor,coatDarkening;
        if(!rwRtIndexedEvaluate(instance,RW_INDEX_COAT_COLOR,f,coatColor)||!rwRtIndexedEvaluate(instance,RW_INDEX_COAT_DARKENING,f,coatDarkening)||!rwCoatLayerParameters(p,coatColor,coatDarkening))p.f0=-1.0f;
        return p;
    }
    return rwLegacyCoat();
}

#ifdef RW_EXEC_ENABLE_GAS_CONTEXT
// S236 WB23: a canonical owner has a complete indexed row. Resolve only the
// required scalar/color properties in ONE loop, so the shared GAS VM has one
// static callsite in the full ClosestHit material preparation. No legacy map
// or Dynamic slot fallback is legal after GAS owner admission. Keep the
// original Coat weight policy and do not evaluate inactive Coat parameters.
bool rwRtGasResolveMaterial(uint owner,RW_RT_MaterialFootprint f,bool sampleCoat,
    inout float3 base,inout float metal,inout float rough,inout float coatWeight,
    out float4 baseWeight,out RW_OpaqueBaseSpec baseSpec,out RW_OpaqueCoat coat,
    out float4 baseAniso,out float4 coatAniso){
    const uint ids[15]={1u,2u,6u,RW_INDEX_BASE_WEIGHT,RW_INDEX_DIFFUSE_ROUGHNESS,
        RW_INDEX_SPECULAR_COLOR,RW_INDEX_SPECULAR_WEIGHT,RW_INDEX_SPECULAR_IOR,
        RW_INDEX_SPECULAR_ANISOTROPY,21u,RW_INDEX_COAT_ROUGHNESS,RW_INDEX_COAT_IOR,
        RW_INDEX_COAT_COLOR,RW_INDEX_COAT_DARKENING,RW_INDEX_COAT_ANISOTROPY};
    baseWeight=0.0f;baseSpec=rwLegacyBaseSpec();coat=rwLegacyCoat();baseAniso=0.0f;coatAniso=0.0f;
    float4 samples[15];
    [loop] for(uint k=0u;k<15u;++k){
        samples[k]=0.0f;
        if((k==9u&&!sampleCoat)||(k>9u&&coatWeight<=0.0f))continue;
        float4 value;
        if(!rwRtIndexedEvaluate(owner,ids[k],f,value)||!rwIndexedEvaluatedValid(value))return false;
        samples[k]=value;
        if(k==9u)coatWeight=saturate(value.x);
    }
    base=saturate(samples[0].rgb);metal=saturate(samples[1].x);rough=clamp(samples[2].x,0.04f,1.0f);
    baseWeight=samples[3];baseSpec=rwIndexedBaseSpecParameters(samples[4],samples[5],samples[6],samples[7]);
    baseAniso=samples[8];
    if(coatWeight>0.0f){
        coat=rwCanonicalCoat(samples[10],samples[11]);
        if(!rwCoatLayerParameters(coat,samples[12],samples[13]))return false;
        coatAniso=samples[14];
    }
    return baseSpec.valid&&coat.f0>=0.0f&&coatWeight>=0.0f;
}
#endif

// S151: exact same derived local U/V directions as Raster. DXR retains its
// additional geometry/view hemisphere safety policy.
float3 rwRtMappedNormal(uint instance,float3 n,float3 geomN,float3 v,float3x3 objectToWorld,float3 localNormal,RW_RT_MaterialFootprint f
#ifdef RW_EXEC_ENABLE_GAS_CONTEXT
    ,bool worldBase,float3 originalN,inout float3 explicitT
#endif
){
    RW_MaterialMapV8 map;const bool indexed=rwRtIndexedNormalMap(instance,map);if(!indexed)map=RW_RT_Maps[instance].slots[4];
    if(indexed&&map.repeatMM<0.0f)return float3(0,0,0);
    if(map.repeatMM<=0.0f)return n;
    // S223: the validated common normal-frame boundary is also used by RT.
    // Native admission owns descriptor/range validity; this is sample/frame validity.
    if(!rwHitFrameInputValid(n,f.tangent,f.bitangent,f.authoredSign))return float3(0,0,0);
    const float4 raw=rwRtMaterialSample(map,f);
    if(!rwHitSampleValid(raw)||(indexed&&!rwIndexedEncodedNormalValid(raw.r,raw.g,raw.b,map.channel)))return float3(0,0,0);
    float3 m=rwMaterialDecodeNormal(raw.rgb,map.channel);
    m.xy*=map.factor;
    m.xy*=rwMaterialAddressNormalSign((rwMaterialRepeatUV(f.uvMetric,map)+map.offset),map.addressMode);
#ifdef RW_EXEC_ENABLE_GAS_CONTEXT
    if(worldBase){
        const float3 contextT=mul(objectToWorld,f.authoredSign!=0.0f?f.shadingTangent:f.tangent);
        const float3 contextB=mul(objectToWorld,f.authoredSign!=0.0f?f.authoredSign*cross(localNormal,f.shadingTangent):f.bitangent);
        float3 mapped=n;
        if(!rwMaterialComposeWorldNormal(originalN,contextT,contextB,geomN,v,m,map.cosRotation,map.sinRotation,mapped,explicitT))return float3(0,0,0);
        return mapped;
    }
#endif
    float3 mapped=n;
    if(f.authoredSign!=0.0f){
        mapped=rwMaterialApplyAuthoredNormal(n,localNormal,f.shadingTangent,f.authoredSign,objectToWorld,m,map.cosRotation,map.sinRotation);
    }else mapped=rwMaterialApplyMappedNormal(n,mul(objectToWorld,f.tangent),mul(objectToWorld,f.bitangent),m,map.cosRotation,map.sinRotation);
    // Reject normals that point below the geometric surface or away from the
    // incident ray. Never flip a sampled normal into an unrelated hemisphere.
    // Invalid common frame result is not the legitimate finite hemisphere fallback.
    if(!rwHitDirectionValid(mapped))return float3(0,0,0);
    if(dot(mapped,geomN)<=1.0e-5f||dot(mapped,v)<=1.0e-5f)return n;
    return mapped;
}
