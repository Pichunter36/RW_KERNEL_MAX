// Portable arithmetic and actual preview writer, not DXC or GPU acceptance.
#include "rw_final_preview_policy.h"
#include "rw_rt_subpixel_contract.h"
#include "../d3d12_raster/tests/rw_final_equivalence_qa.h"
#include <sstream>
#include <vector>
#include <cstdio>
#include <stdexcept>
#include <string>
#include <unordered_set>
namespace {
void check(bool ok,const char* msg){if(!ok)throw std::runtime_error(msg);}
uint32_t hash(uint32_t x){x^=x>>16u;x*=0x7feb352du;x^=x>>15u;x*=0x846ca68bu;return x^(x>>16u);}
using uint=uint32_t;
uint rwHash(uint x){return hash(x);}
#include "rw_final_path_seed.hlsli"
float random(uint32_t x){return (float(hash(x)&0x00ffffffu)+0.5f)*(1.0f/16777216.0f);}
float phase(float j,float shift){const float t=j+.5f+shift;return t-std::floor(t)-.5f;}
uint32_t u32(const std::string& s,size_t i){uint32_t v;std::memcpy(&v,s.data()+i,4);return v;}
float f32(const std::string& s,size_t i){float v;std::memcpy(&v,s.data()+i,4);return v;}
}
int main(){try{
 using namespace rw_final_preview;
 check(due(1,512,0,true)&&!due(1,512,0,false)&&!due(2,512,1999,true)&&due(2,512,2000,true)&&!due(512,512,10000,true),"PREVIEW_CADENCE");
 const auto e=extent(3840,2160);check(e.w==960&&e.h==540,"PREVIEW_BOUND");
 check(extent(640,360).w==640&&extent(640,360).h==360,"PREVIEW_NO_UPSCALE");
 // 1920 -> 960 box-reduction, padded source rows, opaque output despite M2=8.
 const uint32_t w=1920,h=2,pitch=uint32_t(w*16+256);std::vector<uint8_t> raw(pitch*h,0xa5);
 for(uint32_t y=0;y<h;++y)for(uint32_t x=0;x<w;++x){const float v[]={float(1+x%2*2),float(1+x%2*2),float(1+x%2*2),8.f};std::memcpy(raw.data()+y*pitch+x*16,v,16);}
 std::ostringstream out(std::ios::binary);check(write(out,raw.data(),pitch,w,h,4),"PREVIEW_WRITE");const auto bytes=out.str();
 check(u32(bytes,0)==magic&&u32(bytes,4)==960&&u32(bytes,8)==1&&u32(bytes,12)==4&&bytes.size()==20+960*16,"PREVIEW_HEADER");
 check(f32(bytes,16)==2.f&&f32(bytes,20)==2.f&&f32(bytes,24)==2.f&&f32(bytes,28)==1.f,"PREVIEW_BOX_AND_ALPHA");
 check(std::abs(f32(bytes,bytes.size()-4)-std::sqrt(8.0/12.0)/2.0)<1e-6,"NOISE_PROXY");
 // Actual adaptive readback with mixed actual counts and D3D padded rows.
 const uint32_t aw=2,ah=1,ap=256,pass=512;
 std::vector<uint8_t> counts(ap,0xa5),colors(ap,0xa5);
 const float frozen[]={224.f,-2.f},active[]={512.f,-1.f};
 std::memcpy(counts.data(),frozen,8);std::memcpy(counts.data()+8,active,8);
 const float c0[]={1.f,1.f,1.f,224.f*223.f*.01f},c1[]={1.f,1.f,1.f,512.f*511.f*.04f};
 std::memcpy(colors.data(),c0,16);std::memcpy(colors.data()+16,c1,16);
 SampleStats stats{};check(sample_stats(counts.data(),ap,aw,ah,pass,stats)&&stats.min==224&&stats.max==512&&stats.total==736&&stats.converged==1,"ACTUAL_COUNTS");
 std::ostringstream adaptiveOut(std::ios::binary);check(write(adaptiveOut,colors.data(),ap,aw,ah,pass,counts.data(),ap),"ADAPTIVE_PREVIEW_WRITE");
 const auto adaptiveBytes=adaptiveOut.str();check(u32(adaptiveBytes,0)==adaptive_magic&&adaptiveBytes.size()==16+32+28,"RVP2_HEADER");
 check(std::abs(f32(adaptiveBytes,48)-std::sqrt(.025))<1e-6,"ACTUAL_COUNT_NOISE");
 check(u32(adaptiveBytes,52)==224&&u32(adaptiveBytes,56)==512&&u32(adaptiveBytes,60)==1&&u32(adaptiveBytes,64)==2&&u32(adaptiveBytes,68)==736,"RVP2_TRAILER");
 float streak=0.f;for(uint32_t n=1;n<=224;++n){streak=next_streak(streak,n,false,1.,0.,true);if(n<224)check(streak!=-2.f,"PREMATURE_CONVERGENCE");}check(streak==-2.f,"STABLE_CONVERGENCE");
 streak=0.f;for(uint32_t n=1;n<=512;++n)streak=next_streak(streak,n,n==64,1.,0.,true);check(streak==-1.f,"MIXED_NEVER_CONVERGES");
 streak=0.f;for(uint32_t n=1;n<=512;++n)streak=next_streak(streak,n,false,.001,0.,true);check(streak==0.f,"DARK_NOT_FROZEN");
 streak=0.f;for(uint32_t n=1;n<=512;++n)streak=next_streak(streak,n,false,1.,n*100.,true);check(streak==0.f,"NOISY_NOT_FROZEN");
 check(next_streak(3.f,224,false,1.,0.,false)==3.f,"UNIFORM_NEVER_STOPS");
 float invalid[]={223.f,-2.f};std::memcpy(counts.data(),invalid,8);check(!sample_stats(counts.data(),ap,aw,ah,pass,stats),"INVALID_FROZEN_COUNT_REJECTED");
 // Actual FINAL guide row writer strips padding and preserves signed normal samples.
 std::vector<uint8_t> guide(512,0xa5);const float n0[]={-0.5f,0.25f,0.f,1.f},n1[]={0.f,0.f,0.f,0.f};
 std::memcpy(guide.data(),n0,16);std::memcpy(guide.data()+256,n1,16);
 std::ostringstream guideOut(std::ios::binary);check(write_guide_rows(guideOut,guide.data(),256,1,2),"GUIDE_WRITE");
 check(guideOut.str().size()==32&&f32(guideOut.str(),0)==-.5f&&f32(guideOut.str(),12)==1.f&&f32(guideOut.str(),28)==0.f,"GUIDE_PACKED_SIGNED_RGBA");
 check(!write_guide_rows(guideOut,guide.data(),8,1,2),"GUIDE_SHORT_PITCH_REJECTED");
 Moment m;for(double x:{1.,2.,3.,4.})m.add(x);check(m.n==4&&m.mean==2.5&&m.m2==5.,"WELFORD");
 // Independent CPU reference of HLSL fixed per-pixel CP rotation, Halton phase preserved.
 for(uint32_t x:{0u,1u,27u}){const auto key=hash(x*1973u^hash(11u*9277u));double sx=0,sy=0;uint32_t bins[16]{};
  for(uint32_t n=0;n<4096;++n){auto j=rw_rt_subpixel::sample(n,true);float a=phase(j[0],random(key^0x8ad1f3e5u)),b=phase(j[1],random(key^0x24c7a91bu));check(a>=-.5f&&a<.5f&&b>=-.5f&&b<.5f,"CP_DOMAIN");sx+=a;sy+=b;++bins[uint32_t((a+.5f)*4)+4*uint32_t((b+.5f)*4)];}
  check(std::abs(sx/4096)<.002&&std::abs(sy/4096)<.002,"CP_MEAN");for(auto count:bins)check(count>245&&count<267,"CP_COVERAGE");
 }
 check(random(hash(0u)^0x8ad1f3e5u)!=random(hash(1973u)^0x8ad1f3e5u),"CP_DECORRELATION");
 // Actual shader helper: unique sample identities at fixed pixel/depth, full legal SPP range.
 for(uint32_t depth=0;depth<=12u;++depth){std::unordered_set<uint32_t> seeds;uint32_t bins[16]{};
  for(uint32_t n=0;n<16384u;++n){const auto seed=rwFinalPathSeed(117u,43u,n,depth);check(seeds.insert(seed).second,"FINAL_SEED_SAMPLE_COLLISION");++bins[seed>>28u];}
  for(uint32_t count:bins)check(count>=850u&&count<=1200u,"FINAL_SEED_DISTRIBUTION");
 }
 for(uint32_t n=0;n<1024u;++n){check(rwFinalPathSeed(117u,43u,n,0u)!=rwFinalPathSeed(118u,43u,n,0u),"FINAL_SEED_PIXEL");check(rwFinalPathSeed(117u,43u,n,0u)!=rwFinalPathSeed(117u,43u,n,1u),"FINAL_SEED_DEPTH");}
 // Independent projected plane oracle: known interior, sky and mutation rejection.
 {
  using namespace rw_final_equivalence_qa;
  const float quad[]={-.5f,-.5f,0.f,.5f,-.5f,0.f,.5f,.5f,0.f,-.5f,.5f,0.f};
  const float matrix[]={1,0,0,0,0,1,0,0,0,0,1,0,0,0,0,1};
  constexpr uint32_t width=64u,height=64u;const auto projected=project_quad(quad,matrix,width,height);
  Capture image;image.hdr.resize(width*height*4u);image.albedo.resize(image.hdr.size());image.normal.resize(image.hdr.size());
  for(uint32_t y=0;y<height;++y)for(uint32_t x=0;x<width;++x){const size_t i=(size_t(y)*width+x)*4u;image.hdr[i+3u]=1.f;
   if(x>=16u&&x<48u&&y>=16u&&y<48u){image.hdr[i]=.5f;image.hdr[i+1u]=1.f;image.hdr[i+2u]=1.5f;image.albedo[i]=.25f;image.albedo[i+1u]=.5f;image.albedo[i+2u]=.75f;image.albedo[i+3u]=1.f;image.normal[i+2u]=1.f;image.normal[i+3u]=1.f;}}
  const auto proof=emission_reference(image,projected,width,height);check(proof.interior==28u*28u&&proof.sky>1000u&&proof.maximum==0.,"FINAL_EMISSION_ORACLE");
  auto changed=image;changed.hdr[(32u*width+32u)*4u+1u]=.8f;
  check(difference(image.hdr,changed.hdr).over==1u&&emission_reference(changed,projected,width,height).maximum>tolerance,"FINAL_EMISSION_MUTATION_REJECTED");
  changed=image;changed.normal[(32u*width+32u)*4u+2u]=-1.f;
  check(emission_reference(changed,projected,width,height).maximum>tolerance,"FINAL_NORMAL_MUTATION_REJECTED");
 }
 std::puts("[PASS] WB31 FINAL projected emission oracle and mutation rejection");
 std::puts("[PASS] WB31 FINAL common integer seed; all 13 depths x 16384 samples, pixel/depth variation");
 std::puts("[PASS] FINAL live preview cadence / actual padded HDR writer / bounded extent / opacity / noise proxy / Welford / CP sampling");return 0;
 }catch(const std::exception& e){std::fprintf(stderr,"[FAIL] %s\n",e.what());return 1;}}
