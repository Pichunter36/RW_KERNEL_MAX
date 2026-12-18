// Tests the RW callback adapter only, NOT the MikkTSpace algorithm.
#include "../engine/rw_material_system/native/mikk/rw_mikk_corner_adapter.h"
#include <cassert>
#include <iostream>
using namespace rw_mikk_corner;
static Input source(){return {{0,0,0, 100,0,0, 0,100,0, 100,100,0},
 {0,1,2,1,3,2},{0,0,1,0,0,1, 0,0,-1,0,0,1},
 {0,0,1,0,0,1,0,0,1,0,0,1,0,0,1,0,0,1}};}
template<typename F> void rejects(F f){bool bad=false;try{f();}catch(const std::runtime_error&){bad=true;}assert(bad);}
static void emit(FaceIO& io){
    // Synthetic callback outputs, not computed tangents. Different values on a
    // shared indexed vertex prove output identity belongs to the source corner.
    const float t0[3]={1,0,0},t1[3]={0,1,0};
    for(int f=1;f>=0;--f)for(int v=2;v>=0;--v)io.tangent(f?t1:t0,f?-1.f:1.f,f,v);
}
int main(){
    auto in=source();FaceIO io(in);assert(io.faces()==2&&io.vertices_of_face(1)==3);
    float p[3]{},n[3]{},uv[2]{};io.position(p,1,0);io.normal(n,1,0);io.texcoord(uv,1,1);
    assert(p[0]==100&&p[1]==0&&n[2]==1&&uv[0]==-1);
    emit(io);const auto out=io.finish(true);assert(out.size()==24);
    assert(out[4]==1&&out[7]==1&&out[12]==0&&out[13]==1&&out[15]==-1);
    rejects([&]{io.finish(false);});
    {FaceIO a(in);rejects([&]{a.finish(true);});}
    {FaceIO a(in);emit(a);const float t[3]={1,0,0};a.tangent(t,1,0,0);rejects([&]{a.finish(true);});}
    {FaceIO a(in);emit(a);a.position(p,2,0);rejects([&]{a.finish(true);});}
    {FaceIO a(in);const float t[3]={0,0,1};a.tangent(t,1,0,0);rejects([&]{a.finish(true);});}
    {FaceIO a(in);const float t[3]={1,0,0};for(int f=0;f<2;++f)for(int v=0;v<3;++v)a.tangent(t,v?1.f:-1.f,f,v);rejects([&]{a.finish(true);});}
    {auto x=in;x.indices[2]=9;rejects([&]{FaceIO a(x);});}
    {auto x=in;x.uv[2]=0;rejects([&]{FaceIO a(x);});}
    {auto x=in;x.normals[2]=0;rejects([&]{FaceIO a(x);});}
    {auto x=in;x.indices[2]=0;rejects([&]{FaceIO a(x);});}
    {auto x=in;x.uv.pop_back();rejects([&]{FaceIO a(x);});}
    std::cout<<"[PASS] S189A corner callbacks: per-corner addressing, out-of-order outputs, validation and atomic completion; upstream generator NOT tested\n";
}
