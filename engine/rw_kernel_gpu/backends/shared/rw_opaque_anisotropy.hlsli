#ifndef RW_OPAQUE_ANISOTROPY_INCLUDED
#define RW_OPAQUE_ANISOTROPY_INCLUDED
#include "rw_opaque_microfacet_core.hlsli"
// OpenPBR roughness/anisotropy parameterization. Finite-width approximation
// at a=1; same axes for NDF, Smith and visible-normal proposal.
static const float RW_ANISO_PI=3.14159265358979323846f;
float2 rwAnisoAxes(float alpha,float a){
    const float q=1.0f-saturate(a);
    const float at=alpha*sqrt(2.0f/(1.0f+q*q));
    return max(float2(at,q*at),0.0016f);
}
bool rwAnisoValid(float4 v){return all(isfinite(v))&&v.w>=0.0f&&v.x>=0.0f&&v.x<=1.0f;}
// Explicit world tangent is projected on the final shading normal. If it
// degenerates, use the geometry context, then the stable normal-only basis.
float3 rwAnisoTangent(float3 n,float3 preferred,float3 contextT){
    float3 t=preferred-n*dot(n,preferred);float l2=dot(t,t);
    if(!isfinite(l2)||l2<=1.0e-12f){t=contextT-n*dot(n,contextT);l2=dot(t,t);}
    if(!isfinite(l2)||l2<=1.0e-12f){t=cross(abs(n.z)<0.9f?float3(0,0,1):float3(0,1,0),n);l2=dot(t,t);}
    return t*rsqrt(max(1.0e-12f,l2));
}
float3 rwAnisoLocal(float3 n,float3 t,float3 w){return float3(dot(w,t),dot(w,cross(n,t)),dot(w,n));}
float rwAnisoD(float3 n,float3 t,float3 h,float2 axes){
    const float3 q=rwAnisoLocal(n,t,h);if(q.z<=0.0f)return 0.0f;
    const float3 s=float3(q.xy/axes,q.z);const float d=dot(s,s);
    return 1.0f/(RW_ANISO_PI*axes.x*axes.y*d*d);
}
float rwAnisoLambda(float3 n,float3 t,float3 w,float2 axes){
    const float3 q=rwAnisoLocal(n,t,w);const float z=max(1.0e-5f,q.z);
    const float2 a=q.xy*axes;return 0.5f*(sqrt(1.0f+dot(a,a)/(z*z))-1.0f);
}
// Common half-vector, used by opaque reflection and RAW107 optical callers.
float3 rwAnisoVisibleNormal(float3 n,float3 t,float3 v,float2 axes,float2 u){
    const float3 vl=rwAnisoLocal(n,t,v);
    const RW_OpaqueVec3 h=rwOpaqueVisibleNormal(vl.x,vl.y,vl.z,axes.x,axes.y,u.x,u.y);
    return normalize(t*h.x+cross(n,t)*h.y+n*h.z);
}
float3 rwAnisoSample(float3 n,float3 t,float3 v,float2 axes,float2 u){
    return normalize(reflect(-v,rwAnisoVisibleNormal(n,t,v,axes,u)));
}
// Raster IBL approximation: the existing isotropic prefilter supplies the
// minor axis; a symmetric three-tap quadrature supplies the extra major axis.
// This is not a normalized integral of anisotropic GGX.
float3 rwAnisoIblDirection(float3 n,float3 v,float3 t,float offset){
    const float3 reflected=reflect(-v,normalize(n+t*offset));
    return dot(n,reflected)>0.0f?reflected:reflect(-v,n);
}
// Scalar reconstruction guides cannot encode an ellipse. RMS alpha is the
// reference's perceptually close isotropic projection (including finite floor).
float rwAnisoGuideRoughness(float roughness,float a){
    if(a<=0.0f)return roughness;
    const float2 axes=rwAnisoAxes(max(0.0016f,roughness*roughness),a);
    return saturate(sqrt(sqrt(dot(axes,axes)*0.5f)));
}
#endif
