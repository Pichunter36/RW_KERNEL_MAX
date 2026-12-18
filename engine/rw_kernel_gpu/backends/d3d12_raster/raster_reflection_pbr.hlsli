// RC52 C2B3: shared VALUE policy with main Beauty PBR (GGX/Schlick/Studio/RWIB).
// Inline RayQuery hit radiance is linear, evaluated in the exact same exposure
// domain as primary Beauty HDR. No second renderer, no display gamma here.
#include "rw_raster_studio_rig.h"
#include "../shared/rw_opaque_coat.hlsli"
#include "../shared/rw_opaque_base_specular.hlsli"
#include "../shared/rw_opaque_lobes.hlsli"
static const float RW_HIT_PI=3.14159265;
float3 rwOctDecode(float2 f){
    float3 n=float3(f,1.0-abs(f.x)-abs(f.y));
    if(n.z<0.0)n.xy=(1.0-abs(n.yx))*float2(n.x<0?-1:1,n.y<0?-1:1);
    return normalize(n);
}
float3 rwHitSchlick(float cosTheta,float3 f0){return f0+(1.0-f0)*pow(1.0-saturate(cosTheta),5.0);}
float rwHitGGX(float nh,float alpha){
    float a2=alpha*alpha,d=nh*nh*(a2-1.0)+1.0;
    return a2/max(1.e-5,RW_HIT_PI*d*d);
}
float rwHitGeometry(float nv,float rough){
    float k=(rough+1.0)*(rough+1.0)*.125;
    return nv/max(1.e-5,nv*(1.0-k)+k);
}
float3 rwHitDirect(float3 n,float3 v,float3 l,float3 albedo,
                   float metal,float rough,float coat,RW_OpaqueCoat coatParams,RW_OpaqueBaseSpec baseSpec,float3 intensity){
    if(baseSpec.canonical){
        const RW_OpaqueLobes r=rwOpaqueEvaluate(n,v,l,albedo,metal,rough,coat,coatParams,baseSpec);
        return (r.diffuse+r.specular)*intensity*max(0.0f,dot(n,l));
    }
    float nl=saturate(dot(n,l));if(nl<=0.0)return 0.0;
    // RC54-HF1: the secondary hit must use the same finite BRDF policy.
    float3 halfVector=v+l;
    float halfLengthSq=dot(halfVector,halfVector);
    if(halfLengthSq<1.0e-8)return 0.0;
    float3 h=halfVector*rsqrt(halfLengthSq);
    float nv=max(.001,saturate(dot(n,v))),nh=saturate(dot(n,h)),vh=saturate(dot(v,h));
    float D=rwHitGGX(nh,max(.04,rough*rough));
    float G=rwHitGeometry(nv,rough)*rwHitGeometry(nl,rough);
    if(baseSpec.anisotropy>0.0f){
        const float2 axes=rwAnisoAxes(max(.04,rough*rough),baseSpec.anisotropy);
        D=rwAnisoD(n,baseSpec.tangent,h,axes);
        G=1.0f/(1.0f+rwAnisoLambda(n,baseSpec.tangent,v,axes)+rwAnisoLambda(n,baseSpec.tangent,l,axes));
    }
    float3 F=rwBaseFresnel(vh,albedo,metal,baseSpec);
    float3 spec=D*G*F/max(.001,4.0*nv*nl);
    float3 diff=rwBaseDiffuseTransmission(vh,albedo,metal,baseSpec)*(1.0-metal)*albedo/RW_HIT_PI*rwBaseDiffuseFactor(n,v,l,baseSpec);
    float coatTerm=coat*.11*rwCoatRasterStrength(coatParams)*rwHitGGX(nh,rwCoatRasterAlpha(coatParams))*rwHitGeometry(nv,rwCoatRasterGeometryRoughness(coatParams))*rwHitGeometry(nl,rwCoatRasterGeometryRoughness(coatParams))/max(.001,4.0*nv*nl);
    if(coatParams.anisotropy>0.0f){
        const float2 axes=rwAnisoAxes(rwCoatRasterAlpha(coatParams),coatParams.anisotropy);
        const float dc=rwAnisoD(n,coatParams.tangent,h,axes);
        const float gc=1.0f/(1.0f+rwAnisoLambda(n,coatParams.tangent,v,axes)+rwAnisoLambda(n,coatParams.tangent,l,axes));
        coatTerm=coat*0.11f*rwCoatRasterStrength(coatParams)*dc*gc/max(0.001f,4.0f*nv*nl);
    }
    return (rwCoatRasterBaseAttenuation(nv,nl,albedo,metal,rough,rwBaseF0(albedo,metal,baseSpec),baseSpec.dielectricF0,coat,coatParams)*(diff+spec)+coatTerm)*intensity*nl;
}
float3 rwHitStudioDirection(float3 local){
    float3 right=normalize(float3(viewProjection[0][0],viewProjection[0][1],viewProjection[0][2]));
    float3 up=normalize(float3(viewProjection[1][0],viewProjection[1][1],viewProjection[1][2]));
    return normalize(local.x*right+local.y*up+local.z*normalize(cross(right,up)));
}
float3 rwHitHalfRgb(uint byteOffset){
    uint2 v=ReflectionStudioRadiance.Load2(byteOffset);
    return max(float3(f16tof32(v.x&65535u),f16tof32(v.x>>16u),f16tof32(v.y&65535u)),0.0);
}
float3 rwHitTexel(uint offset,uint w,uint h,int x,int y){
    int px=(x%int(w)+int(w))%int(w);
    uint py=uint(clamp(y,0,int(h)-1));
    return rwHitHalfRgb(offset+(py*w+uint(px))*8u);
}
float3 rwHitLevel(float3 d,uint w,uint h,uint offset){
    d=normalize(d);float cs,sn;sincos(reflectedLightingB.w,sn,cs);
    d=float3(cs*d.x+sn*d.y,-sn*d.x+cs*d.y,d.z);
    float u=atan2(d.y,d.x)/(2.0*RW_HIT_PI)+.5;
    float v=acos(clamp(d.z,-1.0,1.0))/RW_HIT_PI;
    float x=u*float(w)-.5,y=v*float(h)-.5;
    int ix=int(floor(x)),iy=int(floor(y));
    float fx=frac(x),fy=frac(y);
    return lerp(lerp(rwHitTexel(offset,w,h,ix,iy),rwHitTexel(offset,w,h,ix+1,iy),fx),
                lerp(rwHitTexel(offset,w,h,ix,iy+1),rwHitTexel(offset,w,h,ix+1,iy+1),fx),fy);
}
float3 rwHitSpecMip(float3 d,uint mip){
    uint w=256u,h=128u,offset=0u;
    [loop]for(uint i=0u;i<mip;++i){offset+=w*h*8u;w=max(1u,w/2u);h=max(1u,h/2u);}
    return rwHitLevel(d,w,h,offset);
}
float3 rwHitSpec(float3 d,float rough){
    float mip=saturate(rough)*8.0;
    uint lo=uint(floor(mip)),hi=min(lo+1u,8u);
    return lerp(rwHitSpecMip(d,lo),rwHitSpecMip(d,hi),frac(mip));
}
float3 rwHitSpecAnisotropic(float3 n,float3 v,float roughness,float anisotropy,float3 t){
    if(anisotropy<=0.0f)return rwHitSpec(reflect(-v,n),roughness);
    const float2 axes=rwAnisoAxes(max(0.0016f,roughness*roughness),anisotropy);
    const float minor=saturate(sqrt(axes.y));
    const float offset=sqrt(max(0.0f,axes.x*axes.x-axes.y*axes.y));
    return 0.5f*rwHitSpec(reflect(-v,n),minor)+0.25f*(rwHitSpec(rwAnisoIblDirection(n,v,t,offset),minor)+rwHitSpec(rwAnisoIblDirection(n,v,t,-offset),minor));
}
float3 rwHitDiffuse(float3 n){return rwHitLevel(n,32u,16u,349528u);}
float3 rwHitPbr(float3 n,float3 v,float3 pos,float4 albedoMetal,float4 material,RW_OpaqueCoat coatParams,RW_OpaqueBaseSpec baseSpec){
    if(coatParams.f0<0.0f||!baseSpec.valid)return float3(1,0,1);
    float3 albedo=saturate(albedoMetal.rgb);
    float metal=saturate(albedoMetal.a);
    float rough=clamp(material.x,.04,1.0),coat=saturate(material.y);
    uint mode=uint(round(reflectedLightingB.z));
    bool studio=mode==1u||mode==2u;
    bool hdri=(mode==0u||mode==2u)&&reflectedLightingA.y>0.0;
    float3 result=0.0;
#ifdef RW_EXEC_ENABLE_GAS_CONTEXT
    const float3 coatN=rwCoatFrameNormal(n,coatParams);
#else
#define coatN n
#endif
    const float3 layerAmbient=rwCoatRasterGuideAttenuation(saturate(dot(coatN,v)),albedo,metal,rough,rwBaseF0(albedo,metal,baseSpec),baseSpec.dielectricF0,coat,coatParams);
    if(studio){
#ifndef RW_EXEC_ENABLE_GAS_CONTEXT
        if(baseSpec.fuzzWeight>0.f)result+=rwFuzzAmbient(layerAmbient*albedo*(1.0-metal)*rwBaseDiffuseAmbient(baseSpec),float3(1,1,1),dot(n,v),baseSpec)*reflectedLightingA.x*.35;
        else
#endif
        result+=layerAmbient*albedo*(1.0-metal)*reflectedLightingA.x*.35*rwBaseDiffuseAmbient(baseSpec);
        float3 key=rwHitStudioDirection(float3(RW_STUDIO_KEY_X,RW_STUDIO_KEY_Y,RW_STUDIO_KEY_Z));
        float3 fill=rwHitStudioDirection(float3(RW_STUDIO_FILL_X,RW_STUDIO_FILL_Y,RW_STUDIO_FILL_Z));
        float3 rim=rwHitStudioDirection(float3(RW_STUDIO_RIM_X,RW_STUDIO_RIM_Y,RW_STUDIO_RIM_Z));
        // Secondary-hit shadowing is deferred; we match the shared BRDF/rig.
        result+=rwHitDirect(n,v,key,albedo,metal,
            max(rough,RW_STUDIO_KEY_MIN_ROUGHNESS),coat,coatParams,baseSpec,
            float3(1.0,.955,.88)*reflectedLightingA.z);
        result+=rwHitDirect(n,v,fill,albedo,metal,max(rough,RW_STUDIO_FILL_MIN_ROUGHNESS),0.0,coatParams,baseSpec,
                 float3(.76,.84,1.0)*reflectedLightingA.w*RW_STUDIO_FILL_ENERGY*rwCoatRasterBaseAttenuation(saturate(dot(coatN,v)),saturate(dot(coatN,fill)),albedo,metal,rough,rwBaseF0(albedo,metal,baseSpec),baseSpec.dielectricF0,coat,coatParams));
        result+=rwHitDirect(n,v,rim,albedo,metal,max(rough,RW_STUDIO_RIM_MIN_ROUGHNESS),coat,coatParams,baseSpec,
                 float3(.94,.96,1.0)*reflectedLightingB.x);
    }
    if(hdri){
        float3 f=rwBaseFresnel(saturate(dot(n,v)),albedo,metal,baseSpec);
        float3 reflected=reflect(-v,n);
#ifndef RW_EXEC_ENABLE_GAS_CONTEXT
        if(baseSpec.fuzzWeight>0.f)result+=rwFuzzAmbient((layerAmbient*(rwHitDiffuse(n)*albedo*(1.0-metal)*rwBaseDiffuseTransmission(saturate(dot(n,v)),albedo,metal,baseSpec)*rwBaseDiffuseAmbient(baseSpec)
           +rwHitSpecAnisotropic(n,v,rough,baseSpec.anisotropy,baseSpec.tangent)*f)+coat*.16*rwCoatRasterStrength(coatParams)*rwHitSpecAnisotropic(coatN,v,rwCoatRasterIblRoughness(coatParams),coatParams.anisotropy,coatParams.tangent)),rwHitDiffuse(n),dot(n,v),baseSpec)*reflectedLightingA.y;
        else
#endif
        result+=(layerAmbient*(rwHitDiffuse(n)*albedo*(1.0-metal)*rwBaseDiffuseTransmission(saturate(dot(n,v)),albedo,metal,baseSpec)*rwBaseDiffuseAmbient(baseSpec)
           +rwHitSpecAnisotropic(n,v,rough,baseSpec.anisotropy,baseSpec.tangent)*f)+coat*.16*rwCoatRasterStrength(coatParams)*rwHitSpecAnisotropic(coatN,v,rwCoatRasterIblRoughness(coatParams),coatParams.anisotropy,coatParams.tangent))*reflectedLightingA.y;
    }
#ifndef RW_EXEC_ENABLE_GAS_CONTEXT
#undef coatN
#endif
    return max(0.0,result*reflectedLightingB.y);
}
