#ifndef RW_ADVANCED_OPTICS_CORE_INCLUDED
#define RW_ADVANCED_OPTICS_CORE_INCLUDED
#include "rw_dielectric_core.hlsli"
// S201: actual RAW107 scalar arithmetic, also executable in portable QA.
// Admitted smooth lossless film, RGB-band approximation, homogeneous medium.
#ifdef __cplusplus
#define RW_ADV_INLINE inline
#define RW_ADV_PRECISE
inline float rwAdvSin(float x){return std::sin(x);}
inline float rwAdvCos(float x){return std::cos(x);}
inline float rwAdvTanh(float x){return std::tanh(x);}
#else
#define RW_ADV_INLINE
#define RW_ADV_PRECISE precise
float rwAdvSin(float x){return sin(x);}
float rwAdvCos(float x){return cos(x);}
float rwAdvTanh(float x){return tanh(x);}
#endif
RW_ADV_INLINE float rwAdvFilmPolar(float y0,float y2,float z,float m,float C,float S){
    const float a=(y0-y2)*C,b=(z*m-y0*y2/m)*S;
    const float c=(y0+y2)*C,d=(z*m+y0*y2/m)*S;
    return rwDielClamp01((a*a+b*b)/(c*c+d*d));
}
RW_ADV_INLINE float rwAdvFilm(float c,float ei,float et,float ef,float thickness,float wavelength){
    c=rwDielClamp01(c);
    const RW_DielInterface base=rwDielInterface(c,ei,et);
    if(thickness==0.0f||ef==ei||ef==et||base.tir)return base.reflectance;
    const float kz0=ei*c,kz2=et*base.cosineT;
    if(kz0<=0.0f||kz2<=0.0f)return 1.0f;
    const float d=ef-ei;
    RW_ADV_PRECISE const float z=(ei>0.5f*ef&&ei<2.0f*ef)?(kz0*kz0+2.0f*ei*d)+d*d:ef*ef-ei*ei*((1.0f-c)*(1.0f+c));
    const float phase=6.283185307179586f*thickness/wavelength;
    const float k=rwDielSqrt(z<0.0f?-z:z),x=phase*k;
    float C,S;
    // Use phase*k rather than an absolute kz^2 threshold. This preserves
    // the correct limit at a critical film even for a thick layer.
    if(x<0.01f){const float x2=x*x;
        if(z>=0.0f){C=1.0f-x2*0.5f+x2*x2/24.0f;S=phase*(1.0f-x2/6.0f+x2*x2/120.0f);}
        else{C=1.0f;S=phase*(1.0f-x2/3.0f+2.0f*x2*x2/15.0f);}
    }else if(z>0.0f){C=rwAdvCos(x);S=rwAdvSin(x)/k;}
    else{C=1.0f;S=rwAdvTanh(x)/k;}
    return 0.5f*(rwAdvFilmPolar(kz0,kz2,z,1.0f,C,S)+rwAdvFilmPolar(kz0/(ei*ei),kz2/(et*et),z,1.0f/(ef*ef),C,S));
}
// HG inverse CDF. Compute 1-cos directly, avoid subtracting nearly
// equal terms near forward scattering; reverse the distribution for g<0.
RW_ADV_INLINE float rwAdvHGCos(float g,float u){
    if(u<=0.0f)return -1.0f;
    if(u>=1.0f)return 1.0f;
    if(g==0.0f)return 2.0f*u-1.0f;
    const bool backward=g<0.0f;
    const float a=backward?-g:g,v=backward?1.0f-u:u;
    const float m=1.0f-a,denom=m+2.0f*a*v;
    const float delta=2.0f*m*m*(1.0f-v)*(1.0f+a*v)/(denom*denom);
    const float c=1.0f-2.0f*rwDielClamp01(0.5f*delta);
    return backward?-c:c;
}
// Midpoint of one of 2^23 survival-probability bins. No clipping of
// the final bin, and no 1-u subtraction. Rate is in mm^-1.
RW_ADV_INLINE float rwAdvFreeFlight(float rate,float survival){
    if(rate==0.0f)return 3.402823e+38f;
    return -rwDielLog(survival)/rate;
}
RW_ADV_INLINE float rwAdvVolumeAttenuation(float sigmaA,float path){
    if(sigmaA==0.0f||path==0.0f)return 1.0f;
    return rwDielExp(-sigmaA*path);
}
#undef RW_ADV_INLINE
#undef RW_ADV_PRECISE
#endif
