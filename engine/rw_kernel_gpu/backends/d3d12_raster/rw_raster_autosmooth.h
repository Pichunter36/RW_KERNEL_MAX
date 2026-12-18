#pragma once
// RW_KERNEL_GPU / GEOM-NORMALS-1. Canonical derived WORKING shading normals.
// The public RwRasterMeshV1 ABI continues to accept positions + indices only.
// No authored normals, mesh resource, edge IDs, or RK Document mutation.
// A vertex may have different normals on different triangle corners: this is
// necessary to retain hard Box/cap transitions while smoothing Cylinder sides.
// This provider is shared by Raster and legacy DXR; RT Beauty Progressive
// already consumes its per-corner output through the raster frame.
// This header deliberately has NO Windows/D3D12 dependencies for portable QA.
#include "rw_material_chart.h"
#include <algorithm>
#include <array>
#include <cmath>
#include <cstdint>
#include <map>
#include <stdexcept>
#include <unordered_map>
#include <utility>
#include <vector>

namespace rw_raster_autosmooth {
constexpr double kWorkingSmoothDegrees=25.0;
struct Vertex {
    float xyz[3];
    float normal[3];
    float uv_metric[2];
    rw_material_chart::Frame material_frame;
};
static_assert(sizeof(Vertex)==56,"internal packed GPU vertex stride");
struct Mesh {
    std::vector<Vertex> vertices; // per triangle corner, hard edges split here
    std::vector<uint32_t> indices; // sequential; source mesh/indices remain untouched
    // RT_AA_0C.5: local 1-based crease-connected triangle island IDs.
    // These are DERIVED and preserve the source mesh and triangle ordering.
    std::vector<uint32_t> face_groups;
    std::vector<uint8_t> material_chart_axes; // one canonical axis per source triangle
    // Renderer-private conservative proof: closed, consistently wound, outward
    // oriented mesh. Unknown/open/degenerate/multi-sided surfaces remain two-sided.
    bool closed_outward=false;
};
struct Face {
    std::array<uint32_t,3> welded;
    std::array<double,3> normal;
    std::array<double,3> area_vector;
    std::array<double,3> corner_angles; // radians at welded triangle corners
};
inline double dot(const std::array<double,3>& a,const std::array<double,3>& b){
    return a[0]*b[0]+a[1]*b[1]+a[2]*b[2];
}
inline std::array<double,3> cross(const std::array<double,3>& a,const std::array<double,3>& b){
    return {a[1]*b[2]-a[2]*b[1],a[2]*b[0]-a[0]*b[2],a[0]*b[1]-a[1]*b[0]};
}
// Deterministic provisional metric UV0: box-projected per triangle using
// geometric normal, not smoothed normal. Positive axes share the same chart
// orientation across coplanar triangles. No canonical UV editing or tangents.
inline std::array<float,2> metric_uv0(const float* xyz,const std::array<double,3>& normal){
    return rw_material_chart::metric_uv0(xyz,rw_material_chart::dominant_axis(normal));
}
inline Mesh build(const float* positions,uint32_t vertex_count,
                  const uint32_t* indices,uint32_t index_count,
                  double degrees=kWorkingSmoothDegrees){
    if(!positions||!indices||!vertex_count||index_count%3!=0||!index_count||
       !std::isfinite(degrees)||degrees<1.0||degrees>89.0||
       index_count>6'000'000u||vertex_count>2'000'000u)
       throw std::runtime_error("RW_RASTER_AUTOSMOOTH_INPUT_INVALID");
    const double cos_limit=std::cos(degrees*3.14159265358979323846/180.0);
    // Exact f32-position welding is only a *derived shading* operation; it
    // does not weld source vertices and it never changes topology or edge IDs.
    std::map<std::array<float,3>,uint32_t> positions_to_weld;
    std::vector<uint32_t> weld(vertex_count);
    for(uint32_t i=0;i<vertex_count;++i){
        std::array<float,3> key={positions[3u*i],positions[3u*i+1],positions[3u*i+2]};
        for(auto& x:key){
            if(!std::isfinite(x))throw std::runtime_error("RW_RASTER_AUTOSMOOTH_NONFINITE");
            if(x==0.0f)x=0.0f; // -0/+0 canonical
        }
        auto [it,inserted]=positions_to_weld.emplace(key,static_cast<uint32_t>(positions_to_weld.size()));
        (void)inserted;
        weld[i]=it->second;
    }
    const size_t face_count=index_count/3;
    // Use a translation-invariant signed volume to reject inside-out shells.
    // This does not modify or re-wind authoritative input triangles.
    const std::array<double,3> origin={positions[0],positions[1],positions[2]};
    std::array<double,3> bounds_min=origin,bounds_max=origin;
    for(uint32_t i=0;i<vertex_count;++i)
        for(int k=0;k<3;++k){
            const double x=positions[3u*i+k];
            bounds_min[k]=std::min(bounds_min[k],x);
            bounds_max[k]=std::max(bounds_max[k],x);
        }
    double signed_volume6=0.0;
    std::vector<Face> faces;
    faces.reserve(face_count);
    std::vector<std::vector<uint32_t>> incident(positions_to_weld.size());
    std::unordered_map<uint64_t,std::vector<uint32_t>> edge_faces;
    edge_faces.reserve(face_count*2);
    const auto edge_key=[](uint32_t a,uint32_t b)->uint64_t{
        if(a>b)std::swap(a,b);
        return (uint64_t(a)<<32)|b;
    };
    for(uint32_t t=0;t<face_count;++t){
        const uint32_t a=indices[3u*t],b=indices[3u*t+1],c=indices[3u*t+2];
        if(a>=vertex_count||b>=vertex_count||c>=vertex_count||
           weld[a]==weld[b]||weld[b]==weld[c]||weld[c]==weld[a])
           throw std::runtime_error("RW_RASTER_AUTOSMOOTH_TRIANGLE_INVALID");
        const auto point=[&](uint32_t id)->std::array<double,3>{
            return {positions[3u*id],positions[3u*id+1],positions[3u*id+2]};
        };
        const auto p=point(a),q=point(b),r=point(c);
        const std::array<double,3> ab={q[0]-p[0],q[1]-p[1],q[2]-p[2]};
        const std::array<double,3> ac={r[0]-p[0],r[1]-p[1],r[2]-p[2]};
        const auto area=cross(ab,ac);
        const double len=std::sqrt(dot(area,area));
        if(!std::isfinite(len)||len<1e-25)
            throw std::runtime_error("RW_RASTER_AUTOSMOOTH_DEGENERATE");
        // Angle weights are independent of triangulation diagonals. A
        // cylindrical quad split into two triangles gives different triangle
        // counts at its top/bottom corners; area/uniform weights bias the
        // interpolated normal longitudinally, visible as metallic streaks.
        const std::array<std::array<double,3>,3> corner_points{p,q,r};
        std::array<double,3> corner_angles{};
        for(uint32_t k=0;k<3u;++k){
            const auto& v=corner_points[k];
            const auto& other_a=corner_points[(k+1u)%3u];
            const auto& other_b=corner_points[(k+2u)%3u];
            const std::array<double,3> va{other_a[0]-v[0],other_a[1]-v[1],other_a[2]-v[2]};
            const std::array<double,3> vb{other_b[0]-v[0],other_b[1]-v[1],other_b[2]-v[2]};
            const auto cp=cross(va,vb);
            corner_angles[k]=std::atan2(std::sqrt(dot(cp,cp)),dot(va,vb));
        }
        Face face{{weld[a],weld[b],weld[c]},
                  {area[0]/len,area[1]/len,area[2]/len},area,corner_angles};
        faces.push_back(face);
        const std::array<double,3> shifted={p[0]-origin[0],p[1]-origin[1],p[2]-origin[2]};
        signed_volume6+=dot(shifted,cross(
            {q[0]-origin[0],q[1]-origin[1],q[2]-origin[2]},
            {r[0]-origin[0],r[1]-origin[1],r[2]-origin[2]}));
        for(const auto w:face.welded)incident[w].push_back(t);
        for(uint32_t e=0;e<3;++e){
            const auto x=face.welded[e],y=face.welded[(e+1)%3];
            edge_faces[edge_key(x,y)].push_back(t);
        }
    }
    // HF2-I: topology classification reuses the exact welding and edge
    // incidence already required by autosmooth. No second geometry traversal
    // or separate authority. An edge must occur twice with opposite direction.
    // A strictly positive signed volume is required for outward orientation.
    bool closed_consistent=true;
    for(const auto& entry:edge_faces){
        const auto& neighbors=entry.second;
        if(neighbors.size()!=2u){closed_consistent=false;break;}
        const auto edge_direction=[&](uint32_t face_id)->int{
            const auto& f=faces[face_id].welded;
            for(uint32_t e=0;e<3;++e){
                const uint32_t a=f[e],b=f[(e+1u)%3u];
                if(edge_key(a,b)==entry.first)return a<b?1:-1;
            }
            return 0;
        };
        if(edge_direction(neighbors[0])+edge_direction(neighbors[1])!=0){
            closed_consistent=false;break;
        }
    }
    const double bounds_volume=(bounds_max[0]-bounds_min[0])*
        (bounds_max[1]-bounds_min[1])*(bounds_max[2]-bounds_min[2]);
    const bool closed_outward=closed_consistent &&
        std::isfinite(signed_volume6) && std::isfinite(bounds_volume) &&
        bounds_volume>0.0 && signed_volume6>6.0e-10*bounds_volume;
    // Opposite face across an actual shared edge; point contacts are not a
    // smoothing connection. Non-manifold edges do not propagate smoothing.
    std::vector<std::array<int32_t,3>> neighbor(face_count,{-1,-1,-1});
    for(uint32_t t=0;t<face_count;++t){
        for(uint32_t e=0;e<3;++e){
            const auto& f=faces[t];
            const auto& adj=edge_faces.at(edge_key(f.welded[e],f.welded[(e+1)%3]));
            if(adj.size()==2)neighbor[t][e]=static_cast<int32_t>(adj[0]==t?adj[1]:adj[0]);
        }
    }
    // RT_AA_0C.5: derive connected smooth islands from the same face
    // normals and shared-edge adjacency already needed by autosmooth.
    // A true shared manifold edge with opposite winding is required.
    std::vector<uint32_t> parent(face_count);
    for(uint32_t t=0;t<face_count;++t)parent[t]=t;
    const auto root_of=[&](uint32_t first){
        uint32_t t=first;
        while(parent[t]!=t){parent[t]=parent[parent[t]];t=parent[t];}
        return t;
    };
    for(uint32_t t=0;t<face_count;++t){
        for(uint32_t e=0;e<3u;++e){
            const int32_t adjacent=neighbor[t][e];
            if(adjacent<0||uint32_t(adjacent)<=t)continue;
            const auto& face=faces[t].welded;
            const uint32_t edgeA=face[e],edgeB=face[(e+1u)%3u];
            const auto& peer=faces[uint32_t(adjacent)].welded;
            bool reversed=false;
            for(uint32_t j=0;j<3u;++j){
                if(peer[j]==edgeB&&peer[(j+1u)%3u]==edgeA){reversed=true;break;}
            }
            if(!reversed)continue;
            if(dot(faces[t].normal,faces[uint32_t(adjacent)].normal)<cos_limit)continue;
            uint32_t a=root_of(t),b=root_of(uint32_t(adjacent));
            if(a!=b){if(a>b)std::swap(a,b);parent[b]=a;}
        }
    }
    std::vector<uint32_t> groups(face_count,0u),root_labels(face_count,0u);
    uint32_t next_group=1u; // zero always invalid
    for(uint32_t t=0;t<face_count;++t){
        const uint32_t root=root_of(t);
        if(root_labels[root]==0u)root_labels[root]=next_group++;
        groups[t]=root_labels[root];
    }
    // Large planar fans (e.g. a tessellated Cylinder cap center) reuse one
    // area-weighted normal rather than repeating O(N^2) traversal per corner.
    std::vector<uint8_t> coplanar(incident.size(),0);
    std::vector<std::array<double,3>> coplanar_normal(incident.size());
    for(size_t w=0;w<incident.size();++w){
        const auto& fan=incident[w];
        if(fan.empty())continue;
        auto sum=std::array<double,3>{0,0,0};
        bool flat=true;
        const auto& first=faces[fan.front()].normal;
        for(const uint32_t t:fan){
            const auto& f=faces[t];
            if(dot(first,f.normal)<0.9999999)flat=false;
            for(int axis=0;axis<3;++axis)sum[axis]+=f.area_vector[axis];
        }
        if(flat){
            const double length=std::sqrt(dot(sum,sum));
            if(length>1e-25){
                coplanar[w]=1;
                coplanar_normal[w]={sum[0]/length,sum[1]/length,sum[2]/length};
            }
        }
    }
    Mesh out;
    out.closed_outward=closed_outward;
    out.vertices.resize(index_count);
    out.indices.resize(index_count);
    out.face_groups=std::move(groups);
    out.material_chart_axes.resize(face_count);
    std::vector<uint32_t> visited(face_count,0);
    std::vector<uint32_t> stack;
    stack.reserve(128);
    uint32_t epoch=0;
    for(uint32_t t=0;t<face_count;++t){
        const auto& base=faces[t];
        const uint32_t chart=rw_material_chart::dominant_axis(base.normal);
        out.material_chart_axes[t]=static_cast<uint8_t>(chart);
        const auto material_frame=rw_material_chart::frame(positions+3u*indices[t*3u],
            positions+3u*indices[t*3u+1u],positions+3u*indices[t*3u+2u],chart);
        for(uint32_t corner=0;corner<3;++corner){
            const uint32_t source=indices[t*3+corner];
            const uint32_t w=base.welded[corner];
            std::array<double,3> average{};
            if(coplanar[w])average=coplanar_normal[w];
            else {
                const uint32_t stamp=++epoch;
                visited[t]=stamp;
                stack.clear();stack.push_back(t);
                auto sum=std::array<double,3>{0,0,0};
                size_t visited_count=0;
                while(!stack.empty()){
                    const auto next=stack.back();stack.pop_back();
                    const auto& f=faces[next];
                    // Use the actual angle at this welded corner, NOT the
                    // whole face area. This avoids quad-diagonal bias while
                    // retaining the same edge-connected crease groups.
                    for(uint32_t local=0;local<3u;++local){
                        if(f.welded[local]!=w)continue;
                        for(int axis=0;axis<3;++axis)
                            sum[axis]+=f.normal[axis]*f.corner_angles[local];
                        break;
                    }
                    ++visited_count;
                    // Degenerate huge nonplanar fans are bounded. Surface
                    // stays valid via face normal rather than timing out.
                    if(visited_count>1024){sum=base.normal;break;}
                    for(uint32_t e=0;e<3;++e){
                        if(f.welded[e]!=w&&f.welded[(e+1)%3]!=w)continue;
                        const int32_t candidate=neighbor[next][e];
                        if(candidate<0||visited[candidate]==stamp)continue;
                        if(dot(base.normal,faces[candidate].normal)<cos_limit)continue;
                        visited[candidate]=stamp;
                        stack.push_back(static_cast<uint32_t>(candidate));
                    }
                }
                const double length=std::sqrt(dot(sum,sum));
                average=length>1e-25?
                    std::array<double,3>{sum[0]/length,sum[1]/length,sum[2]/length}:
                    base.normal;
            }
            auto& v=out.vertices[t*3+corner];
            for(int axis=0;axis<3;++axis){
                v.xyz[axis]=positions[3u*source+axis];
                v.normal[axis]=static_cast<float>(average[axis]);
            }
            const auto uv=rw_material_chart::metric_uv0(v.xyz,chart);v.uv_metric[0]=uv[0];v.uv_metric[1]=uv[1];
            v.material_frame=material_frame;
            out.indices[t*3+corner]=t*3+corner;
        }
    }
    return out;
}
} // namespace rw_raster_autosmooth
