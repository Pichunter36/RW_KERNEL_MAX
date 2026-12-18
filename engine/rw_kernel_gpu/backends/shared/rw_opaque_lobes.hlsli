#ifndef RW_OPAQUE_LOBES_INCLUDED
#define RW_OPAQUE_LOBES_INCLUDED
#include "rw_opaque_base_specular.hlsli"
#include "rw_opaque_coat.hlsli"
#include "rw_opaque_microfacet_core.hlsli"
#ifndef RW_EXEC_ENABLE_GAS_CONTEXT
#include "rw_fuzz_core.hlsli"
void rwFuzzApply(float nv,float nl,float nh,RW_OpaqueBaseSpec p,inout float3 diffuse,inout float3 specular){
 [branch] if(p.fuzzWeight<=0.f)return;const float x=rwFuzzX(p.fuzzRoughness),scale=rwFuzzScaleX(x);
 const float t=rwFuzzTransmissionX(x,scale,p.fuzzWeight,nv,nl);diffuse*=t;specular=specular*t+p.fuzzWeight*p.fuzzColor*rwFuzzBrdfScaled(p.fuzzRoughness,scale,nv,nl,nh);
}
// Prefiltered IBL is an approximation, not the physical FINAL estimator.
float3 rwFuzzAmbient(float3 substrate,float3 irradiance,float nv,RW_OpaqueBaseSpec p){
 [branch] if(p.fuzzWeight<=0.f)return substrate;const float e=rwFuzzDirectional(p.fuzzRoughness,nv);return substrate*(1.f-p.fuzzWeight*rwFuzzClamp(e+.009f))+irradiance*p.fuzzColor*p.fuzzWeight*e;
}
#endif
// Canonical indexed opaque direct response. Reuses the existing F82/Schlick,
// reciprocal rough diffuse and single-pass coat approximation, not the RAW107
// optical closure. Same finite widths and Smith model as the DXR VNDF proposal.
RW_OpaqueMicrofacet rwOpaqueMicrofacetAt(float3 n,float3 v,float3 l,float3 h,float alpha,float aniso,float3 tangent){
    const float nv=dot(n,v),nl=dot(n,l);
    float d,lv,ll;
    if(aniso>0.0f){
        const float2 axes=rwAnisoAxes(alpha,aniso);
        const float3 lh=rwAnisoLocal(n,tangent,h),lview=rwAnisoLocal(n,tangent,v),llight=rwAnisoLocal(n,tangent,l);
        d=rwOpaqueDirectionalD(lh.x,lh.y,lh.z,axes.x,axes.y);
        lv=rwOpaqueDirectionalLambda(lview.x,lview.y,lview.z,axes.x,axes.y);
        ll=rwOpaqueDirectionalLambda(llight.x,llight.y,llight.z,axes.x,axes.y);
    }else{
        const float3 sh=cross(n,h),sv=cross(n,v),sl=cross(n,l);
        d=rwOpaqueStableD(dot(n,h),dot(sh,sh),alpha);
        lv=rwOpaqueStableLambda(nv,dot(sv,sv),alpha);
        ll=rwOpaqueStableLambda(nl,dot(sl,sl),alpha);
    }
    return rwOpaqueMicrofacetResponse(nv,nl,d,lv,ll);
}
struct RW_OpaqueLobes {float3 diffuse;float3 specular;float pdfDiffuse;float pdfBase;float pdfCoat;};
RW_OpaqueLobes rwOpaqueEvaluate(float3 n,float3 v,float3 l,float3 base,float metal,float roughness,float coatAmount,RW_OpaqueCoat coatParams,RW_OpaqueBaseSpec baseSpec){
    RW_OpaqueLobes r;r.diffuse=0.0f;r.specular=0.0f;r.pdfDiffuse=0.0f;r.pdfBase=0.0f;r.pdfCoat=0.0f;
    const float nv=dot(n,v),nl=dot(n,l);
    const float3 sum=v+l;
    if(nv<=1.0e-5f||nl<=1.0e-5f||dot(sum,sum)<=1.0e-12f)return r;
    const float3 h=normalize(sum);
    const float vh=dot(v,h);
    if(dot(n,h)<=0.0f||vh<=0.0f)return r;
    const RW_OpaqueMicrofacet baseLobe=rwOpaqueMicrofacetAt(n,v,l,h,rwOpaqueAlpha(roughness),baseSpec.anisotropy,baseSpec.tangent);
    r.specular=rwBaseFresnel(vh,base,metal,baseSpec)*baseLobe.factor;
    r.diffuse=(1.0f-metal)*rwBaseDiffuseTransmission(vh,base,metal,baseSpec)*base/RW_ANISO_PI*rwBaseDiffuseFactor(n,v,l,baseSpec);
    r.pdfDiffuse=nl/RW_ANISO_PI;r.pdfBase=baseLobe.pdf;
    const float coat=saturate(coatAmount);
    // No coat work at exact zero. A matched-IOR absorbing coat can still
    // attenuate the base; its zero reflection proposal is a legal null lobe.
    if(coat>0.0f){
#ifdef RW_EXEC_ENABLE_GAS_CONTEXT
        const float3 cn=rwCoatFrameNormal(n,coatParams);
        const float cv=dot(cn,v),cl=dot(cn,l);
        if(any(cn!=n)){
            const float3 attenuation=rwCoatBaseAttenuation(cv,cl,base,metal,roughness,rwBaseF0(base,metal,baseSpec),baseSpec.dielectricF0,coat,coatParams);
            r.diffuse*=attenuation;r.specular*=attenuation;
            if(rwOpaqueCoatSupported(nv,nl,cv,cl)&&dot(cn,h)>0.0f){
                const RW_OpaqueMicrofacet top=rwOpaqueMicrofacetAt(cn,v,l,h,rwCoatAlpha(coatParams),coatParams.anisotropy,coatParams.tangent);
                r.specular+=coat*rwCoatFresnel(vh,coatParams)*top.factor*rwOpaqueCoatProjectedRatio(nv,nl,cv,cl);
                r.pdfCoat=top.pdf;
            }
            return r;
        }
#endif
        const RW_OpaqueMicrofacet top=rwOpaqueMicrofacetAt(n,v,l,h,rwCoatAlpha(coatParams),coatParams.anisotropy,coatParams.tangent);
        const float3 attenuation=rwCoatBaseAttenuation(nv,nl,base,metal,roughness,rwBaseF0(base,metal,baseSpec),baseSpec.dielectricF0,coat,coatParams);
        r.diffuse*=attenuation;
        r.specular=r.specular*attenuation+coat*rwCoatFresnel(vh,coatParams)*top.factor;
        r.pdfCoat=top.pdf;
    }
#ifndef RW_EXEC_ENABLE_GAS_CONTEXT
    rwFuzzApply(nv,nl,dot(n,h),baseSpec,r.diffuse,r.specular);
#endif
    return r;
}
// Dedicated specular proposal must use the exact same density as the full
// closure, not the diffuse/specular mixture density used for ordinary MIS.
float rwOpaqueDedicatedPdf(float3 n,float3 v,float3 l,float roughness,float coatAmount,RW_OpaqueCoat coatParams,RW_OpaqueBaseSpec baseSpec,float pCoat){
    const float3 sum=v+l;
    if(dot(n,v)<=1.0e-5f||dot(n,l)<=1.0e-5f||dot(sum,sum)<=1.0e-12f)return 0.0f;
    const float3 h=normalize(sum);
    if(dot(n,h)<=0.0f||dot(v,h)<=0.0f)return 0.0f;
    const RW_OpaqueMicrofacet baseLobe=rwOpaqueMicrofacetAt(n,v,l,h,rwOpaqueAlpha(roughness),baseSpec.anisotropy,baseSpec.tangent);
    float topPdf=0.0f;
    if(coatAmount>0.0f){
#ifdef RW_EXEC_ENABLE_GAS_CONTEXT
        const float3 cn=rwCoatFrameNormal(n,coatParams);
        if(rwOpaqueCoatSupported(dot(n,v),dot(n,l),dot(cn,v),dot(cn,l))&&dot(cn,h)>0.0f){
            const RW_OpaqueMicrofacet top=rwOpaqueMicrofacetAt(cn,v,l,h,rwCoatAlpha(coatParams),coatParams.anisotropy,coatParams.tangent);
            topPdf=top.pdf;
        }
#else
        const RW_OpaqueMicrofacet top=rwOpaqueMicrofacetAt(n,v,l,h,rwCoatAlpha(coatParams),coatParams.anisotropy,coatParams.tangent);
        topPdf=top.pdf;
#endif
    }
    return rwOpaqueSpecularPdf(baseLobe.pdf,topPdf,pCoat);
}
float3 rwOpaqueNormalBasis(float3 n){return normalize(cross(abs(n.z)<0.9f?float3(0,0,1):float3(0,1,0),n));}
float3 rwOpaqueCosineDirection(float3 n,float2 u){
    const float radius=sqrt(u.x),phi=2.0f*RW_ANISO_PI*u.y;
    const float3 t=rwOpaqueNormalBasis(n),b=cross(n,t);
    return normalize(t*(radius*cos(phi))+b*(radius*sin(phi))+n*sqrt(max(0.0f,1.0f-u.x)));
}
// S220: stateless proposals. No prepared aggregate or resource access.
// Same unconditional coat mass and conditional base-specular mass as Eval.
float rwOpaqueSpecProbability(float3 f0){return clamp(0.24f+0.62f*dot(f0,float3(0.2126f,0.7152f,0.0722f)),0.10f,0.90f);}
float rwOpaqueCoatProbability(float amount){return saturate(amount)*0.25f;}
// 0 diffuse, 1 base reflection, 2 coat reflection. No null resampling.
int rwOpaqueSelectLobe(float choice,float pSpec,float pCoat,bool dedicated){
    if(rwOpaquePickCoat(choice,pCoat))return 2;
    return (dedicated||rwOpaquePickSpec(choice,pSpec,pCoat))?1:0;
}
float3 rwOpaqueSpecularDirection(float3 n,float3 v,float alpha,float aniso,float3 tangent,float2 u){
    if(aniso>0.0f)return rwAnisoSample(n,tangent,v,rwAnisoAxes(alpha,aniso),u);
    return rwAnisoSample(n,rwOpaqueNormalBasis(n),v,float2(alpha,alpha),u);
}
float3 rwOpaqueCoatDirection(float3 n,float3 v,RW_OpaqueCoat coatParams,float2 u){
    const float3 cn=rwCoatFrameNormal(n,coatParams);
    const float3 l=rwOpaqueSpecularDirection(cn,v,rwCoatAlpha(coatParams),coatParams.anisotropy,coatParams.tangent,u);
#ifdef RW_EXEC_ENABLE_GAS_CONTEXT
    // A selected top proposal below either supported hemisphere is a null
    // event, never reinterpreted as a successful Base mixture sample.
    if(!rwOpaqueCoatSupported(dot(n,v),dot(n,l),dot(cn,v),dot(cn,l)))return float3(0,0,0);
#endif
    return l;
}
#endif
