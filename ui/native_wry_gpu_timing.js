/** RC18 P20 — DXR hardware-timed sample policy. Never CPU pixel readback.
 * No frame-buffer resize on camera input. The native D3D12 query measures
 * DispatchRays GPU time, not Tauri IPC/Present wall-clock time.
 */
export function nativeGpuHardwareMs(report){
 const value=report?.gpu?.gpuDispatchMs;
 return typeof value==='number'&&Number.isFinite(value)&&value>=0&&value<10000?value:null;
}
export function wryGpuSampleCount({mode='auto',interactive=false,gpuMs=null}={}){
 if(!['auto','performance','quality'].includes(mode))throw Error('RC18_WRY_QUALITY_MODE_INVALID');
 // One sample during authoring makes gizmo/camera response bounded.
 if(interactive||mode==='performance')return 1;
 // Never claim that a missing native timestamp is measured GPU time.
 if(!Number.isFinite(gpuMs)||gpuMs<0)return 1;
 // 4 is the native ABI maximum; more samples accumulate on GPU without
 // changing swapchain size or its DirectComposition layout.
 if(mode==='quality')return gpuMs<=8?4:gpuMs<=16?2:1;
 return gpuMs<=9?2:1;
}
