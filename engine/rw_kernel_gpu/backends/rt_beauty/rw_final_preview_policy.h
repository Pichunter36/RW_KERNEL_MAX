#pragma once
#include <cstdint>
#include <algorithm>
#include <cmath>
#include <cstring>
#include <ostream>
namespace rw_final_preview {
inline constexpr uint32_t magic=0x31505652u; // RVP1, little endian
inline constexpr uint32_t adaptive_magic=0x32505652u; // RVP2, adds measured counts
inline constexpr uint32_t max_edge=960u;
// Fenced final guide plane: float4, packed rows with no D3D12 pitch padding.
inline bool write_guide_rows(std::ostream& out,const uint8_t* raw,uint64_t pitch,uint32_t w,uint32_t h){
 if(!raw||!w||!h||w>4096u||h>4096u||uint64_t(w)*h>8400000u||pitch<uint64_t(w)*16u)return false;
 for(uint32_t y=0;y<h;++y){out.write(reinterpret_cast<const char*>(raw+uint64_t(y)*pitch),std::streamsize(uint64_t(w)*16u));if(!out)return false;}
 return true;
}
// CPU readback of FINAL-exclusive u19 (R32G32_FLOAT). Count is exact up to 16384.
struct PixelState {float count,streak;};
static_assert(sizeof(PixelState)==8);
inline bool pixel_state(const uint8_t* state,uint64_t pitch,uint32_t x,uint32_t y,uint32_t pass,PixelState& out) noexcept {
 std::memcpy(&out,state+uint64_t(y)*pitch+uint64_t(x)*8u,8u);
 return std::isfinite(out.count)&&out.count>=1.f&&out.count<=float(pass)&&std::floor(out.count)==out.count&&
    (out.streak==-2.f||out.streak==-1.f||(out.streak>=0.f&&out.streak<=3.f&&std::floor(out.streak)==out.streak))&&
    (out.streak==-2.f?(out.count>=224.f&&uint32_t(out.count)%32u==0u):out.count==float(pass));
}
struct SampleStats {uint32_t min=0,max=0,converged=0;uint64_t total=0;};
inline bool sample_stats(const uint8_t* raw,uint64_t pitch,uint32_t w,uint32_t h,uint32_t pass,SampleStats& stats) noexcept {
 if(!raw||!w||!h||!pass||pitch<uint64_t(w)*8u)return false;
 stats={pass,0,0,0};
 for(uint32_t y=0;y<h;++y)for(uint32_t x=0;x<w;++x){PixelState s{};if(!pixel_state(raw,pitch,x,y,pass,s))return false;
  const auto n=uint32_t(s.count);stats.min=std::min(stats.min,n);stats.max=std::max(stats.max,n);stats.total+=n;stats.converged+=s.streak==-2.f?1u:0u;}
 return true;
}
// Independent CPU arithmetic reference of shader policy, not a statistical confidence interval.
inline float next_streak(float streak,uint32_t n,bool mixed,double mean,double m2,bool adaptive) noexcept {
 if(streak==-2.f)return streak;
 if(mixed||streak==-1.f)return -1.f;
 if(!adaptive||n<128u||n%32u)return streak;
 const double error=std::sqrt(m2/(double(n)*double(n-1u)));
 const bool eligible=std::isfinite(mean)&&std::isfinite(error)&&mean>=.01&&error<=.005*mean;
 streak=eligible?streak+1.f:0.f;return streak>=4.f?-2.f:streak;
}
// Independent CPU check of WB45 RGB convergence, for an HDR-only optical path.
inline float next_optical_streak(float streak,uint32_t n,bool mixed,const double (&mean)[3],const double (&m2)[3],bool adaptive) noexcept {
 if(streak==-2.f)return streak;
 if(mixed||streak==-1.f)return -1.f;
 if(!adaptive||n<128u||n%32u)return streak;
 bool eligible=.2126*mean[0]+.7152*mean[1]+.0722*mean[2]>=.01;
 for(unsigned c=0;c<3u;++c){const double error=std::sqrt(m2[c]/(double(n)*double(n-1u)));eligible=eligible&&std::isfinite(mean[c])&&std::isfinite(error)&&error<=.005*std::max(mean[c],.01);}
 streak=eligible?streak+1.f:0.f;return streak>=4.f?-2.f:streak;
}
struct Extent {uint32_t w,h;};
inline constexpr Extent extent(uint32_t w,uint32_t h) noexcept {
 const auto m=std::max(w,h);if(!m)return {0,0};
 return m<=max_edge?Extent{w,h}:Extent{std::max(1u,uint32_t(uint64_t(w)*max_edge/m)),std::max(1u,uint32_t(uint64_t(h)*max_edge/m))};
}
inline constexpr uint32_t boundary(uint32_t i,uint32_t src,uint32_t dst) noexcept {return uint32_t(uint64_t(i)*src/dst);}
inline constexpr bool due(uint32_t n,uint32_t target,uint64_t elapsed_ms,bool slot_free) noexcept {
 return n<target&&slot_free&&(n==1u||elapsed_ms>=2000u);
}
// Runs only after the GPU fence. Source can have D3D12 padded rows.
inline bool write(std::ostream& file,const uint8_t* raw,uint64_t pitch,uint32_t w,uint32_t h,uint32_t spp,const uint8_t* state=nullptr,uint64_t statePitch=0){
 if(!raw||!w||!h||!spp||pitch<uint64_t(w)*16u)return false;
 SampleStats stats{};if(state&&!sample_stats(state,statePitch,w,h,spp,stats))return false;
 const auto e=extent(w,h);const uint32_t header[]={state?adaptive_magic:magic,e.w,e.h,spp};
 file.write(reinterpret_cast<const char*>(header),sizeof(header));
 double errorSum=0.0,lumSum=0.0;uint64_t validMoments=0;
 for(uint32_t py=0;py<e.h;++py){
  const uint32_t y0=boundary(py,h,e.h),y1=boundary(py+1,h,e.h);
  for(uint32_t px=0;px<e.w;++px){
   const uint32_t x0=boundary(px,w,e.w),x1=boundary(px+1,w,e.w);
   double sum[3]{};
   for(uint32_t yy=y0;yy<y1;++yy){
    const auto* scan=raw+uint64_t(yy)*pitch;
    for(uint32_t xx=x0;xx<x1;++xx){
     float v[4];std::memcpy(v,scan+uint64_t(xx)*16u,16u);
     for(int k=0;k<3;++k)sum[k]+=v[k];
     const double l=0.2126*double(v[0])+0.7152*double(v[1])+0.0722*double(v[2]);
     PixelState ps{};const uint32_t n=state?(pixel_state(state,statePitch,xx,yy,spp,ps)?uint32_t(ps.count):0u):spp;
     if(n>1&&std::isfinite(l)&&std::isfinite(v[3])&&v[3]>=0.f){
      errorSum+=double(v[3])/(double(n)*double(n-1));lumSum+=std::max(0.0,l);++validMoments;
     }
    }
   }
   const double count=double(x1-x0)*double(y1-y0);
   const float v[4]={float(sum[0]/count),float(sum[1]/count),float(sum[2]/count),1.f};
   file.write(reinterpret_cast<const char*>(v),sizeof(v));
  }
 }
 // Noise proxy only: not a confidence interval for a randomized QMC sequence.
 const float noise=validMoments?float(std::sqrt(errorSum/double(validMoments))/std::max(1.0e-6,lumSum/double(validMoments))):-1.f;
 file.write(reinterpret_cast<const char*>(&noise),sizeof(noise));
 if(state){const uint32_t counts[]={stats.min,stats.max,stats.converged,w*h};file.write(reinterpret_cast<const char*>(counts),sizeof(counts));file.write(reinterpret_cast<const char*>(&stats.total),sizeof(stats.total));}
 return bool(file);
}
// Welford is the arithmetic reference for the FINAL-only GPU luminance moment.
struct Moment {double mean=0,m2=0;uint32_t n=0;void add(double x) noexcept {++n;const double delta=x-mean;mean+=delta/n;m2+=delta*(x-mean);}};
}
