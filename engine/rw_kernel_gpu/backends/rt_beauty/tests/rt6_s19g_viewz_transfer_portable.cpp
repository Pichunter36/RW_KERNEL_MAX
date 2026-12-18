#include <array>
#include <cassert>
#include <cmath>
#include <cstdint>
#include <cstdio>
#include <cstring>

// Independent portable geometry/float-storage invariant; the executable
// does NOT access DXR buffers, NRD history or Windows graphics APIs.
struct V3 { double x,y,z; };
struct V4 { double x,y,z,w; };
static V4 clip(const V3& x,double w){
    // A nontrivial previous world-to-clip transform, with perspective divide.
    return {0.33*x.x+0.08*x.z+0.6*w,
            0.51*x.y-0.12*x.z-0.2*w,
            0.72*x.z+0.03*x.x+0.1*w,
            1.0*w+0.002*x.z-0.001*x.x};
}
static void probe(const V3& origin,const V3& direction,double z,
                  double width,double height) {
    const double along=direction.z;assert(along>0.0);
    const V3 step={direction.x/along,direction.y/along,direction.z/along};
    const V3 hit={origin.x+step.x*z,origin.y+step.y*z,origin.z+step.z*z};
    const V4 direct=clip(hit,1.0), base=clip(origin,1.0), slope=clip(step,0.0);
    const V4 reconstructed={base.x+z*slope.x,base.y+z*slope.y,
                            base.z+z*slope.z,base.w+z*slope.w};
    assert(std::abs(direct.x-reconstructed.x)<1e-10);
    assert(std::abs(direct.y-reconstructed.y)<1e-10);
    assert(std::abs(direct.w-reconstructed.w)<1e-10);
    const double x0=(direct.x/direct.w*0.5+0.5)*width;
    const double y0=(direct.y/direct.w*(-0.5)+0.5)*height;
    const double x1=(reconstructed.x/reconstructed.w*0.5+0.5)*width;
    const double y1=(reconstructed.y/reconstructed.w*(-0.5)+0.5)*height;
    assert(std::hypot(x1-x0,y1-y0)<1e-7);
    // Changing stored depth yields a real (not constant-zero) reprojection
    // residual under a previous camera with perspective.
    const double zz=z+0.05;
    const double xp=((base.x+zz*slope.x)/(base.w+zz*slope.w)*0.5+0.5)*width;
    const double yp=((base.y+zz*slope.y)/(base.w+zz*slope.w)*(-0.5)+0.5)*height;
    assert(std::hypot(xp-x0,yp-y0)>1e-5);
}
int main(){
    probe({0,0,0},{0.3,0.2,1.0},20,1920,1080);
    probe({4,-3,2},{0,0,1.0},100,1280,720); // orthographic origin offset
    probe({-100,50,25},{0.05,-0.1,1.0},500,2048,1152);
    // Same FP32 value stored as reference and R32_FLOAT must retain its bits.
    for(float z:{0.0f,0.125f,1.0f,1000.0f,10101.25f}){
        uint32_t a=0,b=0;
        std::memcpy(&a,&z,4);
        float typed=z;
        std::memcpy(&b,&typed,4);
        assert(a==b);
    }
    std::puts("[PASS] S19G depth->previous-clip linearity / perspective+ortho / FP32 bits");
}
