#pragma once
#include <algorithm>
#include <array>
#include <cmath>
#include <cstddef>
#include <cstdint>
#include <stdexcept>
#include <vector>
namespace rw_final_equivalence_qa {
inline constexpr double tolerance=2e-4;
struct Capture {std::vector<float> hdr,albedo,normal;};
struct Difference {double maximum=0.,rms=0.,refEnergy=0.,actualEnergy=0.;size_t index=0,over=0;};
inline Difference difference(const std::vector<float>& ref,const std::vector<float>& actual){
    if(ref.empty()||ref.size()!=actual.size()||ref.size()%4u)throw std::runtime_error("FINAL_LONG_COMPARE_SIZE");
    Difference out;double squares=0.;
    for(size_t i=0;i<ref.size();++i){
        if(!std::isfinite(ref[i])||!std::isfinite(actual[i]))throw std::runtime_error("FINAL_LONG_COMPARE_NONFINITE");
        const double delta=std::abs(double(actual[i])-ref[i])/(1.+std::abs(double(ref[i])));
        if(delta>out.maximum){out.maximum=delta;out.index=i;}
        if(delta>tolerance)++out.over;
        squares+=delta*delta;
        if(i%4u!=3u){out.refEnergy+=ref[i];out.actualEnergy+=actual[i];}
    }
    out.rms=std::sqrt(squares/double(ref.size()));return out;
}
struct Point {double x,y;};
inline std::array<Point,4> project_quad(const float* vertices,const float* m,uint32_t width,uint32_t height){
    if(!vertices||!m||width<8u||height<8u)throw std::runtime_error("FINAL_EMISSION_REFERENCE_EXTENT");
    std::array<Point,4> result{};
    for(size_t i=0;i<4u;++i){
        const double x=vertices[3u*i],y=vertices[3u*i+1u],z=vertices[3u*i+2u];
        const double w=m[3]*x+m[7]*y+m[11]*z+m[15];
        if(!std::isfinite(w)||w<=0.)throw std::runtime_error("FINAL_EMISSION_REFERENCE_PROJECTION");
        result[i]={(1.+(m[0]*x+m[4]*y+m[8]*z+m[12])/w)*width*.5,
                   (1.-(m[1]*x+m[5]*y+m[9]*z+m[13])/w)*height*.5};
    }
    return result;
}
// Signed distance to the closest convex-quad edge, orientation independent.
inline double interior_distance(const std::array<Point,4>& q,double x,double y){
    double area=0.;for(size_t i=0;i<4u;++i){const auto& a=q[i];const auto& b=q[(i+1u)%4u];area+=a.x*b.y-b.x*a.y;}
    if(!std::isfinite(area)||std::abs(area)<1.)throw std::runtime_error("FINAL_EMISSION_REFERENCE_AREA");
    double distance=1e30;
    for(size_t i=0;i<4u;++i){const auto& a=q[i];const auto& b=q[(i+1u)%4u];const double dx=b.x-a.x,dy=b.y-a.y,len=std::hypot(dx,dy);
        if(!std::isfinite(len)||len<1e-6)throw std::runtime_error("FINAL_EMISSION_REFERENCE_EDGE");
        distance=std::min(distance,(area>0.?1.:-1.)*(dx*(y-a.y)-dy*(x-a.x))/len);
    }return distance;
}
struct EmissionProof {size_t interior=0,sky=0;double maximum=0.;};
inline EmissionProof emission_reference(const Capture& image,const std::array<Point,4>& q,uint32_t width,uint32_t height){
    const size_t count=size_t(width)*height*4u;
    if(image.hdr.size()!=count||image.albedo.size()!=count||image.normal.size()!=count)throw std::runtime_error("FINAL_EMISSION_REFERENCE_SIZE");
    EmissionProof proof;const float le[]={.5f,1.f,1.5f,1.f},albedo[]={.25f,.5f,.75f,1.f},normal[]={0.f,0.f,1.f,1.f};
    // Jitter stays inside half a pixel per axis; 2 px margin excludes all mixed edges.
    for(uint32_t y=0;y<height;++y)for(uint32_t x=0;x<width;++x){
        const double d=interior_distance(q,double(x)+.5,double(y)+.5);if(std::abs(d)<=2.)continue;
        const bool hit=d>0.;if(hit)++proof.interior;else ++proof.sky;
        const size_t i=(size_t(y)*width+x)*4u;
        for(size_t c=0;c<4u;++c){
            const double h=hit?le[c]:(c==3u?1.:0.),a=hit?albedo[c]:0.,n=hit?normal[c]:0.;
            for(const auto& pair:std::array<std::array<double,2>,3>{{{image.hdr[i+c],h},{image.albedo[i+c],a},{image.normal[i+c],n}}}){
                if(!std::isfinite(pair[0]))throw std::runtime_error("FINAL_EMISSION_REFERENCE_NONFINITE");
                proof.maximum=std::max(proof.maximum,std::abs(pair[0]-pair[1])/(1.+std::abs(pair[1])));
            }
        }
    }
    if(proof.interior<32u||proof.sky<32u)throw std::runtime_error("FINAL_EMISSION_REFERENCE_COVERAGE");
    return proof;
}
}
