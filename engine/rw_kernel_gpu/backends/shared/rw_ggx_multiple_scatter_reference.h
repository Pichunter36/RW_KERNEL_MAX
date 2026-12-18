#pragma once
#include <array>
#include <algorithm>
#include <cmath>
#include <stdexcept>
#include <cstdint>
#include "rw_ggx_multiple_scatter_core.hlsli"
// Native bounded reference for the future shared closure. No file I/O, no
// graph/UI activation and no extra renderer. Build one row for a qualified
// isotropic alpha, using the exact existing VNDF/Smith arithmetic.
namespace rw_ggx_ms_reference {
constexpr double pi=3.14159265358979323846;
using Vec=RW_OpaqueVec3;
inline float dot(Vec a,Vec b){return a.x*b.x+a.y*b.y+a.z*b.z;}
inline Vec reflect(Vec v,Vec h){const float d=2.f*dot(v,h);return rwOpaqueVec(d*h.x-v.x,d*h.y-v.y,d*h.z-v.z);}
inline Vec direction(float mu,float phi){const float r=std::sqrt((std::max)(0.f,1.f-mu*mu));return rwOpaqueVec(r*std::cos(phi),r*std::sin(phi),mu);}
inline bool unit(float v){return std::isfinite(v)&&v>=0.f&&v<=1.f;}
inline bool vector_valid(Vec v){return std::isfinite(dot(v,v))&&std::abs(dot(v,v)-1.f)<2.e-4f;}
inline float lambda(Vec v,float alpha){return rwOpaqueStableLambda(v.z,v.x*v.x+v.y*v.y,alpha);}
struct AlbedoRow {
    static constexpr unsigned intervals=64u, samples=128u;
    float alpha=0.f,average=0.f;std::array<float,intervals+1u> values{};
    static AlbedoRow build(float a){
        if(!std::isfinite(a)||a<.2f||a>1.f)throw std::invalid_argument("RW_MS_REFERENCE_ALPHA");
        AlbedoRow row;row.alpha=a;double average=0.;
        for(unsigned i=0;i<=intervals;++i){
            // Exactly zero is a measure-zero hemisphere boundary. Use the
            // nearest interior limit at 1/4096, not an actual admitted ray.
            const float mu=i?float(i)/float(intervals):1.f/4096.f;
            const auto v=direction(mu,0.f);const float lv=lambda(v,a);double sum=0.;
            for(unsigned x=0;x<samples;++x)for(unsigned y=0;y<samples;++y){
                const auto h=rwOpaqueVisibleNormal(v.x,v.y,v.z,a,a,(float(x)+.5f)/float(samples),(float(y)+.5f)/float(samples));
                const auto l=reflect(v,h);
                if(l.z>1.e-5f)sum+=rwClosureSmithSampleWeight(lv,lambda(l,a));
            }
            row.values[i]=float(sum/double(samples*samples));
            if(!unit(row.values[i]))throw std::runtime_error("RW_MS_REFERENCE_ALBEDO");
            // Exact cosine-weighted integral of the piecewise-linear table.
            if(i){const double lo=double(i-1u)/intervals,dx=1./intervals;
                const double e0=row.values[i-1u],delta=row.values[i]-e0;
                average+=2.*dx*(e0*(lo+dx*.5)+delta*(lo*.5+dx/3.));}
        }
        row.average=float(average);if(!unit(row.average)||row.average<=0.f||row.average>=1.f)throw std::runtime_error("RW_MS_REFERENCE_AVERAGE");return row;
    }
    float at(float mu)const{
        if(!unit(mu))throw std::invalid_argument("RW_MS_REFERENCE_COSINE");
        const float q=mu*float(intervals);const unsigned i=(std::min)(unsigned(q),intervals-1u);
        return values[i]+(values[i+1u]-values[i])*(q-float(i));
    }
};
struct Eval {std::array<float,3> single{},multiple{},f{};float pdf=0.f;};
class Closure {
    AlbedoRow row_;std::array<float,3> f0_;float proposal_;
public:
    Closure(const AlbedoRow& row,std::array<float,3> f0,float proposal=.5f):row_(row),f0_(f0),proposal_(proposal){
        if(!std::isfinite(row_.alpha)||row_.alpha<.2f||row_.alpha>1.f||!unit(row_.average)||row_.average<=0.f||row_.average>=1.f||!std::all_of(row_.values.begin(),row_.values.end(),unit)||!std::all_of(f0_.begin(),f0_.end(),unit)||!std::isfinite(proposal_)||proposal_<=0.f||proposal_>=1.f)throw std::invalid_argument("RW_MS_REFERENCE_ADMISSION");
    }
    Eval eval(Vec v,Vec l)const{
        if(!vector_valid(v)||!vector_valid(l))throw std::invalid_argument("RW_MS_REFERENCE_DIRECTION");
        Eval r;if(v.z<=1.e-5f||l.z<=1.e-5f)return r;
        const auto h=rwOpaqueNormalize(rwOpaqueVec(v.x+l.x,v.y+l.y,v.z+l.z));
        const float vh=(std::min)(1.f,(std::max)(0.f,dot(v,h)));
        const float d=rwOpaqueStableD(h.z,h.x*h.x+h.y*h.y,row_.alpha);
        const auto m=rwOpaqueMicrofacetResponse(v.z,l.z,d,lambda(v,row_.alpha),lambda(l,row_.alpha));
        const float t=1.f-vh,t5=t*t*t*t*t;
        for(unsigned c=0;c<3u;++c){
            r.single[c]=(f0_[c]+(1.f-f0_[c])*t5)*m.factor;
            r.multiple[c]=rwMsBrdf(row_.at(v.z),row_.at(l.z),row_.average,rwMsFresnelAverage(f0_[c]));
            r.f[c]=r.single[c]+r.multiple[c];
        }
        r.pdf=rwMsPdf(m.pdf,l.z,proposal_);return r;
    }
    struct Sample {Vec l{};Eval response{};std::array<float,3> throughput{};bool valid=false;};
    Sample sample(Vec v,float choose,float u,float w)const{
        if(!vector_valid(v)||v.z<=1.e-5f||!unit(choose)||!unit(u)||!unit(w)||choose==1.f||u==1.f||w==1.f)throw std::invalid_argument("RW_MS_REFERENCE_SAMPLE");
        Sample s;
        if(choose<proposal_)s.l=direction(std::sqrt(1.f-u),float(2.*pi)*w);
        else s.l=reflect(v,rwOpaqueVisibleNormal(v.x,v.y,v.z,row_.alpha,row_.alpha,u,w));
        // VNDF draws below the surface are explicit zero-contribution events.
        if(s.l.z<=1.e-5f)return s;
        s.response=eval(v,s.l);if(s.response.pdf<=0.f)return s;
        for(unsigned c=0;c<3u;++c)s.throughput[c]=s.response.f[c]*s.l.z/s.response.pdf;
        s.valid=true;return s;
    }
};
}
