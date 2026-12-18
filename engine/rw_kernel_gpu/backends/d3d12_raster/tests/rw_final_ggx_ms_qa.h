#pragma once
#include "rw_final_equivalence_qa.h"
#include "../../shared/rw_ggx_multiple_scatter_reference.h"
// Independent constant-environment oracle. Exact plane interior and sky
// coverage come from original projected quad, not from rendered guides.
namespace rw_final_ggx_ms_qa {
inline constexpr double pi=3.14159265358979323846;
inline constexpr double meanTolerance=.025;
inline constexpr double skyTolerance=2.e-4;
inline double single_integral(double mu,double alpha,double f0){
    const double vx=std::sqrt(1.-mu*mu),a2=alpha*alpha;
    const auto lambda=[&](double z){return .5*(std::sqrt(1.+a2*(1.-z*z)/(z*z))-1.);};
    constexpr unsigned n=256u;double sum=0.;
    for(unsigned i=0;i<n;++i)for(unsigned j=0;j<n;++j){
        const double nl=(i+.5)/n,phi=2.*pi*(j+.5)/n;
        const double lx=std::sqrt(1.-nl*nl)*std::cos(phi),ly=std::sqrt(1.-nl*nl)*std::sin(phi);
        const double hnorm=std::sqrt((vx+lx)*(vx+lx)+ly*ly+(mu+nl)*(mu+nl));
        const double hz=(mu+nl)/hnorm,vh=(vx*(vx+lx)+mu*(mu+nl))/hnorm;
        const double den=1.+(a2-1.)*hz*hz,d=a2/(pi*den*den);
        const double f=f0+(1.-f0)*std::pow(1.-vh,5);
        sum+=f*d/(4.*mu*(1.+lambda(mu)+lambda(nl)))*(2.*pi/(n*n));
    }return sum;
}
inline std::array<double,3> reference(double mu,float alpha,const std::array<float,3>& color,bool multiple){
    if(!(mu>0.&&mu<=1.&&alpha>=.2f&&alpha<=1.f))throw std::runtime_error("FINAL_GGX_MS_REFERENCE_DOMAIN");
    const auto row=rw_ggx_ms_reference::AlbedoRow::build(alpha);
    std::array<double,3> out{};
    for(size_t c=0;c<3u;++c){
        const double f0=color[c],fa=f0+(1.-f0)/21.,ea=row.average;
        out[c]=single_integral(mu,alpha,f0);
        if(multiple)out[c]+=fa*fa*ea/(1.-fa+fa*ea)*(1.-row.at(float(mu)));
    }return out;
}
// WB36 independent directional moments from FP64 angular quadrature (not
// the fitted coefficients or the renderer's VNDF integration). The two
// moments use the same angular measure; no fit is used in this oracle.
struct GeneralMoments {
    static constexpr unsigned intervals=64u;
    std::array<double,intervals+1u> e{},q{};double ea=0.,qa=0.;
    explicit GeneralMoments(double alpha){
        for(unsigned i=0;i<=intervals;++i){
            const double mu=i?double(i)/intervals:1./4096.;
            e[i]=single_integral(mu,alpha,1.);q[i]=single_integral(mu,alpha,0.);
            if(i){const double lo=double(i-1u)/intervals,dx=1./intervals;
                const auto segment=[&](const auto& a){return 2.*dx*(a[i-1u]*(lo+dx*.5)+(a[i]-a[i-1u])*(lo*.5+dx/3.));};
                ea+=segment(e);qa+=segment(q);}
        }
    }
    static double at(const std::array<double,intervals+1u>& a,double mu){const double x=mu*intervals;const unsigned i=(std::min)(unsigned(x),intervals-1u);return a[i]+(a[i+1u]-a[i])*(x-i);}
};
inline double ms_factor(double f0,double ea){const double f=f0+(1.-f0)/21.;return f*f*ea/(1.-f+f*ea);}
inline double dielectric_response(double f0,double e,double q,double ea){return f0==0.?0.:f0*e+(1.-f0)*q+ms_factor(f0,ea)*(1.-e);}
inline double single_brdf(double nv,double nl,double phi,double alpha,double f0,bool matched){
    if(matched&&f0==0.)return 0.;
    const double vx=std::sqrt(1.-nv*nv),lx=std::sqrt(1.-nl*nl)*std::cos(phi),ly=std::sqrt(1.-nl*nl)*std::sin(phi);
    const double len=std::sqrt((vx+lx)*(vx+lx)+ly*ly+(nv+nl)*(nv+nl));
    const double hz=(nv+nl)/len,vh=(vx*(vx+lx)+nv*(nv+nl))/len;
    const double a2=alpha*alpha,den=1.+(a2-1.)*hz*hz;
    const auto g=[&](double z){return .5*(std::sqrt(1.+a2*(1.-z*z)/(z*z))-1.);};
    return (f0+(1.-f0)*std::pow(1.-vh,5))*a2/(pi*den*den*4.*nv*nl*(1.+g(nv)+g(nl)));
}
struct GeneralSurface {double alpha=.7225,metal=0.,f0=.04,coat=0.,coatAlpha=.64,coatIor=1.5;std::array<float,3> base{1.f,1.f,1.f},coatColor{1.f,1.f,1.f};double weight=1.,diffuseRoughness=0.;std::array<float,3> specTint{1.f,1.f,1.f};};
inline double f82(double mu,double base,double tint){
    const double g=1.-mu,edge=1./7.,edgeS=base+(1.-base)*std::pow(1.-edge,5.);
    return std::clamp(base+(1.-base)*std::pow(g,5.)-mu*std::pow(g,6.)/(edge*std::pow(1.-edge,6.))*(1.-tint)*edgeS,0.,1.);
}
inline double f82_average(double base,double tint,double weight){
    double sum=0.;constexpr unsigned n=8192u;
    for(unsigned i=0;i<n;++i){const double mu=(i+.5)/n;sum+=2.*mu*f82(mu,base,tint)*weight/n;}
    return sum;
}
inline std::array<double,3> general_reference(double mu,const GeneralSurface& s,bool compensated=true){
    const GeneralMoments b(s.alpha);const GeneralMoments t(s.coat>0.?s.coatAlpha:s.alpha);
    const double ev=GeneralMoments::at(b.e,mu),dv=dielectric_response(s.f0,ev,GeneralMoments::at(b.q,mu),b.ea);
    const double da=dielectric_response(s.f0,b.ea,b.qa,b.ea),cf0=std::pow((s.coatIor-1.)/(s.coatIor+1.),2.);
    const double tev=GeneralMoments::at(t.e,mu),tv=dielectric_response(cf0,tev,GeneralMoments::at(t.q,mu),t.ea);
    const auto multiple=[](double f,double e0,double e1,double avg){return ms_factor(f,avg)*(1.-e0)*(1.-e1)/(pi*(1.-avg));};
    const auto refracted=[&](double z){return std::sqrt(1.-(1.-z*z)/(s.coatIor*s.coatIor));};
    constexpr unsigned n=256u;std::array<double,3> out{},fa{};
    const bool extended=s.weight!=1.||s.diffuseRoughness!=0.||s.specTint!=std::array<float,3>{1.f,1.f,1.f};
    for(unsigned c=0;c<3u;++c)fa[c]=f82_average(s.base[c],s.specTint[c],s.weight);
    const double sigma2=s.diffuseRoughness*s.diffuseRoughness,orenA=1.-.5*sigma2/(sigma2+.33),orenB=.45*sigma2/(sigma2+.09);
    const double roughNorm=std::max(1.,orenA+.5*orenB/std::max(1.e-6,1.-da));
    for(unsigned i=0;i<n;++i){const double nl=(i+.5)/n,el=GeneralMoments::at(b.e,nl),dl=dielectric_response(s.f0,el,GeneralMoments::at(b.q,nl),b.ea);
        const double tel=GeneralMoments::at(t.e,nl),tl=dielectric_response(cf0,tel,GeneralMoments::at(t.q,nl),t.ea);
        for(unsigned j=0;j<n;++j){const double phi=2.*pi*(j+.5)/n;
            const double ds=single_brdf(mu,nl,phi,s.alpha,s.f0,true)+(s.f0==0.?0.:multiple(s.f0,ev,el,b.ea));
            const double top=s.coat==0.?0.:single_brdf(mu,nl,phi,s.coatAlpha,cf0,true)+(cf0==0.?0.:multiple(cf0,tev,tel,t.ea));
            for(unsigned c=0;c<3u;++c){const double color=s.base[c];
                if(!compensated){
                    // Exact WB35 neutral Schlick mixed base and previous
                    // reciprocal macro-Fresnel coat attenuation, darkening=0.
                    const double f0=(1.-s.metal)*s.f0+s.metal*color;
                    const double vx=std::sqrt(1.-mu*mu),lx=std::sqrt(1.-nl*nl)*std::cos(phi),ly=std::sqrt(1.-nl*nl)*std::sin(phi);
                    const double vh=(vx*(vx+lx)+mu*(mu+nl))/std::sqrt((vx+lx)*(vx+lx)+ly*ly+(mu+nl)*(mu+nl));
                    const auto schlick=[](double f,double x){return f+(1.-f)*std::pow(1.-x,5.);};
                    const double old=single_brdf(mu,nl,phi,s.alpha,f0,false)+(1.-s.metal)*(1.-schlick(f0,vh))*color/pi;
                    const double absorption=std::pow(double(s.coatColor[c]),.5*(1./refracted(mu)+1./refracted(nl)));
                    const double atten=(1.-s.coat*schlick(cf0,mu))*(1.-s.coat*schlick(cf0,nl))*(1.-s.coat+s.coat*absorption);
                    out[c]+=(old*atten+s.coat*single_brdf(mu,nl,phi,s.coatAlpha,cf0,true))*nl*2.*pi/(n*n);continue;
                }
                double base=(1.-s.metal)*(ds+color*(1.-dv)*(1.-dl)/(pi*(1.-da)))+s.metal*(single_brdf(mu,nl,phi,s.alpha,color,false)+multiple(color,ev,el,b.ea));
                if(extended){
                    const double vx=std::sqrt(1.-mu*mu),lx=std::sqrt(1.-nl*nl)*std::cos(phi),ly=std::sqrt(1.-nl*nl)*std::sin(phi);
                    const double vh=(vx*(vx+lx)+mu*(mu+nl))/std::sqrt((vx+lx)*(vx+lx)+ly*ly+(mu+nl)*(mu+nl));
                    const double rough=(orenA+orenB*std::max(0.,vx*lx)/std::max(mu,nl))/roughNorm;
                    const double metalSingle=single_brdf(mu,nl,phi,s.alpha,1.,false)*s.weight*f82(vh,color,s.specTint[c]);
                    const double metalMS=fa[c]*fa[c]*b.ea/(1.-fa[c]+fa[c]*b.ea)*(1.-ev)*(1.-el)/(pi*(1.-b.ea));
                    base=(1.-s.metal)*(ds*s.specTint[c]+color*(1.-dv)*(1.-dl)/(pi*(1.-da))*rough)+s.metal*(metalSingle+metalMS);
                }
                const double trans=std::pow(double(s.coatColor[c]),.5*(1./refracted(mu)+1./refracted(nl)))*(1.-tv)*(1.-tl);
                double gain=1.;
                if(s.f0==0.&&s.metal==0.&&s.diffuseRoughness==0.&&cf0>0.){
                    const double rt=std::pow(double(s.coatColor[c]),1./refracted(0.));
                    const double rate=color*dielectric_response(cf0,t.ea,t.qa,t.ea)*rt;
                    double term=1.;for(unsigned k=0;k<64;++k){term*=rate;gain+=term;}
                }
                out[c]+=(base*(1.-s.coat+s.coat*trans*gain)+s.coat*top)*nl*2.*pi/(n*n);
            }
        }
    }return out;
}
struct Proof{size_t interior=0,sky=0;std::array<double,3> mean{};double maxSky=0.,maxMean=0.;};
inline Proof measure(const std::vector<float>& hdr,const std::array<rw_final_equivalence_qa::Point,4>& quad,uint32_t width,uint32_t height,const std::array<double,3>& expected){
    if(hdr.size()!=size_t(width)*height*4u)throw std::runtime_error("FINAL_GGX_MS_HDR_SIZE");
    Proof p;
    for(uint32_t y=0;y<height;++y)for(uint32_t x=0;x<width;++x){
        const double d=rw_final_equivalence_qa::interior_distance(quad,double(x)+.5,double(y)+.5);
        if(std::abs(d)<=2.)continue;
        const bool hit=d>0.;if(hit)++p.interior;else ++p.sky;
        const size_t k=(size_t(y)*width+x)*4u;
        for(size_t c=0;c<4u;++c){
            if(!std::isfinite(hdr[k+c])||hdr[k+c]<0.f)throw std::runtime_error("FINAL_GGX_MS_HDR_INVALID");
            if(hit&&c<3u)p.mean[c]+=hdr[k+c];
            else if(!hit)p.maxSky=std::max(p.maxSky,std::abs(double(hdr[k+c])-1.));
        }
    }
    if(p.interior<256u||p.sky<256u)throw std::runtime_error("FINAL_GGX_MS_COVERAGE");
    for(size_t c=0;c<3u;++c){p.mean[c]/=double(p.interior);p.maxMean=std::max(p.maxMean,std::abs(p.mean[c]-expected[c]));}
    return p;
}
}
