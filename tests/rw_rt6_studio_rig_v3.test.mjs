import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {createPreviewLightingStore} from '../ui/preview_lighting.js';
import {createNativeBeautyAppearance} from '../ui/native_beauty_bridge.js';
import {validateNativeBeautyAppearance} from '../ui/renderer/native_beauty_input.js';
const source=p=>readFileSync(new URL('../'+p,import.meta.url),'utf8');
const materials={list:()=>[{id:'default',color:'#ffffff',metallic:0,roughness:0.5,clearcoat:0}],getAssignments:()=>new Map()};
test('UI: Studio controls are owned by replaceable module, gated to Progressive',()=>{
 const host=source('ui/lighting_panel.js');
 const ui=source('ui/modules/rw-lighting/panel.js');
 assert.match(host,/createCompactLightingPanel/);
 assert.match(host,/if\(modeChanged\)drawLighting\(\)/);
 assert.match(ui,/const progressive=getViewMode\(\)==='beauty-progressive'/);
 assert.match(ui,/if\(progressive\)/);
 assert.match(ui,/studioRigMode==='WORLD_LOCKED'/);
 assert.doesNotMatch(host,/SOFTBOX SIZE · PROGRESSIVE/);
});
test('working-only rig state normalizes and transports without changing authored materials',()=>{
 const store=createPreviewLightingStore();
 assert.deepEqual([store.getLighting().studioRigMode,store.getLighting().studioRigAzimuthDeg],['CAMERA_FOLLOW',0]);
 store.setLighting({mode:'STUDIO_HDRI',studioRigMode:'WORLD_LOCKED',studioRigAzimuthDeg:160,keySize:2.5});
 const a=createNativeBeautyAppearance(store,materials);
 assert.equal(validateNativeBeautyAppearance(a),a);
 assert.deepEqual([a.lighting.studioRigMode,a.lighting.studioRigAzimuthDeg,a.lighting.keySize],['WORLD_LOCKED',160,2.5]);
 store.setPreset('Soft');
 assert.equal(store.getLighting().studioRigMode,'WORLD_LOCKED');
 assert.equal(store.getLighting().studioRigAzimuthDeg,160);
 assert.equal(store.getLighting().keySize,2.5);
});
test('V3 deep copy, bounded rig mode, and static content hash instead of camera-follow history',()=>{
 const rust=source('src-tauri/src/rw_gpu_scene_pod.rs');
 const dcomp=source('engine/rw_kernel_gpu/runtime/dcomp/rw_gpu_dcomp_session.cpp');
 const rt=source('engine/rw_kernel_gpu/backends/rt_beauty/rt1b_shared_device.h');
 assert.match(rust,/0x0008061B/); // V7 supersedes V6 in Progressive; V3/V5/V6 prefixes remain
 assert.match(dcomp,/g->beauty\.v11\.v10\.v9\.v8\.v7\.studio_rig_mode=rt6v3->studio_rig_mode/);
 assert.match(dcomp,/rt6v3->studio_rig_mode>1u/);
 assert.match(rt,/studioWorldLocked/);
 assert.match(rt,/camera_rig_changes_static_epoch/);
 assert.match(rt,/add\(&rigMode,sizeof\(rigMode\)\)/);
 assert.match(rt,/world_locked_frame\(frame,rt6V3->studio_rig_azimuth_deg\)/);
});
