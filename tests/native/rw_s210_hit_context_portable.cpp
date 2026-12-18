#include "../../engine/rw_kernel_gpu/backends/d3d12_raster/rw_material_normal_frame.hlsli"
#include "../../engine/rw_kernel_gpu/backends/d3d12_raster/rw_authored_ray_corner.h"
#include <array>
#include <cstdlib>
#include <iostream>
#include <limits>
#include <cmath>
#include <cstdint>

namespace {
unsigned checks=0;
void require(bool ok,const char* diagnostic){++checks;if(!ok){std::cerr<<diagnostic<<'\n';std::exit(1);}}
struct Mesh {std::uint32_t index_count;};
bool equal3(const float* a,const float* b){return rwHitSameFinite3(a[0],a[1],a[2],b[0],b[1],b[2]);}
}
int main(){
 const auto nan=std::numeric_limits<float>::quiet_NaN(),inf=std::numeric_limits<float>::infinity();
 const std::uint32_t max=std::numeric_limits<std::uint32_t>::max();
 // Exhaustive small descriptor extents and critical uint boundary. FP64/uint64
 // oracle: shader uses subtract-before-multiply and does not wrap.
 for(std::uint32_t count=0;count<=80;++count)for(std::uint32_t corner=0;corner<=85;++corner)
     require(rwHitCornerSpanValid(count,corner)==(std::uint64_t(corner)+3u<=count),"S210 descriptor corner extent");
 const std::array<std::uint32_t,10> edges{0u,1u,2u,3u,100u,max/3u-1u,max/3u,max/3u+1u,max-2u,max};
 for(auto start:edges)for(auto primitive:edges)
     require(rwHitCornerAddressValid(start,primitive)==(std::uint64_t(start)+3ull*primitive+2u<=max),"S210 uint address overflow");
 for(auto count:edges)for(auto corner:edges)
     require(rwHitCornerSpanValid(count,corner)==(std::uint64_t(corner)+3u<=count),"S210 extreme descriptor extent");
 const unsigned addressChecks=checks;
 // Exact native root SRV stream partition, including repeated mesh instances
 // using a shared mesh offset (instances are not separate corner streams).
 const std::array<Mesh,3> meshes{{{6u},{3u},{12u}}};
 const std::array<std::uint32_t,3> offsets{{0u,6u,9u}};
 const auto ranges=[&](const std::array<Mesh,3>& m,const std::array<std::uint32_t,3>& o,std::uint64_t n){return rw_authored_ray_corner::exact_mesh_ranges(m.data(),m.size(),o.data(),o.size(),n);};
 require(ranges(meshes,offsets,21u),"S210 valid root stream");
 for(std::uint64_t n=0;n<40;++n)require(ranges(meshes,offsets,n)==(n==21u),"S210 complete root stream only");
 for(std::size_t i=0;i<offsets.size();++i)for(std::uint32_t j=0;j<=22u;++j){auto o=offsets;o[i]=j;require(ranges(meshes,o,21u)==(j==offsets[i]),"S210 gap/overlap/swapped root ranges");}
 for(std::size_t i=0;i<meshes.size();++i)for(std::uint32_t j=0;j<=24u;++j){auto m=meshes;m[i].index_count=j;require(ranges(m,offsets,21u)==(j==meshes[i].index_count),"S210 incorrect mesh primitive count");}
 require(!rw_authored_ray_corner::exact_mesh_ranges(meshes.data(),meshes.size(),offsets.data(),2u,21u),"S210 missing offset");
 require(!ranges(meshes,offsets,std::uint64_t(max)+1u),"S210 root uint count overflow");
 const unsigned nativeChecks=checks-addressChecks;
 // Barycentrics and real carrier interpolation. Native V3 stores metric UV0
 // and affine gradient in UV-mm / local-mm, with a signed authored frame.
 const float uv[3][2]={{0.25f,-0.125f},{0.75f,-0.125f},{0.25f,0.875f}};
 const float du[3]={0.001f,0.0f,0.0f},dv[3]={0.0f,0.002f,0.0f};
 const rw_material_chart::Frame frame{{1.0f,0.0f,0.0f},{0.0f,-1.0f,0.0f}};
 const float tangents[3][4]={{1.0f,0.0f,0.0f,-1.0f},{0.0f,1.0f,0.0f,-1.0f},{1.0f,0.0f,0.0f,-1.0f}};
 std::array<rw_authored_ray_corner::CornerV3,3> c{};
 for(std::size_t i=0;i<3;++i)c[i]=rw_authored_ray_corner::corner(rw_material_chart::corner_v2(uv[i],3u,frame,du,dv),tangents[i]);
 for(const auto& v:c){
     require(rwHitChartTagValid(v.uv.axis,v.authored_sign),"S210 native chart tag");
     require(equal3(c[0].uv.frame.tangent,v.uv.frame.tangent)&&equal3(c[0].uv.frame.bitangent,v.uv.frame.bitangent)&&equal3(c[0].uv.du,v.uv.du)&&equal3(c[0].uv.dv,v.uv.dv),"S210 shared per-triangle frame/gradient");
 }
 for(unsigned i=0;i<=100u;++i)for(unsigned j=0;j<=100u-i;++j){
     const float y=float(i)/100.0f,z=float(j)/100.0f,x=1.0f-y-z;
     require(rwHitBaryValid(x,y,z),"S210 valid edge/interior barycentric");
     const auto u=rwHitInterpolate(c[0].uv.u,c[1].uv.u,c[2].uv.u,x,y,z);
     const auto v=rwHitInterpolate(c[0].uv.v,c[1].uv.v,c[2].uv.v,x,y,z);
     require(std::abs(double(u)-(0.25+0.5*double(y)))<=2.0e-7&&std::abs(double(v)-(-0.125+double(z)))<=2.0e-7,"S210 metric UV interpolation");
     const float tx=rwHitInterpolate(c[0].shading_tangent[0],c[1].shading_tangent[0],c[2].shading_tangent[0],x,y,z);
     const float ty=rwHitInterpolate(c[0].shading_tangent[1],c[1].shading_tangent[1],c[2].shading_tangent[1],x,y,z);
     require(std::abs(double(tx)-(1.0-double(y)))<=2.0e-7&&ty==y,"S210 authored tangent interpolation without renormalizing source weights");
 }
 require(rwHitBaryValid(-1.0e-7f,0.5f,0.5000001f),"S210 hardware edge epsilon");
 for(const auto& v:std::array<std::array<float,3>,8>{{{{nan,0.f,1.f}},{{inf,0.f,0.f}},{{-0.01f,0.5f,0.51f}},{{0.5f,0.5f,0.5f}},{{0.f,0.f,0.f}},{{1.001f,0.f,0.f}},{{0.f,-inf,1.f}},{{0.2f,0.2f,0.2f}}}})
     require(!rwHitBaryValid(v[0],v[1],v[2]),"S210 corrupt barycentric");
 for(std::uint32_t axis=0;axis<6u;++axis)for(float sign:{-1.f,0.f,1.f,0.5f,nan,inf})
     require(rwHitChartTagValid(axis,sign)==(axis<=3u&&(sign==0.f||(axis==3u&&(sign==-1.f||sign==1.f)))),"S210 chart/sign domain");
 const float d[3]={2.f,-3.f,0.f};const auto delta=rw_material_chart::chart_delta(c[0].uv,d);
 require(std::abs(delta[0]-2.f)<1e-6f&&std::abs(delta[1]+6.f)<1e-6f,"S210 authored chart differential UV-mm");
 require(!rwHitSameFinite3(1,0,0,1,1,0)&&!rwHitSameFinite3(nan,0,0,nan,0,0)&&!rwHitSameFinite3(inf,0,0,inf,0,0),"S210 invalid triangle frame agreement");
 const unsigned interpolateChecks=checks-addressChecks-nativeChecks;
 // Validate actual shared scalar plane classifier. Numerical oracle uses
 // independently computed cos(theta); same scale-independent grazing policy.
 for(float g:{0.001f,0.1f,1.f,10.f,100.f})for(float len:{0.001f,0.1f,1.f,10.f,100.f})for(float cosine:{-1.f,-0.1f,-0.00002f,-0.000001f,0.f,0.000001f,0.00002f,0.1f,1.f}){
     float denom=g*len*cosine;
     const auto expected=std::abs(double(cosine))<=1e-5?RW_HIT_PLANE_COARSE:RW_HIT_PLANE_PROJECT;
     require(rwHitPlaneState(g*g,len,denom)==expected,"S210 plane classification invariant to transform scale/orientation");
 }
 require(rwHitPlaneState(0.f,1.f,0.f)==RW_HIT_PLANE_COARSE,"S210 finite chart degeneracy coarse LOD");
 for(float invalid:{nan,inf,-inf}){
     require(rwHitPlaneState(invalid,1.f,1.f)==RW_HIT_PLANE_INVALID,"S210 corrupt geometry plane");
     require(rwHitPlaneState(1.f,invalid,1.f)==RW_HIT_PLANE_INVALID,"S210 corrupt ray length");
     require(rwHitPlaneState(1.f,1.f,invalid)==RW_HIT_PLANE_INVALID,"S210 corrupt projection denominator");
     require(!rwHitDirectionScalarValid(invalid,1.f,0.f),"S210 invalid normal/direction");
     require(!rwHitRawSampleValid(0.f,1.f,0.f,invalid)&&!rwHitRawSampleValid(0.f,invalid,0.f,1.f),"S210 invalid raw texture");
 }
 require(rwHitPlaneState(1.f,0.f,0.f)==RW_HIT_PLANE_INVALID&&rwHitPlaneState(-1.f,1.f,1.f)==RW_HIT_PLANE_INVALID,"S210 invalid direction or geometry magnitude");
 require(rwHitDirectionScalarValid(1e-8f,0.f,0.f)&&rwHitDirectionScalarValid(1.f,1.f,0.f)&&!rwHitDirectionScalarValid(0.f,0.f,0.f)&&!rwHitDirectionScalarValid(std::numeric_limits<float>::max(),1.f,0.f),"S210 finite scaled direction vs overflow");
 require(!rwHitRawSampleValid(1.f,0.f,1.f,-1.f)&&rwHitRawSampleValid(1.f,0.f,1.f,1.f)&&rwHitRawSampleValid(1.f,0.f,1.f,0.f),"S210 raw alpha sentinel separate from canonical value W");
 const unsigned planeChecks=checks-addressChecks-nativeChecks-interpolateChecks;
 std::cout<<"[PASS] S210 shared hit arithmetic / native ranges: address="<<addressChecks<<" native="<<nativeChecks<<" interpolation="<<interpolateChecks<<" plane/sample="<<planeChecks<<" total="<<checks<<'\n';
}
