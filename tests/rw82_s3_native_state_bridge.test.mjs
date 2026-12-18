import {test} from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {createRwGpuManagedViewportBridge} from '../ui/renderer/native_managed_viewport_bridge.js';

const source=path=>readFileSync(new URL('../'+path,import.meta.url),'utf8');
const sleep=ms=>new Promise(resolve=>setTimeout(resolve,ms));
test('RC82-S3 UI submits state revisions, never requests render or temporal ACK',async()=>{
 const oldDoc=globalThis.document;
 globalThis.document={hidden:false,documentElement:{classList:{add(){},remove(){}}}};
 const calls=[],effects=[];
 const host={clientWidth:750,clientHeight:500,getBoundingClientRect:()=>({left:8,top:18,width:750,height:500})};
 const viewport={getView:()=>({yaw:.1,pitch:.4,zoom:2,pan:[0,0],projection:'ortho',width:750,height:500}),
  setExternalRendererActive(value){effects.push(value);},getNativeGizmoLines:()=>[]};
 let updates=0;
 const invoke=async(name,args)=>{
  calls.push(name);
  if(name==='rw_gpu_managed_status')return {contract:'rw.gpu.managed-status/1',enabled:true};
  if(name==='rw_gpu_managed_rt_status')return {contract:'rw.gpu.rt5-status/1',state:'UNSUPPORTED',selectable:false,diagnostic:'MOCK_DXR_UNSUPPORTED'};
  if(name==='rw_gpu_managed_update'){
   assert.equal(args.input.width,750);++updates;
   return {contract:'rw.gpu.managed-update/1',sceneRevision:1,meshCount:1,
     instanceCount:1,updateKind:'CAMERA',visualBound:true};
  }
  if(name==='rw_gpu_managed_stats')return {contract:'rw.gpu.managed-stats/1',acceptedFrames:4,
    benchmarkActive:false,benchmarkDone:false,lastFrameMs:3.2};
  if(name==='rw_gpu_managed_stop')return null;
  throw Error('Unexpected per-frame or unknown command '+name);
 };
 const bridge=createRwGpuManagedViewportBridge({invoke,host,viewport,deviceScale:()=>1,
   getAppearance:()=>({materials:[{id:'builtin:default-neutral',baseColorLinear:[.5,.5,.5],metallic:0,
    roughness:.5,clearcoat:0}],assignments:{},lighting:{mode:'STUDIO',exposure:1,ambient:.4,
    environment:.7,key:1,fill:.5,rim:.4}})});
 try{
  assert.equal(await bridge.start(),true);
  assert.equal(updates,1);
  bridge.scheduleCamera();bridge.scheduleOverlay();bridge.scheduleCamera();
  await sleep(20);
  assert.ok(updates>=2&&updates<=3,'coalesced state updates, no frame loop');
  assert.ok(!calls.includes('rw08_viewport_frame')&&!calls.includes('rw08_viewport_ack'));
  assert.equal(bridge.getStatus().active,true);
  await bridge.stop();
  assert.equal(calls.at(-1),'rw_gpu_managed_stop');
 }finally{globalThis.document=oldDoc;}
});
test('RC82-S3 managed Rust owns state, native scheduler owns Present/temporal/benchmark',()=>{
 const ui=source('ui/renderer/native_managed_viewport_bridge.js');
 const rust=source('src-tauri/src/rw_gpu_managed_viewport.rs');
 const native=source('engine/rw_kernel_gpu/runtime/dcomp/rw_gpu_dcomp_session.cpp');
 assert.doesNotMatch(ui,/rw08_viewport_frame|rw08_viewport_ack|ackPresent|setTimeout\(.*requestFullFrame/);
 assert.match(ui,/rw_gpu_managed_update/);
 assert.match(ui,/rw_gpu_managed_benchmark/);
 assert.match(rust,/session\.module\.begin\(session\.id\)/);
 assert.match(rust,/session\.module\.commit\(session\.id\)/);
 assert.match(native,/rw08_host_temporal_history_settle_v1/);
 assert.match(native,/rw08_host_publish_v1/);
});

test('RC82-S3 HF2: Tauri commands resolve in their defining module, Rust Debug and FFI pointer are typed',()=>{
 const main=source('src-tauri/src/main.rs');
 const host=source('src-tauri/src/rw_gpu_editor_adapter.rs');
 const managed=source('src-tauri/src/rw_gpu_managed_viewport.rs');
 assert.match(host,/#\[path="rw_gpu_managed_viewport\.rs"\]\s*pub\(crate\) mod managed;/);
 for(const command of ['status','update','stats','benchmark','stop']){
  assert.match(managed,new RegExp(`#\\[tauri::command\\][\\s\\S]*?\\b(?:async\\s+)?fn rw_gpu_managed_${command}\\b`));
  assert.ok(main.includes(`rw_gpu_editor_adapter::managed::rw_gpu_managed_${command}`),
    `Command ${command} must be registered from its definition module (Tauri generated macros)`);
  assert.ok(!main.includes(`rw_gpu_editor_adapter::rw_gpu_managed_${command}`),
    `Command ${command} cannot be registered through a re-export`);
 }
 assert.match(host,/#\[derive\(Clone,Debug,Deserialize\)\][\s\S]{0,100}pub struct Rw08GizmoLine/);
 assert.match(managed,/ptr::from_ref\(overlay\)\.cast::<c_void>\(\)/);
 assert.doesNotMatch(managed,/\(overlay as \*const _\)\.cast\(\)/);
});


test('RC82-S3 HF3: every scene packet opaque pointer uses a typed address conversion',()=>{
 const managed=source('src-tauri/src/rw_gpu_managed_viewport.rs');
 // Rust's `(&value as *const _).cast()` produces E0282 on Windows Rust.
 // Keep the pointee inferred by ptr::from_ref; cast only to explicit C void.
 const packet=managed.match(/let packet=ffi::Scene\{[\s\S]*?mesh_uids:[\s\S]*?\};/)?.[0];
 assert.ok(packet,'scene packet constructor must exist');
 for(const field of ['draw','beauty','grid']){
  assert.ok(packet.includes(`${field}:`));
 }
 assert.match(packet,/draw:std::ptr::from_ref\(&resources\.draw\)\.cast::<std::ffi::c_void>\(\)/);
 assert.match(packet,/beauty:resources\.beauty\.as_ref\(\)\.map_or\(std::ptr::null\(\),\s*\|v\|std::ptr::from_ref\(v\)\.cast::<std::ffi::c_void>\(\)\)/);
 assert.match(packet,/grid:if input\.grid\{\s*std::ptr::from_ref\(&resources\.grid\)\.cast::<std::ffi::c_void>\(\)/);
 assert.doesNotMatch(packet,/as \*const _|\.cast\(\)/);
});


test('RC82-S4A GPU timestamp from PREPARE, missing samples never presented as zero',()=>{
 const host=source('engine/rw_kernel_gpu/adapters/raster_dcomp/rw08_viewport_host.cpp');
 const dcomp=source('engine/rw_kernel_gpu/runtime/dcomp/rw_gpu_dcomp_session.cpp');
 const native=source('engine/rw_kernel_gpu/runtime/rw_gpu_session.cpp');
 const rust=source('src-tauri/src/rw_gpu_managed_viewport.rs');
 const managed=source('ui/renderer/native_managed_viewport_bridge.js');
 assert.match(host,/gpuBeautyMs=%\.3f;recordMs=%\.3f;fenceWaitMs=%\.3f/);
 assert.match(dcomp,/receipt->gpu_ms=overlay_only\?-1\.:phase\(frame\.diagnostic,"gpuBeautyMs="\)/);
 assert.doesNotMatch(dcomp,/std::max\(0\.,phase\(frame\.diagnostic/);
 assert.match(native,/gpu_samples=0/);
 assert.match(native,/std::isfinite\(receipt\.gpu_ms\)/);
 assert.match(native,/receipt\.present_ms=presented==0\?Ms\(/);
 assert.match(rust,/average_gpu_ms:Option<f64>/);
 assert.match(managed,/nativePresentCallMs:stats\?\.averagePresentMs/);
});
