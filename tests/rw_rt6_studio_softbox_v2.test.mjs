import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {createPreviewLightingStore} from '../ui/preview_lighting.js';
import {createNativeBeautyAppearance} from '../ui/native_beauty_bridge.js';
import {validateNativeBeautyAppearance} from '../ui/renderer/native_beauty_input.js';
const source=path=>readFileSync(new URL('../'+path,import.meta.url),'utf8');
const materials={list:()=>[{id:'mat',color:'#eeeeee',metallic:0,roughness:0.4,clearcoat:0}],getAssignments:()=>new Map()};
test('historical lighting settings default to accepted unit softbox size',()=>{
 const storage={getItem:()=>JSON.stringify({mode:'STUDIO',key:2,fill:1,rim:1}),setItem:()=>{}};
 const store=createPreviewLightingStore(storage);
 assert.deepEqual([store.getLighting().keySize,store.getLighting().fillSize,store.getLighting().rimSize],[1,1,1]);
 const appearance=createNativeBeautyAppearance(store,materials);
 assert.equal(validateNativeBeautyAppearance(appearance),appearance);
 assert.deepEqual([appearance.lighting.keySize,appearance.lighting.fillSize,appearance.lighting.rimSize],[1,1,1]);
});
test('independent view-only dimensions survive normalization and transport',()=>{
 const store=createPreviewLightingStore();
 store.setLighting({mode:'STUDIO_HDRI',keySize:0.25,fillSize:1.5,rimSize:3.0});
 const appearance=createNativeBeautyAppearance(store,materials);
 assert.deepEqual([appearance.lighting.keySize,appearance.lighting.fillSize,appearance.lighting.rimSize],[.25,1.5,3]);
 assert.equal(validateNativeBeautyAppearance(appearance),appearance);
 assert.equal(store.getLighting().mode,'STUDIO_HDRI');
});
test('V3 only in Progressive, V1 preserved for Raster and V2 for legacy tests',()=>{
 const rust=source('src-tauri/src/rw_gpu_scene_pod.rs');
 const wire=source('engine/rw_kernel_gpu/backends/d3d12_raster/rw_raster_backend_abi.h');
 assert.match(rust,/size:if !emission_colors\.is_empty\(\)\{mem::size_of::<Beauty>\(\) as u32\}else if matches!\(mode,10\|11\)\{288\}else\{64\}/);
 assert.match(rust,/abi:if !emission_colors\.is_empty\(\)\{0x0008061C\}else if matches!\(mode,10\|11\)\{0x0008061B\}else\{0x00080410\}/);
 assert.match(wire,/static_assert\(sizeof\(RwRasterBeautyRequestV1\)==64/);
 assert.match(wire,/static_assert\(sizeof\(RwRasterBeautyRequestRt6V2\)==80/);
 assert.match(wire,/static_assert\(sizeof\(RwRasterBeautyRequestRt6V3\)==88/);
});
test('DComp deep copies V2 tail and DXR hashes/apply sizes before rendering',()=>{
 const dcomp=source('engine/rw_kernel_gpu/runtime/dcomp/rw_gpu_dcomp_session.cpp');
 const trace=source('engine/rw_kernel_gpu/backends/rt_beauty/rt1b_shared_device.h');
 assert.match(dcomp,/g->beauty\.v11\.v10\.v9\.v8\.v7\.key_size=rt6->key_size/);
 assert.match(dcomp,/beauty\.v11\.v10\.v9\.v8\.v7\.base\.materials=geo\.materials/);
 assert.match(trace,/add\(rt6SoftboxSizes\.data\(\),sizeof\(rt6SoftboxSizes\)\)/);
 assert.match(trace,/make_rig\(effectiveFrame,rt6SoftboxSizes\)/);
});
