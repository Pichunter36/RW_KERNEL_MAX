import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {createRwGpuManagedViewportBridge} from '../ui/renderer/native_managed_viewport_bridge.js';
import {validCustomSpp} from '../ui/modules/rw-rt-quality/policy.js';
const source=p=>readFileSync(new URL('../'+p,import.meta.url),'utf8');
const pause=()=>new Promise(resolve=>setTimeout(resolve,25));
const appearance={materials:[{id:'builtin:default-neutral',baseColorLinear:[.5,.5,.5],metallic:0,roughness:.5,clearcoat:0}],assignments:{},lighting:{mode:'STUDIO',exposure:1,ambient:.4,environment:.7,key:1,fill:.5,rim:.4}};
test('RC88-S5: normal move/rotate keeps selected and actual DXR; direct geometry uses temporary Raster and restores DXR',async()=>{
 const previous=globalThis.document;
 globalThis.document={hidden:false,documentElement:{classList:{add(){},remove(){}}}};
 const modes=[];
 const bridge=createRwGpuManagedViewportBridge({
  invoke:async(cmd,args)=>{
   if(cmd==='rw_gpu_managed_status')return{contract:'rw.gpu.managed-status/1',enabled:true,progressiveAvailable:true,startupProgressive:true};
   if(cmd==='rw_gpu_managed_rt_status')return{contract:'rw.gpu.rt5-status/1',state:'READY',selectable:true};
   if(cmd==='rw_gpu_managed_update'){modes.push(args.input.mode);return{contract:'rw.gpu.managed-update/1',instanceCount:1};}
   if(cmd==='rw_gpu_managed_stats')return{contract:'rw.gpu.managed-stats/1',acceptedFrames:1,progressiveFrameState:'PRESENTED'};
   if(cmd==='rw_gpu_managed_stop')return null;
   throw Error(cmd);
  },host:{clientWidth:750,clientHeight:500,getBoundingClientRect:()=>({left:0,top:0,width:750,height:500})},
  viewport:{getView:()=>({yaw:0,pitch:0,zoom:2,pan:[0,0],projection:'ortho',width:750,height:500}),setExternalRendererActive(){},getNativeGizmoLines:()=>[]},
  getAppearance:()=>appearance,deviceScale:()=>1});
 const t={id:'obj',position:[1,0,0],rotation:[0,20,0],scale:[1,1,1]};
 try{
  assert.equal(await bridge.start(),true);
  assert.equal(modes.at(-1),'beauty-progressive');
  bridge.setTransformPreview([t]);await pause();
  assert.equal(modes.at(-1),'beauty-progressive');
  assert.equal(bridge.getStatus().renderMode,'beauty-progressive');
  bridge.clearTransformPreview();await pause();
  assert.equal(modes.at(-1),'beauty-progressive');
  bridge.setDirectFormPreview({objectId:'obj',parameterUid:'param',baseRevision:1,value:2},[t]);await pause();
  assert.equal(modes.at(-1),'beauty');
  assert.equal(bridge.getStatus().mode,'beauty-progressive');
  bridge.clearDirectFormPreview();await pause();
  assert.equal(modes.at(-1),'beauty-progressive');
  assert.equal(bridge.getStatus().progressiveRasterFallback,false);
 }finally{await bridge.stop();globalThis.document=previous;}
});
test('RC88-S5: strict Custom SPP and versioned GPU transport, no selects',()=>{
 for(const n of [16,32,48,96,512,2048])assert.equal(validCustomSpp(n),true);
 for(const n of [-1,0,1,17,2049,Infinity,NaN])assert.equal(validCustomSpp(n),false);
 const policy=source('engine/rw_kernel_gpu/backends/rt_beauty/rt6_quality_policy.h');
 const header=source('engine/rw_kernel_gpu/backends/d3d12_raster/rw_raster_backend_abi.h');
 const native=source('engine/rw_kernel_gpu/runtime/dcomp/rw_gpu_dcomp_session.cpp');
 const rust=source('src-tauri/src/rw_gpu_scene_pod.rs');
 const panel=source('ui/modules/rw-rt-quality/panel.js');
 assert.match(policy,/valid_v10/);
 assert.match(header,/sizeof\(RwRasterBeautyRequestRt6V10\)==272/);
 assert.match(header,/sizeof\(RwRasterBeautyRequestRt6V9\)==264/);
 assert.match(native,/q10->custom_target_spp/);
 assert.match(rust,/size_of::<Beauty>\(\)==304/);
 assert.match(rust,/"CUSTOM"=>\(5,input.rt_quality_target_spp\)/);
 assert.match(panel,/customSlider\.type='range'/);
 assert.doesNotMatch(panel,/<select|createElement\(['"]select['"]\)/i);
});
