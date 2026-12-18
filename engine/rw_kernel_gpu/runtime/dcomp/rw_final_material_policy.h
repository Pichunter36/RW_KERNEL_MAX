#pragma once
#include <cmath>
#include <cstdint>
#include <cstring>
// S131 managed scene extension: the legacy lane is strictly zero; the
// explicitly opted-in lane is a bounded scene-linear radiance multiplier.
namespace rw_final_material {
constexpr unsigned emission_v1=1u,coat_v1=2u,known_flags=emission_v1|coat_v1;
inline bool extract_coat(float& live,bool progressive,bool extension,float& final) noexcept {
    if(!std::isfinite(live)||live<0.f||live>1.f||
       (extension&&!progressive)||(!extension&&progressive&&live!=0.f))return false;
    final=live;if(progressive)live=0.f;return true;
}
// S172: explicit managed V12 opt-in, only canonical Progressive RAW107.
constexpr bool raw_emission_view(bool canonical,bool marked,bool interactive,unsigned view,bool rr=false) noexcept {
    return canonical&&marked&&!interactive&&!rr&&view==107u;
}
// S175: RR accepts physical HDR directly; never route emission into NRD demod.
constexpr bool rr_emission_view(bool canonical,bool marked,bool interactive,unsigned view,bool rr=false) noexcept {
    return canonical&&marked&&interactive&&rr&&view>=175u&&view<=185u;
}
// Hash only material data, not camera/model transforms. Include explicit RGB mode
// and its payload, even when strength is zero, for deterministic invalidation.
// S176: curated NRD and RW Spatial only; RAW107 remains separately admitted.
constexpr bool reconstructed_emission_view(bool canonical,bool marked,bool interactive,unsigned view,bool rr=false) noexcept {
    return canonical&&marked&&!rr&&(interactive?(view==0u||view==153u||view==154u||(view>=164u&&view<=170u)):(view==105u||view==106u||view==158u));
}
template<class Surface,class Mix> uint64_t rr_emission_key(uint64_t key,const Surface& s,Mix mix) {
    key=mix(key,s.roughCoat+2,2u*sizeof(float));
    if(s.roughCoat[3]>0.5f)key=mix(key,s.padding,3u*sizeof(uint32_t));
    return key;
}
inline bool valid(float strength,bool extension) noexcept {
    return std::isfinite(strength)&&strength>=0.f&&strength<=16.f&&(extension||strength==0.f);
}
// V13 sidecar is exact-count, finite, canonical, and borrowed only for the call.
template<class Color> bool valid_color(const Color& c) noexcept {
    if(c.enabled>1u)return false;
    for(float x:c.rgb)if(!std::isfinite(x)||x<0.f||x>1.f||(!c.enabled&&x!=0.f))return false;
    return true;
}
template<class Request> bool valid_colors(const Request& r,unsigned count) noexcept {
    if(r.reserved_v13||r.emission_color_count!=count||bool(r.emission_colors)!=bool(count))return false;
    for(unsigned i=0;i<count;++i)if(!valid_color(r.emission_colors[i]))return false;
    return true;
}
// S174: private raster constant / reflected record. Negative strength inherits
// the evaluated (possibly textured) base; positive strength uses explicit RGB.
struct RasterEmission {float rgb[3];float signed_strength;};
static_assert(sizeof(RasterEmission)==16);
template<class Color> RasterEmission raster_emission(float strength,const Color* color) noexcept {
    if(strength==0.f)return {};
    if(color&&color->enabled)return {{color->rgb[0],color->rgb[1],color->rgb[2]},strength};
    return {{0.f,0.f,0.f},-strength};
}
template<class Surface,class Color> void pack_color(Surface& s,const Color& c) noexcept {
    if(c.enabled){s.roughCoat[3]=1.f;std::memcpy(s.padding,c.rgb,3*sizeof(float));}
}
template<class Material> bool extract(Material& material,bool extension,float& out) noexcept {
    if(!valid(material.reserved,extension))return false;
    out=material.reserved;material.reserved=0.f;return true;
}
}
