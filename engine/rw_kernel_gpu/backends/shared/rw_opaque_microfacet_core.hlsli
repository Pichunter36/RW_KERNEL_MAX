#ifndef RW_OPAQUE_MICROFACET_CORE_INCLUDED
#define RW_OPAQUE_MICROFACET_CORE_INCLUDED
#include "rw_closure_core.hlsli"
// S199 shared scalar FP32 arithmetic, executable also in the portable oracle.
// Local surface vectors are normalized. alpha is GGX width, not perceptual roughness.
#ifdef __cplusplus
#include <cmath>
inline float rwOpaqueSqrt(float x){return std::sqrt(x);}
#else
float rwOpaqueSqrt(float x){return sqrt(x);}
#endif
#ifdef __cplusplus
#define RW_OPAQUE_INLINE inline
#else
#define RW_OPAQUE_INLINE
#endif
RW_OPAQUE_INLINE float rwOpaqueAlpha(float roughness){
    const float a=roughness*roughness;
    return a>0.0016f?a:0.0016f;
}
// Do not use 1 + nh*nh*(alpha^2-1): cancellation at narrow peaks.
// sin2 is squared length of the actual perpendicular half-vector component.
RW_OPAQUE_INLINE float rwOpaqueStableD(float nh,float sin2,float alpha){
    const float a2=alpha*alpha;
    const float d=sin2+a2*nh*nh;
    return a2/(3.14159265358979323846f*d*d);
}
RW_OPAQUE_INLINE float rwOpaqueStableLambda(float nw,float sin2,float alpha){
    const float z=nw>1.0e-5f?nw:1.0e-5f;
    const float x=alpha*alpha*sin2/(z*z);
    // Rationalized sqrt(1+x)-1 avoids cancellation for narrow GGX.
    return 0.5f*x/(rwOpaqueSqrt(1.0f+x)+1.0f);
}
RW_OPAQUE_INLINE float rwOpaqueDirectionalD(float hx,float hy,float hz,float ax,float ay){
    const float x=hx/ax,y=hy/ay;
    const float d=x*x+y*y+hz*hz;
    return hz>0.0f?1.0f/(3.14159265358979323846f*ax*ay*d*d):0.0f;
}
RW_OPAQUE_INLINE float rwOpaqueDirectionalLambda(float wx,float wy,float wz,float ax,float ay){
    const float z=wz>1.0e-5f?wz:1.0e-5f;
    const float x=wx*ax,y=wy*ay;
    const float q=(x*x+y*y)/(z*z);
    return 0.5f*q/(rwOpaqueSqrt(1.0f+q)+1.0f);
}
// Shared VNDF density and reflection Jacobian cancellation. The optical
// caller retains its own support (including transmission and exact deltas).
RW_OPAQUE_INLINE float rwClosureVisibleNormalPdf(float nv,float vh,float d,float lambdaV){return d*vh/(nv*(1.0f+lambdaV));}
RW_OPAQUE_INLINE float rwClosureReflectionPdf(float nv,float d,float lambdaV){return d/((1.0f+lambdaV)*4.0f*nv);}
RW_OPAQUE_INLINE float rwClosureSmithSampleWeight(float lambdaV,float lambdaL){return (1.0f+lambdaV)/(1.0f+lambdaV+lambdaL);}
struct RW_OpaqueMicrofacet {float factor;float pdf;};
RW_OPAQUE_INLINE RW_OpaqueMicrofacet rwOpaqueMicrofacetResponse(float nv,float nl,float d,float lambdaV,float lambdaL){
    RW_OpaqueMicrofacet r;
    r.factor=0.0f;r.pdf=0.0f;
    if(nv<=1.0e-5f||nl<=1.0e-5f)return r;
    const float denominator=4.0f*nv*nl;
    r.factor=d/((1.0f+lambdaV+lambdaL)*(denominator>1.0e-7f?denominator:1.0e-7f));
    r.pdf=rwClosureReflectionPdf(nv,d,lambdaV);
    return r;
}
// S236 independent Coat: bounded common base support, plus Coat's own hemisphere.
// Existing callers integrate f * dot(Nbase,L). Convert the top lobe's own
// projected measure exactly once; proposals keep solid-angle density unchanged.
RW_OPAQUE_INLINE bool rwOpaqueCoatSupported(float baseNv,float baseNl,float coatNv,float coatNl){
    return baseNv>1.0e-5f&&baseNl>1.0e-5f&&coatNv>1.0e-5f&&coatNl>1.0e-5f;
}
RW_OPAQUE_INLINE float rwOpaqueCoatProjectedRatio(float baseNv,float baseNl,float coatNv,float coatNl){
    return rwOpaqueCoatSupported(baseNv,baseNl,coatNv,coatNl)?coatNl/baseNl:0.0f;
}
// Complete solid-angle mixture; sub-horizon VNDF draws remain null events.
RW_OPAQUE_INLINE float rwOpaqueMixturePdf(float diffusePdf,float basePdf,float coatPdf,float pSpec,float pCoat){
    return rwClosureMixScalar(rwClosureMixScalar(diffusePdf,basePdf,pSpec),coatPdf,pCoat);
}
RW_OPAQUE_INLINE float rwOpaqueSpecularPdf(float basePdf,float coatPdf,float pCoat){
    return rwClosureMixScalar(basePdf,coatPdf,pCoat);
}
// S205: one local GGX visible-normal sampler for finite-width isotropic and
// directional axes. Reflection/refraction and support/null policy are callers'
// responsibilities. No resampling of rejected reflected directions.
struct RW_OpaqueVec3 {float x;float y;float z;};
RW_OPAQUE_INLINE RW_OpaqueVec3 rwOpaqueVec(float x,float y,float z){
    RW_OpaqueVec3 r;r.x=x;r.y=y;r.z=z;return r;
}
RW_OPAQUE_INLINE RW_OpaqueVec3 rwOpaqueNormalize(RW_OpaqueVec3 v){
    const float inv=1.0f/rwOpaqueSqrt(v.x*v.x+v.y*v.y+v.z*v.z);
    return rwOpaqueVec(v.x*inv,v.y*inv,v.z*inv);
}
RW_OPAQUE_INLINE float rwOpaquePositive(float x){return x>0.0f?x:0.0f;}
RW_OPAQUE_INLINE RW_OpaqueVec3 rwOpaqueVisibleNormal(float vx,float vy,float vz,float ax,float ay,float u,float w){
    const RW_OpaqueVec3 vh=rwOpaqueNormalize(rwOpaqueVec(ax*vx,ay*vy,vz>1.0e-5f?vz:1.0e-5f));
    const float lensq=vh.x*vh.x+vh.y*vh.y;
    RW_OpaqueVec3 t1=rwOpaqueVec(1.0f,0.0f,0.0f);
    if(lensq>1.0e-8f){const float inv=1.0f/rwOpaqueSqrt(lensq);t1=rwOpaqueVec(-vh.y*inv,vh.x*inv,0.0f);}
    const RW_OpaqueVec3 t2=rwOpaqueVec(-vh.z*t1.y,vh.z*t1.x,vh.x*t1.y-vh.y*t1.x);
    const float radius=rwOpaqueSqrt(u),phi=6.28318530717958647692f*w;
#ifdef __cplusplus
    const float p1=radius*std::cos(phi),diskY=radius*std::sin(phi);
#else
    const float p1=radius*cos(phi),diskY=radius*sin(phi);
#endif
    const float blend=0.5f*(1.0f+vh.z);
    const float edge=rwOpaqueSqrt(rwOpaquePositive(1.0f-p1*p1));
    const float p2=(1.0f-blend)*edge+blend*diskY;
    // Stable disk height: A^2-lerp(A,B,s)^2 = s*(1-u)+s*(1-s)*(A-B)^2.
    // Avoid catastrophic cancellation at the rim, notably at alpha=.0016.
    const float gap=edge-diskY;
    const float z=rwOpaqueSqrt(rwOpaquePositive(blend*(1.0f-u)+blend*(1.0f-blend)*gap*gap));
    return rwOpaqueNormalize(rwOpaqueVec(ax*(p1*t1.x+p2*t2.x+z*vh.x),ay*(p1*t1.y+p2*t2.y+z*vh.y),rwOpaquePositive(p2*t2.z+z*vh.z)));
}
// Same proposal thresholds as the existing ordinary RT integrator. pSpec is
// conditional on not choosing coat. These are sampling weights, not energy.
RW_OPAQUE_INLINE float rwOpaqueSpecThreshold(float pSpec,float pCoat){return pCoat+(1.0f-pCoat)*pSpec;}
RW_OPAQUE_INLINE bool rwOpaquePickCoat(float choice,float pCoat){return choice<pCoat;}
RW_OPAQUE_INLINE bool rwOpaquePickSpec(float choice,float pSpec,float pCoat){return rwOpaquePickCoat(choice,pCoat)||choice<rwOpaqueSpecThreshold(pSpec,pCoat);}
#undef RW_OPAQUE_INLINE
#endif
