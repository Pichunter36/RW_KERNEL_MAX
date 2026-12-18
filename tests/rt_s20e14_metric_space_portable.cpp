// RC88-S20E14 portable scale-invariance fixture (no Windows/DXR/NRD).
// Build: c++ -std=c++17 -O2 tests/rt_s20e14_metric_space_portable.cpp -o /tmp/s20e14 && /tmp/s20e14
#include "../engine/rw_kernel_gpu/backends/rt_beauty/rt6_nrd_metric_space.h"
#include <array>
#include <cassert>
#include <cmath>
#include <cstdio>
using Mat=std::array<float,16>;
using Vec=std::array<float,4>;
static Vec mul(const Mat& a,const Vec& b){
    Vec r{};
    for(int row=0;row<4;row++)for(int col=0;col<4;col++)r[row]+=a[col*4+row]*b[col];
    return r;
}
static Mat perspective(float nearDepth){
    Mat a{};
    a[0]=1.9f;a[5]=2.1f;a[10]=1.f;a[11]=1.f;a[14]=-nearDepth;
    return a;
}
static Mat world_view(float cx,float cy,float cz){
    Mat a{};a[0]=a[5]=a[10]=a[15]=1.f;
    a[12]=-cx;a[13]=-cy;a[14]=-cz;
    return a;
}
static float pixel_error(const Vec& a,const Vec& b,float width,float height){
    const float dx=(a[0]/a[3]-b[0]/b[3])*width*.5f;
    const float dy=(a[1]/a[3]-b[1]/b[3])*height*.5f;
    return std::sqrt(dx*dx+dy*dy);
}
static void check_scale(int worldScale){
    using namespace rw_rt6_nrd_metric_space;
    const float s=float(worldScale);
    auto wv=world_view(10.f*s,20.f*s,150.f*s);
    auto vc=perspective(1.0f*s);
    Vec mmPoint{30.f*s,25.f*s,400.f*s,1.f};
    const Vec original=mul(vc,mul(wv,mmPoint));
    assert(standard_projection(vc.data()));
    const float originalPerspectiveW=vc[11];
    // S20E14 negative control: NDC can remain correct while the NRD
    // perspective contract is broken by W-from-Z = 1000.
    Mat oldFault=vc;
    for(int col=0;col<3;col++)for(int row=0;row<4;row++)
        oldFault[col*4+row]*=1000.f;
    assert(!standard_projection(oldFault.data()));
    convert(wv.data(),vc.data());
    assert(standard_projection(vc.data()));
    // The old S20E_14 passed pixel_error despite changing W-from-Z to 1000.
    // This requirement catches the vendor contract failure on a non-RTX host.
    assert(vc[11]==originalPerspectiveW && vc[15]==0.f);
    assert(std::abs(vc[14]+s*.001f)<0.00001f);
    Vec mPoint{mmPoint[0]*kMillimetresToMetres,
               mmPoint[1]*kMillimetresToMetres,
               mmPoint[2]*kMillimetresToMetres,1.f};
    const Vec scaled=mul(vc,mul(wv,mPoint));
    const float pxErr=pixel_error(original,scaled,1280.f,720.f);
    assert(std::isfinite(pxErr) && pxErr<0.0005f);
    for(int i=0;i<4;i++)assert(std::abs(scaled[i]*1000.f-original[i])<
        std::max(0.001f,std::abs(original[i])*0.00001f));
    // NRD ViewZ, hitT and world positions must all use the SAME scale.
    const float mmViewZ=250.f*s;
    const float mViewZ=mmViewZ*kMillimetresToMetres;
    const Vec view=mul(wv,mPoint);
    assert(std::abs(view[2]-mViewZ)<std::max(.0001f,mViewZ*.00001f));
    const float mHitT=35.f*s*kMillimetresToMetres;
    assert(mHitT>0.f);
    // Negative control: no ViewZ conversion is a 1000x mismatch.
    assert(mmViewZ/mViewZ>999.999f && mmViewZ/mViewZ<1000.001f);
    std::printf("[PASS] scale=%dx mm->m projection error %.7g px, ViewZ %.5f m, hitT %.5f m\n",
                worldScale,double(pxErr),double(mViewZ),double(mHitT));
}
static void check_orthographic(){
    using namespace rw_rt6_nrd_metric_space;
    Mat vc{};vc[0]=.02f;vc[5]=.025f;vc[10]=.001f;vc[12]=-.5f;
    vc[13]=.15f;vc[14]=-.1f;vc[15]=1.f;
    auto wv=world_view(20.f,-30.f,100.f);
    Vec mmPoint{40.f,-12.f,300.f,1.f};
    const Vec oldClip=mul(vc,mul(wv,mmPoint));
    assert(standard_projection(vc.data()));
    convert(wv.data(),vc.data());
    assert(standard_projection(vc.data()));
    Vec mPoint{mmPoint[0]*.001f,mmPoint[1]*.001f,mmPoint[2]*.001f,1.f};
    const Vec newClip=mul(vc,mul(wv,mPoint));
    for(int i=0;i<4;i++)assert(std::abs(oldClip[i]-newClip[i])<.00001f);
    std::puts("[PASS] NRD standard orthographic matrix preserved");
}
int main(){
    using namespace rw_rt6_nrd_metric_space;
    assert(enabled(9u)&&!enabled(8u)&&!enabled(0u));
    assert(denoising_range(9u)==500.f && denoising_range(8u)==500000.f);
    check_scale(1);
    check_scale(10);
    check_orthographic();
    std::puts("[PASS] S20E14 metric-space homogeneous projection and ViewZ invariance");
}
