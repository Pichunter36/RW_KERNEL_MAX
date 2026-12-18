// RW08 I3 stand-alone Windows GPU shared-frame + overlay hardware smoke.
// No RW_KERNEL / MAX / Wry and NO CPU texture readback.
#ifndef WIN32_LEAN_AND_MEAN
#define WIN32_LEAN_AND_MEAN
#endif
#ifndef NOMINMAX
#define NOMINMAX
#endif
#include <windows.h>
#include "rw_present_frame_v1.h"
#include "../../backends/d3d12_raster/rw_raster_backend_abi.h"
#include "../../backends/d3d12_raster/rw_raster_overlay_math.h"
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <cmath>
#include <stdexcept>
#include <string>
#include <cwchar>
#include <vector>

namespace {
struct V3{float x,y,z;};
V3 sub(V3 a,V3 b){return {a.x-b.x,a.y-b.y,a.z-b.z};}
V3 cross(V3 a,V3 b){return {a.y*b.z-a.z*b.y,a.z*b.x-a.x*b.z,a.x*b.y-a.y*b.x};}
float dot(V3 a,V3 b){return a.x*b.x+a.y*b.y+a.z*b.z;}
V3 unit(V3 a){float l=std::sqrt(dot(a,a));return {a.x/l,a.y/l,a.z/l};}
void camera(float m[16],float aspect){
    const V3 eye{4,-6,4},focus{0,0,0};
    const V3 f=unit(sub(focus,eye)),r=unit(cross(f,{0,0,1})),u=cross(r,f);
    const float viewH=4.0f,viewW=viewH*aspect,nearP=.1f,farP=30.0f;
    const float x[]={r.x,r.y,r.z},y[]={u.x,u.y,u.z},z[]={f.x,f.y,f.z};
    for(int i=0;i<16;++i)m[i]=0;
    for(int i=0;i<3;++i){
       m[i*4]=x[i]*2/viewW;m[i*4+1]=y[i]*2/viewH;
       m[i*4+2]=z[i]/(farP-nearP);
    }
    m[12]=-dot(r,eye)*2/viewW;
    m[13]=-dot(u,eye)*2/viewH;
    m[14]=(-dot(f,eye)-nearP)/(farP-nearP);
    m[15]=1;
}
LRESULT CALLBACK wndproc(HWND h,UINT m,WPARAM w,LPARAM l){
    if(m==WM_CLOSE){DestroyWindow(h);return 0;}
    if(m==WM_DESTROY){PostQuitMessage(0);return 0;}
    if(m==WM_KEYDOWN&&w==VK_ESCAPE){DestroyWindow(h);return 0;}
    return DefWindowProcW(h,m,w,l);
}
void pump(){MSG msg{};while(PeekMessageW(&msg,nullptr,0,0,PM_REMOVE)){
    TranslateMessage(&msg);DispatchMessageW(&msg);
}}
void demand(bool cond,const char* detail){if(!cond)throw std::runtime_error(detail);}

// I4 GPU-only semantic feature edges, selection bounds and fixed-pixel gizmo.
// No MAX DocumentState, object selection side effects or second WebGL renderer.
void draw_overlay(uint64_t raster,const float vp[16],uint32_t width,uint32_t height,
                  uint64_t revision,bool xray=false,uint32_t gizmoMode=1) {
    static constexpr float xyz[8][3]={
        {-1,-1,-1},{1,-1,-1},{1,1,-1},{-1,1,-1},
        {-1,-1,1},{1,-1,1},{1,1,1},{-1,1,1}};
    static constexpr uint32_t edges[12][2]={
        {0,1},{1,2},{2,3},{3,0},{4,5},{5,6},{6,7},{7,4},
        {0,4},{1,5},{2,6},{3,7}};
    std::vector<RwRasterOverlayStrokeV1> strokes;
    auto push=[&](uint64_t id,uint32_t kind,uint32_t flags,
                  const float a[3],const float b[3],
                  float r,float g,float bl,float alpha,float w){
        RwRasterOverlayStrokeV1 st{};st.semantic_id=id;st.kind=kind;st.flags=flags;
        std::memcpy(st.start_xyz,a,3*sizeof(float));
        std::memcpy(st.end_xyz,b,3*sizeof(float));
        st.rgba[0]=r;st.rgba[1]=g;st.rgba[2]=bl;st.rgba[3]=alpha;
        st.width_px=w;strokes.push_back(st);
    };
    // Feature edges, never the 6 triangulation diagonals.
    for(uint32_t e=0;e<12;++e)
        push(0x10000000ULL+e,RW_OVERLAY_KIND_TOPOLOGY,
             xray?(RW_OVERLAY_ALWAYS_VISIBLE|RW_OVERLAY_DASHED):0u,
             xyz[edges[e][0]],xyz[edges[e][1]],.80f,.88f,.95f,.80f,1.3f);
    // Separate engineering selection box, slightly outside mesh.
    for(uint32_t e=0;e<12;++e){
        float a[3]{},b[3]{};
        for(uint32_t k=0;k<3;++k){
            a[k]=xyz[edges[e][0]][k]*1.035f;
            b[k]=xyz[edges[e][1]][k]*1.035f;
        }
        push(0x20000000ULL+e,RW_OVERLAY_KIND_BOUNDS,
             RW_OVERLAY_ALWAYS_VISIBLE,
             a,b,.93f,.72f,.30f,.65f,1.0f);
    }
    // Screen-anchored universal W/E/R prototype with stable semantic handle IDs.
    // Axis end directions follow the world axes after VP projection, but
    // screen radius stays fixed (72 physical px) under resize/zoom.
    const float origin[3]{0,0,0};
    rw_raster_overlay::Vec2 center{};
    if(!rw_raster_overlay::project(vp,origin,width,height,center))
        throw std::runtime_error("RW08_I4_GIZMO_ANCHOR_INVALID");
    const float directions[3][3]={{1,0,0},{0,1,0},{0,0,1}};
    const float axisColor[3][3]={{.94f,.36f,.30f},{.38f,.83f,.43f},{.33f,.64f,.98f}};
    for(uint32_t axis=0;axis<3;++axis){
        rw_raster_overlay::Vec2 axisEnd{};
        demand(rw_raster_overlay::project(vp,directions[axis],width,height,axisEnd),
               "RW08_I4_GIZMO_PROJECTION_INVALID");
        const float dx=axisEnd.x-center.x,dy=axisEnd.y-center.y;
        const float len=std::hypot(dx,dy);demand(len>1,"RW08_I4_GIZMO_AXIS_DEGENERATE");
        const float nx=dx/len,ny=dy/len,px=-ny,py=nx;
        auto stroke=[&](uint32_t variant,float ax,float ay,float bx,float by,float widthPx){
            RwRasterOverlayStrokeV1 st{};
            st.semantic_id=0x30000000ULL+axis; // same ID for shaft/arrowhead
            st.kind=RW_OVERLAY_KIND_GIZMO;
            st.flags=RW_OVERLAY_ALWAYS_VISIBLE|RW_OVERLAY_PICKABLE|RW_OVERLAY_SCREEN_ANCHORED;
            std::memcpy(st.start_xyz,origin,sizeof(origin));
            st.start_px[0]=ax;st.start_px[1]=ay;
            st.end_px[0]=bx;st.end_px[1]=by;
            st.rgba[0]=axisColor[axis][0];
            st.rgba[1]=axisColor[axis][1];
            st.rgba[2]=axisColor[axis][2];st.rgba[3]=variant?1.0f:.90f;
            st.width_px=widthPx;strokes.push_back(st);
        };
        if(gizmoMode==1){ // W / MOVE: short arrows
            stroke(0,12*nx,12*ny,72*nx,72*ny,2.0f);
            stroke(1,72*nx,72*ny,62*nx+5*px,62*ny+5*py,2.0f);
            stroke(1,72*nx,72*ny,62*nx-5*px,62*ny-5*py,2.0f);
        }else if(gizmoMode==2){ // E / ROTATE: short ring sectors
            constexpr float PI=3.14159265f;
            for(int seg=0;seg<12;++seg){
                const float a0=(-36.0f+float(seg)*6.0f)*PI/180.0f;
                const float a1=(-36.0f+float(seg+1)*6.0f)*PI/180.0f;
                stroke(1,72*(std::cos(a0)*nx+std::sin(a0)*px),
                         72*(std::cos(a0)*ny+std::sin(a0)*py),
                         72*(std::cos(a1)*nx+std::sin(a1)*px),
                         72*(std::cos(a1)*ny+std::sin(a1)*py),2.0f);
            }
        }else{ // R / SCALE: axis stem and small square grip
            stroke(0,12*nx,12*ny,68*nx,68*ny,2.0f);
            const float cx=68*nx,cy=68*ny;
            stroke(1,cx-5*px-5*nx,cy-5*py-5*ny,cx-5*px+5*nx,cy-5*py+5*ny,2.0f);
            stroke(1,cx-5*px+5*nx,cy-5*py+5*ny,cx+5*px+5*nx,cy+5*py+5*ny,2.0f);
            stroke(1,cx+5*px+5*nx,cy+5*py+5*ny,cx+5*px-5*nx,cy+5*py-5*ny,2.0f);
            stroke(1,cx+5*px-5*nx,cy+5*py-5*ny,cx-5*px-5*nx,cy-5*py-5*ny,2.0f);
        }
    }
    RwRasterOverlayRequestV1 request{};request.size=sizeof(request);
    request.abi_version=RW_RASTER_OVERLAY_ABI_V1;
    request.stroke_count=static_cast<uint32_t>(strokes.size());
    request.strokes=strokes.data();request.scene_revision=revision;
    request.overlay_revision=revision;
    std::memcpy(request.view_projection_column_major,vp,sizeof(request.view_projection_column_major));
    demand(rw_gpu_raster_overlay_v1(raster,&request)==0,"RW08_I4_NATIVE_OVERLAY_DRAW_FAILED");
    // A real CPU analytical hit-test of the SAME screen-space descriptors.
    const auto& handle=strokes[24];
    rw_raster_overlay::Vec2 a{},b{};
    demand(rw_raster_overlay::endpoints(handle,vp,width,height,a,b),
           "RW08_I4_HANDLE_ENDPOINTS_INVALID");
    RwRasterOverlayHitRequestV1 hit{};hit.size=sizeof(hit);
    hit.abi_version=RW_RASTER_OVERLAY_ABI_V1;hit.x_px=(a.x+b.x)*.5f;
    hit.y_px=(a.y+b.y)*.5f;hit.tolerance_px=5;
    hit.overlay_revision=revision;
    RwRasterOverlayHitResultV1 result{};result.size=sizeof(result);
    demand(rw_gpu_raster_overlay_hit_v1(raster,&hit,&result)==0&&
           result.status==0&&result.kind==RW_OVERLAY_KIND_GIZMO&&
           result.semantic_id==handle.semantic_id,"RW08_I4_GIZMO_PICK_FAILED");
    hit.overlay_revision=revision+99;result.size=sizeof(result);
    demand(rw_gpu_raster_overlay_hit_v1(raster,&hit,&result)==-4,
           "RW08_I4_STALE_HIT_NOT_REJECTED");
    std::printf("[PASS] RW08_I4_NATIVE_TOPOLOGY_BOUNDS_GIZMO; edges=12; "
                "bounds=12; gizmo=3; hit=1; staleRejected=1; xray=%u; %ux%u\n",
                xray?1:0,width,height);
}

void render(uint64_t raster,uint64_t presenter,uint32_t width,uint32_t height,
            uint32_t mode,uint64_t revision,bool xray=false,uint32_t gizmoMode=1){
    constexpr float positions[]={
        -1,-1,-1, 1,-1,-1, 1,1,-1,-1,1,-1,
        -1,-1,1, 1,-1,1, 1,1,1, -1,1,1};
    constexpr uint32_t indices[]={
        0,1,2,0,2,3,4,6,5,4,7,6,0,4,5,0,5,1,
        1,5,6,1,6,2,2,6,7,2,7,3,3,7,4,3,4,0};
    RwRasterMeshV1 mesh{positions,8,indices,36};
    RwRasterInstanceV1 inst{};inst.mesh_index=0;
    for(int i=0;i<4;++i)inst.model_column_major[i*4+i]=1;
    inst.base_rgba[0]=.58f;inst.base_rgba[1]=.70f;
    inst.base_rgba[2]=.83f;inst.base_rgba[3]=1;
    RwRasterDrawRequestV1 req{};req.size=sizeof(req);req.abi_version=RW_RASTER_ABI_V1;
    req.width=width;req.height=height;req.mode=mode;
    req.mesh_count=1;req.instance_count=1;req.meshes=&mesh;req.instances=&inst;
    req.scene_revision=revision;camera(req.view_projection_column_major,float(width)/height);
    RwRasterDrawInfoV1 draw{};draw.size=sizeof(draw);
    demand(rw_gpu_raster_draw_v1(raster,&req,&draw)==0,"RW08_I3_RASTER_DRAW_FAILED");
    demand(draw.triangles==12&&draw.completed_fence!=0,"RW08_I3_RASTER_COUNTS_INVALID");
    RwRasterGridRequestV1 grid{};grid.size=sizeof(grid);
    grid.abi_version=RW_RASTER_GRID_ABI_V1;
    grid.plane_z=-1.2f;grid.minor_step=.5f;grid.major_every=5;
    grid.opacity=.70f;grid.line_width_px=.70f;
    std::memcpy(grid.view_projection_column_major,req.view_projection_column_major,
                sizeof(grid.view_projection_column_major));
    demand(rw_gpu_raster_grid_v1(raster,&grid)==0,"RW08_I3_GPU_GRID_FAILED");
    draw_overlay(raster,req.view_projection_column_major,width,height,revision,xray,gizmoMode);
    RwRasterFrameLeaseV1 lease{};lease.size=sizeof(lease);
    demand(rw_gpu_raster_export_frame_v1(raster,&lease)==0,"RW08_I3_EXPORT_FAILED");
    demand(lease.width==width&&lease.height==height&&lease.texture_handle&&
           lease.fence_handle&&lease.completed_fence>=draw.completed_fence,
           "RW08_I3_LEASE_INVALID");
    RwPresentGpuFrameV1 frame{};frame.size=sizeof(frame);
    frame.abi_version=RW_PRESENT_FRAME_ABI_V1;
    frame.width=lease.width;frame.height=lease.height;frame.format=lease.dxgi_format;
    frame.texture_handle=lease.texture_handle;frame.fence_handle=lease.fence_handle;
    frame.completed_fence=lease.completed_fence;frame.frame_sequence=lease.frame_sequence;
    frame.scene_revision=lease.scene_revision;frame.adapter_luid=lease.adapter_luid;
    RwPresentResultV1 result{};result.size=sizeof(result);
    const auto rc=rw_present_win32_frame_v1(presenter,&frame,&result);
    if(rc!=0)std::fprintf(stderr,"[FAIL] RW08_I3_PRESENT %s\n",result.diagnostic);
    demand(rc==0,"RW08_I3_PRESENT_FAILED");
    demand(result.width==width&&result.height==height&&
           result.presented_frame==frame.frame_sequence,
           "RW08_I3_RESULT_MISMATCH");
    RwPresentResultV1 stale{};stale.size=sizeof(stale);
    demand(rw_present_win32_frame_v1(presenter,&frame,&stale)!=0,
           "RW08_I3_DUPLICATE_FRAME_NOT_REJECTED");
    demand(rw_gpu_raster_release_frame_v1(raster,lease.lease_id)==0,
           "RW08_I3_LEASE_RELEASE_FAILED");
    std::printf("[PASS] RW08_I3_GPU_PRESENT; mode=%u; %ux%u; revision=%llu; "
                "fence=%llu; grid=1; overlay=1; zeroReadback=1; staleRejected=1\n",
                mode,width,height,(unsigned long long)revision,
                (unsigned long long)lease.completed_fence);
}
}
int wmain(int argc,wchar_t* argv[]){
    if(argc<2){std::fprintf(stderr,"usage: rw_i3_present_smoke.exe SHADER_DIR [--review]\n");return 2;}
    uint64_t raster=0,presenter=0;
    HWND window=nullptr;
    try{
        HINSTANCE instance=GetModuleHandleW(nullptr);
        WNDCLASSW wc{};wc.hInstance=instance;wc.lpfnWndProc=wndproc;
        wc.lpszClassName=L"RW08_I3_NATIVE_GPU_PRESENTER";
        // LoadCursorW requires LPCWSTR. IDC_ARROW may expand to ANSI MAKEINTRESOURCEA
        // when the smoke TU is compiled without /DUNICODE; select wide ID explicitly.
        wc.hCursor=LoadCursorW(nullptr,MAKEINTRESOURCEW(32512)); // IDC_ARROW
        demand(RegisterClassW(&wc)!=0,"RW08_I3_REGISTER_CLASS_FAILED");
        window=CreateWindowExW(0,wc.lpszClassName,L"RW_KERNEL_GPU 0.8 / I4 — Native Topology / Bounds / Gizmo",
           WS_OVERLAPPEDWINDOW,CW_USEDEFAULT,CW_USEDEFAULT,1024,624,nullptr,nullptr,instance,nullptr);
        demand(window!=nullptr,"RW08_I3_CREATE_WINDOW_FAILED");
        RECT desired{0,0,960,540};
        AdjustWindowRect(&desired,WS_OVERLAPPEDWINDOW,FALSE);
        SetWindowPos(window,nullptr,0,0,desired.right-desired.left,
                     desired.bottom-desired.top,SWP_NOMOVE|SWP_NOZORDER|SWP_NOACTIVATE);
        ShowWindow(window,SW_SHOW);UpdateWindow(window);pump();
        RwRasterSessionInfoV1 opened{};opened.size=sizeof(opened);
        demand(rw_gpu_raster_open_v1(argv[1],&opened)==0,"RW08_I3_RASTER_OPEN_FAILED");
        raster=opened.session;
        // Export a first draw to obtain adapter LUID before creating consumer device.
        constexpr uint32_t w=960,h=540;
        RwRasterDrawRequestV1 req{};req.size=sizeof(req);req.abi_version=RW_RASTER_ABI_V1;
        req.width=w;req.height=h;req.mode=RW_RASTER_MODE_SOLID;
        req.scene_revision=1;camera(req.view_projection_column_major,float(w)/h);
        RwRasterDrawInfoV1 warm{};warm.size=sizeof(warm);
        demand(rw_gpu_raster_draw_v1(raster,&req,&warm)==0,"RW08_I3_RASTER_WARMUP_FAILED");
        RwRasterFrameLeaseV1 first{};first.size=sizeof(first);
        demand(rw_gpu_raster_export_frame_v1(raster,&first)==0,"RW08_I3_INITIAL_EXPORT_FAILED");
        demand(rw_present_win32_open_v1(uint64_t(uintptr_t(window)),w,h,
               first.adapter_luid,&presenter)==0,"RW08_I3_PRESENTER_OPEN_FAILED");
        RwPresentGpuFrameV1 frame{};frame.size=sizeof(frame);
        frame.abi_version=RW_PRESENT_FRAME_ABI_V1;
        frame.width=first.width;frame.height=first.height;frame.format=first.dxgi_format;
        frame.texture_handle=first.texture_handle;frame.fence_handle=first.fence_handle;
        frame.completed_fence=first.completed_fence;frame.frame_sequence=first.frame_sequence;
        frame.scene_revision=first.scene_revision;frame.adapter_luid=first.adapter_luid;
        RwPresentResultV1 result{};result.size=sizeof(result);
        demand(rw_present_win32_frame_v1(presenter,&frame,&result)==0,
               "RW08_I3_FIRST_PRESENT_FAILED");
        demand(rw_gpu_raster_release_frame_v1(raster,first.lease_id)==0,
               "RW08_I3_FIRST_RELEASE_FAILED");
        render(raster,presenter,w,h,RW_RASTER_MODE_SOLID,2);pump();
        render(raster,presenter,w,h,RW_RASTER_MODE_TRIANGLE_WIRE,3);pump();
        render(raster,presenter,w,h,RW_RASTER_MODE_DEPTH,4);pump();
        RECT bigger{0,0,1280,720};
        AdjustWindowRect(&bigger,WS_OVERLAPPEDWINDOW,FALSE);
        SetWindowPos(window,nullptr,0,0,bigger.right-bigger.left,
                     bigger.bottom-bigger.top,SWP_NOMOVE|SWP_NOZORDER|SWP_NOACTIVATE);
        pump();
        render(raster,presenter,1280,720,RW_RASTER_MODE_SOLID,5);pump();
        if(argc>=3&&std::wcscmp(argv[2],L"--4k")==0){
            render(raster,presenter,3840,2160,RW_RASTER_MODE_SOLID,6);pump();
            std::puts("[PASS] RW08_I3_4K_GPU_BACKBUFFER_PRESENT_OK");
        }
        std::puts("[PASS] RW08_I3_NATIVE_GRID_PRESENTATION_SMOKE; hardware=1; zeroReadback=1");
        std::puts("[PASS] RW08_I4_NATIVE_INTERACTION_OVERLAY_SMOKE; hardware=1; zeroReadback=1");
        if(argc>=3&&std::wcscmp(argv[2],L"--review")==0){
            std::puts("[INFO] 1=Solid, 2=Wire, 3=Depth; W=Move, E=Rotate, R=Scale; X=Xray, resize window, Escape=close.");
            uint32_t mode=RW_RASTER_MODE_SOLID;
            bool xray=false;
            uint32_t gizmoMode=1;
            uint64_t revision=7;
            MSG msg{};
            while(GetMessageW(&msg,nullptr,0,0)>0){
                if(msg.message==WM_KEYDOWN){
                    if(msg.wParam=='1')mode=RW_RASTER_MODE_SOLID;
                    else if(msg.wParam=='2')mode=RW_RASTER_MODE_TRIANGLE_WIRE;
                    else if(msg.wParam=='3')mode=RW_RASTER_MODE_DEPTH;
                    else if(msg.wParam=='X')xray=!xray;
                    else if(msg.wParam=='W')gizmoMode=1;
                    else if(msg.wParam=='E')gizmoMode=2;
                    else if(msg.wParam=='R')gizmoMode=3;
                    else {TranslateMessage(&msg);DispatchMessageW(&msg);continue;}
                }else if(msg.message!=WM_EXITSIZEMOVE){
                    TranslateMessage(&msg);DispatchMessageW(&msg);continue;
                }
                TranslateMessage(&msg);DispatchMessageW(&msg);
                if(!IsWindow(window))break;
                RECT client{};GetClientRect(window,&client);
                const auto newW=static_cast<uint32_t>(client.right-client.left);
                const auto newH=static_cast<uint32_t>(client.bottom-client.top);
                if(newW>0&&newH>0&&newW<=8192&&newH<=8192&&
                   uint64_t(newW)*newH<=16777216)
                    render(raster,presenter,newW,newH,mode,revision++,xray,gizmoMode);
            }
        }
        demand(rw_present_win32_close_v1(presenter)==0,"RW08_I3_PRESENTER_CLOSE_FAILED");
        presenter=0;
        demand(rw_gpu_raster_close_v1(raster)==0,"RW08_I3_RASTER_CLOSE_FAILED");
        raster=0;
        if(IsWindow(window))DestroyWindow(window);
        return 0;
    }catch(const std::exception& e){
        std::fprintf(stderr,"[FAIL] RW08_I3_PRESENTATION_SMOKE %s\n",e.what());
        if(presenter)rw_present_win32_close_v1(presenter);
        if(raster)rw_gpu_raster_close_v1(raster);
        if(window&&IsWindow(window))DestroyWindow(window);
        return 3;
    }
}
