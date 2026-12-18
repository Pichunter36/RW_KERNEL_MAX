#pragma once
// RT6-1A: private, portable camera-following studio softboxes for DXR/RELAX.
// Scene and camera coordinates use the existing RW GPU world units (mm).
// No public ABI, resource ownership, or project lighting data are changed.
#include <array>
#include <cmath>
#include <algorithm>
#include <stdexcept>
namespace rw_rt6 {
struct V3 {float x,y,z;};
inline V3 add(V3 a,V3 b){return {a.x+b.x,a.y+b.y,a.z+b.z};}
inline V3 sub(V3 a,V3 b){return {a.x-b.x,a.y-b.y,a.z-b.z};}
inline V3 mul(V3 a,float s){return {a.x*s,a.y*s,a.z*s};}
inline float dot(V3 a,V3 b){return a.x*b.x+a.y*b.y+a.z*b.z;}
inline V3 cross(V3 a,V3 b){return {a.y*b.z-a.z*b.y,a.z*b.x-a.x*b.z,a.x*b.y-a.y*b.x};}
inline V3 unit(V3 a){const float n=std::sqrt(dot(a,a));
    if(!std::isfinite(n)||n<1.e-6f)throw std::runtime_error("RW_RT6_STUDIO_FRAME_DEGENERATE");
    return mul(a,1.f/n);
}
struct Bounds {
    V3 lo{0.f,0.f,0.f},hi{0.f,0.f,0.f}; bool valid=false;
    void include(V3 p){
        if(!std::isfinite(p.x)||!std::isfinite(p.y)||!std::isfinite(p.z))
            throw std::runtime_error("RW_RT6_STUDIO_NONFINITE_GEOMETRY");
        if(!valid){lo=hi=p;valid=true;return;}
        lo={std::min(lo.x,p.x),std::min(lo.y,p.y),std::min(lo.z,p.z)};
        hi={std::max(hi.x,p.x),std::max(hi.y,p.y),std::max(hi.z,p.z)};
    }
    V3 center()const{return mul(add(lo,hi),0.5f);}
    float radius()const{return std::max(10.f,0.5f*std::sqrt(dot(sub(hi,lo),sub(hi,lo))));}
};
inline V3 transform_point(const float* m,V3 p){
    if(!m)throw std::runtime_error("RW_RT6_STUDIO_TRANSFORM_MISSING");
    return {m[0]*p.x+m[4]*p.y+m[8]*p.z+m[12],
            m[1]*p.x+m[5]*p.y+m[9]*p.z+m[13],
            m[2]*p.x+m[6]*p.y+m[10]*p.z+m[14]};
}
struct Frame {V3 center, eye, right, up, forward; float radius;};
// b3 layout is three tightly packed arrays of float4, 144 B data in a 256 B CBV.
// center.xyz,halfWidth; axisU.xyz,halfHeight; emitterNormal.xyz,calibration.
// World-locked means fixed orientation in the RW RH/Z-up scene frame,
// *not* a frozen camera matrix or a persisted spatial Light Resource.
// The rig stays centered on live scene bounds when the model is edited.
inline Frame world_locked_frame(Frame camera,float azimuthDeg){
    if(!std::isfinite(azimuthDeg)||azimuthDeg<0.f||azimuthDeg>360.f)
        throw std::runtime_error("RW_RT6_STUDIO_AZIMUTH_INVALID");
    const float a=azimuthDeg*0.01745329251994329577f;
    const float c=std::cos(a),s=std::sin(a);
    camera.right={c,s,0.f};
    camera.up={0.f,0.f,1.f};
    camera.forward={s,-c,0.f}; // cross(right, up), RH Z-up
    return camera;
}
struct Rig {std::array<float,64> cbv{};};
inline Rig make_rig(const Frame& frame,const std::array<float,3>& sizeScales={1.f,1.f,1.f}){
    for(float scale:sizeScales)if(!std::isfinite(scale)||scale<.25f||scale>3.f)
        throw std::runtime_error("RW_RT6_STUDIO_SOFTBOX_SCALE_INVALID");
    if(!std::isfinite(frame.radius)||frame.radius<=0.f)
        throw std::runtime_error("RW_RT6_STUDIO_INVALID_EXTENT");
    const float R=std::clamp(frame.radius,10.f,1.e7f);
    V3 forward=unit(frame.forward);
    V3 right=unit(sub(frame.right,mul(forward,dot(frame.right,forward))));
    V3 up=unit(sub(frame.up,mul(forward,dot(frame.up,forward))));
    // Keep the rig's authored screen-up sign. "front" points toward camera.
    const V3 front=mul(forward,-1.f);
    const V3 offsets[3]={
        add(add(mul(right,1.0f),mul(up,0.90f)),mul(front,1.9f)),
        add(add(mul(right,-1.15f),mul(up,-0.15f)),mul(front,1.7f)),
        add(add(mul(right,-0.85f),mul(up,0.9f)),mul(front,-1.5f))};
    const float widths[3]={0.58f,0.90f,0.42f};
    const float heights[3]={0.70f,0.83f,0.52f};
    // Fixed dimensionless exposure mapping of historical 0..1 sliders to
    // emitted area radiance. NOT a claim of physical lumen calibration.
    const float calibration[3]={8.0f,4.0f,6.0f};
    Rig rig;
    for(unsigned i=0;i<3;++i){
        V3 center=add(frame.center,mul(offsets[i],R));
        V3 normal=unit(sub(frame.center,center));
        V3 tangent=unit(sub(right,mul(normal,dot(right,normal))));
        // Ensure a non-degenerate rectangle basis even for near-grazing rims.
        V3 bitangent=unit(cross(normal,tangent));
        if(dot(bitangent,up)<0.f){tangent=mul(tangent,-1.f);bitangent=mul(bitangent,-1.f);}
        (void)bitangent;
        const V3 rows[3]={center,tangent,normal};
        const float extras[3]={widths[i]*R*sizeScales[i],heights[i]*R*sizeScales[i],calibration[i]};
        for(unsigned j=0;j<3;++j){
            const unsigned k=(j*3+i)*4u;
            rig.cbv[k+0u]=rows[j].x;rig.cbv[k+1u]=rows[j].y;
            rig.cbv[k+2u]=rows[j].z;rig.cbv[k+3u]=extras[j];
        }
    }
    return rig;
}
// One authoring pose applied AFTER default studio placement and independent
// rectangle size scaling, BEFORE packing into dynamic GPU StructuredBuffer.
struct LightPose {std::array<float,3> offsetR{},rotationDegXYZ{};};
inline V3 rotate_about(V3 p,V3 axis,float deg){
    const float a=deg*0.01745329251994329577f,c=std::cos(a),s=std::sin(a);
    return add(add(mul(p,c),mul(cross(axis,p),s)),mul(axis,dot(axis,p)*(1.f-c)));
}
inline void apply_light_poses(Rig& rig,const Frame& frame,const std::array<LightPose,3>& poses){
    const float R=std::clamp(frame.radius,10.f,1.e7f);
    const V3 right=unit(frame.right),up=unit(frame.up),front=mul(unit(frame.forward),-1.f);
    for(unsigned i=0;i<3;++i){
        const auto& p=poses[i];
        for(float x:p.offsetR)if(!std::isfinite(x)||x< -3.f||x>3.f)
            throw std::runtime_error("RW_LIGHT2B_OFFSET_INVALID");
        for(float a:p.rotationDegXYZ)if(!std::isfinite(a)||a< -180.f||a>180.f)
            throw std::runtime_error("RW_LIGHT2B_ROTATION_INVALID");
        if(p.offsetR==std::array<float,3>{0,0,0}&&
           p.rotationDegXYZ==std::array<float,3>{0,0,0})continue; // bit-identical baseline
        const unsigned c=i*4u,t=(3u+i)*4u,n=(6u+i)*4u;
        V3 center{rig.cbv[c],rig.cbv[c+1],rig.cbv[c+2]};
        V3 tangent=unit({rig.cbv[t],rig.cbv[t+1],rig.cbv[t+2]});
        V3 normal=unit({rig.cbv[n],rig.cbv[n+1],rig.cbv[n+2]});
        V3 bitangent=unit(cross(normal,tangent));
        center=add(center,add(add(mul(right,p.offsetR[0]*R),mul(up,p.offsetR[1]*R)),
                              mul(front,p.offsetR[2]*R)));
        // Intrinsic XYZ: rotate around current tangent, then current bitangent,
        // then current normal. Purely geometric; no new ray or recursion path.
        bitangent=rotate_about(bitangent,tangent,p.rotationDegXYZ[0]);
        normal=rotate_about(normal,tangent,p.rotationDegXYZ[0]);
        tangent=rotate_about(tangent,bitangent,p.rotationDegXYZ[1]);
        normal=rotate_about(normal,bitangent,p.rotationDegXYZ[1]);
        tangent=rotate_about(tangent,normal,p.rotationDegXYZ[2]);
        tangent=unit(tangent);normal=unit(normal);
        rig.cbv[c]=center.x;rig.cbv[c+1]=center.y;rig.cbv[c+2]=center.z;
        rig.cbv[t]=tangent.x;rig.cbv[t+1]=tangent.y;rig.cbv[t+2]=tangent.z;
        rig.cbv[n]=normal.x;rig.cbv[n+1]=normal.y;rig.cbv[n+2]=normal.z;
    }
}
} // namespace rw_rt6
