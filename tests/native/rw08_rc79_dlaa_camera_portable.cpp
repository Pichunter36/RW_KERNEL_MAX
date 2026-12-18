#include "../../engine/rw_kernel_gpu/backends/d3d12_raster/rw_raster_nvidia_camera.h"
#include "../../engine/rw_kernel_gpu/backends/d3d12_raster/rw_raster_nvidia_frame_policy.h"
#include <cassert>
#include <cmath>
#include <cstring>
#include <cstdio>
using namespace rw_raster_nvidia;
static void identity(float* m){ for(int i=0;i<16;++i)m[i]=(i%5)==0?1.f:0.f; }
static void verify(bool orthographic){
    RwRasterDrawRequestV1 draw{};
    draw.width=946; draw.height=550;draw.scene_revision=2;
    RwRasterDlaaCameraV1 packet{};
    packet.size=sizeof(packet); packet.abi_version=RW_RASTER_DLAA_CAMERA_ABI_V1;
    packet.scene_revision=2; packet.viewport_epoch=11;
    identity(packet.view_column_major);identity(packet.previous_view_column_major);
    float* p=packet.projection_column_major;
    const float aspect=946.f/550.f;
    if(orthographic){
        p[0]=2.f/20.f;p[5]=p[0]*aspect;
        p[10]=0.00005f;p[14]=-0.25f;p[15]=1.f;
    }else{
        constexpr float near=0.01f,far=100000.f;
        const float tan_half=std::tan(20.f*3.1415926535f/180.f);
        p[0]=1.f/(tan_half*aspect);p[5]=1.f/tan_half;
        p[10]=far/(far-near);p[11]=1.f;
        p[14]=-near*far/(far-near);
    }
    std::memcpy(packet.previous_projection_column_major,p,sizeof(packet.previous_projection_column_major));
    std::memcpy(draw.view_projection_column_major,p,sizeof(draw.view_projection_column_major));
    const auto c=validated_camera(draw,packet);
    assert(c.sdk_supported_projection());
    assert(c.sdk_orthographic==orthographic);
    assert(c.sdk_perspective!=orthographic);
    assert(c.near_mm>0.f && c.far_mm>c.near_mm);
    assert(c.aspect>1.7f && c.aspect<1.8f);
    if(orthographic){assert(std::abs(c.near_mm-5000.f)<1.f);assert(std::abs(c.far_mm-25000.f)<1.f);}
    else assert(std::abs(c.fov_rad-40.f*3.1415926535f/180.f)<1.e-4f);
    FramePolicy policy{};policy.evaluate_opt_in=true;policy.present_common_manual_attested=true;
    policy.gate_ready=true;policy.camera_projection_supported=c.sdk_supported_projection();
    policy.velocity_rendered=true;policy.width=946;policy.height=550;
    assert(frame_decision(policy)==FrameDecision::ReadyForSdkCall);
}
int main(){verify(false);verify(true);std::puts("[PASS] RC79 perspective and orthographic NVIDIA camera ABI");}
