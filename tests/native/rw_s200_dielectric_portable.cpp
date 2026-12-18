// Actual shared HLSL scalar core; independent long-double reference.
#include "../../engine/rw_kernel_gpu/backends/shared/rw_dielectric_core.hlsli"
#include <cassert>
#include <cstdio>
#include <limits>
#include <array>
#include <algorithm>
struct Ref{long double f,ct;bool tir;};
static Ref ref(long double c,long double ei,long double et){
    if(ei==et)return {0,c,false};
    const long double k=1-(ei/et)*(ei/et)*(1-c*c);
    if(k<=0)return {1,0,true};
    const long double ct=std::sqrt(k),a=(ei*c-et*ct)/(ei*c+et*ct),b=(et*c-ei*ct)/(et*c+ei*ct);
    return {(a*a+b*b)/2,ct,false};
}
int main(){
    unsigned n=0,jacCount=0;double maxF=0,maxCt=0,maxJac=0;
    const std::array<float,9> iors{0.0001f,0.5f,1.f,std::nextafter(1.f,2.f),1.00001f,1.33f,1.5f,3.f,10000.f};
    for(float ei:iors)for(float et:iors){
        for(unsigned j=0;j<=2048;++j){
            const float c=float(j)/2048.f;const auto r=rwDielInterface(c,ei,et);const auto a=ref(c,ei,et);
            assert(std::isfinite(r.reflectance)&&r.reflectance>=0&&r.reflectance<=1);
            const double ef=std::abs(double(r.reflectance)-double(a.f)),ec=std::abs(double(r.cosineT)-double(a.ct));
            maxF=std::max(maxF,ef);maxCt=std::max(maxCt,ec);if(!(ef<0.00015&&ec<0.00015)){std::fprintf(stderr,"ei %g et %g c %g F %g ref %g ct %g ref %g\n",double(ei),double(et),double(c),double(r.reflectance),double(a.f),double(r.cosineT),double(a.ct));return 1;}++n;
            if(!a.tir&&!r.tir&&ei!=et&&a.ct>0.005L&&ei>=1&&et>=1&&ei<=3&&et<=3){
                const long double d=ei*static_cast<long double>(c)-et*a.ct;
                const long double want=et*static_cast<long double>(et)*a.ct/(d*d);
                const float got=rwDielTransmissionJac(ei,et,c,r.cosineT);
                const double err=std::abs(double(got/want-1));maxJac=std::max(maxJac,err);assert(std::isfinite(got)&&got>0&&err<0.0005);++jacCount;
            }
            assert(std::abs(rwDielSheetR(r.reflectance)+rwDielSheetT(r.reflectance)-1.f)<2e-7f);
        }
    }
    // Grazing near index match: old 1 - r*r*(1-c*c) loses the c*c term.
    const auto grazing=rwDielInterface(0.0001f,1.f,std::nextafter(1.f,2.f));
    assert(grazing.cosineT>0.0001f&&grazing.reflectance>0&&grazing.reflectance<1);
    assert(rwDielInterface(0.5f,1.5f,1.f).tir);
    assert(rwDielInterface(0.f,1.f,1.f).reflectance==0);
    assert(std::abs(rwDielInterface(1.f,1.f,1.5f).reflectance-0.04f)<1e-7f);
    assert(std::abs(rwDielRadianceEta(1.f,1.5f)*rwDielRadianceEta(1.5f,1.f)-1.f)<2e-7f);
    // Exact boundary bins, no enumeration of 2^32 trials. Quantization < 2^-32.
    for(float p:{0.f,1e-12f,1e-8f,0.1f,0.5f,0.99999994f,1.f}){
        const auto top=std::numeric_limits<std::uint32_t>::max();
        if(p==0){assert(!rwDielCoverage(p,0));continue;}
        if(p==1){assert(rwDielCoverage(p,top));continue;}
        const auto bins=static_cast<std::uint64_t>(std::ceil(double(p)*4294967296.0));
        assert(rwDielCoverage(p,static_cast<std::uint32_t>(bins-1)));
        assert(!rwDielCoverage(p,static_cast<std::uint32_t>(bins)));
        assert(double(bins)/4294967296.0-double(p)<1.0/4294967296.0);
    }
    for(float p:{0.f,1e-12f,1e-8f,0.1f,0.5f,0.99999994f,1.f}){
        const auto a=rwDielPick(p,0),b=rwDielPick(p,0x007fffffu);
        if(p==0||p==1){assert(a.picked==b.picked&&a.picked==(p==1)&&a.mass==1&&a.correction==1);continue;}
        assert(a.picked&&!b.picked);assert(a.mass>0&&b.mass>0);assert(a.mass+b.mass==1);
        assert(std::abs(double(a.mass)*a.correction-p)<1e-7);
        assert(std::abs(double(b.mass)*b.correction-(1.0-double(p)))<1e-7);
    }
    unsigned absorptionRows=0;
    for(float tint:{0.001f,0.2f,0.5f,0.8f,0.99999994f,1.f})for(float depth:{0.001f,1.f,10.f,1000.f})for(float length:{0.f,0.001f,1.f,10.f,1000.f,1000000.f}){
        const float got=rwDielAbsorption(tint,depth,length);
        const double want=std::pow(double(tint),double(length)/depth);
        assert(std::abs(double(got)-want)<2e-6);
        assert(std::abs(got-rwDielAbsorption(tint,depth,length*0.25f)*rwDielAbsorption(tint,depth,length*0.75f))<2e-6f);
        ++absorptionRows;
    }
    assert(rwDielAbsorption(1.f,1e-30f,1e30f)==1.f);
    assert(rwDielAbsorption(0.5f,1e-30f,1e30f)==0.f);
    std::printf("[PASS] S200 incident-medium attenuation: %u distance/tint/depth cases and segment composition, extreme neutral endpoint\n",absorptionRows);
    std::printf("[PASS] S200 shared dielectric scalar core: %u Fresnel/Snell rows, %u rough transmission Jacobians, max F %.9g, max cosine %.9g, max relative Jacobian %.9g; sheet energy, coverage endpoints, finite proposal correction\n",n,jacCount,maxF,maxCt,maxJac);
}
