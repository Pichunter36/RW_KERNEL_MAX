#include "../../engine/rw_kernel_gpu/backends/shared/rw_closure_core.hlsli"
#include "../../engine/rw_kernel_gpu/backends/shared/rw_opaque_microfacet_core.hlsli"
#include <array>
#include <algorithm>
#include <cassert>
#include <cmath>
#include <cstdint>
#include <iomanip>
#include <iostream>
#include <limits>

namespace {
constexpr double bins=8388608.0;
// Independent integer-bin probability: exact for admitted FP32 weights.
double proposal(float p){if(p<=0.f||p>=1.f)return double(p);return std::clamp(std::ceil(double(p)*bins),1.0,bins-1.0)/bins;}
double f64_fresnel(double c,double ei,double et){
    if(ei==et)return 0.0;
    const double st2=(ei/et)*(ei/et)*(1.0-c*c);
    if(st2>=1.0)return 1.0;
    const double ct=std::sqrt(1.0-st2);
    const double rs=(ei*c-et*ct)/(ei*c+et*ct),rp=(et*c-ei*ct)/(et*c+ei*ct);
    return .5*(rs*rs+rp*rp);
}
double reference_average(double ei,double et){
    // Direct integration in squared cosine, split exactly at critical angle.
    if(ei==et)return 1.0;
    const double lower=ei>et?1.0-(et/ei)*(et/ei):0.0;
    constexpr int n=65536;
    double sum=0.0;
    for(int j=0;j<n;++j){const double c=std::sqrt(lower+(1.0-lower)*(double(j)+.5)/n);sum+=1.0-f64_fresnel(c,ei,et);}
    return sum*(1.0-lower)/n;
}
// Normal-incidence reflective GGX pair: two distinct closures, not a
// roughness lerp. Actual shared FP32 evaluation and density arithmetic;
// independent FP64 integration and inverse-CDF proposals including nulls.
RW_OpaqueMicrofacet lobe(float a,double mu){
    const float h=static_cast<float>(std::sqrt((1.0+mu)*.5));
    const float d=rwOpaqueStableD(h,static_cast<float>((1.0-mu)*.5),a);
    const float lambda=rwOpaqueStableLambda(static_cast<float>(mu),static_cast<float>(1.0-mu*mu),a);
    return rwOpaqueMicrofacetResponse(1.f,static_cast<float>(mu),d,0.f,lambda);
}
double f64_lobe(double a,double mu){
    const double d=(1.0-mu)*.5+a*a*(1.0+mu)*.5;
    const double D=a*a/(3.14159265358979323846*d*d);
    const double lambda=(std::sqrt(1.0+a*a*(1.0-mu*mu)/(mu*mu))-1.0)*.5;
    return D/(4.0*mu*(1.0+lambda));
}
void continuous_mix(){
    constexpr float a=.1f,b=.65f;constexpr int n=65536;
    double maxIntegral=0.0,maxMass=0.0;
    for(float w:{0.f,.15f,.4f,.75f,1.f}){
        const float q=static_cast<float>(proposal(w));
        double integral=0.0,mass=0.0,reference=0.0,sampled=0.0;
        for(int i=0;i<n;++i){
            const double mu=(double(i)+.5)/n;
            const auto x=lobe(a,mu),y=lobe(b,mu);
            integral+=2.0*3.14159265358979323846*mu*rwClosureMixScalar(x.factor,y.factor,w)/n;
            mass+=2.0*3.14159265358979323846*rwClosureMixScalar(x.pdf,y.pdf,q)/n;
            reference+=2.0*3.14159265358979323846*mu*((1.0-double(w))*f64_lobe(a,mu)+double(w)*f64_lobe(b,mu))/n;
            const double u=(double(i)+.5)/n;
            // Stratify each component and weight by the actual proposal
            // probability. Reflecting a VNDF normal can fall below horizon.
            for(int j=0;j<2;++j){
                const double aw=j==0?a:b,branchWeight=j==0?1.0-double(q):double(q);
                if(branchWeight==0.0)continue;
                const double slope2=aw*aw*u/(1.0-u),nl=(1.0-slope2)/(1.0+slope2);
                if(nl<=1.0e-5)continue;
                const auto f0=lobe(a,nl),f1=lobe(b,nl);
                const float pdf=rwClosureMixScalar(f0.pdf,f1.pdf,q);
                const float response=rwClosureMixScalar(f0.factor,f1.factor,w);
                assert(pdf>0.f);sampled+=branchWeight*response*nl/pdf/n;
            }
        }
        const double bound=(1.0-1.0e-5)/(1.0+1.0e-5);
        const double accepted=(1.0-double(q))*bound/(bound+double(a)*a)+double(q)*bound/(bound+double(b)*b);
        maxMass=std::max(maxMass,std::abs(mass-accepted));maxIntegral=std::max(maxIntegral,std::abs(sampled-reference));
        assert(std::abs(integral-reference)<3e-6&&std::abs(mass-accepted)<2e-5&&std::abs(sampled-reference)<5e-5);
        assert(reference>=0.0&&reference<=1.0);
    }
    const float mixed=rwClosureMixScalar(lobe(a,1.0).factor,lobe(b,1.0).factor,.5f);
    assert(std::abs(mixed-lobe((a+b)*.5f,1.0).factor)>1.f);
    std::cout<<"S203 continuous GGX mixture oracle PASS five weights; max estimator abs="<<maxIntegral<<" max accepted mass abs="<<maxMass<<"; not a new graph/GPU route\n";
}

}
int main(){
    std::size_t branches=0,massRows=0,mixRows=0,layerRows=0,averageRows=0;
    double maxCorrection=0.0,maxAverage=0.0,maxLayer=0.0,maxMixture=0.0;
    const std::array<float,11> weights{0.f,1.e-10f,1.e-7f,0.001f,0.1f,0.25f,0.5f,0.9f,0.999f,std::nextafter(1.f,0.f),1.f};
    for(float m:weights)for(float t:weights)for(float s:weights){
        const auto p=rwClosureSubstrateMasses(m,t,s);
        const std::array<double,4> target{m,(1.0-double(m))*t,(1.0-double(m))*(1.0-double(t))*s,(1.0-double(m))*(1.0-double(t))*(1.0-double(s))};
        const double qm=proposal(m),qt=proposal(t),qs=proposal(s);
        const std::array<double,4> actual{qm,(1.0-qm)*qt,(1.0-qm)*(1.0-qt)*qs,(1.0-qm)*(1.0-qt)*(1.0-qs)};
        const std::array<float,4> computed{p.metal,p.transmission,p.subsurface,p.diffuse};
        std::array<bool,4> visited{};double physicalSum=0.0,proposalSum=0.0;
        for(unsigned bits=0;bits<8u;++bits){
            // Extreme variates select each nonzero branch, including weights
            // below one 23-bit bin. No dependence on unused branch variates.
            const std::uint32_t a=(bits&1u)?8388607u:0u,b=(bits&2u)?8388607u:0u,c=(bits&4u)?8388607u:0u;
            const auto v=rwClosurePickSubstrate(m,t,s,a,b,c);
            const unsigned expected=double(a)/bins<qm?0u:(double(b)/bins<qt?1u:(double(c)/bins<qs?2u:3u));
            assert(v.branch==expected&&v.branch<4u&&actual[expected]>0.0&&target[expected]>0.0);
            assert(std::abs(double(v.mass)/actual[expected]-1.0)<3e-7);
            const double recovered=double(v.mass)*v.correction;
            const double error=std::abs(recovered/target[expected]-1.0);
            maxCorrection=std::max(maxCorrection,error);assert(error<6e-7);
            if(!visited[expected]){visited[expected]=true;physicalSum+=recovered;proposalSum+=v.mass;}
            ++branches;
        }
        for(unsigned j=0;j<4u;++j){assert(visited[j]==(actual[j]>0.0));assert(std::abs(computed[j]-target[j])<2e-7);}
        assert(std::abs(physicalSum-1.0)<5e-7&&std::abs(proposalSum-1.0)<5e-7);++massRows;
    }
    const float nan=std::numeric_limits<float>::quiet_NaN();
    assert(rwClosureMixScalar(2.f,nan,0.f)==2.f&&rwClosureMixScalar(nan,3.f,1.f)==3.f);
    const std::array<float,7> densities{0.f,1.e-30f,1.e-12f,0.01f,0.5f,2.f,1.e30f};
    for(float a:densities)for(float b:densities)for(float w:weights){
        const double ref=(1.0-double(w))*a+double(w)*b;
        const float got=rwClosureMixScalar(a,b,w);assert(std::isfinite(got)&&got>=0.f);
        if(ref>1e-35){const double err=std::abs(double(got)/ref-1.0);maxMixture=std::max(maxMixture,err);assert(err<3e-7);}else assert(std::abs(got-ref)<1e-35);
        ++mixRows;
    }
    // Ordinary solid-angle density uses the exact same scalar composition.
    for(float w:weights)for(float c:weights){
        const double pdf=(1.0-double(c))*((1.0-double(w))*.25+double(w)*2.0)+double(c)*5.0;
        assert(std::abs(rwOpaqueMixturePdf(.25f,2.f,5.f,w,c)-pdf)<7e-7);
    }
    const std::array<float,9> iors{1.f,1.0001f,1.001f,1.01f,1.1f,1.33f,1.5f,2.f,3.f};
    for(float ei:iors)for(float et:iors){
        const float a=rwClosureDiffuseAverageT(ei,et);const double ref=reference_average(ei,et);
        assert(a>=0.f&&a<=1.000001f);const double err=std::abs(a-ref);maxAverage=std::max(maxAverage,err);
        assert(err<0.0005);const float reverse=rwClosureDiffuseAverageT(et,ei);
        assert(std::abs(double(a)*ei*ei-double(reverse)*et*et)<2e-6);++averageRows;
    }
    const std::array<float,12> escapes{0.f,1.e-30f,1.e-15f,1.e-8f,1.e-5f,0.001f,0.01f,.1f,.2f,.5f,.9f,1.f};
    for(float rho:weights)for(float escape:escapes){
        const float value=rwClosureLayerEscape(rho,escape);assert(value>=0.f&&value<=1.f);
        const long double r=rho,t=escape,ref=t==0.0L||r==0.0L?0.0L:r*t/((1.0L-r)+r*t);
        const double err=std::abs(double(value)-double(ref));maxLayer=std::max(maxLayer,err);assert(err<2e-7);
        if(escape>0.f&&rho==1.f)assert(value==1.f);
        // Smooth coat response: direct reflected fraction + returning base.
        for(float angle:weights){const float f=rwDielInterface(angle,1.f,1.5f).reflectance;const double total=f+(1.0-double(f))*value;assert(total>=0.0&&total<=1.0000001);}
        ++layerRows;
    }
    continuous_mix();
    std::cout<<std::setprecision(10)<<"S203 shared closure core PASS substrate="<<massRows<<" branch="<<branches<<" mix="<<mixRows<<" average="<<averageRows<<" layer="<<layerRows<<" max_correction_rel="<<maxCorrection<<" max_mix_rel="<<maxMixture<<" max_average_abs="<<maxAverage<<" max_layer_abs="<<maxLayer<<"\n";
}
