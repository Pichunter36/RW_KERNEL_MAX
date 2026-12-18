#ifndef RW_OPAQUE_BASE_SPECULAR_INCLUDED
#define RW_OPAQUE_BASE_SPECULAR_INCLUDED
#include "rw_opaque_anisotropy.hlsli"
// Existing opaque GGX model, not a full OpenPBR dielectric/coat BSDF.
// Dielectric normal reflectivity modulation uses Schlick, with the matched
// interface explicitly zero. Metal uses bounded F82 edge tint. Weight <= 1.
struct RW_OpaqueBaseSpec { float dielectricF0; float weight; float3 color; float diffuseRoughness; float anisotropy; float3 tangent; bool valid; bool canonical; float fuzzWeight; float3 fuzzColor; float fuzzRoughness; };
RW_OpaqueBaseSpec rwLegacyBaseSpec(){RW_OpaqueBaseSpec p;p.dielectricF0=0.04f;p.weight=1.0f;p.color=1.0f;p.diffuseRoughness=0.0f;p.anisotropy=0.0f;p.tangent=0.0f;p.valid=true;p.canonical=false;p.fuzzWeight=0.f;p.fuzzColor=1.f;p.fuzzRoughness=.5f;return p;}
RW_OpaqueBaseSpec rwCanonicalBaseSpec(float4 diffuse,float4 color,float4 weight,float4 ior){
    RW_OpaqueBaseSpec p=rwLegacyBaseSpec();p.canonical=true;
    p.valid=all(isfinite(diffuse))&&all(isfinite(color))&&all(isfinite(weight))&&all(isfinite(ior))&&min(min(diffuse.w,color.w),min(weight.w,ior.w))>=0.0f&&diffuse.x>=0.0f&&diffuse.x<=1.0f&&all(color.rgb>=0.0f)&&all(color.rgb<=1.0f)&&weight.x>=0.0f&&weight.x<=1.0f&&ior.x>=1.0f&&ior.x<=3.0f;
    if(!p.valid)return p;
    const float eta=(ior.x-1.0f)/(ior.x+1.0f);
    p.dielectricF0=(weight.x==1.0f&&ior.x==1.5f)?0.04f:saturate(weight.x*eta*eta);p.weight=weight.x;p.color=color.rgb;p.diffuseRoughness=diffuse.x;return p;
}
// Exact canonical source values. Invalid reads fail closed, never replace with defaults.
bool rwFuzzSetProperty(inout RW_OpaqueBaseSpec p,uint id,float4 value){
 if(!all(isfinite(value))||value.w<0.f||any(value.rgb<0.f)||any(value.rgb>1.f))return false;
 if(id==27u)p.fuzzWeight=value.x;else if(id==28u)p.fuzzColor=value.rgb;else if(id==29u)p.fuzzRoughness=value.x;else return false;return true;
}
bool rwBaseSpecNeutral(RW_OpaqueBaseSpec p){return p.weight==1.0f&&all(p.color==1.0f)&&p.dielectricF0==0.04f&&p.diffuseRoughness==0.0f;}
float3 rwBaseF0(float3 base,float metal,RW_OpaqueBaseSpec p){
    if(rwBaseSpecNeutral(p))return lerp(float3(0.04f,0.04f,0.04f),base,metal);
    return lerp(p.dielectricF0*p.color,p.weight*base,metal);
}
float rwBaseDielectricFresnel(float mu,RW_OpaqueBaseSpec p){return p.dielectricF0<=0.0f?0.0f:p.dielectricF0+(1.0f-p.dielectricF0)*pow(1.0f-saturate(mu),5.0f);}
// Shared bounded F82 conductor response for ordinary and RAW107.
float3 rwClosureConductorF82(float mu,float3 base,float3 tint,float weight){
    mu=saturate(mu);const float g=1.0f-mu;
    const float3 schlick=base+(1.0f-base)*pow(g,5.0f);
    const float edge=1.0f/7.0f;
    const float3 edgeSchlick=base+(1.0f-base)*pow(1.0f-edge,5.0f);
    const float shape=mu*pow(g,6.0f)/(edge*pow(1.0f-edge,6.0f));
    return weight*saturate(schlick-shape*(1.0f-tint)*edgeSchlick);
}
float3 rwBaseMetalFresnel(float mu,float3 base,RW_OpaqueBaseSpec p){return rwClosureConductorF82(mu,base,p.color,p.weight);}
float3 rwBaseFresnel(float mu,float3 base,float metal,RW_OpaqueBaseSpec p){
    if(rwBaseSpecNeutral(p)){const float3 f0=rwBaseF0(base,metal,p);return f0+(1.0f-f0)*pow(1.0f-saturate(mu),5.0f);}
    return lerp(rwBaseDielectricFresnel(mu,p)*p.color,rwBaseMetalFresnel(mu,base,p),metal);
}
// Do not use artistic reflection tint to create extra diffuse transmission.
// Keep the neutral historic mixed-metal approximation exactly.
float3 rwBaseDiffuseTransmission(float mu,float3 base,float metal,RW_OpaqueBaseSpec p){
    RW_OpaqueBaseSpec untinted=p;untinted.color=1.0f;
    return 1.0f-rwBaseFresnel(mu,base,metal,untinted);
}
// Bounded Oren-Nayar approximation, sigma = authored roughness in radians.
// Cosine sampling remains a valid proposal; PDF remains nl/pi.
float rwBaseDiffuseAmbient(RW_OpaqueBaseSpec p){const float s=p.diffuseRoughness*p.diffuseRoughness;return 1.0f-0.5f*s/(s+0.33f);}
float rwBaseDiffuseFactor(float3 n,float3 v,float3 l,RW_OpaqueBaseSpec p){
    if(p.diffuseRoughness==0.0f)return 1.0f;
    const float nv=saturate(dot(n,v)),nl=saturate(dot(n,l));
    const float s=p.diffuseRoughness*p.diffuseRoughness;
    const float az=max(0.0f,dot(v-n*nv,l-n*nl));
    // sin(alpha)*tan(beta)*cos(phi) = projected dot / max(nv,nl).
    return rwBaseDiffuseAmbient(p)+0.45f*s/(s+0.09f)*az/max(1.0e-5f,max(nv,nl));
}
#endif
