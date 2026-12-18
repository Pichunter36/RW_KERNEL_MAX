// Test-only minimal vector adapter for the ACTUAL shared HLSL closure code.
// This does not compile DXIL, execute GPU intrinsics, or model a D3D binding.
// Swizzle members are read-only snapshots, sufficient for these headers (no
// component writes in the evaluated functions). The inout validator is not
// exercised; test inputs are constructed as already validated hit properties.
#include <algorithm>
#include <array>
#include <cassert>
#include <cmath>
#include <cstdio>
#include <cstdlib>
#include <limits>
using std::abs;using std::sqrt;using std::sin;using std::cos;using std::isfinite;using std::min;using std::max;
struct float2 {float x,y;float2(float q=0):x(q),y(q){} float2(float a,float b):x(a),y(b){}};
struct float3 {float x,y,z;float2 xy;float3(float q=0):x(q),y(q),z(q),xy(q){} float3(float a,float b,float c):x(a),y(b),z(c),xy(a,b){} float3(float2 a,float b):float3(a.x,a.y,b){} };
struct float4 {float x,y,z,w;float3 rgb;float4(float q=0):x(q),y(q),z(q),w(q),rgb(q){} float4(float a,float b,float c,float d):x(a),y(b),z(c),w(d),rgb(a,b,c){}};
#define RW_VEC_OP(op) inline float2 operator op(float2 a,float2 b){return {a.x op b.x,a.y op b.y};} inline float3 operator op(float3 a,float3 b){return {a.x op b.x,a.y op b.y,a.z op b.z};}
RW_VEC_OP(+) RW_VEC_OP(-) RW_VEC_OP(*) RW_VEC_OP(/)
#undef RW_VEC_OP
inline float3 operator-(float3 a){return {-a.x,-a.y,-a.z};}
inline float3& operator*=(float3& a,float3 b){a=a*b;return a;}
using bool3=std::array<bool,3>;using bool4=std::array<bool,4>;
#define RW_COMPARE(op) inline bool3 operator op(float3 a,float3 b){return {a.x op b.x,a.y op b.y,a.z op b.z};}
RW_COMPARE(==) RW_COMPARE(<) RW_COMPARE(>) RW_COMPARE(<=) RW_COMPARE(>=)
#undef RW_COMPARE
template<std::size_t N> bool all(std::array<bool,N> b){return std::all_of(b.begin(),b.end(),[](bool q){return q;});}
template<std::size_t N> bool any(std::array<bool,N> b){return std::any_of(b.begin(),b.end(),[](bool q){return q;});}
inline bool3 isfinite(float3 a){return {isfinite(a.x),isfinite(a.y),isfinite(a.z)};}
inline bool4 isfinite(float4 a){return {isfinite(a.x),isfinite(a.y),isfinite(a.z),isfinite(a.w)};}
inline float dot(float2 a,float2 b){return a.x*b.x+a.y*b.y;}
inline float dot(float3 a,float3 b){return a.x*b.x+a.y*b.y+a.z*b.z;}
inline float3 cross(float3 a,float3 b){return {a.y*b.z-a.z*b.y,a.z*b.x-a.x*b.z,a.x*b.y-a.y*b.x};}
inline float rsqrt(float x){return 1.0f/sqrt(x);} inline float rcp(float x){return 1.0f/x;}
inline float3 normalize(float3 a){return a*rsqrt(dot(a,a));}
inline float3 reflect(float3 i,float3 n){return i-2.0f*dot(n,i)*n;}
inline float clamp(float x,float a,float b){return std::clamp(x,a,b);}
inline float saturate(float x){return clamp(x,0,1);}
inline float3 saturate(float3 x){return {saturate(x.x),saturate(x.y),saturate(x.z)};}
inline float2 max(float2 a,float2 b){return {max(a.x,b.x),max(a.y,b.y)};}
inline float3 max(float3 a,float3 b){return {max(a.x,b.x),max(a.y,b.y),max(a.z,b.z)};}
inline float lerp(float a,float b,float t){return a+(b-a)*t;}
inline float3 lerp(float3 a,float3 b,float t){return a+(b-a)*t;}
// Test-only adapter names; never redeclare a CRT scalar overload (MSVC C2382).
inline float rwPortablePow(float a,float b){return std::pow(a,b);}
inline float3 rwPortablePow(float3 a,float b){return {rwPortablePow(a.x,b),rwPortablePow(a.y,b),rwPortablePow(a.z,b)};}
// The full portable gate supplies a temporary adaptation of the current HLSL
// (only HLSL control-flow hints and inout syntax are translated). Preinclude
// the shared scalar Fuzz core before the HLSL vector pow adapter is active.
#include "../../engine/rw_kernel_gpu/backends/shared/rw_fuzz_core.hlsli"
#define pow rwPortablePow
#define inout
#include "rw_opaque_lobes_portable.generated.h"
#undef inout
#undef pow
// CPU fixture only: never included in the ray library.
struct RW_TestOpaqueInput {float3 n,v,base;float metal,roughness,coat;RW_OpaqueCoat coatParams;RW_OpaqueBaseSpec baseSpec;float pSpec,pCoat;};
struct RW_TestResponse : RW_OpaqueLobes {float fullPdf,dedicatedPdf;};
RW_TestOpaqueInput prepareFixture(float3 n,float3 v,float3 base,float metal,float roughness,float coat,RW_OpaqueCoat cp,RW_OpaqueBaseSpec bs){return {n,v,base,metal,roughness,saturate(coat),cp,bs,rwOpaqueSpecProbability(rwBaseF0(base,metal,bs)),rwOpaqueCoatProbability(coat)};}
RW_TestResponse evalFixture(RW_TestOpaqueInput c,float3 l){RW_TestResponse r{};static_cast<RW_OpaqueLobes&>(r)=rwOpaqueEvaluate(c.n,c.v,l,c.base,c.metal,c.roughness,c.coat,c.coatParams,c.baseSpec);r.fullPdf=rwOpaqueMixturePdf(r.pdfDiffuse,r.pdfBase,r.pdfCoat,c.pSpec,c.pCoat);r.dedicatedPdf=rwOpaqueDedicatedPdf(c.n,c.v,l,c.roughness,c.coat,c.coatParams,c.baseSpec,c.pCoat);return r;}
float3 sampleFixture(RW_TestOpaqueInput c,float choice,float2 u,bool dedicated){const int lobe=rwOpaqueSelectLobe(choice,c.pSpec,c.pCoat,dedicated);return lobe==2?rwOpaqueSpecularDirection(c.n,c.v,rwCoatAlpha(c.coatParams),c.coatParams.anisotropy,c.coatParams.tangent,u):lobe==1?rwOpaqueSpecularDirection(c.n,c.v,rwOpaqueAlpha(c.roughness),c.baseSpec.anisotropy,c.baseSpec.tangent,u):rwOpaqueCosineDirection(c.n,u);}
float3 directFixture(RW_TestOpaqueInput c,float3 l,float3 intensity){const auto r=evalFixture(c,l);return (r.diffuse+r.specular)*intensity*max(0.f,dot(c.n,l));}
namespace {
constexpr double pi=3.14159265358979323846;
unsigned checks=0;
void near(double actual,double expected,double rel=3.e-4,double ab=2.e-7){
    ++checks;if(!std::isfinite(actual)||std::abs(actual-expected)>ab+rel*std::abs(expected)){
        std::fprintf(stderr,"closure check %u: actual %.12g expected %.12g\n",checks,actual,expected);std::abort();}
}
void near3(float3 a,float3 b,double rel=3.e-4,double ab=2.e-7){near(a.x,b.x,rel,ab);near(a.y,b.y,rel,ab);near(a.z,b.z,rel,ab);}
struct V {double x,y,z;};
V d(float3 a){return {a.x,a.y,a.z};}
V plus(V a,V b){return {a.x+b.x,a.y+b.y,a.z+b.z};}
V scale(V a,double s){return {a.x*s,a.y*s,a.z*s};}
double dd(V a,V b){return a.x*b.x+a.y*b.y+a.z*b.z;}
V dc(V a,V b){return {a.y*b.z-a.z*b.y,a.z*b.x-a.x*b.z,a.x*b.y-a.y*b.x};}
V unit(V a){return scale(a,1/std::sqrt(dd(a,a)));}
float3 f(V a){return {static_cast<float>(a.x),static_cast<float>(a.y),static_cast<float>(a.z)};}
// Independent FP64 distribution evaluated on the *actual* emitted direction.
struct RefMicro {double factor,pdf;};
RefMicro micro(V n,V t,V v,V l,double alpha,double anisotropy){
    if(dd(n,v)<=1.e-5||dd(n,l)<=1.e-5)return {0,0};
    V h=unit(plus(v,l));V b=dc(n,t);const double q=1-anisotropy;
    const double ax=anisotropy>0?std::max(.0016,alpha*std::sqrt(2/(1+q*q))):alpha;
    const double ay=anisotropy>0?std::max(.0016,q*ax):alpha;
    auto local=[&](V w){return V{dd(w,t),dd(w,b),dd(w,n)};};
    const V H=local(h);const double k=(H.x/ax)*(H.x/ax)+(H.y/ay)*(H.y/ay)+H.z*H.z;
    const double D=1/(pi*ax*ay*k*k);
    auto lambda=[&](V w){const V W=local(w);return .5*(std::sqrt(1+(ax*ax*W.x*W.x+ay*ay*W.y*W.y)/(W.z*W.z))-1);};
    const double nv=dd(n,v),nl=dd(n,l),lv=lambda(v),ll=lambda(l);
    return {D/((1+lv+ll)*std::max(1.e-7,4*nv*nl)),D/((1+lv)*4*nv)};
}
double mix(double a,double b,double t){return a+(b-a)*t;}
double sat(double x){return std::clamp(x,0.,1.);}
double fres(double mu,double f0){return f0<=0?0:f0+(1-f0)*std::pow(1-sat(mu),5);}
double channel(float3 v,int i){return i==0?v.x:i==1?v.y:v.z;}
void reference(const RW_TestOpaqueInput& c,float3 light,const RW_TestResponse& r){
    const V n=unit(d(c.n)),v=unit(d(c.v)),l=unit(d(light));
    const double nv=dd(n,v),nl=dd(n,l);
    if(nv<=1.e-5||nl<=1.e-5){near(r.fullPdf,0);near(r.dedicatedPdf,0);near3(r.diffuse,0);near3(r.specular,0);return;}
    const V h=unit(plus(v,l));const double vh=dd(v,h);
    const double a=std::max(.0016,static_cast<double>(c.roughness)*c.roughness),ca=static_cast<double>(c.coatParams.roughness)*c.coatParams.roughness;
    const V bt=c.baseSpec.anisotropy>0?unit(d(c.baseSpec.tangent)):unit(dc(V{0,1,0},n));
    const V ct=c.coatParams.anisotropy>0?unit(d(c.coatParams.tangent)):unit(dc(V{0,1,0},n));
    const RefMicro base=micro(n,bt,v,l,a,c.baseSpec.anisotropy),top=c.coat>0?micro(n,ct,v,l,ca,c.coatParams.anisotropy):RefMicro{0,0};
    const double rough=c.baseSpec.diffuseRoughness,ss=rough*rough;
    const double diffFactor=1-.5*ss/(ss+.33)+.45*ss/(ss+.09)*std::max(0.,dd(plus(v,scale(n,-nv)),plus(l,scale(n,-nl))))/std::max(1.e-5,std::max(nv,nl));
    const double dielectric=c.baseSpec.dielectricF0,weight=c.baseSpec.weight,metal=c.metal,coat=c.coat;
    const double pCoat=coat*.25;
    std::array<double,3> f0{};
    for(int i=0;i<3;++i){
        const double al=channel(c.base,i),tint=channel(c.baseSpec.color,i),col=channel(c.coatParams.color,i);
        f0[static_cast<std::size_t>(i)]=mix(dielectric*tint,weight*al,metal);
        const double schlick=al+(1-al)*std::pow(1-vh,5);
        const double edge=1./7.,edgeSchlick=al+(1-al)*std::pow(1-edge,5);
        const double shape=vh*std::pow(1-vh,6)/(edge*std::pow(1-edge,6));
        const bool neutral=weight==1&&all(c.baseSpec.color==1)&&c.baseSpec.dielectricF0==.04f&&rough==0;
        const double F=neutral?f0[static_cast<std::size_t>(i)]+(1-f0[static_cast<std::size_t>(i)])*std::pow(1-vh,5):mix(fres(vh,dielectric)*tint,weight*sat(schlick-shape*(1-tint)*edgeSchlick),metal);
        const double untintedF=neutral?F:mix(fres(vh,dielectric),weight*schlick,metal);
        double atten=1;
        if(coat>0){
            const double cf=c.coatParams.f0,ior=c.coatParams.ior;
            const auto refr=[&](double mu){return std::sqrt(std::max(1.e-8,1-(1-mu*mu)/(ior*ior)));};
            const double trans=mix(1,std::pow(col,.5*(1/refr(nv)+1/refr(nl))),coat);
            double dark=1;
            if(c.coatParams.darkening>0&&ior>1){
                const double ff=f0[static_cast<std::size_t>(i)],eb=sat(al*(1-metal)*(1-ff)+ff);
                const double rb=mix(mix(1,c.roughness,dielectric),c.roughness,metal),fm=cf<=0?0:cf+(1-cf)/21;
                const double kr=1-(1-fm)/(ior*ior),k=sat(mix(cf,kr,rb));
                dark=mix(1,sat((1-k)/std::max(1.e-6,1-eb*k)),coat*c.coatParams.darkening);
            }
            atten=(1-coat*fres(nv,cf))*(1-coat*fres(nl,cf))*trans*dark;
        }
        near(channel(r.diffuse,i),(1-metal)*(1-untintedF)*al/pi*diffFactor*atten,1.e-3);
        near(channel(r.specular,i),F*base.factor*atten+coat*fres(vh,c.coatParams.f0)*top.factor,1.e-3);
    }
    const double ps=std::clamp(.24+.62*(f0[0]*.2126+f0[1]*.7152+f0[2]*.0722),.10,.90);
    near(c.pSpec,ps);near(c.pCoat,pCoat);
    near(r.pdfDiffuse,nl/pi);near(r.pdfBase,base.pdf,1.e-3);near(r.pdfCoat,top.pdf,1.e-3);
    near(r.fullPdf,mix(mix(nl/pi,base.pdf,ps),top.pdf,pCoat),1.e-3);
    near(r.dedicatedPdf,mix(base.pdf,top.pdf,pCoat),1.e-3);
}
// Deterministic low-discrepancy quadrature and MC, both actual closure calls.
double radical(unsigned n,unsigned b){double x=0,inv=1./b;while(n){x+=(n%b)*inv;n/=b;inv/=b;}return x;}
}
int main(){
    const float3 n(0,0,1);unsigned contexts=0;double worstMix=0,worstDedicated=0;
    for(float metal:{0.f,.45f,1.f})for(float coat:{0.f,.65f,1.f})for(float a:{0.f,.8f})for(float angle:{0.f,.8f}){
        RW_OpaqueBaseSpec bs=rwLegacyBaseSpec();bs.canonical=true;bs.dielectricF0=.072f;bs.color={.72f,.91f,.38f};bs.weight=.77f;bs.diffuseRoughness=.36f;bs.anisotropy=a;bs.tangent={1,0,0};
        RW_OpaqueCoat cp=rwLegacyCoat();cp.roughness=.63f;cp.ior=1.7f;cp.f0=std::pow((cp.ior-1)/(cp.ior+1),2.f);cp.color={.63f,.84f,1};cp.darkening=.55f;cp.anisotropy=a*.65f;cp.tangent={0,1,0};
        const auto c=prepareFixture(n,normalize(float3(sin(angle),0,cos(angle))),float3(.22f,.62f,.9f),metal,.56f,coat,cp,bs);++contexts;
        for(unsigned j=1;j<=256;++j){const double z=radical(j,2),phi=2*pi*radical(j,3),rad=std::sqrt(1-z*z);const float3 l=f({rad*std::cos(phi),rad*std::sin(phi),z});
            auto r=evalFixture(c,l);reference(c,l,r);
            auto reverse=prepareFixture(n,l,c.base,metal,c.roughness,coat,cp,bs);auto rev=evalFixture(reverse,c.v);
            near3(r.diffuse,rev.diffuse,1.e-3);near3(r.specular,rev.specular,1.e-3);
        }
        // Sample full/dedicated with unchanged unconditional selection, including
        // sub-horizon directions as zero. Compare mass and RGB energy against
        // independent uniform solid-angle quadrature (not a white-furnace pass).
        constexpr unsigned N=32768;double mass=0,dsMass=0,accepted=0,dsAccepted=0;
        double e=0,dsE=0,mc=0,dsMc=0;
        for(unsigned j=1;j<=N;++j){
            const double z=radical(j,2),phi=2*pi*radical(j,3),rad=std::sqrt(1-z*z);
            const auto r=evalFixture(c,f({rad*std::cos(phi),rad*std::sin(phi),z}));
            mass+=r.fullPdf*2*pi;dsMass+=r.dedicatedPdf*2*pi;e+=(r.diffuse.x+r.specular.x)*z*2*pi;dsE+=r.specular.x*z*2*pi;
            const float choice=static_cast<float>(radical(j,5));const float2 u(static_cast<float>(radical(j,7)),static_cast<float>(radical(j,11)));
            const float3 l=sampleFixture(c,choice,u,false),sl=sampleFixture(c,choice,u,true);
            const auto mr=evalFixture(c,l),sr=evalFixture(c,sl);
            if(mr.fullPdf>0){++accepted;mc+=(mr.diffuse.x+mr.specular.x)*l.z/mr.fullPdf;}
            if(sr.dedicatedPdf>0){++dsAccepted;dsMc+=sr.specular.x*sl.z/sr.dedicatedPdf;}
        }
        near(accepted/N,mass/N,0,.012);near(dsAccepted/N,dsMass/N,0,.012);
        near(mc/N,e/N,0,.008);near(dsMc/N,dsE/N,0,.008);
        worstMix=std::max(worstMix,std::abs(mc-e)/N);worstDedicated=std::max(worstDedicated,std::abs(dsMc-dsE)/N);
        const auto reject=evalFixture(c,float3(0,0,-1));near(reject.fullPdf,0);near(reject.dedicatedPdf,0);near3(reject.diffuse,0);near3(reject.specular,0);
    }
    // Neutral no coat, zero specular and matched-IOR transparent coat retain
    // exact legal zero lobes, not fabricated energy. Proposal may still be nonzero.
    RW_OpaqueBaseSpec bs=rwLegacyBaseSpec();bs.canonical=true;bs.dielectricF0=0;bs.weight=0;
    RW_OpaqueCoat cp=rwLegacyCoat();cp.roughness=.04f;cp.ior=1;cp.f0=0;
    auto c=prepareFixture(n,n,float3(.5f),0,.04f,1,cp,bs);auto r=evalFixture(c,n);
    near3(r.diffuse,float3(.5f/static_cast<float>(pi)));near3(r.specular,0);near(r.pdfBase,1/(4*pi*.0016*.0016),.001);near(r.pdfCoat,r.pdfBase,.001);
    std::printf("[PASS] S220 actual shared opaque Eval/Sample/PDF: %u contexts, %u comparisons, worst full estimator %.8f dedicated %.8f\n",contexts,checks,worstMix,worstDedicated);
    const unsigned proposalBefore=checks;
    for(float ps:{.1f,.24f,.5f,.9f})for(float pc:{0.f,.125f,.25f})for(bool dedicated:{false,true}){
        const float threshold=rwOpaqueSpecThreshold(ps,pc);
        for(float u:{0.f,std::nextafter(pc,0.f),pc,std::nextafter(pc,1.f),std::nextafter(threshold,0.f),threshold,std::nextafter(threshold,1.f),std::nextafter(1.f,0.f)}){
            const int expected=u<pc?2:((dedicated||u<threshold)?1:0);
            near(rwOpaqueSelectLobe(u,ps,pc,dedicated),expected,0,0);
        }
        unsigned counts[3]{};constexpr unsigned N=65536;
        for(unsigned j=0;j<N;++j)++counts[rwOpaqueSelectLobe((float(j)+.5f)/N,ps,pc,dedicated)];
        near(double(counts[2])/N,pc,0,1./N);near(double(counts[1])/N,(1-pc)*(dedicated?1.:ps),0,1./N);near(double(counts[0])/N,(1-pc)*(dedicated?0.:1-ps),0,1./N);
    }
    std::printf("[PASS] S220 exact threshold and proposal masses: %u checks\n",checks-proposalBefore);
    const unsigned before=checks;
    // Compare the shared conductor response, VNDF density and reflection
    // Jacobian with independent FP64 expressions, including near smooth.
    for(float a:{.0016f,.01f,.1f,.5f,1.f})for(float nv:{.0001f,.01f,.3f,.9f,1.f})for(float nh:{.01f,.5f,.9f,.999f,1.f}){
        const double az=a,cv=nv,ch=nh;
        const float dv=rwOpaqueStableD(nh,static_cast<float>(1-ch*ch),a);
        const float lv=rwOpaqueStableLambda(nv,static_cast<float>(1-cv*cv),a);
        const double den=1-ch*ch+az*az*ch*ch,D=az*az/(pi*den*den);
        const double lambda=.5*(std::sqrt(1+az*az*(1-cv*cv)/(cv*cv))-1);
        near(rwClosureReflectionPdf(nv,dv,lv),D/(4*cv*(1+lambda)),.001);
        for(float vh:{.01f,.3f,1.f}){
            near(rwClosureVisibleNormalPdf(nv,vh,dv,lv),D*vh/(cv*(1+lambda)),.001);
            for(float mass:{0.f,1.f/8388608.f,.37f,1.f}){
                auto continuous=rwClosureEventMeasure(false,mass,rwClosureReflectionPdf(nv,dv,lv));
                near(continuous.solidAnglePdf,mass*D/(4*cv*(1+lambda)),.001);near(continuous.deltaMass,0);
                near(rwClosureEventValid(continuous)?1:0,mass>0?1:0);
                auto delta=rwClosureEventMeasure(true,mass,std::numeric_limits<float>::quiet_NaN());
                near(delta.solidAnglePdf,0);near(delta.deltaMass,mass);near(rwClosureEventValid(delta)?1:0,mass>0?1:0);
            }
        }
        for(float nl:{.001f,.1f,1.f}){
            const double cl=nl,lambdaL=.5*(std::sqrt(1+az*az*(1-cl*cl)/(cl*cl))-1);
            near(rwClosureSmithSampleWeight(lv,rwOpaqueStableLambda(nl,static_cast<float>(1-cl*cl),a)),(1+lambda)/(1+lambda+lambdaL),.001);
        }
    }
    for(float al:{0.f,.2f,.8f,1.f})for(float tint:{0.f,.3f,1.f})for(float w:{0.f,.2f,1.f})for(unsigned j=0;j<=100;++j){
        const float mu=static_cast<float>(j)/100.f;
        const double g=1-static_cast<double>(mu),edge=1./7.;
        const double shape=mu*std::pow(g,6)/(edge*std::pow(1-edge,6));
        const double ref=w*sat(al+(1-al)*std::pow(g,5)-shape*(1-tint)*(al+(1-al)*std::pow(1-edge,5)));
        near3(rwClosureConductorF82(mu,float3(al),float3(tint),w),float3(static_cast<float>(ref)),.001);
    }
    for(unsigned a:{0u,1u,65535u})for(unsigned b:{0u,1u,65535u})for(unsigned c0:{0u,1u,65535u})for(unsigned d0:{0u,1u,65535u})
        near(rwClosureBoundaryMatches(a,b,c0,d0)?1:0,a==c0&&b==d0?1:0);
    for(float bad:{-1.f,std::numeric_limits<float>::infinity(),std::numeric_limits<float>::quiet_NaN()}){
        near(rwClosureEventValid(rwClosureEventMeasure(false,1.f,bad))?1:0,0);
        near(rwClosureEventValid(rwClosureEventMeasure(true,bad,0.f))?1:0,0);
    }
    near(rwClosureEventValid(RW_ClosureEventMeasure{1.f,1.f})?1:0,0);
    for(float a:{0.f,1.f/8388608.f,.3f,1.f})for(float b:{0.f,1.f/8388608.f,.75f,1.f})for(bool delta:{false,true}){
        auto joint=rwClosureJointMeasure(rwClosureEventMeasure(delta,a,2.f),b);
        near(joint.solidAnglePdf,delta?0:2.*a*b,1.e-6,1.e-25);near(joint.deltaMass,delta?double(a)*b:0,1.e-6,1.e-25);
        near(rwClosureEventValid(joint)?1:0,a>0&&b>0?1:0);
    }
    near(rwClosureEventValid(rwClosureEventMeasure(false,2.f,1.f))?1:0,0);
    near(rwClosureEventValid(rwClosureJointMeasure(rwClosureEventMeasure(false,1.f,1.f),2.f))?1:0,0);
    std::printf("[PASS] S212 shared conductor / VNDF / typed event measures / boundary identity: %u comparisons\n",checks-before);
}
