import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {createRwGpuManagedViewportBridge} from '../ui/renderer/native_managed_viewport_bridge.js';
const read=p=>readFileSync(new URL('../'+p,import.meta.url),'utf8');
const app={materials:[{id:'builtin:default-neutral',baseColorLinear:[.5,.5,.5],metallic:0,roughness:.5,clearcoat:0}],assignments:{},lighting:{mode:'STUDIO',exposure:1,ambient:.4,environment:.7,key:1,fill:.5,rim:.4}};
async function mockBridge({progressiveAvailable,startupProgressive,startupBeauty=false,
 runtimeState=progressiveAvailable?'CAN_INITIALIZE':'UNSUPPORTED',failProgressive=false,
 frameFailure=false}){
 const old=globalThis.document;
 globalThis.document={hidden:false,documentElement:{classList:{add(){},remove(){}}}};
 const modes=[],notifications=[];
 const bridge=createRwGpuManagedViewportBridge({
  invoke:async(name,args)=>{
   if(name==='rw_gpu_managed_status')return {contract:'rw.gpu.managed-status/1',enabled:true,progressiveAvailable,startupProgressive,startupBeauty};
   if(name==='rw_gpu_managed_rt_status'){
    const state=failProgressive&&modes.includes('beauty-progressive')?'FAILED':
      modes.at(-1)==='beauty-progressive'?'READY':runtimeState;
    return {contract:'rw.gpu.rt5-status/1',state,
      selectable:state==='READY'||state==='CAN_INITIALIZE',diagnostic:'MOCK_RT5_'+state};
   }
   if(name==='rw_gpu_managed_update'){
    modes.push(args.input.mode);
    if(failProgressive&&args.input.mode==='beauty-progressive')throw Error('RW_RT5_B_LAZY_INIT_FAILED:MOCK_VENDOR_MISSING');
    return {contract:'rw.gpu.managed-update/1',sceneRevision:1,instanceCount:1};
   }
   if(name==='rw_gpu_managed_stats')return {contract:'rw.gpu.managed-stats/1',acceptedFrames:1,
    progressiveFrameState:frameFailure&&modes.at(-1)==='beauty-progressive'?'FAILED':'PRESENTED',
    progressiveFrameDiagnostic:frameFailure&&modes.at(-1)==='beauty-progressive'?
      'RW_RT5_FRAME_GPU_PREPARE:rc=-14:MOCK_NRD_DISPATCH_FAILED':'RW_RT5_FRAME_PROGRESSIVE_PRESENTED'};
   if(name==='rw_gpu_managed_stop')return null;
   throw Error(name);
  },host:{clientWidth:750,clientHeight:500,getBoundingClientRect:()=>({left:0,top:0,width:750,height:500})},
  viewport:{getView:()=>({yaw:.1,pitch:.4,zoom:2,pan:[0,0],projection:'ortho',width:750,height:500}),setExternalRendererActive(){},getNativeGizmoLines:()=>[]},
  getAppearance:()=>app,deviceScale:()=>1,onStatus:r=>notifications.push(r)});
 try {await bridge.start();return {bridge,modes,notifications,restore:()=>{globalThis.document=old;}};}
 catch(e){globalThis.document=old;throw e;}
}
test('RT5-A native standalone --rt chooses Progressive, then Interactive and back',async()=>{
 const {bridge,modes,restore}=await mockBridge({progressiveAvailable:true,startupProgressive:true});
 try{
  assert.equal(modes[0],'beauty-progressive');
  assert.equal(bridge.getStatus().startupMode,'beauty-progressive');
  assert.ok(bridge.getStatus().viewModes.includes('beauty-progressive'));
  bridge.setMode('beauty');await new Promise(resolve=>setTimeout(resolve,10));
  assert.equal(modes.at(-1),'beauty');
  bridge.setMode('beauty-progressive');await new Promise(resolve=>setTimeout(resolve,10));
  assert.equal(modes.at(-1),'beauty-progressive');
  await bridge.stop();
 }finally{restore();}
});
test('RT5-A ordinary Pilot/Raster UI never advertises unavailable Progressive',async()=>{
 const {bridge,modes,restore}=await mockBridge({progressiveAvailable:false,startupProgressive:false});
 try{
  assert.equal(modes[0],'solid');
  assert.ok(!bridge.getStatus().viewModes.includes('beauty-progressive'));
  assert.throws(()=>bridge.setMode('beauty-progressive'),/RW_RT5_B_PROGRESSIVE_UNAVAILABLE/);
  await bridge.stop();
 }finally{restore();}
});
test('RT5-A standalone --raster explicitly starts in Beauty Interactive',async()=>{
 const {bridge,modes,restore}=await mockBridge({progressiveAvailable:false,startupProgressive:false,startupBeauty:true});
 try{
  assert.equal(modes[0],'beauty');
  assert.equal(bridge.getStatus().startupMode,'beauty');
  assert.ok(!bridge.getStatus().viewModes.includes('beauty-progressive'));
  await bridge.stop();
 }finally{restore();}
});
test('RT5-A semantic mode 11 stays private to DComp, public Raster mode 10 unchanged',()=>{
 const dcomp=read('engine/rw_kernel_gpu/runtime/dcomp/rw_gpu_dcomp_session.cpp');
 const router=read('engine/rw_kernel_gpu/runtime/dcomp/rw_rt5_progressive_route.h');
 const raster=read('engine/rw_kernel_gpu/backends/d3d12_raster/raster_d3d12.cpp');
 const host=read('engine/rw_kernel_gpu/adapters/raster_dcomp/rw08_viewport_host.cpp');
 const rust=read('src-tauri/src/rw_gpu_editor_adapter.rs');
 const pod=read('src-tauri/src/rw_gpu_scene_pod.rs');
 const managed=read('src-tauri/src/rw_gpu_managed_viewport.rs');
 assert.match(router,/RW_GPU_DCOMP_MODE_BEAUTY_PROGRESSIVE 11u/);
 assert.match(router,/return progressive\(mode\)\?10u:mode;/);
 assert.match(dcomp,/draw\.mode=rw_rt5::raster_mode\(s->mode\)/);
 assert.match(dcomp,/rw08_host_set_rt_progressive_v1\(h\.backend,rw_rt5::progressive\(s->mode\)\?1u:0u\)/);
 assert.match(dcomp,/temporal\.mode=draw\.mode/);
 assert.match(host,/rw_gpu_raster_set_rt_progressive_v1\(host->raster,enabled\)/);
 assert.match(raster,/bool rt_mode_explicit=false/);
 assert.match(raster,/rt3d_experimental&&\(!rt_mode_explicit\|\|rt3d_selected\)/);
 assert.match(raster,/reset_progressive_history/);
 assert.match(rust,/"beauty-progressive"=>Ok\(11\)/);
 assert.match(pod,/matches!\(mode,1\|4\|5\|10\|11\)/);
 assert.match(managed,/startup_progressive/);
 assert.match(read('STANDALONE_RUN.BAT'),/--rw-beauty-progressive/);
 assert.match(read('STANDALONE_RUN.BAT'),/--rw-beauty-interactive/);
 assert.match(read('engine/rw_kernel_gpu/backends/d3d12_raster/rw_raster_backend_abi.h'),/#define RW_RASTER_MODE_BEAUTY 10u/);
 assert.doesNotMatch(read('engine/rw_kernel_gpu/backends/d3d12_raster/rw_raster_backend_abi.h'),/#define RW_RASTER_MODE_BEAUTY_PROGRESSIVE/);
});


test('RT5-B ordinary Pilot session offers capability after native probe, lazily activates Progressive',async()=>{
 const {bridge,modes,restore}=await mockBridge({progressiveAvailable:true,startupProgressive:false});
 try{
  assert.equal(modes[0],'solid');
  assert.equal(bridge.getStatus().progressiveState,'CAN_INITIALIZE');
  assert.ok(bridge.getStatus().viewModes.includes('beauty-progressive'));
  bridge.setMode('beauty-progressive');await new Promise(r=>setTimeout(r,10));
  assert.equal(modes.at(-1),'beauty-progressive');
  assert.equal(bridge.getStatus().progressiveState,'READY');
  bridge.setMode('beauty');await new Promise(r=>setTimeout(r,10));
  assert.equal(modes.at(-1),'beauty');
  await bridge.stop();
 }finally{restore();}
});
test('RT5-B failed lazy initialization preserves Raster and exposes diagnostic without false Ready',async()=>{
 const errors=[];
 const {bridge,modes,restore}=await mockBridge({progressiveAvailable:true,startupProgressive:false,failProgressive:true});
 try{
  assert.equal(bridge.getStatus().mode,'solid');
  bridge.setMode('beauty-progressive');await new Promise(r=>setTimeout(r,50));
  assert.equal(bridge.getStatus().mode,'beauty-progressive');
  assert.equal(bridge.getStatus().renderMode,'beauty');
  assert.equal(bridge.getStatus().progressiveRasterFallback,true);
  assert.equal(modes.at(-1),'beauty');
  assert.equal(bridge.getStatus().progressiveState,'FAILED');
  assert.match(bridge.getStatus().progressiveDiagnostic,/FAILED|LAZY_INIT/);
  assert.ok(!bridge.getStatus().viewModes.includes('beauty-progressive'));
  await bridge.stop();
 }finally{restore();}
});
test('RT5-B native source exposes same-session lazy init and read-only capability query',()=>{
 const raster=read('engine/rw_kernel_gpu/backends/d3d12_raster/raster_d3d12.cpp');
 const dcomp=read('engine/rw_kernel_gpu/runtime/dcomp/rw_gpu_dcomp_session.cpp');
 const rust=read('src-tauri/src/rw_gpu_managed_viewport.rs');
 const main=read('src-tauri/src/main.rs');
 assert.match(raster,/void ensure_rt5b_progressive\(\)/);
 assert.match(raster,/rw_rt_init::initialize\(rt1b,device\.Get\(\),queue\.Get\(\)/);
 assert.match(read('engine/rw_kernel_gpu/backends/rt_beauty/rt_canonical_init_policy.h'),/queue,ptr\(a.compose\),a.compose.size\(\)/);
 assert.match(raster,/rt3d_experimental=true; \/\/ Ready only after real native setup succeeds/);
 assert.match(raster,/rt5b_lazy_failed=true/);
 assert.match(dcomp,/rw_gpu_dcomp_session_rt_progressive_status_v1/);
 assert.match(dcomp,/rw08_host_set_rt_progressive_v1\(h->backend,1u\)/);
 assert.match(rust,/pub fn rw_gpu_managed_rt_status\(app:AppHandle\)/);
 assert.match(main,/managed::rw_gpu_managed_rt_status/);
});

test('RT5-B2 asynchronous Progressive GPU PREPARE failure triggers visible error and Raster recovery',async()=>{
 const {bridge,modes,notifications,restore}=await mockBridge({
  progressiveAvailable:true,startupProgressive:false,frameFailure:true});
 try{
  bridge.setMode('beauty-progressive');
  await new Promise(resolve=>setTimeout(resolve,360)); // native frame poll, not UI update ACK
  assert.equal(bridge.getStatus().mode,'beauty-progressive');
  assert.equal(bridge.getStatus().renderMode,'beauty');
  assert.equal(bridge.getStatus().progressiveRasterFallback,true);
  assert.equal(modes.at(-1),'beauty');
  assert.ok(notifications.some(n=>n.reason==='GPU_ERROR'&&
    n.lastError.includes('RW_RT5_FRAME_GPU_PREPARE')));
  assert.match(bridge.getStatus().progressiveDiagnostic,/MOCK_NRD_DISPATCH_FAILED/);
  await bridge.stop();
 }finally{restore();}
});
test('RT5-B2 source distinguishes DXR setup READY from first actual DComp Present',()=>{
 const dcomp=read('engine/rw_kernel_gpu/runtime/dcomp/rw_gpu_dcomp_session.cpp');
 const rust=read('src-tauri/src/rw_gpu_managed_viewport.rs');
 const ui=read('ui/renderer/native_managed_viewport_bridge.js');
 assert.match(dcomp,/rw_gpu_dcomp_session_rt_frame_health_v1/);
 assert.match(dcomp,/frame_failed\(h,s->mode,overlay_only\?"OVERLAY_PREPARE":"GPU_PREPARE",-14,frame\.diagnostic\)/);
 assert.match(dcomp,/h\.last_presented_mode=h\.pending\.snapshot\?/);
 assert.match(rust,/pub fn frame_health\(&self,id:u64\)/);
 assert.match(rust,/progressive_frame_state,progressive_frame_diagnostic/);
 assert.match(ui,/progressiveFrameState==='FAILED'/);
 assert.match(ui,/RW_RT5_FRAME_FIRST_PRESENT_TIMEOUT_15000MS/);
});

test('RT6-1 Progressive forwards authored Studio lighting without changing Raster semantics',()=>{
 const native=read('src-tauri/src/rw_gpu_scene_pod.rs');
 const defaults=read('ui/preview_lighting.js');
 const frontend=read('engine/rw_kernel_gpu/backends/rt_beauty/rt1b_shared_device.h');
 const app=read('ui/app.js');
 assert.match(defaults,/mode:'STUDIO_HDRI'/);
 assert.match(frontend,/if\(beauty\.lighting_mode>2\)/);
 assert.match(native,/lighting_mode:match l\.mode\.as_str\(\)/);
 assert.match(native,/"STUDIO_HDRI"=>2/);
 assert.match(app,/RT6 STUDIO AREA \(CAMERA FOLLOW\)/);
});
