#pragma once
// R8-RC44 VS3-B: native D3D12-only directional Studio Key shadow camera.
// Column-major matrices, RH world Z-up; no legacy WebGL conventions.
// Fits a directional orthographic depth map over ALL authored scene geometry.
#include "rw_raster_studio_rig.h"
#include "rw_raster_matrix.h"
#include <array>
#include <cmath>
#include <algorithm>
namespace rw_raster_shadow {
struct Vec3{double x=0,y=0,z=0;};
inline Vec3 add(Vec3 a,Vec3 b){return {a.x+b.x,a.y+b.y,a.z+b.z};}
inline Vec3 sub(Vec3 a,Vec3 b){return {a.x-b.x,a.y-b.y,a.z-b.z};}
inline Vec3 mul(Vec3 a,double s){return {a.x*s,a.y*s,a.z*s};}
inline double dot(Vec3 a,Vec3 b){return a.x*b.x+a.y*b.y+a.z*b.z;}
inline Vec3 cross(Vec3 a,Vec3 b){return {a.y*b.z-a.z*b.y,a.z*b.x-a.x*b.z,a.x*b.y-a.y*b.x};}
inline double length(Vec3 a){return std::sqrt(dot(a,a));}
inline Vec3 unit(Vec3 a){const double n=length(a);return n>1e-10?mul(a,1.0/n):Vec3{};}
struct Camera {std::array<float,16> vp{};Vec3 light{};double radius=0;};
inline bool build(const float camera_vp[16],Vec3 minp,Vec3 maxp,Camera &out){
 if(!rw_raster_math::finite(camera_vp,16)||
    !std::isfinite(minp.x)||!std::isfinite(minp.y)||!std::isfinite(minp.z)||
    !std::isfinite(maxp.x)||!std::isfinite(maxp.y)||!std::isfinite(maxp.z)||
    minp.x>maxp.x||minp.y>maxp.y||minp.z>maxp.z)return false;
 // Matches rwCameraRigLight in raster.hlsl: rows 0/1 of column-major VP.
 const Vec3 right=unit({camera_vp[0],camera_vp[4],camera_vp[8]});
 const Vec3 up=unit({camera_vp[1],camera_vp[5],camera_vp[9]});
 const Vec3 toward=unit(cross(right,up));
 if(length(right)<.5||length(up)<.5||length(toward)<.5)return false;
 const Vec3 light=unit(add(add(mul(right,RW_STUDIO_KEY_X),mul(up,RW_STUDIO_KEY_Y)),mul(toward,RW_STUDIO_KEY_Z)));
 const Vec3 x=unit(sub(right,mul(light,dot(right,light))));
 const Vec3 y=unit(cross(x,light)); // cross(x,y)=-light => light looking toward scene
 if(length(x)<.5||length(y)<.5)return false;
 const Vec3 center=mul(add(minp,maxp),.5);
 const Vec3 ext=mul(sub(maxp,minp),.5);
 const double radius=std::max(1.0,length(ext)*1.12); // padded bounding sphere
 if(!std::isfinite(radius)||radius>1.0e9)return false;
 const Vec3 z=mul(light,-1.0);
 const double inv=1.0/radius;
 const Vec3 row0=mul(x,inv),row1=mul(y,inv),row2=mul(z,inv*.5);
 const double tx=-dot(row0,center),ty=-dot(row1,center),tz=.5-dot(row2,center);
 const double values[16]={row0.x,row1.x,row2.x,0, row0.y,row1.y,row2.y,0,
                           row0.z,row1.z,row2.z,0, tx,ty,tz,1};
 for(unsigned i=0;i<16;++i){if(!std::isfinite(values[i])||std::abs(values[i])>1.e12)return false;
  out.vp[i]=static_cast<float>(values[i]);}
 out.light=light;out.radius=radius;return true;
}
} // rw_raster_shadow
