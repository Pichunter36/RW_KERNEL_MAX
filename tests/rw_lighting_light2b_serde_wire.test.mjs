import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {createPreviewLightingStore} from '../ui/preview_lighting.js';
import {createPreviewMaterialStore} from '../ui/preview_materials.js';
import {createNativeBeautyAppearance} from '../ui/native_beauty_bridge.js';
import {validateNativeBeautyAppearance} from '../ui/renderer/native_beauty_input.js';
import {exportProjectAppearance} from '../ui/project_appearance.js';
const source=p=>readFileSync(new URL('../'+p,import.meta.url),'utf8');
const wireKey='rotationDegXYZ';
const oldTypoKey='rotationDegXyz';
test('LIGHT-2B hotfix: SDK serde uses canonical rotationDegXYZ, not automatic rotationDegXyz',()=>{
 const rust=source('sdk/rw_render_contracts_0_8/rust/src/legacy_gpu_scene.rs');
 const field=rust.match(/pub struct NativeStudioLightPose\s*\{([\s\S]*?)\}/)?.[1]||'';
 assert.match(field,/#\[serde\(rename="rotationDegXYZ",alias="rotationDegXyz"\)\]/);
 assert.match(field,/pub rotation_deg_xyz:\[f32;3\]/);
 assert.match(rust,/#\[serde\(rename_all="camelCase",deny_unknown_fields\)\]\s*pub struct NativeStudioLightPose/);
});
test('LIGHT-2B hotfix: startup Beauty DTO and saved project use same strict pose key as SDK',()=>{
 const light=createPreviewLightingStore();
 const materials=createPreviewMaterialStore();
 const props=light.getLighting().studioLightPoses;
 props[0].rotationDegXYZ=[0,25,0];
 light.setLighting({studioLightPoses:props});
 const appearance=validateNativeBeautyAppearance(createNativeBeautyAppearance(light,materials));
 const saved=exportProjectAppearance(materials,light,[]);
 for(const pose of [...appearance.lighting.studioLightPoses,...saved.lighting.studioLightPoses]){
  assert.deepEqual(Object.keys(pose).sort(),['offsetR',wireKey].sort());
  assert.equal(Object.hasOwn(pose,oldTypoKey),false);
 }
});
test('LIGHT-2B hotfix: field contract matches strict project validator and DTO consumer',()=>{
 const pilot=source('src-tauri/src/rw_pilot_session.rs');
 const js=source('ui/renderer/native_beauty_input.js');
 assert.match(pilot,/obj\.contains_key\("rotationDegXYZ"\)/);
 assert.match(js,/p\.rotationDegXYZ/);
 assert.doesNotMatch(pilot,/obj\.contains_key\("rotationDegXyz"\)/);
});
