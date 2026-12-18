// S20F39: reproduce an ACTUAL Perspective viewport camera whose valid
// float32 VP yields a nonzero clip.w constant after camera matrix recovery.
// Zero D3D12/Windows/NRD dependencies. Negative tests reject nonstandard VP.
#include "../rt1b_policy.h"
#include "../rt_nrd_projection_repair.h"
#include <cassert>
#include <cmath>
#include <cstdio>
#include <cstring>
namespace repair=rw_rt_nrd_projection_repair;
namespace metric=rw_rt6_nrd_metric_space;
static void reconstructed_view(const rw_rt1b::Camera& c,float* wv){
    float right[3]={c.constants[8],c.constants[9],c.constants[10]};
    float up[3]={c.constants[12],c.constants[13],c.constants[14]};
    float forward[3]={c.constants[4],c.constants[5],c.constants[6]};
    auto norm=[](float* v){float len=std::sqrt(v[0]*v[0]+v[1]*v[1]+v[2]*v[2]);
       assert(len>1.e-7f);for(int i=0;i<3;i++)v[i]/=len;};
    norm(forward);norm(right);
    float dot=right[0]*forward[0]+right[1]*forward[1]+right[2]*forward[2];
    for(int i=0;i<3;i++)right[i]-=forward[i]*dot;
    norm(right);
    float projectedUp[3]={up[0],up[1],up[2]};norm(projectedUp);
    float rawUp[3]={forward[1]*right[2]-forward[2]*right[1],
       forward[2]*right[0]-forward[0]*right[2],forward[0]*right[1]-forward[1]*right[0]};
    float orientation=rawUp[0]*projectedUp[0]+rawUp[1]*projectedUp[1]+rawUp[2]*projectedUp[2];
    const float sign=orientation<0.f?-1.f:1.f;
    float* rows[3]={right,rawUp,forward};
    std::memset(wv,0,16*sizeof(float));
    for(int row=0;row<3;row++){
       for(int col=0;col<3;col++)wv[col*4+row]=rows[row][col]*((row==1)?sign:1.f);
       wv[12+row]=-(wv[row]*c.constants[0]+wv[4+row]*c.constants[1]+wv[8+row]*c.constants[2]);
    }
    wv[15]=1.f;
}
int main(){
    // Draw VP, camera origin from nativeViewportCameraMatrices: Perspective,
    // yaw=0, pitch=-0.75, zoom=0.1, 900x680, FOV 40 deg.
    const float vp[16]={2.0758718280323816f,0.f,0.f,0.f,
      0.f,-1.8727871013891588f,0.7317447147649493f,0.7316888688738209f,
      0.f,2.010298645297117f,0.6816907858578118f,0.6816387600233341f,
      0.f,0.f,755.6139579135543f,763.1881720707285f};
    const float eye[3]={0.f,-558.4162903603103f,-520.2186392747662f};
    rw_rt1b::Camera camera{};
    assert(rw_rt1b::camera(vp,eye,camera) && !camera.ortho);
    float wv[16]{};reconstructed_view(camera,wv);
    float vi[16]{};assert(rw_raster_math::inverse_column(wv,vi));
    float projection[16]{};rw_raster_math::mul_column(vp,vi,projection);
    const float oldResidual=projection[15];
    assert(std::fabs(oldResidual)>1.0e-5f);
    assert(!metric::standard_projection(projection));
    assert(repair::try_repair_perspective(projection,vp,wv,eye));
    assert(metric::standard_projection(projection));
    assert(projection[15]==0.f && projection[11]==1.f);
    // Metric NRD conversion retains W canonical, no perspective rejection.
    metric::convert(wv,projection);
    assert(metric::standard_projection(projection));
    // Negative: arbitrary W constant is not interpreted as round-off.
    float pBad[16]{};rw_raster_math::mul_column(vp,vi,pBad);
    pBad[15]=0.25f;assert(!repair::try_repair_perspective(pBad,vp,wv,eye));
    pBad[15]=0.f;pBad[11]=0.5f;
    assert(!repair::try_repair_perspective(pBad,vp,wv,eye));
    pBad[11]=1.f;pBad[3]=0.05f;
    assert(!repair::try_repair_perspective(pBad,vp,wv,eye));
    pBad[3]=0.f;pBad[7]=0.01f;
    assert(!repair::try_repair_perspective(pBad,vp,wv,eye));
    pBad[7]=0.f;
    float notSameVp[16]{};std::memcpy(notSameVp,vp,sizeof(vp));
    notSameVp[11]*=0.9f;
    assert(!repair::try_repair_perspective(pBad,notSameVp,wv,eye));
    float ortho[16]{};ortho[0]=ortho[5]=ortho[10]=ortho[15]=1.f;
    assert(!repair::try_repair_perspective(ortho,vp,wv,eye));
    std::printf("[PASS] S20F39: perspective residual %.8f repaired, true oblique/wrong VP rejected; metric NRD W=1 preserved\n",oldResidual);
}
