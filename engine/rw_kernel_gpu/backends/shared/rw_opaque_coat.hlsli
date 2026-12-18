#ifndef RW_OPAQUE_COAT_INCLUDED
#define RW_OPAQUE_COAT_INCLUDED
#include "rw_opaque_anisotropy.hlsli"
// Existing opaque dielectric coat approximation, not the optical BTDF.
// A negative roughness is the *absent owner* legacy policy, not an authored value.
struct RW_OpaqueCoat { float roughness; float f0; float anisotropy; float3 tangent; float ior; float3 color; float darkening;
#ifdef RW_EXEC_ENABLE_GAS_CONTEXT
    float3 frameNormal;
#endif
};
RW_OpaqueCoat rwLegacyCoat(){RW_OpaqueCoat p;p.roughness=-1.0f;p.f0=0.04f;p.anisotropy=0.0f;p.tangent=0.0f;p.ior=1.5f;p.color=1.0f;p.darkening=0.0f;
#ifdef RW_EXEC_ENABLE_GAS_CONTEXT
    p.frameNormal=0.0f;
#endif
    return p;}
RW_OpaqueCoat rwCanonicalCoat(float4 roughness,float4 ior){
    RW_OpaqueCoat p=rwLegacyCoat();p.roughness=clamp(roughness.x,0.04f,1.0f);p.f0=-1.0f;
    if(roughness.w<0.0f||ior.w<0.0f||!isfinite(roughness.x)||!isfinite(ior.x)||ior.x<1.0f||ior.x>3.0f)return p;
    const float eta=(ior.x-1.0f)/(ior.x+1.0f);p.f0=eta*eta;p.ior=ior.x;return p;
}
// Ordinary variants keep exactly their common-frame behavior. Only the matched
// private GAS variant carries a separate evaluated Coat normal (not GPU wire).
float3 rwCoatFrameNormal(float3 baseNormal,RW_OpaqueCoat p){
#ifdef RW_EXEC_ENABLE_GAS_CONTEXT
    if(dot(p.frameNormal,p.frameNormal)>0.0f)return p.frameNormal;
#elif defined(__cplusplus)
    // Portable ordinary-frame specialization: preserve strict warnings.
    (void)p;
#endif
    return baseNormal;
}
float rwCoatRoughness(RW_OpaqueCoat p){return p.roughness<0.0f?0.18f:p.roughness;}
float rwCoatAlpha(RW_OpaqueCoat p){return p.roughness<0.0f?0.0324f:p.roughness*p.roughness;}
float rwCoatFresnel(float mu,RW_OpaqueCoat p){return p.f0<=0.0f?0.0f:p.f0+(1.0f-p.f0)*pow(1.0f-saturate(mu),5.0f);}
float rwCoatMeanFresnel(RW_OpaqueCoat p){return p.f0<=0.0f?0.0f:p.f0+(1.0f-p.f0)/21.0f;}
// Preserve the existing legacy Raster approximation and its finite GGX floor.
float rwCoatRasterAlpha(RW_OpaqueCoat p){return p.roughness<0.0f?0.16f:max(0.04f,rwCoatAlpha(p));}
float rwCoatRasterGeometryRoughness(RW_OpaqueCoat p){return p.roughness<0.0f?0.24f:p.roughness;}
float rwCoatRasterIblRoughness(RW_OpaqueCoat p){return p.roughness<0.0f?0.12f:p.roughness;}
// Existing artistic amplitude calibrated at F0=.04. Keep its approximation
// separate from DXR BRDF energy; do not claim identical Raster/DXR radiometry.
float rwCoatRasterStrength(RW_OpaqueCoat p){return p.f0/0.04f;}
// Coat color is squared normal-incidence transmittance (not top-lobe tint).
// Validate the full exact sampled descriptor; invalid carrier must not fall back.
bool rwCoatLayerParameters(inout RW_OpaqueCoat p,float4 color,float4 darkening){
    if(p.f0<0.0f||!all(isfinite(color))||!all(isfinite(darkening))||color.w<0.0f||darkening.w<0.0f||any(color.rgb<0.0f)||any(color.rgb>1.0f)||darkening.x<0.0f||darkening.x>1.0f){p.f0=-1.0f;return false;}
    p.color=color.rgb;p.darkening=darkening.x;return true;
}
bool rwCoatLayerNeutral(float coat,RW_OpaqueCoat p){return coat<=0.0f||(all(p.color==1.0f)&&(p.darkening==0.0f||p.ior==1.0f));}
bool rwCoatHasLayer(float coat,RW_OpaqueCoat p){return coat>0.0f&&(p.f0>0.0f||any(p.color<1.0f));}
float rwCoatRefractedCosine(float mu,float ior){mu=saturate(mu);return sqrt(max(1.0e-8f,1.0f-(1.0f-mu*mu)/(ior*ior)));}
float3 rwCoatTransmission(float muV,float muL,float coat,RW_OpaqueCoat p){
    if(coat<=0.0f||all(p.color==1.0f))return 1.0f;
    const float exponent=0.5f*(rcp(rwCoatRefractedCosine(muV,p.ior))+rcp(rwCoatRefractedCosine(muL,p.ior)));
    // Avoid pow(0,0) and preserve exact black/white endpoints.
    return lerp(1.0f,pow(p.color,exponent),saturate(coat));
}
// OpenPBR-inspired bounded darkening approximation. The base albedo and K
// are estimated at normal incidence to keep the two-direction BRDF reciprocal.
// This does not model actual internal bounces or multiscatter compensation.
float3 rwCoatDarkening(float3 base,float metal,float roughness,float3 f0,float dielectricF0,float coat,RW_OpaqueCoat p){
    if(coat<=0.0f||p.darkening<=0.0f||p.ior<=1.0f)return 1.0f;
    const float3 eb=saturate(base*(1.0f-metal)*(1.0f-f0)+f0);
    const float rb=lerp(lerp(1.0f,saturate(roughness),saturate(dielectricF0)),saturate(roughness),saturate(metal));
    const float kr=1.0f-(1.0f-rwCoatMeanFresnel(p))/(p.ior*p.ior);
    const float k=saturate(lerp(p.f0,kr,rb));
    const float3 delta=(1.0f-k)/max(1.0e-6f,1.0f-eb*k);
    return lerp(1.0f,saturate(delta),saturate(coat)*p.darkening);
}
float3 rwCoatBaseAttenuation(float nv,float nl,float3 base,float metal,float roughness,float3 f0,float dielectricF0,float coat,RW_OpaqueCoat p){
    const float interfaceTransmission=(1.0f-coat*rwCoatFresnel(nv,p))*(1.0f-coat*rwCoatFresnel(nl,p));
    return interfaceTransmission*rwCoatTransmission(nv,nl,coat,p)*rwCoatDarkening(base,metal,roughness,f0,dielectricF0,coat,p);
}
// IBL/reconstruction only: cosine-weighted Schlick mean and representative
// incident cosine; no claim that this equals the integrated layered BRDF.
float3 rwCoatGuideAttenuation(float nv,float3 base,float metal,float roughness,float3 f0,float dielectricF0,float coat,RW_OpaqueCoat p){
    const float interfaceTransmission=(1.0f-coat*rwCoatFresnel(nv,p))*(1.0f-coat*rwCoatMeanFresnel(p));
    return interfaceTransmission*rwCoatTransmission(nv,2.0f/3.0f,coat,p)*rwCoatDarkening(base,metal,roughness,f0,dielectricF0,coat,p);
}
// Keep the absent-owner Raster policy; only canonical owners acquire
// physical base attenuation. Top coat specular remains untinted.
float3 rwCoatRasterBaseAttenuation(float nv,float nl,float3 base,float metal,float roughness,float3 f0,float dielectricF0,float coat,RW_OpaqueCoat p){
    return p.roughness<0.0f?1.0f:rwCoatBaseAttenuation(nv,nl,base,metal,roughness,f0,dielectricF0,coat,p);
}
float3 rwCoatRasterGuideAttenuation(float nv,float3 base,float metal,float roughness,float3 f0,float dielectricF0,float coat,RW_OpaqueCoat p){
    return p.roughness<0.0f?1.0f:rwCoatGuideAttenuation(nv,base,metal,roughness,f0,dielectricF0,coat,p);
}
#endif
