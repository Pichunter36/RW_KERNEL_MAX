// Independent S2 Windows GPU acceptance host. No editor, Tauri, Rust, JS, Wry.
#ifndef WIN32_LEAN_AND_MEAN
#define WIN32_LEAN_AND_MEAN
#endif
#ifndef NOMINMAX
#define NOMINMAX
#endif
#include <windows.h>
#include "rw_gpu_win32_session_v1.h"
#include "../../backends/d3d12_raster/rw_raster_backend_abi.h"
#include <chrono>
#include <cmath>
#include <cstdio>
#include <cstring>
#include <cwchar>
#include <thread>

namespace {
static bool alive=true;
LRESULT CALLBACK proc(HWND hwnd,UINT msg,WPARAM w,LPARAM l){
 if(msg==WM_CLOSE){DestroyWindow(hwnd);return 0;}
 if(msg==WM_DESTROY){alive=false;PostQuitMessage(0);return 0;}
 if(msg==WM_KEYDOWN&&w==VK_ESCAPE){DestroyWindow(hwnd);return 0;}
 return DefWindowProcW(hwnd,msg,w,l);
}
void messages(){MSG msg{};while(PeekMessageW(&msg,nullptr,0,0,PM_REMOVE)){
 TranslateMessage(&msg);DispatchMessageW(&msg);}}
void identity(float* m){for(int i=0;i<16;++i)m[i]=i%5==0?1.f:0.f;}
}
int wmain(int argc,wchar_t** argv){
 if(argc<2){std::puts("usage: rw_gpu_win32_host.exe SHADER_DIR [--smoke]");return 2;}
 const bool smoke=argc>=3&&std::wcscmp(argv[2],L"--smoke")==0;
 HINSTANCE instance=GetModuleHandleW(nullptr);
 WNDCLASSW wc{};wc.lpfnWndProc=proc;wc.hInstance=instance;
 wc.lpszClassName=L"RW_GPU_NATIVE_S2_HOST";
 wc.hCursor=LoadCursorW(nullptr,MAKEINTRESOURCEW(32512));
 if(!RegisterClassW(&wc))return 3;
 HWND hwnd=CreateWindowExW(0,wc.lpszClassName,L"RW_KERNEL_GPU | Independent D3D12 scheduler",
  WS_OVERLAPPEDWINDOW,CW_USEDEFAULT,CW_USEDEFAULT,1024,700,
  nullptr,nullptr,instance,nullptr);
 if(!hwnd)return 4;
 ShowWindow(hwnd,SW_SHOW);UpdateWindow(hwnd);
 uint64_t session=0;
 if(rw_gpu_win32_session_open_v1(uint64_t(uintptr_t(hwnd)),argv[1],&session)!=0){
  std::puts("[FAIL] RC82_S2_NATIVE_SESSION_OPEN");DestroyWindow(hwnd);return 5;}
 constexpr float positions[]={-0.8f,-0.8f,0.0f,0.8f,-0.8f,0.f,0.f,0.8f,0.f};
 constexpr uint32_t indices[]={0,1,2};
 RwRasterMeshV1 mesh{positions,3,indices,3};
 RwRasterInstanceV1 inst{};identity(inst.model_column_major);
 inst.base_rgba[0]=0.88f;inst.base_rgba[1]=0.55f;
 inst.base_rgba[2]=0.30f;inst.base_rgba[3]=1.f;
 RwRasterDrawRequestV1 draw{};draw.size=sizeof(draw);draw.abi_version=RW_RASTER_ABI_V1;
 draw.width=960;draw.height=600;draw.mode=RW_RASTER_MODE_SOLID;
 draw.mesh_count=1;draw.meshes=&mesh;draw.instance_count=1;draw.instances=&inst;
 identity(draw.view_projection_column_major);draw.scene_revision=1;
 RwGpuWin32SceneV1 scene{sizeof(scene),RW_GPU_WIN32_SESSION_ABI_V1,&draw,nullptr,nullptr};
 if(rw_gpu_win32_session_set_scene_v1(session,&scene)!=0){
  rw_gpu_win32_session_close_v1(session);DestroyWindow(hwnd);return 6;}
 bool benchmark_started=false,benchmark_done=false;
 auto started=std::chrono::steady_clock::now();
 while(alive){
  messages();
  RwGpuWin32StatsV1 stats{};stats.size=sizeof(stats);
  stats.abi_version=RW_GPU_WIN32_SESSION_ABI_V1;
  if(rw_gpu_win32_session_stats_v1(session,&stats)!=0)break;
  if(stats.scheduler.accepted_frames>0&&!benchmark_started&&!benchmark_done){
   if(rw_gpu_win32_session_benchmark_v1(session,1000)!=0)break;
   benchmark_started=true;
  }
  if(stats.scheduler.benchmark_done){
   benchmark_done=true;
   std::printf("[PASS] RC82_S2_NATIVE_GPU: frames=%llu bench=%.1f FPS; presentation=%.2f ms; no JS/Rust IPC\n",
    static_cast<unsigned long long>(stats.scheduler.accepted_frames),
    stats.scheduler.benchmark_e2e_fps,stats.last_present_cpu_ms);
   if(smoke)break;
   benchmark_started=true; // no automatic restart
  }
  if(std::chrono::steady_clock::now()-started>std::chrono::seconds(smoke?10:30))break;
  std::this_thread::sleep_for(std::chrono::milliseconds(10));
 }
 const int rc=rw_gpu_win32_session_close_v1(session);
 if(alive)DestroyWindow(hwnd);
 if(rc!=0||!benchmark_done){std::puts("[FAIL] RC82_S2_GPU_HOST_NO_CONFIRMED_BENCH");return 7;}
 return 0;
}
