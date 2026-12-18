// S199 executes the actual scalar arithmetic shared with the three HLSL
// consumers. Independent FP64 formulas and change-of-variable quadrature.
#include "../../engine/rw_kernel_gpu/backends/shared/rw_opaque_microfacet_core.hlsli"
#include <cassert>
#include <cstdio>
#include <cstdlib>
#include <algorithm>
namespace {
constexpr double pi=3.14159265358979323846;
void near(double actual,double expected,double rel=2.e-5,double abs=1.e-10){
    assert(std::isfinite(actual));if(!(std::abs(actual-expected)<=abs+rel*std::abs(expected))){std::fprintf(stderr,"actual %.12g expected %.12g rel %.12g abs %.12g\n",actual,expected,rel,abs);std::abort();}
}
void check(){
    assert(rwOpaqueAlpha(0.f)==.0016f);near(rwOpaqueAlpha(.04f),.0016);near(rwOpaqueAlpha(.5f),.25);near(rwOpaqueAlpha(1.f),1.);
    for(float a:{.0016f,.01f,.09f,.25f,.64f,1.f}){
        const double alpha=a,aa=alpha*alpha;
        near(rwOpaqueStableD(1.f,0.f,a),1./(pi*aa));
        for(double theta:{0.,.0001,.001,.01,.1,.4,1.2,1.56}){
            const double z=std::cos(theta),s=std::sin(theta),den=s*s+aa*z*z;
            const float d=rwOpaqueStableD(static_cast<float>(z),static_cast<float>(s*s),a);
            near(d,aa/(pi*den*den));
            // FP64 rationalized identity, independent of production FP32 operands.
            const double x=aa*s*s/(z*z);
            near(rwOpaqueStableLambda(static_cast<float>(z),static_cast<float>(s*s),a),x/(2*(std::sqrt(1+x)+1)));
        }
        // Integrate projected NDF using the inverse CDF in slope space.
        // For normal incidence, visible normals have this same measure.
        // Reflection acceptance is analytically 1/(1+alpha^2); do NOT
        // renormalize away sub-horizon null events in the direction PDF.
        double mass=0.,reflected=0.;constexpr int count=4096;
        const double limit=1./(1.+aa);
        for(int i=0;i<count;++i){
            const double u=(i+.5)/count;
            const auto term=[&](double q,bool reflection){
                const double slope2=aa*q/(1-q),z=1/std::sqrt(1+slope2),s2=slope2/(1+slope2);
                const double jac=pi*aa/((1-q)*(1-q)*(1+slope2)*(1+slope2)); // projected solid angle / du
                const float d=rwOpaqueStableD(static_cast<float>(z),static_cast<float>(s2),a);
                if(!reflection)return static_cast<double>(d)*jac;
                const float nl=static_cast<float>(2*z*z-1);
                const auto r=rwOpaqueMicrofacetResponse(1.f,nl,d,0.f,0.f);
                return static_cast<double>(r.pdf)*4*jac;
            };
            mass+=term(u,false)/count;
            reflected+=term(u*limit,true)*limit/count;
        }
        near(mass,1.,2.e-5);near(reflected,limit,2.e-5);
    }
    // Directional widths: same actual scalar path for both base and coat.
    // Rotate axes 90 degrees; compare independent FP64 density and masking.
    for(float ax:{.0016f,.03f,.25f,.7f,1.4f})for(float ay:{.0016f,.08f,.5f,1.f})for(double mu:{.03,.25,.8,1.})for(double phi:{0.,.3,1.57,2.1}){
        const double x=std::sqrt(1-mu*mu)*std::cos(phi),y=std::sqrt(1-mu*mu)*std::sin(phi);
        const float fx=static_cast<float>(x),fy=static_cast<float>(y),fz=static_cast<float>(mu);
        const double d=x*x/(static_cast<double>(ax)*ax)+y*y/(static_cast<double>(ay)*ay)+mu*mu;
        near(rwOpaqueDirectionalD(fx,fy,fz,ax,ay),1/(pi*ax*ay*d*d));
        const double q=(x*x*ax*ax+y*y*ay*ay)/(mu*mu);
        near(rwOpaqueDirectionalLambda(fx,fy,fz,ax,ay),q/(2*(std::sqrt(1+q)+1)));
        near(rwOpaqueDirectionalD(fx,fy,fz,ax,ay),rwOpaqueDirectionalD(fy,fx,fz,ay,ax));
        near(rwOpaqueDirectionalLambda(fx,fy,fz,ax,ay),rwOpaqueDirectionalLambda(fy,fx,fz,ay,ax));
    }
    for(float a:{.0016f,.1f,.5f,1.f})for(double mu:{.1,.5,.9,1.}){
        const float z=static_cast<float>(mu),x=static_cast<float>(std::sqrt(1-mu*mu));
        near(rwOpaqueDirectionalD(x,0.f,z,a,a),rwOpaqueStableD(z,x*x,a));
        near(rwOpaqueDirectionalLambda(x,0.f,z,a,a),rwOpaqueStableLambda(z,x*x,a));
    }
    for(float nv:{.0001f,.02f,.25f,.8f,1.f})for(float nl:{.0002f,.15f,.4f,.9f,1.f}){
        const auto a=rwOpaqueMicrofacetResponse(nv,nl,2.f,.4f,.7f),b=rwOpaqueMicrofacetResponse(nl,nv,2.f,.7f,.4f);
        near(a.factor,b.factor);near(a.pdf,2./(1.4*4*nv));
        near(a.factor,2./(2.1*std::max(1.e-7,4.*nv*nl)));
    }
    assert(rwOpaqueMicrofacetResponse(1.f,-.2f,1.f,0.f,0.f).pdf==0.f);
    assert(rwOpaqueMicrofacetResponse(0.f,1.f,1.f,0.f,0.f).factor==0.f);
    for(float p:{0.f,.1f,.24f,.9f,1.f})for(float c:{0.f,.1f,.25f,1.f}){
        const double q=(1.-c)*((1.-p)*.2+p*2.5)+c*4.5;
        near(rwOpaqueMixturePdf(.2f,2.5f,4.5f,p,c),q);
        near(rwOpaqueSpecularPdf(2.5f,4.5f,c),(1.-c)*2.5+c*4.5);
        near(rwOpaqueMixturePdf(1.f,1.f,1.f,p,c),1.);
    }
    assert(rwOpaqueMixturePdf(.2f,2.5f,0.f,1.f,0.f)==2.5f);
    assert(rwOpaqueSpecularPdf(2.5f,0.f,0.f)==2.5f);
}
// S205 executes the actual shared sampler, not a separately copied sampler.
// Compare normal-incidence inverse CDF and integrated reflected-direction
// density including lost mass. No conditioning on above-surface draws.
void sharedSampler(){
    for(float a:{.0016f,.04f,.25f,1.f})for(float u:{0.f,.01f,.25f,.75f,.99f,1.f})for(float w:{0.f,.125f,.25f,.8f,1.f}){
        const auto h=rwOpaqueVisibleNormal(0.f,0.f,1.f,a,a,u,w);
        const double r=std::sqrt(static_cast<double>(u)),z=std::sqrt(1.-u),x=a*r*std::cos(2*pi*w),y=a*r*std::sin(2*pi*w),len=std::sqrt(x*x+y*y+z*z);
        near(h.x,x/len,2.e-4,2.e-5);near(h.y,y/len,2.e-4,2.e-5);near(h.z,z/len,2.e-4,2.e-5);
    }
    for(float ps:{0.f,.24f,.9f,1.f})for(float pc:{0.f,.125f,.25f,1.f}){
        int counts[3]={};constexpr int count=16384;
        for(int i=0;i<count;++i){const float u=(static_cast<float>(i)+.5f)/count;const int k=rwOpaquePickCoat(u,pc)?2:rwOpaquePickSpec(u,ps,pc)?1:0;++counts[k];}
        near(static_cast<double>(counts[0])/count,(1.-pc)*(1.-ps),0.,1./count);
        near(static_cast<double>(counts[1])/count,(1.-pc)*ps,0.,1./count);
        near(static_cast<double>(counts[2])/count,pc,0.,1./count);
    }
    // Independent FP64 quadrature of D*G1/(4*v.z) over the outgoing hemisphere.
    // Four azimuth sectors x two elevation bands: test shape as well as total
    // accepted mass. Smooth moderate widths avoid unresolved quadrature peaks.
    double maxBinError=0.,maxMassError=0.;
    for(float ax:{.35f,.7f,1.f})for(float ay:{.4f,.85f})for(float vz:{.3f,.8f,1.f}){
        const float vx=std::sqrt(1.f-vz*vz);double expected[8]={},actual[8]={};
        constexpr int nz=256,np=512,ns=512;
        const double q=static_cast<double>(ax)*ax*vx*vx/(static_cast<double>(vz)*vz),g1=2/(1+std::sqrt(1+q));
        for(int i=0;i<nz;++i)for(int j=0;j<np;++j){
            const double lz=(i+.5)/nz,phi=2*pi*(j+.5)/np,lr=std::sqrt(1-lz*lz),lx=lr*std::cos(phi),ly=lr*std::sin(phi);
            const double hx=vx+lx,hy=ly,hz=vz+lz,len=std::sqrt(hx*hx+hy*hy+hz*hz);
            const double den=(hx*hx/(static_cast<double>(ax)*ax)+hy*hy/(static_cast<double>(ay)*ay)+hz*hz)/(len*len);
            const double d=1/(pi*ax*ay*den*den);
            expected[4*(i>=nz/2)+j/(np/4)]+=d*g1/(4*vz)*2*pi/(nz*np);
        }
        for(int i=0;i<ns;++i)for(int j=0;j<ns;++j){
            const auto h=rwOpaqueVisibleNormal(vx,0.f,vz,ax,ay,(static_cast<float>(i)+.5f)/ns,(static_cast<float>(j)+.5f)/ns);
            near(h.x*h.x+h.y*h.y+h.z*h.z,1.,2.e-5);assert(h.z>=0.f);
            const double vh=vx*h.x+vz*h.z;assert(vh>=-1.e-6);
            const double lx=2*vh*h.x-vx,ly=2*vh*h.y,lz=2*vh*h.z-vz;
            if(lz<=1.e-5)continue;
            double phi=std::atan2(ly,lx);if(phi<0)phi+=2*pi;
            const int bin=4*(lz>=.5)+std::min(3,static_cast<int>(phi/(pi/2)));
            actual[bin]+=1./(ns*ns);
        }
        double em=0,am=0;
        for(int k=0;k<8;++k){near(actual[k],expected[k],0.,.0025);maxBinError=std::max(maxBinError,std::abs(actual[k]-expected[k]));em+=expected[k];am+=actual[k];}
        near(am,em,0.,.003);maxMassError=std::max(maxMassError,std::abs(am-em));assert(am<1.);
    }
    std::printf("S205 18 anisotropic cases: max bin absolute error=%.9g max mass absolute error=%.9g\n",maxBinError,maxMassError);
    std::puts("[PASS] S205 actual shared VNDF: normal incidence, anisotropic oblique density bins, null mass and proposal branch thresholds (portable CPU only)");
}

// Normal-incidence full proposal: evaluate the actual shared density for
// each actual sample, and compare the unconditioned Monte Carlo integral
// of a bounded test function to independent analytic quadrature.
void integratedProposal(){
    constexpr int n=256;
    double maxMass=0.,maxIntegral=0.;
    const float baseAlpha=.35f,coatAlpha=.7f;
    for(float ps:{0.f,.24f,.9f,1.f})for(float pc:{0.f,.25f,1.f}){
        double integral=0.,mass=0.;
        // Deterministic stratified branch selection; endpoints covered as
        // mathematical proposal tests, not changes to production policy.
        for(int k=0;k<n;++k){
            const float choice=(static_cast<float>(k)+.5f)/n;
            const bool coat=rwOpaquePickCoat(choice,pc),spec=rwOpaquePickSpec(choice,ps,pc);
            for(int j=0;j<n;++j){
                const float u=(static_cast<float>(j)+.5f)/n;
                double lz;
                if(spec){const float alpha=coat?coatAlpha:baseAlpha;const auto h=rwOpaqueVisibleNormal(0.f,0.f,1.f,alpha,alpha,u,.125f);lz=2.*h.z*h.z-1.;}
                else lz=std::sqrt(1.-u);
                if(lz<=1.e-5)continue;
                const float hz=static_cast<float>(std::sqrt((1.+lz)*.5)),sin2=static_cast<float>((1.-lz)*.5);
                const float pdfBase=rwOpaqueStableD(hz,sin2,baseAlpha)*.25f,pdfCoat=rwOpaqueStableD(hz,sin2,coatAlpha)*.25f;
                const float pdf=rwOpaqueMixturePdf(static_cast<float>(lz/pi),pdfBase,pdfCoat,ps,pc);
                assert(pdf>0.f);mass+=1./(n*n);
                integral+=lz/pdf/(n*n);
            }
        }
        const double expected=(1.-pc)*((1.-ps)+ps/(1.+static_cast<double>(baseAlpha)*baseAlpha))+pc/(1.+static_cast<double>(coatAlpha)*coatAlpha);
        // Integral of cos(theta) over upper hemisphere = pi, for every
        // admitted full proposal that supports it, without null resampling.
        near(mass,expected,0.,.004);near(integral,pi,0.,.035);
        maxMass=std::max(maxMass,std::abs(mass-expected));maxIntegral=std::max(maxIntegral,std::abs(integral-pi));
    }
    std::printf("[PASS] S205 full diffuse/base/coat proposal: 12 cases, max mass error=%.9g max integral error=%.9g (CPU quadrature)\n",maxMass,maxIntegral);
}

}
int main(){check();sharedSampler();integratedProposal();std::puts("[PASS] S199 shared FP32 opaque microfacet: narrow peak, Smith, reciprocal response, projected NDF and null-event PDF mass, exact proposal mixtures (CPU arithmetic, not GPU)");}
