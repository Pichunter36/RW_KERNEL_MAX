#pragma once
#include "rw_final_ggx_ms_qa.h"
#include "rw_final_fuzz_qa.h"
// Independent FP64 oracle for the admitted width extension. Importance
// quadrature of the GGX visible-normal distribution (with explicit nulls),
// not the FP32 fitted moments, coefficient table, or shader implementation.
namespace rw_final_width_qa {
constexpr double pi=3.14159265358979323846;
struct Vec{double x,y,z;};
inline Vec add(Vec a,Vec b){return {a.x+b.x,a.y+b.y,a.z+b.z};}
inline Vec scale(Vec a,double s){return {a.x*s,a.y*s,a.z*s};}
inline double dot(Vec a,Vec b){return a.x*b.x+a.y*b.y+a.z*b.z;}
inline Vec cross(Vec a,Vec b){return {a.y*b.z-a.z*b.y,a.z*b.x-a.x*b.z,a.x*b.y-a.y*b.x};}
inline Vec unit(Vec a){return scale(a,1./std::sqrt(dot(a,a)));}
inline Vec direction(double mu,double phi){const double r=std::sqrt(std::max(0.,1.-mu*mu));return {r*std::cos(phi),r*std::sin(phi),mu};}
inline Vec local(Vec w,bool rotated){return rotated?Vec{w.y,-w.x,w.z}:w;}
inline Vec world(Vec w,bool rotated){return rotated?Vec{-w.y,w.x,w.z}:w;}
struct Width{double ax,ay;};
inline Width axes(double alpha,double aniso){const double q=1.-aniso,a=alpha*std::sqrt(2./(1.+q*q));return {std::max(.0016,a),std::max(.0016,q*a)};}
inline double lambda(Vec w,Width a){const double z=std::max(1.e-5,w.z),t=((a.ax*w.x)*(a.ax*w.x)+(a.ay*w.y)*(a.ay*w.y))/(z*z);return .5*t/(std::sqrt(1.+t)+1.);}
inline double ndf(Vec h,Width a){const double v=(h.x/a.ax)*(h.x/a.ax)+(h.y/a.ay)*(h.y/a.ay)+h.z*h.z;return h.z>0.?1./(pi*a.ax*a.ay*v*v):0.;}
struct Visible{
    Vec v,V,t,b;Width a;double lv;
    Visible(Vec w,Width widths):v(w),V(unit({widths.ax*w.x,widths.ay*w.y,w.z})),a(widths),lv(lambda(w,widths)){
        const double s=std::hypot(V.x,V.y);t=s>1.e-12?Vec{-V.y/s,V.x/s,0.}:Vec{1.,0.,0.};b=cross(V,t);
    }
    Vec half(double u,double phi)const{
        const double r=std::sqrt(u),px=r*std::cos(phi),dy=r*std::sin(phi),s=.5*(1.+V.z),edge=std::sqrt(std::max(0.,1.-px*px));
        const double py=(1.-s)*edge+s*dy;
        const double pz=std::sqrt(std::max(0.,1.-px*px-py*py));
        const Vec h=add(add(scale(t,px),scale(b,py)),scale(V,pz));return unit({a.ax*h.x,a.ay*h.y,std::max(0.,h.z)});
    }
    Vec light(double u,double phi)const{const auto h=half(u,phi);return add(scale(h,2.*dot(v,h)),scale(v,-1.));}
};
struct Moments{double e=0.,q=0.;std::array<double,3> metal{};};
inline Moments reference_moments(double alpha,double aniso,Vec view,unsigned n=192u,const std::array<float,3>& color={1.f,1.f,1.f},const std::array<float,3>& tint={1.f,1.f,1.f},double weight=1.){
    const Visible vis(view,axes(alpha,aniso));Moments m;
    // Uniform strata for grazing/support discontinuity; logarithmic tail
    // quadrature resolves rare GGX slopes near a nearly smooth normal.
    const bool tail=alpha<.05&&view.z>4.*alpha;
    for(unsigned i=0;i<n;++i){
        const double a=tail?-std::expm1(-24.*i/n):double(i)/n;
        const double b=tail?-std::expm1(-24.*(i+1u)/n):double(i+1u)/n;
        const double u=.5*(a+b),w=(b-a)/n;
        for(unsigned j=0;j<n;++j){const auto h=vis.half(u,2.*pi*(j+.5)/n);const double vh=dot(view,h);const auto l=add(scale(h,2.*vh),scale(view,-1.));
            if(l.z<=1.e-5||vh<=0.)continue;
            const double c=w*(1.+vis.lv)/(1.+vis.lv+lambda(l,vis.a));
            m.e+=c;m.q+=c*std::pow(std::clamp(1.-vh,0.,1.),5.);
            for(unsigned k=0;k<3;++k)m.metal[k]+=c*weight*rw_final_ggx_ms_qa::f82(vh,color[k],tint[k]);
        }
    }return m;
}
struct Grid{
    static constexpr unsigned nm=64u,np=8u;
    double alpha,aniso,ea=0.,qa=0.;bool rotated;
    std::array<Moments,(nm+1u)*(np+1u)> rows{};
    static double mu(unsigned i){const double x=double(i)/nm;return x*x;}
    Grid(double a,double s,bool rotate=false):alpha(a),aniso(s),rotated(rotate){
        const unsigned pcount=s>0.?np:0u;
        for(unsigned i=0;i<=nm;++i)for(unsigned j=0;j<=pcount;++j)rows[i*(np+1u)+j]=reference_moments(a,s,direction(std::max(1.e-5,mu(i)),.5*pi*j/np),80u);
        for(unsigned i=1;i<=nm;++i){const double lo=mu(i-1u),dx=mu(i)-lo;
            for(unsigned j=0;j<=pcount;++j){const double w=pcount?(j==0u||j==pcount?.5:1.)/pcount:1.;const auto& l=rows[(i-1u)*(np+1u)+j];const auto& h=rows[i*(np+1u)+j];
                ea+=w*2.*dx*(l.e*(lo+.5*dx)+(h.e-l.e)*(.5*lo+dx/3.));qa+=w*2.*dx*(l.q*(lo+.5*dx)+(h.q-l.q)*(.5*lo+dx/3.));
            }
        }
    }
    Moments at(Vec w)const{
        w=local(w,rotated);const double z=std::clamp(w.z,0.,1.);const unsigned i=std::min(nm-1u,unsigned(nm*std::sqrt(z)));const double t=(z-mu(i))/(mu(i+1u)-mu(i));
        const double p=aniso>0.?2.*np*std::atan2(std::abs(w.y),std::abs(w.x))/pi:0.;const unsigned j=std::min(np-1u,unsigned(p));const double f=p-j;
        const auto row=[&](unsigned k){const auto& a=rows[k*(np+1u)+j];const auto& b=rows[k*(np+1u)+j+1u];return Moments{a.e+(b.e-a.e)*f,a.q+(b.q-a.q)*f,{}};};
        const auto a=row(i),b=row(i+1u);return {a.e+(b.e-a.e)*t,a.q+(b.q-a.q)*t,{}};
    }
};
inline double factor(Vec v,Vec l,Vec h,Width a){return ndf(h,a)/(std::max(1.e-7,4.*v.z*l.z)*(1.+lambda(v,a)+lambda(l,a)));}
inline double pdf(Vec v,Vec h,Width a){return ndf(h,a)/(4.*v.z*(1.+lambda(v,a)));}
inline double ms(double ev,double el,double ea,double fa){return ea<1.?fa*fa*ea/(1.-fa+fa*ea)*(1.-ev)*(1.-el)/(pi*(1.-ea)):0.;}
inline double dielectric(double f0,double vh){return f0>0.?f0+(1.-f0)*std::pow(1.-vh,5.):0.;}
inline double response(double f0,Moments m,double ea){const double fa=f0+(1.-f0)/21.;return f0>0.?f0*m.e+(1.-f0)*m.q+fa*fa*ea/(1.-fa+fa*ea)*(1.-m.e):0.;}
struct Material{rw_final_ggx_ms_qa::GeneralSurface base;double aniso=0.,coatAniso=0.;bool rotated=false,coatRotated=false;double fuzz=0.,fuzzRough=.5;std::array<float,3> fuzzColor{1.f,1.f,1.f};};
inline std::array<double,3> reference(double mu,const Material& m){
    const auto& s=m.base;const Vec v=direction(mu,std::atan2(-6.,4.));
    const Grid base(s.alpha,m.aniso,m.rotated);const auto ev=reference_moments(s.alpha,m.aniso,local(v,m.rotated),256u,s.base,s.specTint,s.weight);
    const double dv=response(s.f0,ev,base.ea),da=response(s.f0,{base.ea,base.qa,{}},base.ea);
    std::array<double,3> fa{},out{};for(unsigned c=0;c<3;++c)fa[c]=rw_final_ggx_ms_qa::f82_average(s.base[c],s.specTint[c],s.weight);
    if(s.coat==0.&&s.diffuseRoughness==0.&&m.fuzz==0.){
        for(unsigned c=0;c<3;++c){const double metal=ev.metal[c]+fa[c]*fa[c]*base.ea/(1.-fa[c]+fa[c]*base.ea)*(1.-ev.e);out[c]=(1.-s.metal)*(dv*s.specTint[c]+(1.-dv)*s.base[c])+s.metal*metal;}return out;
    }
    // Independent mixture quadrature for coated substrates; explicit
    // base/coat/cosine proposal masses, independent double-precision NDF/PDF.
    const Grid top(s.coatAlpha,m.coatAniso,m.coatRotated);const double cf0=std::pow((s.coatIor-1.)/(s.coatIor+1.),2.);
    const auto cv=reference_moments(s.coatAlpha,m.coatAniso,local(v,m.coatRotated),256u);const double rv=response(cf0,cv,top.ea);
    const auto ba=axes(s.alpha,m.aniso),ca=axes(s.coatAlpha,m.coatAniso);const Visible vb(local(v,m.rotated),ba),vc(local(v,m.coatRotated),ca);
    const double f0=(1.-s.metal)*s.f0+s.metal*s.weight*(.2126*s.base[0]+.7152*s.base[1]+.0722*s.base[2]);
    const double ps=std::clamp(.24+.62*f0,.1,.9),pc=s.coat*.25;
    const std::array<double,3> probs{(1.-pc)*(1.-ps),(1.-pc)*ps,pc};
    const rw_final_fuzz_qa::Grid fuzz(m.fuzzRough,m.fuzz>0.);
    const double fuzzV=m.fuzz>0.?fuzz.upper(v.z):0.;
    constexpr unsigned n=160u;
    for(unsigned branch=0;branch<3;++branch)if(probs[branch]>0.)for(unsigned i=0;i<n;++i)for(unsigned j=0;j<n;++j){const double u=(i+.5)/n,phi=2.*pi*(j+.5)/n;
        const Vec l=branch==0u?direction(std::sqrt(1.-u),phi):branch==1u?world(vb.light(u,phi),m.rotated):world(vc.light(u,phi),m.coatRotated);
        if(l.z<=1.e-5)continue;
        const Vec h=unit(add(v,l));const double vh=dot(v,h);
        const auto el=base.at(l),cl=top.at(l);const double dl=response(s.f0,el,base.ea),rl=response(cf0,cl,top.ea);
        const double bf=factor(local(v,m.rotated),local(l,m.rotated),local(h,m.rotated),ba),cf=factor(local(v,m.coatRotated),local(l,m.coatRotated),local(h,m.coatRotated),ca);
        const double p=probs[0]*l.z/pi+probs[1]*pdf(local(v,m.rotated),local(h,m.rotated),ba)+probs[2]*pdf(local(v,m.coatRotated),local(h,m.coatRotated),ca);
        const double df=dielectric(s.f0,vh)*bf+(s.f0>0.?ms(ev.e,el.e,base.ea,s.f0+(1.-s.f0)/21.):0.);
        const double coat=dielectric(cf0,vh)*cf+(cf0>0.?ms(cv.e,cl.e,top.ea,cf0+(1.-cf0)/21.):0.);
        const double transv=std::sqrt(1.-(1.-v.z*v.z)/(s.coatIor*s.coatIor)),transl=std::sqrt(1.-(1.-l.z*l.z)/(s.coatIor*s.coatIor));
        const double ft=m.fuzz>0.?(1.-m.fuzz*fuzzV)*(1.-m.fuzz*fuzz.upper(l.z)):1.;
        const double fs=m.fuzz>0.?m.fuzz*rw_final_fuzz_qa::brdf(fuzz.r,fuzz.s,v.z,l.z,h.z):0.;
        for(unsigned c=0;c<3;++c){const double d=(1.-s.metal)*(df*s.specTint[c]+s.base[c]*(1.-dv)*(1.-dl)/(pi*(1.-da)));
            const double metal=s.metal*(s.weight*rw_final_ggx_ms_qa::f82(vh,s.base[c],s.specTint[c])*bf+ms(ev.e,el.e,base.ea,fa[c]));
            const double t=std::pow(double(s.coatColor[c]),.5*(1./transv+1./transl))*(1.-rv)*(1.-rl);
            double gain=1.;
            if(s.f0==0.&&s.metal==0.&&s.diffuseRoughness==0.&&cf0>0.){
                const double rt=std::pow(double(s.coatColor[c]),1./std::sqrt(1.-1./(s.coatIor*s.coatIor)));
                const double rate=s.base[c]*response(cf0,{top.ea,top.qa,{}},top.ea)*rt;
                double term=1.;for(unsigned k=0;k<64;++k){term*=rate;gain+=term;}
            }
            out[c]+=(((d+metal)*(1.-s.coat+s.coat*t*gain)+s.coat*coat)*ft+fs*m.fuzzColor[c])*l.z*probs[branch]/(p*n*n);
        }
    }return out;
}
}
