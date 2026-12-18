// LIGHT-1A: finite rectangular sources from a dynamic GPU list.
// centers / rectangle half-extents use the same RW world coordinates as TLAS.
// Light sampling is area-uniform, converted to solid-angle density through
// the geometry term. These virtual cards are sampled ONLY by NEE, not by
// BSDF rays: their MIS weight is therefore exactly 1 (no double counting).
// LIGHT-1A: private dynamic list, t5 root SRV + b3 light count CBV.
// Root SRV is backed by a 64-byte-stride upload buffer, never a fixed [3] CBV.
struct RWLightingRectGpu {
    float4 centerHalfWidth;
    float4 tangentHalfHeight;
    float4 normalCalibration;
    float4 colorIntensity;
};
StructuredBuffer<RWLightingRectGpu> RW_RT6_Lights : register(t5);
cbuffer RW_RT6_LightMetadata : register(b3) {
    uint RW_RT6_LightCount;
    uint3 RW_RT6_LightReserved;
};
static const uint RW_RT6_MAX_LIGHTS=256u;
bool rwRt6HasEnvironment(){return (BeautyLight0.x<0.5f || BeautyLight0.x>1.5f) && BeautyLight0.z>0.0f;}
bool rwRt6HasStudio(){return BeautyLight0.x>0.5f;}
// Correct finite-segment shadow, not an infinite directional shadow: an
// object behind the emitting card must not occlude the light source.
float rwRt6SegmentVisibility(float3 p,float3 n,float3 l,float epsilon,float distanceToLight){
    if(dot(n,l)<=0.0f ||
       (!rwRt6UseRobustOrigin() && distanceToLight<=3.0f*epsilon))return 0.0f;
    RayDesc shadow;
    shadow.Origin=rwRt6UseRobustOrigin()?rwRt6OffsetPoint(p,n,epsilon):p+n*epsilon;
    shadow.Direction=l;
    if(rwRt6UseRobustOrigin()){
        shadow.TMin=rwRt6RobustTMin(epsilon);
        const float consumed=dot(shadow.Origin-p,l);
        shadow.TMax=distanceToLight-consumed-shadow.TMin;
        if(shadow.TMax<=shadow.TMin)return 0.0f;
    }else{
        shadow.TMin=epsilon*0.5f;
        shadow.TMax=distanceToLight-2.0f*epsilon;
    }
    HitPayload blocked;blocked.color=-1.0f;blocked.rayDepth=2u;
#ifdef RW_RT3C2B
    if(rwRtOpticalEnabled()){
        blocked.rayDepth=RW_OPT_SHADOW;
        TraceRay(Scene,RAY_FLAG_ACCEPT_FIRST_HIT_AND_END_SEARCH |
            RAY_FLAG_SKIP_CLOSEST_HIT_SHADER | RAY_FLAG_FORCE_NON_OPAQUE,
            0xff,0,1,0,shadow,blocked);
        return blocked.color.x>=0.0f?1.0f:0.0f;
    }
#endif
    TraceRay(Scene,RAY_FLAG_ACCEPT_FIRST_HIT_AND_END_SEARCH |
        RAY_FLAG_SKIP_CLOSEST_HIT_SHADER | RAY_FLAG_FORCE_OPAQUE,
        0xff,0,1,0,shadow,blocked);
    return blocked.color.x>=0.0f?1.0f:0.0f;
}
// S130 FINAL-only: stable power heuristic and complementary per-card BSDF
// estimator. Virtual cards remain additive, one-sided, and absent from TLAS.
// Geometry occludes each finite segment; cards themselves do not block other
// cards, environment or the recursively traced scene. This is not a mesh emitter.
float rwRt6FinalCardWeight(float a,float b){
    return rwLightPowerWeight(a,b);
}
float3 rwRt6FinalStudioBsdf(float3 hit,float3 direction,float3 shadowNormal,
    float epsilon,float pdfBsdf,bool noVisibility){
    const uint count=min(RW_RT6_LightCount,RW_RT6_MAX_LIGHTS);
    float totalPower=0.0f;
    [loop]for(uint i=0u;i<count;++i)totalPower+=max(0.0f,RW_RT6_Lights[i].colorIntensity.w);
    if(totalPower<=1.0e-8f)return 0.0f;
    float3 emitted=0.0f;
    [loop]for(uint j=0u;j<count;++j){
        const RWLightingRectGpu light=RW_RT6_Lights[j];
        const float power=max(0.0f,light.colorIntensity.w);
        if(power<=0.0f)continue;
        const float3 lampN=normalize(light.normalCalibration.xyz);
        const float cosEmitter=-dot(lampN,direction);
        if(cosEmitter<=0.0f)continue;
        const float distance=dot(lampN,hit-light.centerHalfWidth.xyz)/cosEmitter;
        if(distance<=0.001f)continue; // same dist2 floor as direct NEE
        const float3 local=hit+direction*distance-light.centerHalfWidth.xyz;
        const float3 axisU=normalize(light.tangentHalfHeight.xyz);
        const float3 axisV=normalize(cross(lampN,axisU));
        if(abs(dot(local,axisU))>light.centerHalfWidth.w ||
           abs(dot(local,axisV))>light.tangentHalfHeight.w)continue;
        const float area=4.0f*light.centerHalfWidth.w*light.tangentHalfHeight.w;
        if(area<=0.0f)continue;
        const float pdfLight=rwLightAreaPdf(power/totalPower,distance*distance,area,cosEmitter);
        const float visibility=noVisibility?1.0f:rwRt6SegmentVisibility(hit,shadowNormal,direction,epsilon,distance);
        emitted+=light.colorIntensity.rgb*power*light.normalCalibration.w*visibility*
            rwRt6FinalCardWeight(pdfBsdf,pdfLight);
    }
    return emitted;
}
// LIGHT-1A: exactly ONE sampled rectangle per hit. The summed light
// energy is preserved by power-proportional selection and 1/p compensation.
// Terminal-depth NEE is enabled only in the corrected QA transport candidate.
// There is no BSDF continuation beyond it; virtual cards are NEE-only.
void rwRt6StudioNEE(float3 hit,float3 n,float3 v,float3 base,float metallic,
    float roughness,float coatAmount,RW_OpaqueCoat coatParams,RW_OpaqueBaseSpec baseSpec,float epsilon,uint seed,
    float3 shadowNormal,bool noVisibility,float3 geomNormal,bool geometrySideGate,
    out float3 total,out float3 diffuse,out float3 specular,bool finalBsdfCompetes,bool bsdfSideGate){
    total=0.0f;diffuse=0.0f;specular=0.0f;
    const uint count=min(RW_RT6_LightCount,RW_RT6_MAX_LIGHTS);
    if(count==0u)return;
    float totalPower=0.0f;
    [loop] for(uint j=0u;j<count;++j)
        totalPower+=max(0.0f,RW_RT6_Lights[j].colorIntensity.w);
    if(totalPower<=1.0e-8f)return;
    const float select=rwRt2Random(seed^0x4ef0a9bdu)*totalPower;
    float cumulative=0.0f;
    uint i=0u;
    [loop] for(uint j=0u;j<count;++j){
        float weight=max(0.0f,RW_RT6_Lights[j].colorIntensity.w);
        cumulative+=weight;
        if(weight>0.0f){i=j;if(select<cumulative)break;}
    }
    const RWLightingRectGpu light=RW_RT6_Lights[i];
    const float power=max(0.0f,light.colorIntensity.w);
    const float pSelect=power/totalPower;
    if(pSelect<=0.0f)return;
    const float4 centerHalf=light.centerHalfWidth;
    const float4 tangentHalf=light.tangentHalfHeight;
    const float4 normalScale=light.normalCalibration;
    const float3 axisU=normalize(tangentHalf.xyz);
    const float3 lampNormal=normalize(normalScale.xyz);
    const float3 axisV=normalize(cross(lampNormal,axisU));
    const float2 xi=float2(rwRt2Random(seed^0x2b992ddfu),
        rwRt2Random(seed^0x437a11e5u));
    const float3 position=centerHalf.xyz+(2.0f*xi.x-1.0f)*centerHalf.w*axisU+
        (2.0f*xi.y-1.0f)*tangentHalf.w*axisV;
    const float3 offset=position-hit;
    const float dist2=dot(offset,offset);
    if(dist2<=1.0e-6f)return;
    const float distanceToLight=sqrt(dist2), invDist=rcp(distanceToLight);
    const float3 l=offset*invDist;
    const float nl=max(0.0f,dot(n,l));
    const float cosEmitter=max(0.0f,dot(lampNormal,-l));
    if(nl<=0.0f||cosEmitter<=0.0f)return;
    // S20E-2E-A diagnostic-only. The normal used to orient the emitted
    // ray is different from the normal defining an opaque solid's outside.
    if(geometrySideGate && dot(geomNormal,l)<=1.0e-5f)return;
    float pdfBsdf=0.0f;
    float3 df,sf;
    const float3 f=rwRt2BsdfSplit(n,v,l,base,metallic,roughness,coatAmount,coatParams,baseSpec,pdfBsdf,df,sf);
    const float area=4.0f*centerHalf.w*tangentHalf.w;
    const float visibility=noVisibility?1.0f:rwRt6SegmentVisibility(hit,
        rwRt6UseRobustOrigin()?geomNormal:shadowNormal,l,epsilon,distanceToLight);
    const float weight=nl*cosEmitter*area/max(dist2,1.0e-6f)*visibility;
    // Balance the one-light estimator against the whole current list.
    const float3 radiance=light.colorIntensity.rgb*power*normalScale.w*weight/pSelect;
    // S130: only FINAL competes with the explicit BSDF card estimator.
    const float mis=(finalBsdfCompetes && area>0.0f && rwLightBsdfSupported(pdfBsdf,nl,!bsdfSideGate || dot(geomNormal,l)>1.0e-5f))?
        rwRt6FinalCardWeight(rwLightAreaPdf(pSelect,dist2,area,cosEmitter),pdfBsdf):1.0f;
    total=f*radiance;diffuse=df*radiance;specular=sf*radiance;
    if(finalBsdfCompetes){total*=mis;diffuse*=mis;specular*=mis;}
}

// RT_SPECULAR_0A-2A TEST-only: analytic virtual-rectangle visibility in the
// exact mirror direction. Area cards are not in the TLAS, so conventional
// BSDF TraceRay cannot see them as emitters. This is a DELTA-like approximation
// for polished metal, NOT a general GGX integral or an LTC replacement.
// The caller REPLACES (never adds to) the original studio specular NEE with a
// roughness-weighted blend, preserving diffuse NEE and all environment paths.
// A separate finite shadow ray preserves physical occlusion by geometry.
float3 rwRt6StudioPolishedMirror(float3 hit,float3 n,float3 geomN,float3 v,
                                 float3 fresnel,float epsilon,bool noVisibility,out float visibleHitT){
    visibleHitT=0.0f;
    const uint count=min(RW_RT6_LightCount,RW_RT6_MAX_LIGHTS);
    if(count==0u || count>16u)return 0.0f; // candidate budget: fail-closed by caller
    const float3 direction=normalize(reflect(-v,n));
    if(dot(n,direction)<=1.0e-5f || dot(geomN,direction)<=1.0e-5f)return 0.0f;
    float3 emitted=0.0f;
    [loop]for(uint i=0u;i<count;++i){
        const RWLightingRectGpu light=RW_RT6_Lights[i];
        const float power=max(0.0f,light.colorIntensity.w);
        if(power<=0.0f)continue;
        const float3 lampN=normalize(light.normalCalibration.xyz);
        const float denom=dot(lampN,direction);
        if(denom>=-1.0e-5f)continue; // one-sided source, viewed from front
        const float distance=dot(lampN,light.centerHalfWidth.xyz-hit)/denom;
        if(distance<=max(2.0f*epsilon,1.0e-4f))continue;
        const float3 local=hit+direction*distance-light.centerHalfWidth.xyz;
        const float3 axisU=normalize(light.tangentHalfHeight.xyz);
        const float3 axisV=normalize(cross(lampN,axisU));
        if(abs(dot(local,axisU))>light.centerHalfWidth.w ||
           abs(dot(local,axisV))>light.tangentHalfHeight.w)continue;
        const float visibility=noVisibility?1.0f:rwRt6SegmentVisibility(
            hit,geomN,direction,epsilon,distance);
        emitted+=light.colorIntensity.rgb*power*light.normalCalibration.w*visibility;
        if(visibility>0.0f && (visibleHitT==0.0f || distance<visibleHitT))visibleHitT=distance;
    }
    return fresnel*emitted;
}

// S20E-2C: precise QA ONLY. This copies the actual Studio NEE light selection,
// rectangle sampling and emitter/receiver facing checks without touching the
// production estimator. Keep RNG salts and finite-segment bounds in sync.
bool rwRt6SampleActualStudioNeeTarget(float3 hit,float3 n,uint seed,
                                     out float3 direction,out float distanceToLight){
    direction=0.0f; distanceToLight=0.0f;
    const uint count=min(RW_RT6_LightCount,RW_RT6_MAX_LIGHTS);
    if(count==0u)return false;
    float totalPower=0.0f;
    [loop]for(uint j=0u;j<count;++j)
        totalPower+=max(0.0f,RW_RT6_Lights[j].colorIntensity.w);
    if(totalPower<=1.0e-8f)return false;
    const float select=rwRt2Random(seed^0x4ef0a9bdu)*totalPower;
    float cumulative=0.0f;
    uint i=0u;
    [loop]for(uint j=0u;j<count;++j){
        const float weight=max(0.0f,RW_RT6_Lights[j].colorIntensity.w);
        cumulative+=weight;
        if(weight>0.0f){i=j;if(select<cumulative)break;}
    }
    const RWLightingRectGpu light=RW_RT6_Lights[i];
    const float4 centerHalf=light.centerHalfWidth;
    const float4 tangentHalf=light.tangentHalfHeight;
    const float3 axisU=normalize(tangentHalf.xyz);
    const float3 lampNormal=normalize(light.normalCalibration.xyz);
    const float3 axisV=normalize(cross(lampNormal,axisU));
    const float2 xi=float2(rwRt2Random(seed^0x2b992ddfu),
        rwRt2Random(seed^0x437a11e5u));
    const float3 position=centerHalf.xyz+(2.0f*xi.x-1.0f)*centerHalf.w*axisU+
        (2.0f*xi.y-1.0f)*tangentHalf.w*axisV;
    const float3 offset=position-hit;
    const float dist2=dot(offset,offset);
    if(dist2<=1.0e-6f)return false;
    distanceToLight=sqrt(dist2);
    direction=offset/ distanceToLight;
    return dot(n,direction)>0.0f && dot(lampNormal,-direction)>0.0f;
}
