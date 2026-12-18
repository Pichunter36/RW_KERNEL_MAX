#ifndef RW_GGX_MULTIPLE_SCATTER_CORE_INCLUDED
#define RW_GGX_MULTIPLE_SCATTER_CORE_INCLUDED
#include "rw_opaque_microfacet_core.hlsli"
// CLOS-I4 engineering reference. Isotropic finite-width GGX, Smith height
// correlation, directional unit-Fresnel albedo E and its cosine average.
// This is an additive reciprocal compensation lobe, not a renormalization of
// the existing single-scattering lobe. E must come from the same NDF/support.
// No active target includes this candidate until numerical/GPU admission.
#ifdef __cplusplus
#define RW_MS_INLINE inline
#else
#define RW_MS_INLINE
#endif
RW_MS_INLINE float rwMsFresnelAverage(float f0){return f0+(1.0f-f0)/21.0f;}
RW_MS_INLINE float rwMsColorFactor(float fAverage,float eAverage){
    const float denominator=(1.0f-fAverage)+fAverage*eAverage;
    return denominator>0.0f?fAverage*fAverage*eAverage/denominator:0.0f;
}
RW_MS_INLINE float rwMsBrdf(float eView,float eLight,float eAverage,float fAverage){
    const float missing=1.0f-eAverage;
    if(missing<=0.0f)return 0.0f;
    return rwMsColorFactor(fAverage,eAverage)*(1.0f-eView)*(1.0f-eLight)/(3.14159265358979323846f*missing);
}
// Mixture proposal: existing VNDF (including its null events) + a cosine
// proposal for the broad compensation lobe. The marginal density evaluates
// both terms at the returned direction, irrespective of the selected branch.
RW_MS_INLINE float rwMsPdf(float singlePdf,float nl,float multipleProbability){
    if(nl<=0.0f)return 0.0f;
    return (1.0f-multipleProbability)*singlePdf+multipleProbability*nl/3.14159265358979323846f;
}
#undef RW_MS_INLINE
#endif
