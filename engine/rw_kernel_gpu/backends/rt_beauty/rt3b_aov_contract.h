#pragma once
// RC83 RT3B — GPU-only AOV wire *inside renderer*, not public RW/NRD ABI.
// Encodings are real DXR outputs. NRD input calibration is still BLOCKED.
#include <array>
#include <cmath>
#include <cstdint>
namespace rw_rt3b {
enum class Signal : uint8_t { Diffuse, Specular, NormalRoughness, ViewZ, Motion, Count };
enum class Encoding : uint8_t { Rgba16f, R32f };
struct Spec {Signal signal; Encoding format; bool hitDistance;};
inline constexpr std::array<Spec,5> kSignals{{
    {Signal::Diffuse, Encoding::Rgba16f,true},
    {Signal::Specular, Encoding::Rgba16f,true},
    {Signal::NormalRoughness, Encoding::Rgba16f,false},
    {Signal::ViewZ, Encoding::R32f,false},
    {Signal::Motion, Encoding::Rgba16f,false}
}};
// AOV motion.xy = PREVIOUS unjittered full-resolution pixel minus CURRENT pixel.
// motion.w=1 only for valid geometry-preserving camera reprojection.
// Geometry/topology/instance changes => motion.w=0 (NRD temporal reset).
struct Motion {float x=0,y=0;bool valid=false;};
inline Motion projectPrevious(const std::array<float,16>& previousColumnMajor,
                             std::array<float,3> world,
                             float currentPixelX,float currentPixelY,
                             uint32_t width,uint32_t height,bool geometryUnchanged){
    if(!geometryUnchanged||!width||!height)return {};
    const auto& m=previousColumnMajor;
    const float x=world[0],y=world[1],z=world[2];
    const float cx=m[0]*x+m[4]*y+m[8]*z+m[12];
    const float cy=m[1]*x+m[5]*y+m[9]*z+m[13];
    const float cw=m[3]*x+m[7]*y+m[11]*z+m[15];
    if(!std::isfinite(cx)||!std::isfinite(cy)||!std::isfinite(cw)||cw<=1.0e-6f)return {};
    const float nx=cx/cw,ny=cy/cw;
    if(!std::isfinite(nx)||!std::isfinite(ny)||std::abs(nx)>=4||std::abs(ny)>=4)return {};
    return {(nx*0.5f+0.5f)*float(width)-currentPixelX,
            (-ny*0.5f+0.5f)*float(height)-currentPixelY,true};
}
// RT3B outputs are modulated per-lobe radiance with a first-hit ray distance.
// RELAX requires vendor-conformant radiance demodulation/hit-distance semantics.
inline constexpr bool kVendorNrdRadianceCalibrated=false;
inline constexpr bool kActualNrdDenoisingExecuted=false;
}
