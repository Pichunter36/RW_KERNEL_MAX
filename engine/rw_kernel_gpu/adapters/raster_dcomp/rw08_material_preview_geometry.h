#pragma once
// VS2-MP: preview-only procedural display primitives. No RW_KERNEL geometry,
// authoring data or production mesh identity is involved.
#include <vector>
#include <array>
#include <limits>
#include <cmath>
#include <cstdint>
#include <algorithm>
#include <stdexcept>
#include <utility>
#include "../../backends/shared/rw_relay_geometry.h"

namespace rw08_preview {
constexpr float PI=3.14159265358979323846f;
struct Mesh {std::vector<float> xyz;std::vector<uint32_t> indices;};
inline void vertex(Mesh& m,float x,float y,float z){m.xyz.insert(m.xyz.end(),{x,y,z});}
inline Mesh sphere(){
    Mesh m;constexpr int sectors=40,rings=24;constexpr float radius=83.f;
    // Singular poles are separate vertices, not zero-area triangles: the
    // native autosmooth provider rejects degenerate faces by design.
    vertex(m,0,0,radius);
    for(int y=1;y<rings;y++){
        float theta=PI*float(y)/rings;
        for(int x=0;x<sectors;x++){
            float phi=2.f*PI*float(x)/sectors;
            vertex(m,radius*std::sin(theta)*std::cos(phi),
                     radius*std::sin(theta)*std::sin(phi),radius*std::cos(theta));
        }
    }
    const uint32_t bottom=static_cast<uint32_t>(m.xyz.size()/3);
    vertex(m,0,0,-radius);
    for(int x=0;x<sectors;x++){
        uint32_t a=uint32_t(1+x),b=uint32_t(1+(x+1)%sectors);
        m.indices.insert(m.indices.end(),{0,a,b});
    }
    for(int y=0;y<rings-2;y++)for(int x=0;x<sectors;x++){
        uint32_t a=uint32_t(1+y*sectors+x);
        uint32_t c=uint32_t(1+y*sectors+(x+1)%sectors);
        uint32_t b=a+sectors,d=c+sectors;
        m.indices.insert(m.indices.end(),{a,b,c,b,d,c});
    }
    for(int x=0;x<sectors;x++){
        uint32_t a=uint32_t(1+(rings-2)*sectors+x);
        uint32_t c=uint32_t(1+(rings-2)*sectors+(x+1)%sectors);
        m.indices.insert(m.indices.end(),{a,bottom,c});
    }
    return m;
}
inline Mesh box(){
    Mesh m;const float s=75.f;
    // CCW viewed from outside, with hard corners reconstructed by autosmooth.
    const float faces[6][4][3]={
      {{s,-s,-s},{s,s,-s},{s,s,s},{s,-s,s}},
      {{-s,-s,s},{-s,s,s},{-s,s,-s},{-s,-s,-s}},
      {{-s,s,-s},{-s,s,s},{s,s,s},{s,s,-s}},
      {{-s,-s,s},{-s,-s,-s},{s,-s,-s},{s,-s,s}},
      {{s,-s,s},{s,s,s},{-s,s,s},{-s,-s,s}},
      {{-s,-s,-s},{-s,s,-s},{s,s,-s},{s,-s,-s}}
    };
    for(const auto& face:faces){
        uint32_t base=static_cast<uint32_t>(m.xyz.size()/3);
        for(const auto& v:face)vertex(m,v[0],v[1],v[2]);
        m.indices.insert(m.indices.end(),{base,base+1,base+2,base,base+2,base+3});
    }
    return m;
}
inline Mesh cylinder(){
    Mesh m;constexpr int segments=48;constexpr float radius=76.f,half=82.f;
    for(int i=0;i<=segments;i++){
        const float a=2.f*PI*float(i)/segments;
        const float x=std::cos(a)*radius,z=std::sin(a)*radius;
        vertex(m,x,-half,z);vertex(m,x,half,z);
    }
    for(int i=0;i<segments;i++){
        const uint32_t a=uint32_t(i*2);
        // IMPORTANT: cylinder axis is +Y. With angle increasing from +X
        // towards +Z, cross(tangent, +Y) points INWARD. Side triangles
        // must go bottom -> top -> next-bottom for OUTWARD radial normals.
        // The cap triangles below already have the correct ±Y winding.
        m.indices.insert(m.indices.end(),{a,a+1,a+2,a+2,a+1,a+3});
    }
    for(int side : {-1,1}){
        uint32_t center=static_cast<uint32_t>(m.xyz.size()/3);
        vertex(m,0,half*float(side),0);
        for(int i=0;i<=segments;i++){
            float a=2.f*PI*float(i)/segments;
            vertex(m,std::cos(a)*radius,half*float(side),std::sin(a)*radius);
        }
        for(int i=0;i<segments;i++){
            uint32_t a=center+1+uint32_t(i);
            // Cross(+X,+Z)=-Y; flip for +Y cap.
            if(side>0)m.indices.insert(m.indices.end(),{center,a+1,a});
            else m.indices.insert(m.indices.end(),{center,a,a+1});
        }
    }
    return m;
}
// Scene-mapping samples preserve metric UV origin and material binding transforms.
inline Mesh plane(){Mesh m;vertex(m,-75.f,-75.f,0.f);vertex(m,75.f,-75.f,0.f);vertex(m,75.f,75.f,0.f);vertex(m,-75.f,75.f,0.f);m.indices={0,1,2,0,2,3};return m;}
inline Mesh slab(){auto m=box();for(size_t i=2;i<m.xyz.size();i+=3)m.xyz[i]*=5.f/75.f;return m;}
inline Mesh relay(){auto m=rw_relay::build(2);return {std::move(m.xyz),std::move(m.indices)};}
inline Mesh make(uint32_t shape){
    switch(shape){case 1:return sphere();case 2:return box();case 3:return cylinder();case 4:return plane();case 5:return slab();case rw_relay::shape_id:return relay();
      default:throw std::runtime_error("RW08_MP_SHAPE_UNSUPPORTED");}
}
// Preview-only authored UV, in metric metres; V increases down the chart.
// A slab has a separately rendered untextured backing (five faces).
struct Sample {Mesh face,backing;std::vector<float> corner_uv;float radius=105.f;};
inline void uv(Sample& s,float u_mm,float v_mm){s.corner_uv.insert(s.corner_uv.end(),{u_mm*.001f,v_mm*.001f});}
inline void quad(Mesh& m,const float (&p)[4][3]){
    const auto i=uint32_t(m.xyz.size()/3);for(const auto& v:p)vertex(m,v[0],v[1],v[2]);
    m.indices.insert(m.indices.end(),{i,i+1,i+2,i,i+2,i+3});
}
inline Sample sample(uint32_t shape,uint32_t mapping,float tile_u,float tile_v){
    if(mapping<1||mapping>2||!std::isfinite(tile_u)||!std::isfinite(tile_v)||tile_u<1.f||tile_v<1.f||tile_u>10000.f||tile_v>10000.f)
        throw std::runtime_error("RW08_MP_SAMPLE_MAPPING");
    Sample s;const bool single=mapping==1;
    if(shape==4||shape==5){
        const float u=tile_u*(single?1.f:2.f),v=tile_v*(single?1.f:2.f),x=u*.5f,y=v*.5f;
        const float z=shape==5?std::min(5.f,std::min(u,v)*.025f):0.f;
        const float p[4][3]={{-x,-y,z},{x,-y,z},{x,y,z},{-x,y,z}};
        quad(s.face,p);uv(s,0,v);uv(s,u,v);uv(s,u,0);uv(s,0,v);uv(s,u,0);uv(s,0,0);
        if(shape==5){
            // Same outward winding as box(), omit +Z (authored face).
            const float sides[5][4][3]={
                {{x,-y,-z},{x,y,-z},{x,y,z},{x,-y,z}},
                {{-x,-y,z},{-x,y,z},{-x,y,-z},{-x,-y,-z}},
                {{-x,y,-z},{-x,y,z},{x,y,z},{x,y,-z}},
                {{-x,-y,z},{-x,-y,-z},{x,-y,-z},{x,-y,z}},
                {{-x,-y,-z},{-x,y,-z},{x,y,-z},{x,-y,-z}}
            };for(const auto& side:sides)quad(s.backing,side);
        }
        s.radius=std::sqrt(x*x+y*y+z*z);return s;
    }
    if(shape==rw_relay::shape_id){
        auto m=rw_relay::build(2);
        s.face={std::move(m.xyz),std::move(m.indices)};s.radius=m.radius;
        for(size_t i=0;i<m.corner_uv_mm.size();i+=2)
            uv(s,single?float(m.corner_uv_mm[i]/m.chart_u_mm*tile_u):m.corner_uv_mm[i],
                 single?float(m.corner_uv_mm[i+1]/m.chart_v_mm*tile_v):m.corner_uv_mm[i+1]);
        return s;
    }
    s.face=make(shape);
    if(shape==2){
        // Independent, consistently oriented UV islands; no negative origin.
        const float u=single?tile_u:150.f,v=single?tile_v:150.f;
        const float corners[4][2]={{u,v},{u,0},{0,0},{0,v}};
        for(auto index:s.face.indices){const auto& c=corners[index%4];uv(s,c[0],c[1]);}
        s.radius=std::sqrt(3.f)*75.f;
    }else if(shape==3){
        constexpr uint32_t segments=48,side_vertices=2*(segments+1);
        const float u=single?tile_u:2.f*PI*76.f,v=single?tile_v:164.f;
        for(auto index:s.face.indices){
            if(index<side_vertices){uv(s,u*float(index/2)/segments,index%2?0.f:v);}
            else {const float* p=&s.face.xyz[3*index];const float a=single?tile_u:152.f,b=single?tile_v:152.f;
                uv(s,a*(p[0]/152.f+.5f),b*(p[1]>0?p[2]/152.f+.5f:.5f-p[2]/152.f));}
        }
        s.radius=std::sqrt(76.f*76.f+82.f*82.f);
    }else if(shape==1){
        constexpr uint32_t sectors=40,rings=24,bottom=1+(rings-1)*sectors;
        const float u=single?tile_u:2.f*PI*83.f,v=single?tile_v:PI*83.f;
        // Explicit per-corner seam; a pole takes the midpoint U of its two
        // neighbours, so every source triangle retains a nondegenerate chart.
        for(size_t i=0;i<s.face.indices.size();i+=3){
            float us[3]{},vs[3]{};bool pole[3]{};float lo=1.f,hi=0.f;
            for(int j=0;j<3;j++){const auto k=s.face.indices[i+j];pole[j]=k==0||k==bottom;
                if(pole[j]){vs[j]=k==0?0.f:1.f;continue;}
                us[j]=float((k-1)%sectors)/sectors;vs[j]=float(1+(k-1)/sectors)/rings;
                lo=std::min(lo,us[j]);hi=std::max(hi,us[j]);}
            const bool seam=hi-lo>.5f;float sum=0.f;int count=0;
            for(int j=0;j<3;j++)if(!pole[j]){if(seam&&us[j]<.5f)us[j]+=1.f;sum+=us[j];++count;}
            for(int j=0;j<3;j++)uv(s,u*(pole[j]?sum/static_cast<float>(count):us[j]),v*vs[j]);
        }s.radius=83.f;
    }
    return s;
}
// Resize the preview sample only. Scene UV are reconstructed from the scaled
// local geometry; authored repeat UV scale with the mesh, Single Tile does not.
// `extent_mm` is the maximum bounding-box dimension, not camera zoom.
inline Sample sized_sample(uint32_t shape,uint32_t mapping,float tile_u,float tile_v,float extent_mm){
    if(!std::isfinite(extent_mm)||extent_mm<1.f||extent_mm>10000.f||mapping>2u)throw std::runtime_error("RW08_MP_SAMPLE_EXTENT");
    Sample s;if(mapping)s=sample(shape,mapping,tile_u,tile_v);else{s.face=make(shape);s.radius=105.f;if(shape==rw_relay::shape_id){s.radius=0.f;for(size_t i=0;i<s.face.xyz.size();i+=3)s.radius=(std::max)(s.radius,std::hypot(s.face.xyz[i],s.face.xyz[i+1],s.face.xyz[i+2]));}}
    float lo[3]={1e20f,1e20f,1e20f},hi[3]={-1e20f,-1e20f,-1e20f};
    for(const Mesh* mesh:{&s.face,&s.backing})for(size_t i=0;i<mesh->xyz.size();++i){const auto j=i%3;lo[j]=std::min(lo[j],mesh->xyz[i]);hi[j]=std::max(hi[j],mesh->xyz[i]);}
    const float span=std::max({hi[0]-lo[0],hi[1]-lo[1],hi[2]-lo[2]});
    if(!(span>0.f))throw std::runtime_error("RW08_MP_SAMPLE_EXTENT");
    const float scale=extent_mm/span;
    for(Mesh* mesh:{&s.face,&s.backing})for(auto& x:mesh->xyz)x*=scale;
    if(mapping==2u)for(auto& x:s.corner_uv)x*=scale;
    s.radius*=scale;return s;
}
// Fit a camera, not a model transform, to the actual assigned original MAS
// triangles. Keep the whole scene in the depth range; adjacent owners remain
// visible. Called only after native scene/packet admission. No synthetic mesh.
template<class Draw,class Regional>
inline void assigned_camera(const Draw& draw,const Regional& regional,uint32_t owner,
    float angle,float pitch,float zoom,float vp[16],float camera[3]){
    if(owner>=regional.owner_count||draw.width<32||draw.height<32||draw.width>768||draw.height>768||
       !std::isfinite(angle)||std::abs(angle)>1000.f||!std::isfinite(pitch)||std::abs(pitch)>1.41f||
       !std::isfinite(zoom)||zoom<.35f||zoom>2.8f)throw std::runtime_error("RW08_MP_GAS_CAMERA_SCOPE");
    struct Bounds{
        std::array<double,3> lo{{std::numeric_limits<double>::infinity(),std::numeric_limits<double>::infinity(),std::numeric_limits<double>::infinity()}},hi{{-std::numeric_limits<double>::infinity(),-std::numeric_limits<double>::infinity(),-std::numeric_limits<double>::infinity()}};
        void add(const std::array<double,3>& p){for(size_t k=0;k<3;++k){if(!std::isfinite(p[k]))throw std::runtime_error("RW08_MP_GAS_CAMERA_NONFINITE");lo[k]=std::min(lo[k],p[k]);hi[k]=std::max(hi[k],p[k]);}}
    } all,selected;
    uint64_t count=0,selected_count=0;
    for(uint32_t i=0;i<draw.instance_count;++i){
        const auto& instance=draw.instances[i];const auto& mesh=draw.meshes[instance.mesh_index];const auto& row=regional.instances[i];
        const float* m=instance.model_column_major;
        for(uint32_t j=0;j<row.span_count;++j){const auto& span=regional.spans[row.first_span+j];
            count+=span.triangle_count;if(count>350000u)throw std::runtime_error("RW08_MP_GAS_GEOMETRY_BUDGET");
            if(span.owner_index==owner)selected_count+=span.triangle_count;
            for(uint64_t c=3ull*span.first_triangle;c<3ull*(uint64_t(span.first_triangle)+span.triangle_count);++c){
                const float* v=mesh.positions_xyz+3ull*mesh.indices[c];std::array<double,3> p{};
                for(size_t k=0;k<3;++k)p[k]=double(m[k])*v[0]+double(m[4+k])*v[1]+double(m[8+k])*v[2]+m[12+k];
                all.add(p);if(span.owner_index==owner)selected.add(p);
            }
        }
    }
    if(!selected_count)throw std::runtime_error("MAT_PREVIEW_REQUIRES_ASSIGNED_SCENE_GEOMETRY");
    std::array<double,3> center{},half{},extent{};
    double radius2=0,depth2=0;
    for(size_t k=0;k<3;++k){center[k]=.5*(selected.lo[k]+selected.hi[k]);half[k]=.5*(selected.hi[k]-selected.lo[k]);extent[k]=std::max(std::abs(all.lo[k]-center[k]),std::abs(all.hi[k]-center[k]));radius2+=half[k]*half[k];depth2+=extent[k]*extent[k];}
    const double radius=std::sqrt(radius2),depth=std::sqrt(depth2);
    if(!(radius>1e-6&&depth>0.&&std::isfinite(depth)))throw std::runtime_error("RW08_MP_GAS_CAMERA_BOUNDS");
    const double ca=std::cos(angle),sa=std::sin(angle),cp=std::cos(pitch),sp=std::sin(pitch);
    const double axes[3][3]={{ca,sa*sp,sa*cp},{0,cp,-sp},{-sa,ca*sp,ca*cp}};
    const double aspect=double(draw.width)/draw.height,scale=.81/radius*zoom;
    const double scales[3]={scale/std::max(1.,aspect),scale*std::min(1.,aspect),-.49/depth};
    std::fill(vp,vp+16,0.f);vp[15]=1.f;
    for(size_t k=0;k<3;++k){double offset=k==2?.5:0.;for(size_t j=0;j<3;++j){const double a=axes[k][j]*scales[k];vp[4*j+k]=float(a);offset-=a*center[j];}vp[12+k]=float(offset);camera[k]=float(center[k]+axes[2][k]*(depth+3.*radius));}
    for(size_t k=0;k<16;++k)if(!std::isfinite(vp[k]))throw std::runtime_error("RW08_MP_GAS_CAMERA_NONFINITE");
    for(size_t k=0;k<3;++k)if(!std::isfinite(camera[k]))throw std::runtime_error("RW08_MP_GAS_CAMERA_NONFINITE");
}
inline void matrices(float angle,float pitch,float zoom,uint32_t width,uint32_t height,
                     float model[16],float vp[16],float fit_radius=105.f){
    const float ca=std::cos(angle),sa=std::sin(angle),cp=std::cos(pitch),sp=std::sin(pitch);
    // Rotation Y(angle) * X(pitch) in column-major, same as material preview 0.6.
    const float m[16]={ca,0,-sa,0,sa*sp,cp,ca*sp,0,sa*cp,-sp,ca*cp,0,0,0,0,1};
    std::copy(m,m+16,model);
    std::fill(vp,vp+16,0.f);
    const float aspect=float(width)/float(height);
    const float scale=(0.81f/fit_radius)*zoom;
    vp[0]=scale/std::max(1.f,aspect);
    vp[5]=scale*std::min(1.f,aspect);
    vp[10]=-0.002f*std::min(1.f,105.f/fit_radius);vp[14]=0.5f;vp[15]=1.f;
}
}
