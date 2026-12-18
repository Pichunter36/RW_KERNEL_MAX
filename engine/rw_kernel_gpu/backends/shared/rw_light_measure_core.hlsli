#ifndef RW_LIGHT_MEASURE_CORE_INCLUDED
#define RW_LIGHT_MEASURE_CORE_INCLUDED
// S202: identical power heuristic and area-to-solid-angle measure for light proposals.
#ifdef __cplusplus
#include <cmath>
#define RW_LIGHT_INLINE inline
inline bool rwLightFinite(float x){return std::isfinite(x);}
#else
#define RW_LIGHT_INLINE
bool rwLightFinite(float x){return isfinite(x);}
#endif
RW_LIGHT_INLINE float rwLightPowerWeight(float a,float b){
    if(!(a>=0.0f)||!(b>=0.0f))return 0.0f;
    if(!rwLightFinite(a))return rwLightFinite(b)?1.0f:0.5f;
    if(!rwLightFinite(b))return 0.0f;
    const float scale=a>b?a:b;
    if(scale==0.0f)return 0.0f;
    const float x=a/scale,y=b/scale;
    return x*x/(x*x+y*y);
}
// All quantities in a consistent length unit; pSelect is a dimensionless mass.
// A grazing/back-facing or absent proposal is not resampled.
RW_LIGHT_INLINE float rwLightAreaPdf(float pSelect,float distance2,float area,float cosine){
    if(!(pSelect>0.0f&&distance2>0.0f&&area>0.0f&&cosine>0.0f))return 0.0f;
    return (pSelect*distance2/area)/cosine;
}
RW_LIGHT_INLINE bool rwLightBsdfSupported(float pdf,float nl,bool side){
    return side&&pdf>1.0e-9f&&nl>1.0e-5f&&rwLightFinite(pdf);
}
#undef RW_LIGHT_INLINE
#endif
