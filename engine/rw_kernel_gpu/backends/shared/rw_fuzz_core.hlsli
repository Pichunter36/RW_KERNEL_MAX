#ifndef RW_FUZZ_CORE_INCLUDED
#define RW_FUZZ_CORE_INCLUDED
// WB41: normalized Imageworks/Charlie sheen (MaterialX 1.39.6 reference).
// Scale limits the grazing response; upper directional moment reserves substrate energy.
// Private coefficient data, no texture, descriptor, or ABI change. Finite roughness [.005,1].
#ifdef __cplusplus
#include <cmath>
#include <cstdint>
#define RW_FZ_INLINE inline
#define RW_FZ_LOG(x) std::log(x)
#define RW_FZ_EXP(x) std::exp(x)
#define RW_FZ_SQRT(x) std::sqrt(x)
#define RW_FZ_POW(x,y) std::pow(x,y)
using RW_FzUint=uint32_t;
#else
#define RW_FZ_INLINE
#define RW_FZ_LOG(x) log(x)
#define RW_FZ_EXP(x) exp(x)
#define RW_FZ_SQRT(x) sqrt(x)
#define RW_FZ_POW(x,y) pow(x,y)
#define RW_FzUint uint
#endif
RW_FZ_INLINE float rwFuzzClamp(float x){return x<0.f?0.f:x>1.f?1.f:x;}
RW_FZ_INLINE float rwFuzzRough(float r){return r<.005f?.005f:rwFuzzClamp(r);}
// WB42: bounded polynomial, no dynamically indexed constant array.
RW_FZ_INLINE float rwFuzzMix(float a,float b,float t){return a+(b-a)*t;}
RW_FZ_INLINE float rwFuzzX(float r){return 24.f*rwFuzzClamp(RW_FZ_LOG(rwFuzzRough(r)/.005f)/5.29831736655f);}
RW_FZ_INLINE float rwFuzzGrazing(float x){return RW_FZ_EXP(((((((-1.4425934038e-02f*x+-1.3089361786e-02f)*x+4.4030644016e-02f)*x+1.1722871671e-01f)*x+1.5528266328e-01f)*x+-1.1968539751e+00f)*x+4.5628687332e-01f));}
RW_FZ_INLINE float rwFuzzNodeScale(float x){return rwFuzzClamp(1.f/(1.005f*rwFuzzGrazing(x)));}
RW_FZ_INLINE float rwFuzzScaleX(float x){const RW_FzUint a=RW_FzUint(x)<24u?RW_FzUint(x):23u;return rwFuzzMix(rwFuzzNodeScale(float(a)/12.f-1.f),rwFuzzNodeScale(float(a+1u)/12.f-1.f),x-float(a));}
RW_FZ_INLINE float rwFuzzScale(float r){return rwFuzzScaleX(rwFuzzX(r));}
RW_FZ_INLINE float rwFuzzShape(float x,float y){
    const float c0=(((((3.6259638977e-02f*x+-1.5086582962e-02f)*x+-1.5941207785e-01f)*x+7.0692340426e-02f)*x+4.2994038116e-01f)*x+2.5653908227e-01f);
    const float c1=(((((7.2398883547e-02f*x+-2.3555030129e-01f)*x+-8.1041314501e-02f)*x+6.0316225621e-01f)*x+-1.6416623012e-01f)*x+-6.1420617507e-01f);
    const float c2=(((((-2.5403052151e-01f*x+-1.8160984784e-01f)*x+8.5727279215e-01f)*x+-2.2356097816e-02f)*x+-7.6700531278e-01f)*x+3.8981460885e-01f);
    const float c3=(((((-5.2886784113e-01f*x+6.0177770704e-01f)*x+6.4901195176e-01f)*x+-1.0763818155e+00f)*x+2.7466088146e-01f)*x+8.6257498686e-02f);
    const float c4=(((((2.5687791437e-01f*x+3.8551203791e-01f)*x+-9.4951919988e-01f)*x+5.6991943383e-02f)*x+3.5531957680e-01f)*x+-9.0849095457e-02f);
    const float c5=(((((7.1056467107e-01f*x+-5.5153687865e-01f)*x+-7.4777362339e-01f)*x+6.7272364805e-01f)*x+-3.4404113230e-02f)*x+-4.9370747870e-02f);
    const float c6=(((((-6.8005677929e-02f*x+-1.7606194483e-01f)*x+3.3714920331e-01f)*x+-6.0384682198e-02f)*x+-1.9568278381e-02f)*x+-5.5696635410e-02f);
    const float c7=(((((-2.8392606860e-01f*x+1.9982540381e-01f)*x+2.6521391350e-01f)*x+-1.5644772990e-01f)*x+-7.5549370280e-02f)*x+7.5765527367e-02f);
    return rwFuzzClamp((((((((c7*y+c6)*y+c5)*y+c4)*y+c3)*y+c2)*y+c1)*y+c0));
}
RW_FZ_INLINE float rwFuzzDirectionalX(float x,float scale,float nv){const float z=x/12.f-1.f;return rwFuzzClamp(scale*rwFuzzGrazing(z)*rwFuzzShape(z,2.f*RW_FZ_SQRT(rwFuzzClamp(nv))-1.f));}
RW_FZ_INLINE float rwFuzzDirectional(float r,float nv){const float x=rwFuzzX(r);return rwFuzzDirectionalX(x,rwFuzzScaleX(x),nv);}
RW_FZ_INLINE float rwFuzzUpper(float r,float nv){return rwFuzzClamp(rwFuzzDirectional(r,nv)+.009f);}
RW_FZ_INLINE float rwFuzzBrdfScaled(float r,float scale,float nv,float nl,float nh){if(nv<=0.f||nl<=0.f||nh<=0.f)return 0.f;r=rwFuzzRough(r);nh=rwFuzzClamp(nh);return scale*(2.f+1.f/r)*RW_FZ_POW(rwFuzzClamp(1.f-nh*nh),.5f/r)/(25.1327412287f*(nv+nl-nv*nl));}
RW_FZ_INLINE float rwFuzzBrdf(float r,float nv,float nl,float nh){return rwFuzzBrdfScaled(r,rwFuzzScale(r),nv,nl,nh);}
RW_FZ_INLINE float rwFuzzTransmissionX(float x,float scale,float w,float nv,float nl){return (1.f-w*rwFuzzClamp(rwFuzzDirectionalX(x,scale,nv)+.009f))*(1.f-w*rwFuzzClamp(rwFuzzDirectionalX(x,scale,nl)+.009f));}
RW_FZ_INLINE float rwFuzzTransmission(float r,float w,float nv,float nl){const float x=rwFuzzX(r);return rwFuzzTransmissionX(x,rwFuzzScaleX(x),w,nv,nl);}
#undef RW_FZ_INLINE
#undef RW_FZ_LOG
#undef RW_FZ_EXP
#undef RW_FZ_SQRT
#undef RW_FZ_POW
#ifndef __cplusplus
#undef RW_FzUint
#endif
#endif
