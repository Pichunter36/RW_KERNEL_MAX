// S190: binding to the vendored original MikkTSpace C implementation.
#include "rw_mikk_corner_adapter.h"
#include "mikktspace.h"
namespace rw_mikk_corner {
namespace {
FaceIO& io(const SMikkTSpaceContext* c) noexcept {return *static_cast<FaceIO*>(c->m_pUserData);}
int faces(const SMikkTSpaceContext* c){return io(c).faces();}
int vertices(const SMikkTSpaceContext* c,int f){return io(c).vertices_of_face(f);}
void position(const SMikkTSpaceContext* c,float* out,int f,int v){io(c).position(out,f,v);}
void normal(const SMikkTSpaceContext* c,float* out,int f,int v){io(c).normal(out,f,v);}
void uv(const SMikkTSpaceContext* c,float* out,int f,int v){io(c).texcoord(out,f,v);}
void tangent(const SMikkTSpaceContext* c,const float* t,float s,int f,int v){io(c).tangent(t,s,f,v);}
}
std::vector<float> generate(const Input& input){
    FaceIO adapter(input);
    SMikkTSpaceInterface callbacks{};
    callbacks.m_getNumFaces=faces;
    callbacks.m_getNumVerticesOfFace=vertices;
    callbacks.m_getPosition=position;
    callbacks.m_getNormal=normal;
    callbacks.m_getTexCoord=uv;
    callbacks.m_setTSpaceBasic=tangent;
    SMikkTSpaceContext context{};
    context.m_pInterface=&callbacks;
    context.m_pUserData=&adapter;
    const bool ok=genTangSpaceDefault(&context)!=0;
    return adapter.finish(ok);
}
} // namespace rw_mikk_corner
