import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {createRwGpuManagedViewportBridge} from '../ui/renderer/native_managed_viewport_bridge.js';
import {RT_DENOISE_VIEWS,validDenoiseView} from '../ui/modules/rw-rt-quality/policy.js';
const src=p=>readFileSync(new URL('../'+p,import.meta.url),'utf8');
const sleep=()=>new Promise(r=>setTimeout(r,35));
test('RT6-2C2A: transient Scale rejection does not lock Raster Safety; commit recovers Progressive',async()=>{
 const prev=globalThis.document;
 globalThis.document={hidden:false,documentElement:{classList:{add(){},remove(){}}}};
 let rejected=0,accepted=0;
 const appearance={materials:[{id:'builtin:default-neutral',baseColorLinear:[.5,.5,.5],metallic:0,roughness:.5,clearcoat:0}],assignments:{},lighting:{mode:'STUDIO',exposure:1,ambient:.4,environment:.7,key:1,fill:.5,rim:.4}};
 const bridge=createRwGpuManagedViewportBridge({
  invoke:async(cmd,args)=>{
   if(cmd==='rw_gpu_managed_status')return{contract:'rw.gpu.managed-status/1',enabled:true,progressiveAvailable:true,startupProgressive:true};
   if(cmd==='rw_gpu_managed_rt_status')return{contract:'rw.gpu.rt5-status/1',state:'READY',selectable:true};
   if(cmd==='rw_gpu_managed_update'){
    assert.equal(args.input.rtDiagnosticView,3);
    if(args.input.previewTransforms.length){rejected++;throw Error('RW08_I5_TRANSFORM_PREVIEW_REJECTED');}
    accepted++;return{contract:'rw.gpu.managed-update/1',instanceCount:1};
   }
   if(cmd==='rw_gpu_managed_stats')return{contract:'rw.gpu.managed-stats/1',acceptedFrames:1,progressiveFrameState:'PRESENTED'};
   if(cmd==='rw_gpu_managed_stop')return null;
   throw Error(cmd);
  },host:{clientWidth:750,clientHeight:500,getBoundingClientRect:()=>({left:0,top:0,width:750,height:500})},
  viewport:{getView:()=>({yaw:0,pitch:0,zoom:2,pan:[0,0],projection:'ortho',width:750,height:500}),setExternalRendererActive(){},getNativeGizmoLines:()=>[]},
  getAppearance:()=>appearance,getRtDiagnosticView:()=>3,deviceScale:()=>1});
 try{
  assert.equal(await bridge.start(),true);
  bridge.setTransformPreview([{id:'obj',position:[0,0,0],rotation:[0,0,0],scale:[1.3,1,1]}]);
  await sleep();
  assert.equal(rejected>0,true);
  assert.equal(bridge.getStatus().mode,'beauty-progressive');
  assert.equal(bridge.getStatus().renderMode,'beauty-progressive');
  assert.equal(bridge.getStatus().progressiveRasterFallback,false);
  bridge.clearTransformPreview();await sleep();
  assert.equal(accepted>=2,true);
  assert.equal(bridge.getStatus().progressiveRasterFallback,false);
 }finally{await bridge.stop();globalThis.document=prev;}
});
