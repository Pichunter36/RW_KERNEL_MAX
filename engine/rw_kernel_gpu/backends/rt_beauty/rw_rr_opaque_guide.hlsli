#ifndef RW_RR_OPAQUE_GUIDE_INCLUDED
#define RW_RR_OPAQUE_GUIDE_INCLUDED
#include "../shared/rw_opaque_coat.hlsli"
#include "../shared/rw_opaque_base_specular.hlsli"
float3 rr1bIntegratedSpecular(float3 f0,float linearRoughness,float noV){
    noV=saturate(abs(noV));
    float alpha=saturate(linearRoughness*linearRoughness);
    float4 X=float4(1.0f,noV,noV*noV,noV*noV*noV);
    float4 Y=float4(1.0f,alpha,alpha*alpha,alpha*alpha*alpha);
    float2x2 M1=float2x2(0.99044f,-1.28514f,1.29678f,-0.755907f);
    float3x3 M2=float3x3(1.0f,2.92338f,59.4188f,20.3225f,-27.0302f,222.592f,121.563f,626.13f,316.627f);
    float2x2 M3=float2x2(0.0365463f,3.32707f,9.0632f,-9.04756f);
    float3x3 M4=float3x3(1.0f,3.59685f,-1.36772f,9.04401f,-16.3174f,9.22949f,5.56589f,19.7886f,-20.2123f);
    float bias=dot(mul(M1,X.xy),Y.xy)/max(1.0e-6f,dot(mul(M2,X.xyw),Y.xyw));
    float scale=dot(mul(M3,X.xy),Y.xy)/max(1.0e-6f,dot(mul(M4,X.xzw),Y.xyw));
    bias*=saturate(f0.g*50.0f);
    return max(0.0f,f0*max(0.0f,scale)+max(0.0f,bias));
}
// The SDK fit is for Schlick; F82 tint is approximated by a bounded
// view-angle correction, never by a fabricated unmodified dielectric F0.
void rwRrCanonicalBaseGuides(float3 base,float metal,float nv,float roughness,RW_OpaqueBaseSpec p,float coat,RW_OpaqueCoat coatParams,out float3 diffuse,out float3 spec,out float guideRoughness){
    nv=saturate(abs(nv));
    roughness=rwAnisoGuideRoughness(roughness,p.anisotropy);
    const float coatGuide=rwAnisoGuideRoughness(rwCoatRoughness(coatParams),coatParams.anisotropy);
    float3 dielectric=p.dielectricF0<=0.0f?0.0f:rr1bIntegratedSpecular(p.dielectricF0.xxx,roughness,nv)*p.color;
    float3 metalSpec=rr1bIntegratedSpecular(base,roughness,nv)*p.weight;
    RW_OpaqueBaseSpec untinted=p;untinted.color=1.0f;
    float3 ratio=saturate(rwBaseMetalFresnel(nv,base,p)/max(1.0e-6f,rwBaseMetalFresnel(nv,base,untinted)));
    spec=saturate(lerp(dielectric,metalSpec*ratio,metal));
    diffuse=saturate(base*(1.0f-metal)*rwBaseDiffuseAmbient(p));guideRoughness=roughness;
    if(rwCoatHasLayer(coat,coatParams)){
        const float3 attenuation=rwCoatGuideAttenuation(nv,base,metal,roughness,rwBaseF0(base,metal,p),p.dielectricF0,coat,coatParams);
        const float3 baseSpec=attenuation*spec;
        const float3 coatSpec=coatParams.f0<=0.0f?0.0f:coat*rr1bIntegratedSpecular(coatParams.f0.xxx,coatGuide,nv);
        const float be=dot(baseSpec,float3(0.2126f,0.7152f,0.0722f)),ce=dot(coatSpec,float3(0.2126f,0.7152f,0.0722f));
        guideRoughness=sqrt(lerp(roughness*roughness,(coatParams.anisotropy>0.0f?coatGuide*coatGuide:rwCoatAlpha(coatParams)),saturate(ce/max(1.0e-8f,be+ce))));
        diffuse=saturate(attenuation*diffuse);spec=saturate(baseSpec+coatSpec);
    }
}
#endif
