// RW_KERNEL_GPU owned material demodulation. No NVIDIA headers/deployment.
// This is a new model approximation: do not assume byte-identical legacy NRD
// material factors. The same factors are used for demodulation and remodulation.
#ifndef RW_RT_MATERIAL_FACTORS_INCLUDED
#define RW_RT_MATERIAL_FACTORS_INCLUDED
#include "../shared/rw_opaque_coat.hlsli"
#include "../shared/rw_opaque_base_specular.hlsli"
void rwRtMaterialFactors(float3 n,float3 v,float3 albedo,float3 f0,
                         float roughness,out float3 diffuse,out float3 specular){
    // Schlick hemispherical reflectance approximation, bounded for rough GGX.
    // 0.02 and 0.1 stabilize the division without introducing negative energy.
    const float nv=saturate(abs(dot(normalize(n),normalize(v))));
    const float grazing=pow(1.0f-nv,5.0f);
    const float horizon=lerp(1.0f,0.6f,saturate(roughness*roughness));
    const float3 f=saturate(f0+(1.0f-f0)*grazing*horizon);
    diffuse=max(float3(0.02f,0.02f,0.02f),float3(0.02f,0.02f,0.02f)+0.98f*(1.0f-f)*saturate(albedo));
    specular=max(float3(0.02f,0.02f,0.02f),float3(0.02f,0.02f,0.02f)+0.98f*f*(0.1f+0.9f*saturate(roughness)));
}
// Base lobe demodulation: preserve the historical neutral factor and use
// actual view-dependent reflectance for nonneutral canonical properties.
void rwRtBaseMaterialFactors(float3 n,float3 v,float3 base,float metal,RW_OpaqueBaseSpec p,
                         float roughness,out float3 diffuse,out float3 specular){
    roughness=rwAnisoGuideRoughness(roughness,p.anisotropy);
    const float3 f0=rwBaseF0(base,metal,p);
    if(rwBaseSpecNeutral(p)){rwRtMaterialFactors(n,v,base*(1.0f-metal),f0,roughness,diffuse,specular);return;}
    const float nv=saturate(abs(dot(normalize(n),normalize(v))));
    const float horizon=lerp(1.0f,0.6f,saturate(roughness*roughness));
    const float3 f=saturate(lerp(f0,rwBaseFresnel(nv,base,metal,p),horizon));
    const float3 transmission=saturate(rwBaseDiffuseTransmission(nv,base,metal,p));
    diffuse=max(0.02f,0.02f+0.98f*transmission*saturate(base*(1.0f-metal))*rwBaseDiffuseAmbient(p));
    specular=max(0.02f,0.02f+0.98f*f*(0.1f+0.9f*saturate(roughness)));
}
// S165 candidate: separate neutral dielectric coat factor from colored base.
// This is a bounded demodulation heuristic, NOT integrated GGX reflectance.
// S168: RAW and admitted RELAX candidate; no RR or REBLUR admission.
void rwRtLayeredMaterialFactors(float3 n,float3 v,float3 base,float metal,RW_OpaqueBaseSpec baseSpec,
                                float roughness,float coat,RW_OpaqueCoat coatParams,out float3 diffuse,out float3 specular){
    rwRtBaseMaterialFactors(n,v,base,metal,baseSpec,roughness,diffuse,specular);
    if(!rwCoatHasLayer(coat,coatParams))return;
    const float nv=saturate(abs(dot(normalize(n),normalize(v))));
    const float3 attenuation=rwCoatGuideAttenuation(nv,base,metal,roughness,rwBaseF0(base,metal,baseSpec),baseSpec.dielectricF0,coat,coatParams);
    float3 unused,coatSpec;
    rwRtMaterialFactors(n,v,0.0f,coatParams.f0.xxx,rwAnisoGuideRoughness(rwCoatRoughness(coatParams),coatParams.anisotropy),unused,coatSpec);
    if(coatParams.f0<=0.0f)coatSpec=0.02f;
    diffuse=clamp(0.02f+(diffuse-0.02f)*attenuation,0.02f,1.0f);
    specular=clamp(0.02f+(specular-0.02f)*attenuation+coat*(coatSpec-0.02f),0.02f,1.0f);
}
// S167: single stable perceptual roughness from reflectance-weighted GGX alpha.
// Not a two-lobe reconstruction; no stochastic lobe selection in the guide.
float rwRtLayeredGuideRoughness(float3 n,float3 v,float3 base,float metal,RW_OpaqueBaseSpec baseSpec,float roughness,float coat,RW_OpaqueCoat coatParams){
    roughness=rwAnisoGuideRoughness(roughness,baseSpec.anisotropy);
    if(!rwCoatHasLayer(coat,coatParams))return roughness;
    const float coatGuide=rwAnisoGuideRoughness(rwCoatRoughness(coatParams),coatParams.anisotropy);
    const float nv=saturate(abs(dot(normalize(n),normalize(v))));
    const float grazing=pow(1.0f-nv,5.0f);
    const float fresnelCoat=rwCoatFresnel(nv,coatParams);
    const float3 f0=rwBaseF0(base,metal,baseSpec);
    const float3 attenuation=rwCoatGuideAttenuation(nv,base,metal,roughness,f0,baseSpec.dielectricF0,coat,coatParams);
    const float3 fresnelBase=rwBaseSpecNeutral(baseSpec)?saturate(f0+(1.0f-f0)*grazing*lerp(1.0f,0.6f,roughness*roughness)):saturate(lerp(f0,rwBaseFresnel(nv,base,metal,baseSpec),lerp(1.0f,0.6f,roughness*roughness)));
    const float baseWeight=dot(attenuation*fresnelBase,float3(0.2126f,0.7152f,0.0722f));
    const float coatWeight=coat*fresnelCoat;
    const float weight=coatWeight/max(1.0e-8f,baseWeight+coatWeight);
    return sqrt(lerp(roughness*roughness,(coatParams.anisotropy>0.0f?coatGuide*coatGuide:rwCoatAlpha(coatParams)),saturate(weight)));
}
#endif
