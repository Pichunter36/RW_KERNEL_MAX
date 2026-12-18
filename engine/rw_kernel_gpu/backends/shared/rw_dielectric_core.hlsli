#ifndef RW_DIELECTRIC_CORE_INCLUDED
#define RW_DIELECTRIC_CORE_INCLUDED
// S200 shared admitted dielectric arithmetic. Inputs are finite positive IORs,
// unit cosine and validated coverage. No new resource or ray ABI.
#ifdef __cplusplus
#include <cmath>
#include <cstdint>
#define RW_DIEL_INLINE inline
#define RW_DIEL_PRECISE
using RW_DielUInt=std::uint32_t;
inline float rwDielSqrt(float x){return std::sqrt(x);}
inline float rwDielCeil(float x){return std::ceil(x);}
inline float rwDielExp(float x){return std::exp(x);}
inline float rwDielLog(float x){return std::log(x);}
#else
#define RW_DIEL_INLINE
#define RW_DIEL_PRECISE precise
#define RW_DielUInt uint
float rwDielSqrt(float x){return sqrt(x);}
float rwDielCeil(float x){return ceil(x);}
float rwDielExp(float x){return exp(x);}
float rwDielLog(float x){return log(x);}
#endif
struct RW_DielInterface {float reflectance;float cosineT;bool tir;};
RW_DIEL_INLINE float rwDielClamp01(float x){return x<0.0f?0.0f:(x>1.0f?1.0f:x);}
RW_DIEL_INLINE RW_DielInterface rwDielInterface(float c,float ei,float et){
    RW_DielInterface r;r.reflectance=0.0f;r.cosineT=c;r.tir=false;
    if(ei==et)return r;
    // et^2 - ei^2*sin^2(theta_i), avoiding cancellation at matched IOR.
    const float delta=(et-ei)*(et+ei),a=ei*c;
    const float d=et-ei;
    // Split the IOR difference near matching media; far from matching use
    // the factored sin^2 term to retain normal incidence at large eta.
    RW_DIEL_PRECISE const float k=(ei>0.5f*et&&ei<2.0f*et)?(a*a+2.0f*ei*d)+d*d:et*et-ei*ei*((1.0f-c)*(1.0f+c));
    if(k<=0.0f){r.reflectance=1.0f;r.cosineT=0.0f;r.tir=true;return r;}
    const float b=rwDielSqrt(k);
    r.cosineT=rwDielClamp01(b/et);
    // Rationalize the s amplitude; p numerator is safe in absolute error
    // near the Brewster zero. Use the same transmitted cosine in all consumers.
    const float sum=a+b;
    const float rs=-delta/(sum*sum);
    const float p0=et*c,p1=ei*r.cosineT;
    const float rp=(p0-p1)/(p0+p1);
    r.reflectance=rwDielClamp01(0.5f*(rs*rs+rp*rp));return r;
}
RW_DIEL_INLINE float rwDielSheetR(float f){return 2.0f*f/(1.0f+f);}
RW_DIEL_INLINE float rwDielSheetT(float f){return (1.0f-f)/(1.0f+f);}
// Positive authored attenuation reference distance, actual incident segment
// length in mm. Exact white/zero-path endpoints avoid 0*infinity at very
// long segments. A finite input ratio can overflow to +inf: tinted channels
// tend to zero; neutral channels stay one. Diagnostic ingress may be stricter.
RW_DIEL_INLINE float rwDielAbsorption(float tint,float depth,float path){
    if(tint==1.0f||path==0.0f)return 1.0f;
    return rwDielExp(rwDielLog(tint)*(path/depth));
}
RW_DIEL_INLINE float rwDielRadianceEta(float ei,float et){const float r=ei/et;return r*r;}
// Walter Jacobian. Transmission lh is negative; direct subtraction of
// ei*vh and et*ct loses precision for nearly index-matched media.
RW_DIEL_INLINE float rwDielTransmissionJac(float ei,float et,float vh,float ct){
    const float delta=(ei-et)*(ei+et);
    const float sum=ei*vh+et*ct;
    const float denom=delta/sum;
    return et*et*ct/(denom*denom);
}
// Full 32-bit half-open candidate test. Endpoints bypass conversion (2^32
// cannot fit uint). Interior probability error < 2^-32, not exact for tiny p.
RW_DIEL_INLINE bool rwDielCoverage(float p,RW_DielUInt bits){
    if(p<=0.0f)return false;
    if(p>=1.0f)return true;
    const RW_DielUInt bins=(RW_DielUInt)rwDielCeil(p*4294967296.0f);
    return bits<bins;
}
struct RW_DielProposal {bool picked;float mass;float correction;};
// 23-bit finite proposal with support for both interior events. Actual
// proposal mass and target/proposal correction are returned together.
RW_DIEL_INLINE RW_DielProposal rwDielPick(float p,RW_DielUInt bits){
    RW_DielProposal r;r.picked=p>=1.0f;r.mass=1.0f;r.correction=1.0f;
    if(p<=0.0f||p>=1.0f)return r;
    RW_DielUInt bins=(RW_DielUInt)rwDielCeil(p*8388608.0f);
    bins=bins<1u?1u:(bins>8388607u?8388607u:bins);
    r.picked=(bits&0x007fffffu)<bins;
    const float q=float(bins)*(1.0f/8388608.0f);
    r.mass=r.picked?q:1.0f-q;
    r.correction=(r.picked?p:1.0f-p)/r.mass;return r;
}
#undef RW_DIEL_INLINE
#undef RW_DIEL_PRECISE
#ifndef __cplusplus
#undef RW_DielUInt
#endif
#endif
