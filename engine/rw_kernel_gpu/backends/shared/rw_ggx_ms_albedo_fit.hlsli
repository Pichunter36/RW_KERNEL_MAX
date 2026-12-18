#ifndef RW_GGX_MS_ALBEDO_FIT_INCLUDED
#define RW_GGX_MS_ALBEDO_FIT_INCLUDED
#include "rw_ggx_multiple_scatter_core.hlsli"
// WB35: bounded polynomial representation of WB34 VNDF directional albedo.
// Fit: 17 alpha rows [0.2,1], 65 mu nodes, degree 7x7 Chebyshev,
// x=(alpha-.6)/.4, y=2*sqrt(mu)-1. Odd alpha rows withheld.
// Average is the analytic integral of the same polynomial under 2*mu dmu.
// No texture, descriptor, runtime allocation or per-hit quadrature.
#ifdef __cplusplus
#define RW_MSF_INLINE inline
#else
#define RW_MSF_INLINE
#endif
struct RW_MsFitRow {float c0,c1,c2,c3,c4,c5,c6,c7;};
RW_MSF_INLINE float rwMsFitClamp(float x){return x<0.f?0.f:(x>1.f?1.f:x);}
RW_MSF_INLINE float rwMsFitDot(float x,float c0,float c1,float c2,float c3,float c4,float c5,float c6,float c7){
    // Clenshaw, fixed arithmetic, no dynamic array indexing.
    const float b7=c7,b6=2.f*x*b7+c6,b5=2.f*x*b6-b7+c5,b4=2.f*x*b5-b6+c4;
    const float b3=2.f*x*b4-b5+c3,b2=2.f*x*b3-b4+c2,b1=2.f*x*b2-b3+c1;
    return x*b1-b2+c0;
}
RW_MSF_INLINE RW_MsFitRow rwMsFitRow(float alpha){
    const float x=(alpha-.6f)/.4f;RW_MsFitRow r;
    r.c0=rwMsFitDot(x,7.7729926151e-01f,-1.5130843064e-01f,6.2951837201e-03f,3.0863070018e-03f,-8.6512422559e-04f,6.9139736253e-05f,3.2915031678e-05f,-1.8070019522e-05f);
    r.c1=rwMsFitDot(x,-2.0777199392e-01f,-1.7444632240e-01f,1.3134749978e-02f,3.7982746590e-03f,-1.3362659688e-03f,1.5477130532e-04f,2.1313465298e-05f,-2.6744323561e-05f);
    r.c2=rwMsFitDot(x,3.8676849166e-02f,-1.7015543986e-02f,4.9560020389e-03f,2.9356138365e-03f,-1.3897953401e-03f,2.8128040426e-04f,-1.0641065933e-05f,-1.4348796414e-05f);
    r.c3=rwMsFitDot(x,1.2820576427e-02f,7.0232472112e-03f,-4.9936222115e-03f,3.4495298428e-03f,-1.1313554713e-03f,1.4464702699e-04f,3.5226289598e-05f,-2.7282147174e-05f);
    r.c4=rwMsFitDot(x,-9.7301818326e-03f,2.6054793307e-03f,-3.0856281431e-03f,7.7913771223e-04f,2.3697034142e-04f,-3.1800176938e-04f,1.5920953467e-04f,-5.9275678831e-05f);
    r.c5=rwMsFitDot(x,2.1925304973e-03f,4.4138579098e-04f,1.0727002022e-03f,-9.9508264851e-04f,6.0848808705e-04f,-2.4562304836e-04f,6.2927459292e-05f,6.8491212414e-07f);
    r.c6=rwMsFitDot(x,3.0617356054e-05f,-1.3899166521e-03f,6.5401627355e-04f,-2.5476549768e-04f,-1.4181257864e-05f,9.6842491094e-05f,-7.8740158362e-05f,3.6005749541e-05f);
    r.c7=rwMsFitDot(x,-2.9489863146e-05f,4.7144202207e-04f,-3.5488282101e-04f,2.7608974721e-04f,-1.6163495932e-04f,6.6878233337e-05f,-1.1326907421e-05f,-5.9331498552e-06f);
    return r;
}
RW_MSF_INLINE float rwMsFitAt(RW_MsFitRow r,float mu){
    const float y=2.f*rwDielSqrt(rwMsFitClamp(mu))-1.f;
    return rwMsFitClamp(rwMsFitDot(y,r.c0,r.c1,r.c2,r.c3,r.c4,r.c5,r.c6,r.c7));
}
RW_MSF_INLINE float rwMsFitAverage(RW_MsFitRow r){
    return rwMsFitClamp(r.c0*(1.0000000000e+00f)+r.c1*(6.0000000000e-01f)+r.c2*(-6.6666666667e-02f)+r.c3*(-3.1428571429e-01f)+r.c4*(-2.1904761905e-01f)+r.c5*(-1.1111111111e-01f)+r.c6*(-6.6666666666e-02f)+r.c7*(-4.6464646463e-02f));
}
// Domain is explicit; no clamping roughness or substituting a different Fresnel.
RW_MSF_INLINE bool rwMsFitEligible(float alpha,float metal,float coat,float anisotropy,bool neutral){
    return neutral&&alpha>=.2f&&alpha<=1.f&&metal==1.f&&coat==0.f&&anisotropy==0.f;
}
// WB36: Schlick grazing moment Q = integral f_GGX(F=1)*(1-v.h)^5*cos(l) dOmega.
// Same alpha/mu domain and Chebyshev basis as E; 192x192 VNDF strata,
// 17 training alpha rows, 16 withheld intermediate rows. Integrates the
// same directional reflectance used by the generalized surface closure.
RW_MSF_INLINE RW_MsFitRow rwMsGrazingRow(float alpha){
    const float x=(alpha-.6f)/.4f;RW_MsFitRow r;
    r.c0=rwMsFitDot(x,4.7612161341e-02f,-4.0436255267e-02f,1.5422988022e-02f,-5.2478510574e-03f,1.6747348283e-03f,-5.1355085072e-04f,1.5227661687e-04f,-4.4519479548e-05f);
    r.c1=rwMsFitDot(x,-5.9971395836e-02f,4.8379600849e-02f,-1.8786300286e-02f,6.5555870510e-03f,-2.1584708715e-03f,6.8583882948e-04f,-2.1103958125e-04f,6.4078899828e-05f);
    r.c2=rwMsFitDot(x,7.2317437967e-03f,-1.0790870557e-03f,5.5959727967e-04f,-2.7000212892e-04f,1.3578441343e-04f,-6.6041111374e-05f,2.9188726124e-05f,-1.2239653695e-05f);
    r.c3=rwMsFitDot(x,7.0751058769e-03f,-8.0999581074e-03f,3.2500137072e-03f,-1.2516584453e-03f,4.5336333577e-04f,-1.5497357301e-04f,5.0179179800e-05f,-1.5420784879e-05f);
    r.c4=rwMsFitDot(x,-1.5344582012e-03f,1.3193342900e-04f,1.3620938367e-04f,-6.5399151821e-05f,1.6302166958e-05f,1.0673011818e-06f,-3.5032260861e-06f,2.1002914467e-06f);
    r.c5=rwMsFitDot(x,-2.6174182598e-04f,1.0127505384e-03f,-4.8929916516e-04f,2.3383157865e-04f,-1.0699397722e-04f,4.5794683799e-05f,-1.8754100407e-05f,7.4620212838e-06f);
    r.c6=rwMsFitDot(x,-2.3519461876e-04f,2.8484876516e-04f,-2.5476134324e-04f,1.4621564157e-04f,-7.1278319753e-05f,3.0011662370e-05f,-1.0333096774e-05f,2.9649433229e-06f);
    r.c7=rwMsFitDot(x,8.2185715414e-05f,-9.6737895640e-05f,8.4130862724e-05f,-6.1440439438e-05f,4.2180513675e-05f,-2.5264087724e-05f,1.2935123432e-05f,-6.3202241398e-06f);
    return r;
}
// Unit-Schlick dielectric directional response, including the same MS
// compensation. Matched interface is exactly zero, not Schlick grazing.
RW_MSF_INLINE float rwMsDielectricFactor(float f0,float ea){return f0<=0.f?0.f:rwMsColorFactor(rwMsFresnelAverage(f0),ea);}
RW_MSF_INLINE float rwMsDielectricR(float f0,float e,float q,float ea){
    return f0<=0.f?0.f:rwMsFitClamp(f0*e+(1.f-f0)*q+rwMsDielectricFactor(f0,ea)*(1.f-e));
}
// Reciprocal energy-residual diffuse substrate. The same cosine-weighted
// average of R normalizes both legs, giving integral rho*(1-R(v)).
RW_MSF_INLINE float rwMsResidualDiffuse(float rv,float rl,float ravg){
    const float tavg=1.f-ravg;
    return tavg>1.e-6f?(1.f-rv)*(1.f-rl)/(3.14159265358979323846f*tavg):0.f;
}
// WB43: reciprocal rank-one layer return for a Lambertian substrate.
// Top interface is represented by its compensated directional R; internal
// return is direction preserving in this bounded model, not refracted.
// The worst-case two-leg absorption is a lower bound for all angles.
RW_MSF_INLINE float rwMsLayerReturnFactor(float rho,float averageR,float roundTrip){
    const float k=rwMsFitClamp(rho)*rwMsFitClamp(averageR)*rwMsFitClamp(roundTrip);
    return 1.f/(1.f-k>1.e-6f?1.f-k:1.e-6f);
}
RW_MSF_INLINE bool rwMsGeneralBaseEligible(float alpha,float metal,float anisotropy,float weight,float dielectricF0,float diffuseRoughness,bool untinted){
    return untinted&&alpha>=.2f&&alpha<=1.f&&metal>=0.f&&metal<=1.f&&anisotropy==0.f&&weight==1.f&&dielectricF0>=0.f&&dielectricF0<=.25f&&diffuseRoughness==0.f;
}
RW_MSF_INLINE bool rwMsGeneralCoatEligible(float amount,float alpha,float aniso,float f0,float darkening){
    return amount==0.f||(amount>0.f&&amount<=1.f&&alpha>=.2f&&alpha<=1.f&&aniso==0.f&&f0>=0.f&&f0<=.25f&&darkening==0.f);
}
// WB38: artistic specular controls keep the existing physical interpretation.
// Dielectric F0 already includes weight; dielectric tint must not refund
// absorbed energy to diffuse. Conductor weight scales the whole F82 response.
RW_MSF_INLINE bool rwMsExtendedBaseEligible(float alpha,float metal,float anisotropy,float weight,float dielectricF0,float diffuseRoughness,bool validTint){
    return validTint&&alpha>=.2f&&alpha<=1.f&&metal>=0.f&&metal<=1.f&&anisotropy==0.f&&weight>=0.f&&weight<=1.f&&dielectricF0>=0.f&&dielectricF0<=.25f&&diffuseRoughness>=0.f&&diffuseRoughness<=1.f;
}
RW_MSF_INLINE float rwMsPow5(float x){const float x2=x*x;return x2*x2*x;}
RW_MSF_INLINE float rwMsF82Scalar(float mu,float base,float tint){
    const float g=1.f-mu,edge=1.f/7.f,eg=1.f-edge;
    const float s=base+(1.f-base)*rwMsPow5(g);
    const float edgeS=base+(1.f-base)*rwMsPow5(eg);
    return rwMsFitClamp(s-mu*rwMsPow5(g)*g/(edge*rwMsPow5(eg)*eg)*(1.f-tint)*edgeS);
}
// WB39: identical 16 Gauss-Legendre nodes, factored into constants.
// Sum only the clipped nonnegative F82 loss from the analytic Schlick mean.
// A single RGB loop prevents three copies of the fully expanded quadrature.
struct RW_MsF82Node {float w,g5,drop;};
static const RW_MsF82Node RW_MsF82Nodes[16]={
    {8.57252162566e-02f,4.91977708514e-02f,2.15142330363e-01f},
    {1.03725394243e-01f,1.89698065151e-02f,8.29551483649e-02f},
    {6.55908224739e-02f,1.08048447642e-01f,4.38990576050e-01f},
    {1.17012592526e-01f,5.97958311845e-03f,2.42944780327e-02f},
    {4.58399977287e-02f,2.05902978662e-01f,7.18008821402e-01f},
    {1.23316521671e-01f,1.46143409467e-03f,5.09619908700e-03f},
    {2.85820905315e-02f,3.46398906826e-01f,9.45027909956e-01f},
    {1.21013898269e-01f,2.54606923312e-04f,6.94605681071e-04f},
    {1.52418484828e-02f,5.20877916380e-01f,9.86916799325e-01f},
    {1.09387122817e-01f,2.73585545678e-05f,5.18367476507e-05f},
    {6.39316739927e-03f,7.06283409619e-01f,7.81307546218e-01f},
    {8.87653443007e-02f,1.36880686970e-06f,1.51420679298e-06f},
    {1.72520006205e-03f,8.68907483621e-01f,4.13259216642e-01f},
    {6.05283238379e-02f,1.63447252866e-08f,7.77367958670e-09f},
    {1.43895341045e-04f,9.73781703511e-01f,9.06087773085e-02f},
    {2.70085640590e-02f,4.18011085542e-12f,3.88952403047e-13f}
};
#ifdef __cplusplus
#define RW_MSF_F82_TYPE float
#define RW_MSF_F82_NAME rwMsF82Average
#define RW_MSF_F82_NEUTRAL(t) ((t)==1.f)
#define RW_MSF_F82_MIN(a,b) ((a)<(b)?(a):(b))
#define RW_MSF_F82_CLAMP(x) rwMsFitClamp(x)
#define RW_MSF_F82_LOOP
#else
#define RW_MSF_F82_TYPE float3
#define RW_MSF_F82_NAME rwMsF82AverageRgb
#define RW_MSF_F82_NEUTRAL(t) all((t)==1.f)
#define RW_MSF_F82_MIN(a,b) min((a),(b))
#define RW_MSF_F82_CLAMP(x) saturate(x)
#define RW_MSF_F82_LOOP [loop]
#endif
RW_MSF_INLINE RW_MSF_F82_TYPE RW_MSF_F82_NAME(RW_MSF_F82_TYPE base,RW_MSF_F82_TYPE tint,float weight){
    const RW_MSF_F82_TYPE upper=base+(1.f-base)/21.f;
    if(weight==0.f)return 0.f;
    if(RW_MSF_F82_NEUTRAL(tint))return weight*upper;
    const RW_MSF_F82_TYPE edgeS=base+(1.f-base)*rwMsPow5(6.f/7.f);
    const RW_MSF_F82_TYPE drop=(1.f-tint)*edgeS;
    RW_MSF_F82_TYPE loss=0.f;
    RW_MSF_F82_LOOP for(int i=0;i<16;++i){
        const RW_MsF82Node q=RW_MsF82Nodes[i];
        const RW_MSF_F82_TYPE schlick=base+(1.f-base)*q.g5;
        loss+=q.w*RW_MSF_F82_MIN(schlick,drop*q.drop);
    }
    return weight*RW_MSF_F82_CLAMP(upper-loss);
}
#undef RW_MSF_F82_TYPE
#undef RW_MSF_F82_NAME
#undef RW_MSF_F82_NEUTRAL
#undef RW_MSF_F82_MIN
#undef RW_MSF_F82_CLAMP
#undef RW_MSF_F82_LOOP
// Oren-Nayar approximation already used by the opaque closure. Its positive
// azimuthal term has cosine integral <= 1/2 for every view; residual weights
// are <= 1/(1-Ravg). A single symmetric normalization therefore bounds the
// weighted rough diffuse energy without changing its directional shape.
RW_MSF_INLINE float rwMsRoughDiffuseNorm(float roughness,float ravg){
    const float s=roughness*roughness;
    const float a=1.f-.5f*s/(s+.33f),b=.45f*s/(s+.09f);
    const float t=1.f-ravg;
    const float bound=a+.5f*b/(t>1.e-6f?t:1.e-6f);
    return bound>1.f?bound:1.f;
}
#undef RW_MSF_INLINE
#endif
