#pragma once
// S189A: CPU-only adapter contract. No renderer or DocumentState dependency.
// No tangent generation algorithm here: the runner must be the pinned original
// MikkTSpace implementation, with the exception of explicit adapter test doubles.
#include <array>
#include <cmath>
#include <cstddef>
#include <cstdint>
#include <stdexcept>
#include <vector>

namespace rw_mikk_corner {
using std::size_t;
constexpr size_t kMaxCorners=12288; // current S188 authoring admission, not GPU limit
using Vec3=std::array<double,3>;
struct Input {
    std::vector<float> positions_mm; // exact evaluated indexed geometry (XYZ)
    std::vector<uint32_t> indices; // original triangle order
    std::vector<float> uv; // UV in source convention, two floats / corner
    std::vector<float> normals; // unit XYZ per corner, not per vertex
};
inline Vec3 vec(const float* a){return {a[0],a[1],a[2]};}
inline Vec3 sub(const Vec3& a,const Vec3& b){return {a[0]-b[0],a[1]-b[1],a[2]-b[2]};}
inline Vec3 cross(const Vec3& a,const Vec3& b){return {a[1]*b[2]-a[2]*b[1],a[2]*b[0]-a[0]*b[2],a[0]*b[1]-a[1]*b[0]};}
inline double dot(const Vec3& a,const Vec3& b){return a[0]*b[0]+a[1]*b[1]+a[2]*b[2];}
inline bool unit(const Vec3& a){return std::isfinite(dot(a,a))&&std::abs(std::sqrt(dot(a,a))-1.)<=1e-3;}
inline void validate(const Input& in){
    const size_t count=in.indices.size();
    if(!count||count%3||count>kMaxCorners||in.positions_mm.empty()||in.positions_mm.size()%3||
       in.positions_mm.size()/3>kMaxCorners||in.uv.size()!=2*count||in.normals.size()!=3*count)
        throw std::runtime_error("RW_MIKK189_INPUT_SIZE");
    for(const float p:in.positions_mm)if(!std::isfinite(p)||std::abs(p)>1e8f)throw std::runtime_error("RW_MIKK189_POSITION");
    for(const float u:in.uv)if(!std::isfinite(u)||std::abs(u)>1e8f)throw std::runtime_error("RW_MIKK189_UV");
    for(const uint32_t i:in.indices)if(i>=in.positions_mm.size()/3)throw std::runtime_error("RW_MIKK189_INDEX");
    for(size_t i=0;i<count;i+=3){
        const auto a=vec(in.positions_mm.data()+3ull*in.indices[i]);
        const auto b=vec(in.positions_mm.data()+3ull*in.indices[i+1]);
        const auto c=vec(in.positions_mm.data()+3ull*in.indices[i+2]);
        const auto geom=cross(sub(b,a),sub(c,a));
        if(!std::isfinite(dot(geom,geom))||dot(geom,geom)<=1e-24)throw std::runtime_error("RW_MIKK189_DEGENERATE_GEOMETRY");
        const double u=double(in.uv[2*i+2])-in.uv[2*i], v=double(in.uv[2*i+3])-in.uv[2*i+1];
        const double x=double(in.uv[2*i+4])-in.uv[2*i], y=double(in.uv[2*i+5])-in.uv[2*i+1];
        const double scale=std::hypot(u,v)*std::hypot(x,y);
        if(!std::isfinite(scale)||scale<=0.||std::abs(u*y-v*x)<=1e-12||std::abs(u*y-v*x)<=1e-8*scale)
            throw std::runtime_error("RW_MIKK189_DEGENERATE_UV");
        Vec3 sum{};
        for(size_t k=0;k<3;++k){
            const auto n=vec(in.normals.data()+3*(i+k));
            if(!unit(n))throw std::runtime_error("RW_MIKK189_NORMAL");
            for(size_t j=0;j<3;++j)sum[j]+=n[j];
        }
        for(size_t k=0;k<3;++k)if(dot(vec(in.normals.data()+3*(i+k)),sum)<=1e-6)
            throw std::runtime_error("RW_MIKK189_NORMAL_HEMISPHERE");
    }
}
// A callback cannot throw across the upstream C boundary. Invalid access/output
// marks the transaction failed; finish() is the only publication boundary.
class FaceIO {
    const Input& input_;
    std::vector<float> tangents_;
    std::vector<uint8_t> written_;
    bool failed_=false;
    bool locate(int face,int vert,size_t& corner) noexcept {
        if(face<0||face>=faces()||vert<0||vert>=3){failed_=true;return false;}
        corner=3ull*static_cast<size_t>(face)+static_cast<size_t>(vert);return true;
    }
public:
    explicit FaceIO(const Input& input):input_(input){
        validate(input_);tangents_.resize(4*input_.indices.size());written_.resize(input_.indices.size());
    }
    int faces()const noexcept{return static_cast<int>(input_.indices.size()/3);}
    int vertices_of_face(int face)noexcept{size_t i=0;return locate(face,0,i)?3:0;}
    void position(float* out,int face,int vert)noexcept{
        size_t i=0;if(!locate(face,vert,i)){out[0]=out[1]=out[2]=0;return;}
        for(size_t j=0;j<3;++j)out[j]=input_.positions_mm[3ull*input_.indices[i]+j];
    }
    void normal(float* out,int face,int vert)noexcept{
        size_t i=0;if(!locate(face,vert,i)){out[0]=out[1]=out[2]=0;return;}
        for(size_t j=0;j<3;++j)out[j]=input_.normals[3*i+j];
    }
    void texcoord(float* out,int face,int vert)noexcept{
        size_t i=0;if(!locate(face,vert,i)){out[0]=out[1]=0;return;}
        for(size_t j=0;j<2;++j)out[j]=input_.uv[2*i+j];
    }
    void tangent(const float* t,float sign,int face,int vert)noexcept{
        size_t i=0;if(!locate(face,vert,i))return;
        const auto T=vec(t);const auto N=vec(input_.normals.data()+3*i);
        if(written_[i]||!unit(T)||std::abs(dot(T,N))>1e-3||(sign!=1.f&&sign!=-1.f)){
            failed_=true;return;
        }
        for(size_t j=0;j<3;++j)tangents_[4*i+j]=t[j]==0.f?0.f:t[j];
        tangents_[4*i+3]=sign;written_[i]=1;
    }
    std::vector<float> finish(bool upstream_ok)const{
        if(!upstream_ok||failed_)throw std::runtime_error("RW_MIKK189_GENERATOR_FAILED");
        for(size_t i=0;i<written_.size();++i){
            if(!written_[i])throw std::runtime_error("RW_MIKK189_INCOMPLETE_OUTPUT");
            if(tangents_[4*i+3]!=tangents_[4*(i-i%3)+3])throw std::runtime_error("RW_MIKK189_TRIANGLE_SIGN");
        }
        return tangents_;
    }
};
// Defined only in the original-upstream adapter translation unit. No fallback.
std::vector<float> generate(const Input& input);
} // namespace rw_mikk_corner
