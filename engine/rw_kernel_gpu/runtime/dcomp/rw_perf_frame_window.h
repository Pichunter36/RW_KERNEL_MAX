#pragma once
#include <algorithm>
#include <array>
#include <cmath>
#include <cstddef>
#include <cstdint>
namespace rw_perf_frame_window {
// Nearest-rank quantiles on the last N valid samples. Negative sentinel or
// nonfinite GPU timings never appear as zero-cost samples. No heap allocation.
struct Summary {std::size_t count=0;double p50=-1.,p95=-1.,p99=-1.,max=-1.;};
template<std::size_t N=128> class Window {
 static_assert(N>0,"positive timing window");
 std::array<double,N> values_{};std::size_t next_=0,count_=0;
public:
 void push(double value) noexcept {if(!std::isfinite(value)||value<0.)return;values_[next_]=value;next_=(next_+1)%N;count_=std::min(count_+1,N);}
 Summary summary()const noexcept{
  if(!count_)return {};
  auto sorted=values_;std::sort(sorted.begin(),sorted.begin()+static_cast<std::ptrdiff_t>(count_));
  const auto q=[&](std::size_t pct){return sorted[(pct*count_+99u)/100u-1u];};
  return {count_,q(50u),q(95u),q(99u),sorted[count_-1u]};
 }
};
enum class Kind:std::size_t {Scene=0,Transform,Camera,Settings,Steady,Overlay,Material,Count};
inline const char* name(Kind k) noexcept{
 switch(k){case Kind::Scene:return "SCENE";case Kind::Transform:return "TRANSFORM";case Kind::Camera:return "CAMERA";case Kind::Settings:return "SETTINGS";case Kind::Steady:return "STEADY";case Kind::Overlay:return "OVERLAY";case Kind::Material:return "MATERIAL";default:return "UNKNOWN";}
}
struct Lane {Window<> queue,prepare,publish,gpu;std::uint64_t total=0;};
}
