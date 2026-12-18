#pragma once
// CLOS-I3: renderer-private source-to-hit admission. No new material authority,
// GPU ABI or shader-side context object. All ranges are in source corner order.
#include "rw_authored_ray_corner.h"
#include <cstddef>
#include <cstring>
#include <limits>
#include <type_traits>
#include <vector>
namespace rw_material_hit_provenance {
inline bool finite_values(const float* v,size_t n) noexcept {
    if(!v)return false;
    for(size_t i=0;i<n;++i)if(!std::isfinite(v[i]))return false;
    return true;
}
// Check the actual expanded raster stream before upload. A shape-compatible
// corner permutation is not an admitted mapping to the original BLAS indices.
// Coincident vertices can share positions; stable semantic UID remains MAS-owned.
template<class Mesh,class Derived> inline bool source_corner_order(const Mesh& mesh,const Derived& d) noexcept {
    if(!mesh.positions_xyz||!mesh.indices||!mesh.vertex_count||!mesh.index_count||mesh.index_count%3u||
       d.indices.size()!=mesh.index_count||d.vertices.size()!=mesh.index_count||
       d.face_groups.size()!=mesh.index_count/3u||d.material_chart_axes.size()!=mesh.index_count/3u)return false;
    for(size_t t=0;t<d.face_groups.size();++t)
        if(!d.face_groups[t]||d.material_chart_axes[t]>3u)return false;
    for(size_t j=0;j<mesh.index_count;++j){
        const auto src=mesh.indices[j];const auto& v=d.vertices[j];
        if(src>=mesh.vertex_count||d.indices[j]!=j||
           !finite_values(v.xyz,3)||!finite_values(v.normal,3)||!finite_values(v.uv_metric,2)||
           !finite_values(v.material_frame.tangent,3)||!finite_values(v.material_frame.bitangent,3)||
           std::memcmp(v.xyz,mesh.positions_xyz+size_t(src)*3u,3u*sizeof(float)))return false;
        const auto axis=d.material_chart_axes[j/3u];
        if(axis<3u){const auto expected=rw_material_chart::metric_uv0(v.xyz,axis);
            if(std::memcmp(expected.data(),v.uv_metric,2u*sizeof(float)))return false;
        }
    }
    return true;
}
// Authoring owns the original corner UV values and unit policy. The derived
// metric stream must not silently use a dominant-axis chart for authored UV.
template<class Derived> inline bool authored_uv_order(const Derived& d,const float* uv,size_t floats,double factor) noexcept {
    if(!uv||d.vertices.size()>SIZE_MAX/2u||floats!=2u*d.vertices.size()||
       !std::isfinite(factor)||factor<=0.0||d.material_chart_axes.size()!=d.vertices.size()/3u)return false;
    for(auto axis:d.material_chart_axes)if(axis!=3u)return false;
    for(size_t j=0;j<d.vertices.size();++j)for(size_t k=0;k<2u;++k){
        const double value=double(uv[2u*j+k])*factor;
        if(!std::isfinite(value)||std::abs(value)>(std::numeric_limits<float>::max)())return false;
        const float metric=static_cast<float>(value);
        if((value!=0.0&&metric==0.f)||std::memcmp(&metric,&d.vertices[j].uv_metric[k],sizeof(float)))return false;
    }
    return true;
}
struct HitAddress {uint32_t mesh=0,corner=0,primitive=0;};
// GeometryIndex==0 is an explicit current native BLAS contract. Do not infer
// a multi-geometry offset or confuse transient InstanceID with a semantic UID.
template<class Mesh,class Instance> inline bool hit_address(const Mesh* meshes,size_t mesh_count,
        const Instance* instances,size_t instance_count,const uint32_t* offsets,size_t offset_count,
        uint64_t corner_count,uint32_t instance,uint32_t geometry,uint32_t primitive,HitAddress& out) noexcept {
    out={};
    if(!meshes||!instances||!offsets||offset_count!=mesh_count||instance>=instance_count||geometry||corner_count>UINT32_MAX)return false;
    const uint32_t m=instances[instance].mesh_index;
    if(m>=mesh_count)return false;
    const uint64_t n=meshes[m].index_count,first=offsets[m];
    if(!n||n%3u||primitive>=n/3u||first>corner_count||n>corner_count-first)return false;
    out={m,uint32_t(first+3ull*primitive),primitive};return true;
}
template<class Mesh,class Instance> inline bool stream_layout(const Mesh* meshes,size_t mesh_count,
        const Instance* instances,size_t instance_count,const uint32_t* offsets,size_t offset_count,
        size_t normal_floats,size_t group_count,size_t rt_corners,size_t reflected_corners,
        bool need_rt,bool need_reflected) noexcept {
    if(!instances||!instance_count||!normal_floats||normal_floats%9u||group_count!=normal_floats/9u)return false;
    const uint64_t count=normal_floats/3u;
    if(!rw_authored_ray_corner::exact_mesh_ranges(meshes,mesh_count,offsets,offset_count,count)||
       rt_corners!=(need_rt?count:0u)||reflected_corners!=(need_reflected?count:0u))return false;
    for(size_t m=0;m<mesh_count;++m)if(!meshes[m].index_count)return false;
    for(size_t i=0;i<instance_count;++i){HitAddress a{};
        if(i>UINT32_MAX||!hit_address(meshes,mesh_count,instances,instance_count,offsets,offset_count,count,uint32_t(i),0u,0u,a))return false;
        if(!hit_address(meshes,mesh_count,instances,instance_count,offsets,offset_count,count,uint32_t(i),0u,meshes[a.mesh].index_count/3u-1u,a))return false;
    }
    return true;
}
// Validate the real t1 packed addressing contract against the original MAS
// transient owner partition. Optics sidecars may exist between spans/owners;
// their physical values remain the existing optical packer's responsibility.
template<class Draw,class Surface,class Regional> inline bool packed_routes(const Draw& draw,const std::vector<uint32_t>& offsets,
        const std::vector<Surface>& rows,const Regional* regional) noexcept {
    const size_t count=draw.instance_count;
    if(!draw.instances||!draw.meshes||!count||offsets.size()!=draw.mesh_count||rows.size()<count||rows.size()>16777216u)return false;
    if(!regional&&rows.size()!=count)return false;
    size_t owner_base=0,span_count=0;
    if(regional){
        if(regional->instance_count!=count||!regional->instances||!regional->spans||!regional->owner_count||
           regional->owner_count>rows.size()-count)return false;
        owner_base=rows.size()-regional->owner_count;span_count=regional->span_count;
        if(span_count>owner_base-count)return false;
    }
    size_t next_span=0;
    for(size_t i=0;i<count;++i){
        const uint32_t mesh=draw.instances[i].mesh_index;const auto& h=rows[i];
        if(mesh>=draw.mesh_count||h.normalStart!=offsets[mesh])return false;
        if(!regional){if(h.roughCoat[3]==-1.f)return false;continue;}
        const auto& src=regional->instances[i];
        if(src.mesh_index!=mesh||!src.primitive_count||uint64_t(src.primitive_count)*3u!=draw.meshes[mesh].index_count||
           src.first_span!=next_span||!src.span_count||src.span_count>span_count-next_span||
           h.roughCoat[3]!=-1.f||h.baseMetallic[0]!=float(rows.size())||h.baseMetallic[1]!=float(regional->owner_count)||
           h.padding[0]!=count+src.first_span||h.padding[1]!=src.span_count||h.padding[2]!=src.primitive_count)return false;
        uint32_t next_primitive=0;
        for(size_t j=0;j<src.span_count;++j){
            const auto& s=regional->spans[next_span+j];const auto& p=rows[count+next_span+j];
            if(s.first_triangle!=next_primitive||!s.triangle_count||s.triangle_count>src.primitive_count-next_primitive||
               s.owner_index>=regional->owner_count||p.padding[0]!=s.first_triangle||p.padding[1]!=s.triangle_count||
               p.padding[2]!=s.owner_index||p.normalStart!=owner_base+s.owner_index)return false;
            next_primitive+=s.triangle_count;
        }
        if(next_primitive!=src.primitive_count)return false;
        next_span+=src.span_count;
    }
    return !regional||next_span==span_count;
}
// Generation is a private exact immutable-stream proof, not scene_revision or
// a digest. Unknown generation never grants reuse. Each GPU bank owns its key.
struct StreamBinding {
    uint64_t generation=0,bytes=0;
    bool matches(uint64_t expected,uint64_t extent)const noexcept {
        return expected&&generation==expected&&extent&&bytes==extent;
    }
};
template<class T> inline bool same_records(const std::vector<T>& a,const std::vector<T>& b) noexcept {
    static_assert(std::is_trivially_copyable<T>::value,"exact POD records only");
    return a.size()==b.size()&&(a.empty()||std::memcmp(a.data(),b.data(),a.size()*sizeof(T))==0);
}
// Validate the actual D3D12 instance descriptor at the production binding seam;
// portable fake descriptor tests exercise the same implementation.
template<class Instance,class Desc> inline bool instance_binding(const Instance& source,const Desc& desc,uint32_t id,uint64_t blas) noexcept {
    if(!blas||desc.InstanceID!=id||desc.InstanceMask!=255u||desc.InstanceContributionToHitGroupIndex||desc.Flags||desc.AccelerationStructure!=blas)return false;
    for(size_t row=0;row<3;++row)for(size_t col=0;col<4;++col)
        if(!std::isfinite(source.model_column_major[col*4u+row])||desc.Transform[row][col]!=source.model_column_major[col*4u+row])return false;
    return true;
}
}
