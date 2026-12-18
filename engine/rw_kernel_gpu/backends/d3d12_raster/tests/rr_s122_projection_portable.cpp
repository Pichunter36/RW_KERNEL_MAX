#include "../rw_raster_rr_camera_packet.h"
#include <cassert>
#include <cstdio>
using namespace rw_raster_nvidia;
using M=std::array<float,16>;
static const M identity={1,0,0,0,0,1,0,0,0,0,1,0,0,0,0,1};
static M perspective(double n,double f,double lens,double aspect){
    const double y=1.0/std::tan(lens*3.141592653589793/360.0);
    // Native editor sends GL camera converted to D3D [0,1]. Include FP32
    // rounding at the transport boundary, not a synthetic fixed-near matrix.
    const float glz=static_cast<float>((f+n)/(f-n));
    const float glbias=static_cast<float>(-2.0*f*n/(f-n));
    return {static_cast<float>(y/aspect),0,0,0,0,static_cast<float>(y),0,0,
        0,0,0.5f*(glz+1.f),1,0,0,0.5f*glbias,0};
}
static CameraState verify(const M& p,const M& view,const M& previous_projection,const M& previous_view,bool reset){
    RwRasterDrawRequestV1 draw{};draw.width=1018;draw.height=877;draw.scene_revision=2;
    RwRasterDlaaCameraV1 packet{};packet.size=sizeof(packet);packet.abi_version=RW_RASTER_DLAA_CAMERA_ABI_V1;
    packet.viewport_epoch=11;packet.scene_revision=2;packet.host_sequence=8;
    packet.flags=reset?RW_RASTER_DLAA_CAMERA_RESET:0;
    std::copy(p.begin(),p.end(),packet.projection_column_major);
    std::copy(view.begin(),view.end(),packet.view_column_major);
    std::copy(previous_projection.begin(),previous_projection.end(),packet.previous_projection_column_major);
    std::copy(previous_view.begin(),previous_view.end(),packet.previous_view_column_major);
    rw_raster_math::mul_column(p.data(),view.data(),draw.view_projection_column_major);
    return validated_camera(draw,packet);
}
int main(){
    const M ortho={.002f,0,0,0,0,.003f,0,0,0,0,.00005f,0,0,0,-.25f,1};
    const auto orth=verify(ortho,identity,ortho,identity,true);
    assert(orth.sdk_orthographic && !orth.sdk_perspective);
    const double f=100000.0;
    for(double n:{.01,.05,.2,.76,1.25,10.,100.,1000.})for(double lens:{35.,40.,50.,62.}){
        const auto p=perspective(n,f,lens,1018.0/877.0);
        M view=identity;view[12]=-25;view[13]=8;view[14]=50;
        // Reset uses current projection as previous at ortho->perspective cut.
        const auto c=verify(p,view,p,view,true);
        assert(c.sdk_perspective && !c.sdk_orthographic && c.reset);
        assert(std::abs(double(c.near_mm)-n)<=n*1.e-6);
        assert(c.far_mm==100000.f);
        assert(std::abs(double(c.fov_rad)-lens*3.141592653589793/180.0)<1.e-6);
        RrCameraPacket out{};assert(rr_camera_packet(c,out));
        assert(out.clip_to_prev_clip==identity);
        auto moved=view;moved[12]+=2;const auto next=verify(p,moved,p,view,false);
        assert(next.sdk_perspective && !next.reset && rr_camera_packet(next,out));
        // Projection switching back takes the existing reset/identity path.
        const auto back=verify(ortho,identity,ortho,identity,true);
        assert(back.sdk_orthographic && rr_camera_packet(back,out));
    }
    for(const auto& p:{perspective(.005,f,40,1.2),perspective(1100,f,40,1.2),perspective(100,20000,40,1.2)})
        assert(!verify(p,identity,p,identity,true).sdk_supported_projection());
    std::puts("[PASS] adaptive near / 4 lenses / camera cut / moving view / invalid projection rejection");
}
