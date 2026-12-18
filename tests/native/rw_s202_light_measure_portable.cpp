// Actual HLSL scalar functions, independent double-precision checks.
#include "../../engine/rw_kernel_gpu/backends/shared/rw_light_measure_core.hlsli"
#include <cassert>
#include <cstdio>
#include <limits>
#include <algorithm>
int main(){
    unsigned pairs=0,measure=0;double maxWeight=0,maxPdf=0;
    for(int i=-35;i<=35;++i)for(int j=-35;j<=35;++j)for(float k:{1.0f,1.25f,3.0f,7.0f}){
        const float a=static_cast<float>(std::pow(10.0,i))*k,b=static_cast<float>(std::pow(10.0,j));
        const double ratio=double(b)/a,expected=1.0/(1.0+ratio*ratio);
        const float got=rwLightPowerWeight(a,b);const double error=std::abs(double(got)-expected);
        maxWeight=std::max(maxWeight,error);assert(error<2e-7);assert(std::abs(double(got)+rwLightPowerWeight(b,a)-1.0)<2e-7);++pairs;
    }
    const float inf=std::numeric_limits<float>::infinity();
    assert(rwLightPowerWeight(0.f,0.f)==0.f&&rwLightPowerWeight(1.f,0.f)==1.f&&rwLightPowerWeight(0.f,1.f)==0.f);
    assert(rwLightPowerWeight(inf,1.f)==1.f&&rwLightPowerWeight(1.f,inf)==0.f&&rwLightPowerWeight(inf,inf)==0.5f);
    assert(rwLightPowerWeight(-1.f,1.f)==0.f&&rwLightPowerWeight(std::numeric_limits<float>::quiet_NaN(),1.f)==0.f);
    for(float p:{0.001f,0.1f,0.5f,1.f})for(float d:{0.1f,1.f,100.f,10000.f})for(float a:{0.01f,1.f,10000.f,1e8f})for(float c:{0.001f,0.1f,0.5f,1.f}){
        const float pdf=rwLightAreaPdf(p,d*d,a,c);const double ref=double(p)*double(d)*d/(double(a)*c);const double err=std::abs(double(pdf)/ref-1.0);
        maxPdf=std::max(maxPdf,err);assert(err<5e-7);
        // metre/mm conversion must leave the solid-angle proposal invariant.
        const float dm=d*0.001f,am=a*0.000001f;
        assert(std::abs(double(rwLightAreaPdf(p,dm*dm,am,c))/ref-1.0)<5e-7);++measure;
    }
    assert(rwLightAreaPdf(0.f,1.f,1.f,1.f)==0.f&&rwLightAreaPdf(1.f,1.f,1.f,0.f)==0.f);
    assert(!rwLightBsdfSupported(1e-9f,1.f,true)&&!rwLightBsdfSupported(1.f,1e-5f,true)&&!rwLightBsdfSupported(1.f,1.f,false)&&!rwLightBsdfSupported(inf,1.f,true));
    assert(rwLightBsdfSupported(std::nextafter(1e-9f,1.f),std::nextafter(1e-5f,1.f),true));
    // Actual shared weights over two overlapping virtual rectangles, integrate
    // both estimators in the common area measure (Lambert receiver).
    double full=0,light=0,bsdf=0;unsigned count=0;
    for(int card=0;card<2;++card){const float z=card==0?2.f:4.f,ps=card==0?0.4f:0.6f,emission=card==0?3.f:7.f;const float area=card==0?4.f:4.5f;
        for(int i=0;i<100;++i)for(int j=0;j<100;++j){const float x=(float(i)+0.5f)/50.f-1.f,y=(float(j)+0.5f)/50.f-1.f;const float d2=x*x+y*y+z*z,cosine=z/std::sqrt(d2),pLight=rwLightAreaPdf(ps,d2,area,cosine),pBsdf=cosine/3.14159265358979323846f;
            const double term=double(emission)*cosine*cosine/d2*area/10000.0;full+=term;light+=term*rwLightPowerWeight(pLight,pBsdf);bsdf+=term*rwLightPowerWeight(pBsdf,pLight);++count;}
    }
    assert(std::abs((light+bsdf)/full-1.0)<2e-7);
    std::printf("[PASS] S202 shared light measure: %u MIS pairs max_abs=%.9g, %u area/solid-angle cases max_rel=%.9g, %u reciprocal card quadrature rows; support endpoints\n",pairs,maxWeight,measure,maxPdf,count);
}
