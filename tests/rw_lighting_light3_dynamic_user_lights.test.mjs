import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {createPreviewLightingStore} from '../ui/preview_lighting.js';
import {normalizeProjectAppearance,exportProjectAppearance} from '../ui/project_appearance.js';
import {createPreviewMaterialStore} from '../ui/preview_materials.js';
import {createNativeBeautyAppearance} from '../ui/native_beauty_bridge.js';
import {validateNativeBeautyAppearance} from '../ui/renderer/native_beauty_input.js';
const source=x=>readFileSync(new URL('../'+x,import.meta.url),'utf8');
const create=()=>({store:createPreviewLightingStore(),materials:createPreviewMaterialStore()});
test('LIGHT-3 Add Duplicate Rename Disable Remove use stable UID and preserve ordinal',()=>{
 const {store}=create();
 let d=store.studioLightCommand({type:'ADD'});
 assert.equal(d.userStudioLights[0].lightUid,'studio:user-0001');
 assert.equal(d.userStudioNextOrdinal,2);
 store.studioLightCommand({type:'UPDATE',lightUid:'studio:user-0001',patch:{
  name:'Work Softbox',colorLinear:[1,0,0],widthScale:2.5,heightScale:1.5,
  offsetR:[.5,-1,2],intensity:2.3,enabled:false}});
 d=store.studioLightCommand({type:'DUPLICATE',lightUid:'studio:user-0001'});
 assert.equal(d.userStudioLights[1].lightUid,'studio:user-0002');
 assert.equal(d.userStudioLights[1].name,'Work Softbox Copy');
 assert.equal(d.userStudioLights[1].enabled,true);
 assert.deepEqual(d.userStudioLights[1].offsetR,[.5,-1,2]);
 d=store.studioLightCommand({type:'REMOVE',lightUid:'studio:user-0001'});
 assert.equal(d.userStudioNextOrdinal,3);
 d=store.studioLightCommand({type:'ADD'});
 assert.equal(d.userStudioLights.at(-1).lightUid,'studio:user-0003');
 assert.throws(()=>store.studioLightCommand({type:'REMOVE',lightUid:'studio:key'}),/LIGHT_NOT_FOUND/);
 assert.throws(()=>store.studioLightCommand({type:'UPDATE',lightUid:'studio:user-0002',patch:{lightUid:'studio:key'}}),/PATCH_INVALID/);
});
test('LIGHT-3 Appearance V4 Save/Open and legacy 0.1 read unchanged',()=>{
 const {store,materials}=create();
 const legacy=exportProjectAppearance(materials,store,[]);
 assert.equal(legacy.contract,'rw.kernel.max.appearance/1.0');
 store.studioLightCommand({type:'ADD'});
 store.studioLightCommand({type:'UPDATE',lightUid:'studio:user-0001',patch:{colorLinear:[0,1,.3],offsetR:[-.75,0,1.25]}});
 const saved=exportProjectAppearance(materials,store,[]);
 assert.equal(saved.contract,'rw.kernel.max.appearance/1.0');
 assert.equal(saved.lighting.userStudioLights.length,1);
 assert.equal(saved.lighting.userStudioNextOrdinal,2);
 const reopened=normalizeProjectAppearance(JSON.parse(JSON.stringify(saved)),[]);
 const fresh=createPreviewLightingStore();fresh.loadProjectState(reopened.lighting);
 assert.deepEqual(fresh.getLighting().userStudioLights,store.getLighting().userStudioLights);
 assert.equal(fresh.getLightingDocument().lights.length,4);
 const native=createNativeBeautyAppearance(fresh,materials);
 assert.equal(validateNativeBeautyAppearance(native),native);
 fresh.studioLightCommand({type:'REMOVE',lightUid:'studio:user-0001'});
 const deleted=exportProjectAppearance(materials,fresh,[]);
 assert.equal(deleted.contract,'rw.kernel.max.appearance/1.0');
 assert.equal(deleted.lighting.userStudioNextOrdinal,2);
 fresh.studioLightCommand({type:'ADD'});
 assert.equal(fresh.getLighting().userStudioLights[0].lightUid,'studio:user-0002');
 assert.equal(normalizeProjectAppearance(legacy,[]).contract,'rw.kernel.max.appearance/1.0');
});
test('LIGHT-3 rejects corrupted or over-budget lights instead of silently clamping',()=>{
 const {store,materials}=create();
 store.studioLightCommand({type:'ADD'});
 assert.throws(()=>store.studioLightCommand({type:'UPDATE',lightUid:'studio:user-0001',patch:{offsetR:[5,0,0]}}),/LIGHT_VALUE_INVALID/);
 const bad=exportProjectAppearance(materials,store,[]);
 bad.lighting.userStudioLights[0].lightUid='studio:key';
 assert.throws(()=>normalizeProjectAppearance(bad,[]),/LIGHT3_UID/);
 assert.throws(()=>store.setLighting({userStudioLights:Array.from({length:254},(_,i)=>({
   lightUid:`studio:user-${String(i+1).padStart(4,'0')}`,name:'X',enabled:true,intensity:1,colorLinear:[1,1,1],
   widthScale:1,heightScale:1,offsetR:[0,0,0],rotationDegXYZ:[0,0,0]
 })),userStudioNextOrdinal:255}),/BUDGET/);
});
test('LIGHT-3 V6 payload is copied in DComp and merged into structured GPU list; old V5 prefix untouched',()=>{
 const h=source('engine/rw_kernel_gpu/backends/d3d12_raster/rw_raster_backend_abi.h');
 const rust=source('src-tauri/src/rw_gpu_scene_pod.rs');
 const dc=source('engine/rw_kernel_gpu/runtime/dcomp/rw_gpu_dcomp_session.cpp');
 const rt=source('engine/rw_kernel_gpu/backends/rt_beauty/rt1b_shared_device.h');
 assert.match(h,/sizeof\(RwRasterBeautyRequestRt6V5\)==224/);
 assert.match(h,/sizeof\(RwRasterBeautyRequestRt6V6\)==240/);
 assert.match(h,/sizeof\(RwRasterStudioUserLightV1\)==64/);
 assert.match(rust,/size_of::<Beauty>\(\)==304/);
 assert.match(rust,/abi:if !emission_colors\.is_empty\(\)\{0x0008061C\}else if matches!\(mode,10\|11\)\{0x0008061B\}else/);
 assert.match(dc,/g->user_lights.assign\(lights->user_lights/);
 assert.match(dc,/beauty.v11.v10.v9.v8.v7.user_lights=geo.user_lights.empty\(\)\?nullptr:geo.user_lights.data\(\)/);
 assert.match(rt,/append_user_studio_lights\(lightList.lights/);
 assert.match(rt,/user_light_count\)\s*add\(rt6V6->user_lights/);
});
