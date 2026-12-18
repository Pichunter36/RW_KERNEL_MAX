import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {createRwGpuManagedViewportBridge} from '../ui/renderer/native_managed_viewport_bridge.js';
const read=p=>readFileSync(new URL('../'+p,import.meta.url),'utf8');
test('GEOM-SMOOTH-1: removed artist control retains stored GPU shading angle and ABI',()=>{
 const slider=read('ui/modules/rw-shading/smooth_angle.js');
 const host=read('ui/modules/rw-lighting/panel.js');
 const rust=read('src-tauri/src/rw_gpu_editor_adapter.rs');
 const pod=read('src-tauri/src/rw_gpu_scene_pod.rs');
 const dcomp=read('engine/rw_kernel_gpu/runtime/dcomp/rw_gpu_dcomp_session.cpp');
 const raster=read('engine/rw_kernel_gpu/backends/d3d12_raster/raster_d3d12.cpp');
 const header=read('engine/rw_kernel_gpu/backends/d3d12_raster/rw_raster_backend_abi.h');
 assert.match(slider,/appendRWSlider\(row,'Smooth angle',angle,1,89,1/);
 assert.doesNotMatch(host,/SHADING · SMOOTH ANGLE/);
 const panel=read('ui/lighting_panel.js');
 assert.match(panel,/readSmoothAnglePreference\(uiStorage\)/);
 assert.doesNotMatch(panel,/createSmoothAngleControl\(/);
 assert.doesNotMatch(slider,/createElement\(['"]select['"]\)/);
 assert.match(rust,/smooth_angle_degrees:f32/);
 assert.match(pod,/smooth_angle_degrees:input\.smooth_angle_degrees/);
 assert.match(dcomp,/rw_raster_beauty_rt6_v12\(b\)/);
 assert.match(raster,/mesh_cache_smooth_degrees==smooth_degrees/);
 assert.match(raster,/mesh\.positions_xyz,mesh\.vertex_count,mesh\.indices,mesh\.index_count,smooth_degrees\)/);
 assert.match(header,/sizeof\(RwRasterBeautyRequestRt6V12\)==288/);
 assert.match(pod,/size_of::<Beauty>\(\)==304/);
});
test('GEOM-SMOOTH-1: managed wire sends selected angle in render request',async()=>{
 const prior=globalThis.document;
 globalThis.document={hidden:false,documentElement:{classList:{add(){},remove(){}}}};
 const inputs=[];
 const appearance={materials:[{id:'builtin:default-neutral',baseColorLinear:[.5,.5,.5],metallic:0,roughness:.5,clearcoat:0}],assignments:{},lighting:{mode:'STUDIO',exposure:1,ambient:.4,environment:.7,key:1,fill:.5,rim:.4}};
 const bridge=createRwGpuManagedViewportBridge({
  invoke:async(cmd,args)=>{
   if(cmd==='rw_gpu_managed_status')return {contract:'rw.gpu.managed-status/1',enabled:true,progressiveAvailable:true,startupProgressive:true};
   if(cmd==='rw_gpu_managed_rt_status')return {contract:'rw.gpu.rt5-status/1',state:'READY',selectable:true};
   if(cmd==='rw_gpu_managed_update'){inputs.push(args.input);return {contract:'rw.gpu.managed-update/1',instanceCount:1};}
   if(cmd==='rw_gpu_managed_stats')return {contract:'rw.gpu.managed-stats/1',acceptedFrames:1,progressiveFrameState:'PRESENTED'};
   if(cmd==='rw_gpu_managed_stop')return null;
   throw Error(cmd);
  },host:{clientWidth:750,clientHeight:500,getBoundingClientRect:()=>({left:0,top:0,width:750,height:500})},
  viewport:{getView:()=>({yaw:0,pitch:0,zoom:2,pan:[0,0],projection:'ortho',width:750,height:500}),setExternalRendererActive(){},getNativeGizmoLines:()=>[]},
  getAppearance:()=>appearance,getSmoothAngle:()=>72,deviceScale:()=>1});
 try{
  assert.equal(await bridge.start(),true);
  assert.equal(inputs.at(-1)?.smoothAngleDegrees,72);
  assert.equal(inputs.at(-1)?.mode,'beauty-progressive');
 }finally{await bridge.stop();globalThis.document=prior;}
});
