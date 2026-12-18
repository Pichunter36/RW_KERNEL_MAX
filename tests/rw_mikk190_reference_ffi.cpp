#include "../engine/rw_material_system/native/mikk/rw_mikk_ffi.h"
#include "../engine/rw_material_system/native/mikk/rw_mikk_corner_adapter.h"
#include <cassert>
#include <iostream>
#include <limits>
using namespace rw_mikk_corner;
static int run(const Input& in,std::vector<float>& out){
 return rw_mikk_generate_v1(in.positions_mm.data(),static_cast<uint32_t>(in.positions_mm.size()/3),
  in.indices.data(),static_cast<uint32_t>(in.indices.size()),in.uv.data(),in.normals.data(),out.data(),static_cast<uint32_t>(out.size()));
}
static bool near(float a,float b){return std::abs(a-b)<1e-5f;}
int main(){
 Input in{{0,0,0,100,0,0,0,100,0,100,100,0},{0,1,2,1,3,2},
 {0,0,1,0,0,1, 0,0,1,0,1,1},
 {0,0,1,0,0,1,0,0,1,0,0,1,0,0,1,0,0,1}};
 // second chart U points +Y, V points -X? triangle 1->3 = +Y, 3->2=-X,
 // chosen UV 0,0 -> 1,0 -> 1,1 maps U +Y and V -X (positive handedness).
 std::vector<float> out(24,99.f);assert(run(in,out)==0);
 for(size_t i=0;i<6;++i){assert(near(out[4*i],i<3?1.f:0.f));assert(near(out[4*i+1],i<3?0.f:1.f));assert(near(out[4*i+2],0.f));assert(out[4*i+3]==1.f);}
 // Same source positions/indices, mirrored second UV chart.
 in.uv[11]=-1.f;assert(run(in,out)==0);for(size_t i=0;i<6;++i)assert(out[4*i+3]==(i<3?1.f:-1.f));
 assert(out==generate(in));auto repeat=out;assert(run(in,repeat)==0&&repeat==out);
 // Smooth per-corner normals: project the U direction to each tangent plane.
 Input smooth{{0,0,0,100,0,0,0,100,0},{0,1,2},{0,0,1,0,0,1},
 {0,0,1, .6f,0,.8f, 0,.6f,.8f}};
 std::vector<float> st(12);assert(run(smooth,st)==0);
 for(size_t i=0;i<3;++i){assert(unit(vec(st.data()+4*i)));assert(std::abs(dot(vec(st.data()+4*i),vec(smooth.normals.data()+3*i)))<1e-5);assert(st[4*i+3]==1.f);}
 assert(near(st[4],.8f)&&near(st[6],-.6f));
 // FFI rejection never modifies caller's output.
 const std::vector<float> sentinel(24,123.f);out=sentinel;
 auto bad=in;bad.indices[0]=99;assert(run(bad,out)!=0&&out==sentinel);
 bad=in;bad.uv[0]=std::numeric_limits<float>::infinity();assert(run(bad,out)!=0&&out==sentinel);
 bad=in;bad.uv[2]=0;assert(run(bad,out)!=0&&out==sentinel);
 bad=in;bad.positions_mm[0]=1e20f;assert(run(bad,out)!=0&&out==sentinel);
 assert(rw_mikk_generate_v1(nullptr,4,in.indices.data(),6,in.uv.data(),in.normals.data(),out.data(),24)!=0&&out==sentinel);
 assert(rw_mikk_generate_v1(in.positions_mm.data(),4,in.indices.data(),6,in.uv.data(),in.normals.data(),out.data(),23)!=0&&out==sentinel);
 std::cout<<"[PASS] S190 original MikkTSpace FFI: rotated / mirrored seam, smooth N/T, repeatability, atomic rejection\n";
}
