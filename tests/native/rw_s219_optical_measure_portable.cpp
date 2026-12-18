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
#define pow rwPortablePow
#define inout
#include "../../engine/rw_kernel_gpu/backends/shared/rw_opaque_lobes.hlsli"
#undef inout
#undef pow
namespace {
constexpr double pi=3.14159265358979323846;
unsigned checks=0;
void near(double actual,double expected,double rel=3.e-4,double ab=2.e-7){
    ++checks;if(!std::isfinite(actual)||std::abs(actual-expected)>ab+rel*std::abs(expected)){
        std::fprintf(stderr,"closure check %u: actual %.12g expected %.12g\n",checks,actual,expected);std::abort();}
}
void near3(float3 a,float3 b,double rel=3.e-4,double ab=2.e-7){near(a.x,b.x,rel,ab);near(a.y,b.y,rel,ab);near(a.z,b.z,rel,ab);}
double sat(double x){return std::clamp(x,0.,1.);}
}
int main(){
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
