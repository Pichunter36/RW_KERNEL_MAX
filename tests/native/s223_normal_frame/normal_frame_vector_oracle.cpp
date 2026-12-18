// The production HLSL expressions are included via a mechanically translated
// excerpt. This host test is NOT a DXC or GPU execution test.
#include <cmath>
#include <cstdint>
#include <cstdlib>
#include <iostream>
#include <limits>
#include <random>
#include <algorithm>
#include "rw_material_normal_frame.hlsli"
using float2=float __attribute__((ext_vector_type(2)));
using float3=float __attribute__((ext_vector_type(3)));
using int2=int __attribute__((ext_vector_type(2)));
using int3=int __attribute__((ext_vector_type(3)));
struct float3x3 {float3 r[3]; const float3& operator[](int i)const{return r[i];}};
inline float2 v2(float x,float y){return {x,y};}
inline float3 v3(float x,float y,float z){return {x,y,z};}
inline float dot(float2 a,float2 b){return a.x*b.x+a.y*b.y;}
inline float dot(float3 a,float3 b){return a.x*b.x+a.y*b.y+a.z*b.z;}
inline float3 cross(float3 a,float3 b){return {a.y*b.z-a.z*b.y,a.z*b.x-a.x*b.z,a.x*b.y-a.y*b.x};}
inline float length(float3 a){return std::sqrt(dot(a,a));}
inline float3 normalize(float3 a){return a/length(a);}
inline float rsqrt(float x){return 1/std::sqrt(x);}
inline float saturate(float x){return std::clamp(x,0.f,1.f);}
inline bool isfinite(float x){return std::isfinite(x);}
inline int3 isfinite(float3 a){return {std::isfinite(a.x),std::isfinite(a.y),std::isfinite(a.z)};}
inline bool all(int3 a){return a.x&&a.y&&a.z;}
inline float abs(float x){return std::fabs(x);}
inline float2 frac(float2 a){return {a.x-std::floor(a.x),a.y-std::floor(a.y)};}
inline float2 step(float x,float2 a){return {float(a.x>=x),float(a.y>=x)};}
inline float3 mul(float3x3 m,float3 v){return {dot(m[0],v),dot(m[1],v),dot(m[2],v)};}
#define float2(...) v2(__VA_ARGS__)
#define float3(...) v3(__VA_ARGS__)
#include "normal_frame_vector_excerpt.inc"
#undef float2
#undef float3
// Independent FP64 reference, no calls to the candidate vector functions.
struct D {double x,y,z;};
D d(float3 a){return {a.x,a.y,a.z};}
D operator+(D a,D b){return {a.x+b.x,a.y+b.y,a.z+b.z};}
D operator-(D a,D b){return {a.x-b.x,a.y-b.y,a.z-b.z};}
D operator*(D a,double s){return {a.x*s,a.y*s,a.z*s};}
double dd(D a,D b){return a.x*b.x+a.y*b.y+a.z*b.z;}
D dc(D a,D b){return {a.y*b.z-a.z*b.y,a.z*b.x-a.x*b.z,a.x*b.y-a.y*b.x};}
D dn(D a){return a*(1/std::sqrt(dd(a,a)));}
D dm(float3x3 m,D a){return {dd(d(m[0]),a),dd(d(m[1]),a),dd(d(m[2]),a)};}
struct Frame {D n,t,b;};
Frame reference(D n,D t,D b){t=dn(t-n*dd(n,t));D q=dc(n,t);return {n,t,q*(dd(q,b)<0?-1:1)};}
D evaluate(Frame f,D m){return dn(f.t*m.x+f.b*m.y+f.n*m.z);}
unsigned checks=0;double worst=0;
void require(bool v,const char* label){++checks;if(!v){std::cerr<<"FAIL "<<label<<" check="<<checks<<'\n';std::exit(1);}}
void equal(float3 a,D b,const char* label){auto e=std::max({std::abs(a.x-b.x),std::abs(a.y-b.y),std::abs(a.z-b.z)});worst=std::max(worst,e);require(all(isfinite(a))&&std::isfinite(e)&&e<=3e-5,label);}
void equal2(float2 a,double x,double y,const char* label){auto e=std::max(std::abs(a.x-x),std::abs(a.y-y));require(std::isfinite(a.x)&&std::isfinite(a.y)&&std::isfinite(e)&&e<3e-4,label);}
int main(){
 std::mt19937 gen(223);std::uniform_real_distribution<float> u(-1,1);const float3 n={0,0,1};
 for(int i=0;i<4096;i++){
  const float angle=u(gen)*3.14159265f,c=std::cos(angle),s=std::sin(angle);
  const float sign=i&1?-1.f:1.f,sx=.25f+3.f*std::abs(u(gen)),sy=.25f+3.f*std::abs(u(gen));
  const float3 t={c*sx,s*sx,.15f*u(gen)},b={-s*sy*sign,c*sy*sign,.15f*u(gen)};
  const float3 m=normalize(v3(u(gen)*.5f,u(gen)*.5f,.5f+std::abs(u(gen))));
  RW_MaterialContextFrame actual;require(rwMaterialWorldFrame(n,t,b,actual),"valid world frame");
  const auto ref=reference(d(n),d(t),d(b));equal(actual.normal,ref.n,"normal");equal(actual.tangent,ref.t,"tangent");equal(actual.bitangent,ref.b,"signed bitangent");
  equal(rwMaterialApplyNormal(n,t,b,m),evaluate(ref,d(m)),"world mapped normal");
  const float rotation=u(gen)*3.14159265f,cr=std::cos(rotation),sr=std::sin(rotation);
  equal(rwMaterialApplyMappedNormal(n,t,b,m,cr,sr),evaluate(reference(d(n),d(t)*cr-d(b)*sr,d(t)*sr+d(b)*cr),d(m)),"UV rotated raw derivatives");
  // Authored local tangent is deliberately nonorthogonal to N. Forward world
  // transform has independent scales, arbitrary in-plane rotation and mirror.
  const float3 lt={c,s,.2f*u(gen)};
  const float3x3 mat{{v3(cr*sx,-sr*sy*sign,0),v3(sr*sx,cr*sy*sign,0),v3(0,0,.7f)}};
  const D t0=dn(d(lt)-d(n)*dd(d(n),d(lt))),b0=dc(d(n),t0)*sign;
  const auto ar=reference(d(n),dm(mat,t0),dm(mat,b0));const D mr{cr*m.x+sr*m.y,-sr*m.x+cr*m.y,m.z};
  equal(rwMaterialApplyAuthoredNormal(n,n,lt,sign,mat,m,cr,sr),evaluate(ar,mr),"authored tangent / inverse UV rotation / nonuniform mirror");
  const float2 uv={u(gen)*2,u(gen)*2};RW_MaterialMapV8 map{};map.repeatMM=100.f;map.repeatVMM=i&2?100.f:75.f;map.cosRotation=cr;map.sinRotation=sr;
  const double rx=(double(cr)*uv.x-double(sr)*uv.y)*1000.0/map.repeatMM,ry=(double(sr)*uv.x+double(cr)*uv.y)*1000.0/map.repeatVMM;
  equal2(rwMaterialRepeatUV(uv,map),rx,ry,"independent repeat and rotation");
  const float2 sample={float(i%11)-5.25f,float(i%13)-6.75f};
  const auto fold=[](double x){return std::fmod(std::fabs(std::floor(x)),2.0)==1.0?-1.0:1.0;};
  equal2(rwMaterialAddressNormalSign(sample,2),fold(sample.x),fold(sample.y),"negative mirrored tiles");
  equal2(rwMaterialAddressNormalSign(sample,0),1,1,"repeat no fold");
 }
 const float3 t={1,0,0},b={0,1,0},zero={0,0,0},neutral={0,0,1};const auto nan=std::numeric_limits<float>::quiet_NaN(),inf=std::numeric_limits<float>::infinity();
 equal(rwMaterialApplyNormal(n,t,b,neutral),d(n),"neutral");equal(rwMaterialApplyNormal(n,zero,b,neutral),d(n),"finite degenerate neutral");
 equal(rwMaterialApplyNormal(n,zero,b,v3(.4f,.3f,.5f)),d(n),"finite degenerate fallback");equal(rwMaterialApplyNormal(n,t,b,v3(0,0,-1)),d(n),"finite below tangent hemisphere");
 for(float x:{nan,inf,-inf}){
  equal(rwMaterialApplyNormal(n,v3(x,0,0),b,neutral),d(zero),"invalid tangent not fallback");equal(rwMaterialApplyNormal(n,t,b,v3(0,x,1)),d(zero),"invalid normal map not fallback");equal(rwMaterialApplyNormal(v3(0,x,1),t,b,neutral),d(zero),"invalid normal not fallback");
 }
 const float3x3 identity{{v3(1,0,0),v3(0,1,0),v3(0,0,1)}};
 equal(rwMaterialApplyAuthoredNormal(n,n,t,0,identity,neutral,1,0),d(zero),"invalid authored sign");
 equal(rwMaterialApplyAuthoredNormal(n,n,n,1,identity,v3(.2f,.2f,1),1,0),d(n),"finite degenerate authored tangent");
 equal(rwMaterialApplyAuthoredNormal(n,n,t,1,float3x3{{v3(nan,0,0),v3(0,1,0),v3(0,0,1)}},neutral,1,0),d(zero),"invalid transform");
 std::cout<<"[PASS] S223 actual normal-frame HLSL expression oracle: "<<checks<<" checks, max vector delta="<<worst<<"; host vector translation, not DXC/GPU\n";
}
