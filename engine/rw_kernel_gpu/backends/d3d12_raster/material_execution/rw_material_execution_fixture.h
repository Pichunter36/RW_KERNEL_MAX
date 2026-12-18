#pragma once
// Shared test fixture and independent mathematical oracle, never production.
#include "rw_material_execution_poc.h"
#include "../rw_material_repeat_axes_v8.h"
#include <algorithm>
#include <initializer_list>
namespace rw_material_execution_poc {
using Pixel=std::array<float,4>;
inline Instruction base(Op op,Kind kind){return {{op,kind,none,none,none,none,0,0},{}};}
inline Instruction constant(Kind kind,float x,float y=0,float z=0){auto r=base(literal,kind);r.data[0]=x;r.data[1]=y;r.data[2]=z;return r;}
inline Instruction mapped(Kind kind,uint32_t image,uint32_t addr,float u,float v,float c,float s,float ou,float ov){auto r=base(sample,kind);r.meta[5]=image;r.meta[6]=addr;r.data[0]=u;r.data[1]=v;r.data[2]=c;r.data[3]=s;r.data[4]=ou;r.data[5]=ov;return r;}
inline Instruction math(Op op,Kind kind,uint32_t a,uint32_t b=none,uint32_t c=none){auto r=base(op,kind);r.meta[2]=a;r.meta[3]=b;r.meta[4]=c;return r;}
inline Instruction affine_map(Kind kind,uint32_t a,float factor,float bias){auto r=math(affine,kind,a);r.data[0]=factor;r.data[1]=bias;return r;}
inline Instruction map_a(){return mapped(mask,0,0,1000.f,1000.f,1.f,0.f,0.f,0.f);}
inline Instruction map_b(){return mapped(mask,0,2,500.f,1000.f,0.f,1.f,0.25f,-0.25f);}
inline Instruction map_c(){return mapped(color,1,1,1000.f,500.f,1.f,0.f,0.f,0.f);}
struct Fixture {std::vector<Instruction> records;std::vector<Span> spans;std::vector<uint32_t> owners;std::vector<Query> queries;};
inline Fixture fixture(){
    Fixture f;
    const auto push=[&](std::initializer_list<Instruction> rows){f.spans.push_back({static_cast<uint32_t>(f.records.size()),static_cast<uint32_t>(rows.size())});f.records.insert(f.records.end(),rows);};
    for(Op op:{intersection,product,unite,difference,invert,exclusive,add}){
        if(op==invert)push({map_a(),math(op,mask,0)});
        else push({map_a(),map_b(),math(op,mask,0,1)});
    }
    push({map_a(),map_b(),math(product,mask,0,1),constant(scalar,.2f),constant(scalar,.8f),math(blend,scalar,3,4,2)});
    push({map_c(),constant(color,.5f,.25f,1.f),math(multiply,color,0,1)});
    push({map_c(),constant(color,1.f,.5f,0.f),map_a(),math(blend,color,0,1,2)});
    push({constant(scalar,.375f)});
    auto scalar_map=map_a();scalar_map.meta[1]=scalar;
    push({scalar_map,affine_map(scalar,0,-.6f,.8f)});
    push({map_c(),affine_map(color,0,.5f,.25f)});
    // Dedicated physical terminal programs (ascending, descending, constant).
    for(auto bounds: {std::array<float,2>{1.f,3.f},std::array<float,2>{3.f,1.f},std::array<float,2>{1.5f,1.5f}}){
        auto physical=math(physical_ior,coat_ior,0);physical.data[0]=bounds[0];physical.data[1]=bounds[1];
        push({scalar_map,physical});
    }
    // Many owners, same immutable program. Include negative coordinates,
    // exact boundaries, explicit coarse mip and independent rotated domains.
    for(uint32_t i=0;i<100;++i)f.owners.push_back(i%static_cast<uint32_t>(f.spans.size()));
    for(uint32_t i=0;i<100;++i)for(uint32_t mip=0;mip<2;++mip)for(float u:{-.75f,-.125f,0.f,.25f,.5f,1.f,1.25f})f.queries.push_back({i,mip,u,.375f-u*.5f});
    return f;
}
inline Pixel pixel(uint32_t image,int x,int y,uint32_t mip){
    const float v=mip? .375f:float(x+2*y)*.25f;
    return image==0?Pixel{v,0,0,1}:Pixel{1-v,v,.5f,1};
}
inline int address(int i,int extent,uint32_t mode){
    if(mode==1)return std::clamp(i,0,extent-1);
    const int n=mode==2?2*extent:extent; i=((i%n)+n)%n;
    return i<extent?i:n-1-i;
}
inline Pixel reference_sample(const Instruction& r,const Query& q){
    // Reference mapping uses existing V8 CPU math, not a second mapping policy.
    RwRasterMaterialMapV8 m{};m.v7.repeat_mm=r.data[0];m.repeat_v_mm=r.data[1];m.v7.cos_rotation=r.data[2];m.v7.sin_rotation=r.data[3];m.v7.offset_u=r.data[4];m.v7.offset_v=r.data[5];
    const auto uv=rw_material_repeat_axes::uv_cycles(m,{q.u,q.v});
    const int extent=q.mip?1:2; const float x=uv.x*float(extent)-.5f,y=uv.y*float(extent)-.5f;
    const int ix=static_cast<int>(std::floor(x)),iy=static_cast<int>(std::floor(y));const float fx=x-float(ix),fy=y-float(iy);
    Pixel out{};
    for(int j=0;j<2;++j)for(int i=0;i<2;++i){const auto p=pixel(r.meta[5],address(ix+i,extent,r.meta[6]),address(iy+j,extent,r.meta[6]),q.mip);const float w=(i?fx:1-fx)*(j?fy:1-fy);for(size_t c=0;c<3;++c)out[c]+=p[c]*w;}
    return out;
}
inline Pixel expected(const Fixture& f,const Query& q){
    const float a=reference_sample(map_a(),q)[0],b=reference_sample(map_b(),q)[0];
    auto c=reference_sample(map_c(),q);float v=0;
    switch(f.owners[q.owner]){
        case 0:v=std::min(a,b);break;case 1:v=a*b;break;case 2:v=std::max(a,b);break;case 3:v=std::max(a-b,0.f);break;case 4:v=1-a;break;case 5:v=std::abs(a-b);break;case 6:v=std::min(a+b,1.f);break;
        case 7:v=.2f+(.8f-.2f)*a*b;break;
        case 8:return {c[0]*.5f,c[1]*.25f,c[2],0};
        case 9:return {c[0]*(1-a)+a,c[1]*(1-a)+.5f*a,c[2]*(1-a),0};
        case 11:v=.8f-.6f*a;break;
        case 12:return {.25f+.5f*c[0],.25f+.5f*c[1],.25f+.5f*c[2],0};
        case 13:v=1.f+2.f*a;break;
        case 14:v=3.f-2.f*a;break;
        case 15:v=1.5f;break;
        default:v=.375f;break;
    }
    return {v,0,0,0};
}
}
