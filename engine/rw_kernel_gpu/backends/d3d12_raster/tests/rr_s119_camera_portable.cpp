#include "../rw_raster_rr_camera_packet.h"
#include <cassert>
#include <iostream>
using V=std::array<float,4>;
using M=std::array<float,16>;
static V row_mul(const V& v,const M& m){
 V out{};for(unsigned i=0;i<4;++i)for(unsigned j=0;j<4;++j)out[i]+=v[j]*m[4*j+i];return out;
}
static void near(const V& a,const V& b,float tol){for(unsigned i=0;i<4;++i)assert(std::abs(a[i]-b[i])<tol);}
int main(){
 using namespace rw_raster_nvidia;
 for(bool ortho:{false,true}){
 CameraState c{};constexpr float n=.01f,f=100000.f;
 c.current_view={1,0,0,0,0,1,0,0,0,0,1,0,-12000,2500,4000,1};
 assert(rw_raster_math::inverse_column(c.current_view.data(),c.inverse_view_column.data()));
 c.current_projection=ortho?M{.002f,0,0,0,0,.003f,0,0,0,0,1.f/(f-n),0,0,0,-n/(f-n),1}:
 M{1.3f,0,0,0,0,1.7f,0,0,0,0,f/(f-n),1,0,0,-n*f/(f-n),0};
 c.previous_view=c.current_view;c.previous_projection=c.current_projection;
 RrCameraPacket p{};assert(rr_camera_packet(c,p));
 const V world={12020,-2485,-3900,1}; const V view={20,15,100,1};
 near(row_mul(world,p.world_to_view),view,.001f);
 near(row_mul(view,p.view_to_world),world,.001f);
 const V clip=row_mul(view,p.view_to_clip);
 assert(std::abs(clip[3]-(ortho?1.f:100.f))<.001f);
 const M identity={1,0,0,0,0,1,0,0,0,0,1,0,0,0,0,1};
 assert(p.clip_to_prev_clip==identity&&p.prev_clip_to_clip==identity);
 // Old storage-only conversion demonstrably breaks row-vector perspective w
 // and the world-to-camera translation for either camera type.
 M old{};rw_raster_math::column_to_row(c.current_view.data(),old.data());
 assert(std::abs(row_mul(world,old)[0]-view[0])>100.f);
 c.previous_view[12]+=5.f;c.previous_view[13]-=3.f;
 assert(rr_camera_packet(c,p));
 const auto prev=row_mul(row_mul(world,c.previous_view),c.previous_projection);
 near(row_mul(clip,p.clip_to_prev_clip),prev,ortho?.002f:.05f);
 }
 std::cout<<"[PASS] RR row-vector projection, static identity, translated camera reprojection; legacy serialization negative control\n";
}
