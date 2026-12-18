float3 rwIndexedWeightedBase(float3 base,float4 weight){
    if(weight.w<0.0f)return float3(1,0,1);
    return base*saturate(weight.x);
}
float rwRtCallerScalar(float v,float status){return status==0.0f?v:-1.0f;}
float3 rwRtCallerColor(float3 v,float status){return status==0.0f?v:float3(-1,-1,-1);}
void rwRtMaterialEvaluate(uint instance,RW_RT_MaterialFootprint f,float3& base,float& metal,float& rough){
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
    if(m.repeatMM<=0.0f)return fallback;
    return saturate(rwRtMaterialSample(m,f).rgb*m.factor+m.bias);
}
float rwRtMaterialCoat(uint instance,RW_RT_MaterialFootprint f,float fallback){
    float4 dv;if(rwRtIndexedEvaluate(instance,21u,f,dv))return rwRtCallerScalar(saturate(dv.x),dv.w);
    if(rwDynamicEvaluate(instance,3u,f.uvMetric,f.dx,f.dy,f.coarse,f.secondary,dv))return rwRtCallerScalar(saturate(dv.x),dv.w);
    const RW_MaterialMapV8 m=RW_RT_Maps[instance].slots[3];
    if(m.repeatMM<=0.0f)return fallback;
    return saturate(rwRtMaterialSample(m,f)[m.channel]*m.factor+m.bias);
}


bool coatGuard(float f0,float coatAmount){struct {float f0;} coatParams{f0};return coatParams.f0<0.0f||coatAmount<0.0f;}
bool baseGuard(bool valid,float3 emissionBase,float3 base,float metallic,float roughness){struct {bool valid;} baseSpec{valid};return !baseSpec.valid||any(emissionBase<0.0f)||any(base<0.0f)||metallic<0.0f||roughness<0.0f;}
bool emissionGuard(float3 emissionColor){return any(emissionColor<0.0f);}
