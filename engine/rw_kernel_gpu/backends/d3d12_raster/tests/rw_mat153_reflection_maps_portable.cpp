#include "../rw_beauty_reflection_maps.h"
#include "../rw_raster_autosmooth.h"
#include <cassert>
#include <cmath>
#include <cstdio>
#include <cstring>
using V=std::array<double,3>;
static V add(V a,V b){return {a[0]+b[0],a[1]+b[1],a[2]+b[2]};}
static V scale(V a,double s){return {a[0]*s,a[1]*s,a[2]*s};}
static V sub(V a,V b){return add(a,scale(b,-1));}
static double dot(V a,V b){return a[0]*b[0]+a[1]*b[1]+a[2]*b[2];}
static V normalize(V a){return scale(a,1/std::sqrt(dot(a,a)));}
static V reflect(V a,V n){return sub(a,scale(n,2*dot(a,n)));}
static V intersect(V o,V d,V plane,V n){return add(o,scale(d,dot(n,sub(plane,o))/dot(n,d)));}
int main(){
    using namespace rw_beauty_reflection_maps;
    static_assert(map_slot==11&&corner_slot==12&&image_slot==13&&dynamic_slot==125&&property_index_slot==134&&descriptor_count==135);
    RwRasterMaterialInstanceV6 packet{};
    for(auto& slot:packet.slots)slot={RW_RASTER_BASE_COLOR_NONE,0.f,0u};
    assert(!has_maps(packet));
    for(uint32_t i=0;i<5;++i){packet.slots[i]={i,100.f+static_cast<float>(i),0u};assert(has_maps(packet));packet.slots[i]={RW_RASTER_BASE_COLOR_NONE,0.f,0u};}
    // Shared real derived mesh with an unrelated first triangle; offset plus
    // primitive index addresses the same three UV/frame corners as raster.
    const float vertices[]={0,0,0,0,100,0,0,0,100, 0,0,10,100,0,10,0,100,10};
    const uint32_t indices[]={0,1,2,3,4,5};
    auto mesh=rw_raster_autosmooth::build(vertices,6,indices,6);
    std::vector<rw_material_chart::Corner> corners;
    for(size_t i=0;i<mesh.vertices.size();++i){const auto& v=mesh.vertices[i];corners.push_back(rw_material_chart::corner(v.uv_metric,mesh.material_chart_axes[i/3],v.material_frame));}
    const uint32_t instanceOffset=0,primitiveIndex=1,base=instanceOffset+primitiveIndex*3;
    const double weights[]={.5,.2,.3};double u=0,v=0;
    for(uint32_t j=0;j<3;++j){const auto& c=corners[base+j];u+=weights[j]*c.u;v+=weights[j]*c.v;assert(c.axis==2u);assert(std::memcmp(&c.frame,&mesh.vertices[base+j].material_frame,sizeof(c.frame))==0);}
    assert(std::abs(u-.02)<1e-7&&std::abs(v+.03)<1e-7);
    // First-order footprint from local planar receiver and reflected direction
    // differences; verify against an independent adjacent ray-plane hit.
    const V origin{1,2,0},eye{0,0,100},n{0,0,1},plane{0,0,35},geom=normalize(V{.2,.1,1});
    const V d=reflect(normalize(sub(origin,eye)),n);
    const double t=dot(geom,sub(plane,origin))/dot(geom,d);
    const V center=intersect(origin,d,plane,geom);
    for(V shift:{V{.001,0,0},V{0,.001,0},V{.001,.001,0}}){
        const V o2=add(origin,shift),d2=reflect(normalize(sub(o2,eye)),n);
        const V delta=add(shift,scale(sub(d2,d),t));
        const V projected=sub(delta,scale(d,dot(geom,delta)/dot(geom,d)));
        const V expected=sub(intersect(o2,d2,plane,geom),center);
        assert(std::sqrt(dot(sub(projected,expected),sub(projected,expected)))<1e-6);
    }
    std::puts("MAT153 reflection map ABI, shared corner data, planar reflected footprint: PASS");
}
