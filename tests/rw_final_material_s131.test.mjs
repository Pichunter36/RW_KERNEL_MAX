import {test} from 'node:test';
import assert from 'node:assert/strict';
import {createPreviewMaterialStore,hexToLinear} from '../ui/preview_materials.js';
import {createPreviewLightingStore} from '../ui/preview_lighting.js';
import {exportProjectAppearance,normalizeProjectAppearance} from '../ui/project_appearance.js';
import {createNativeBeautyAppearance} from '../ui/native_beauty_bridge.js';
import {validateNativeBeautyAppearance} from '../ui/renderer/native_beauty_input.js';
const scene=[{id:'body'}];
test('S131 emission project roundtrip, legacy shape and color wire',()=>{
 const m=createPreviewMaterialStore(),l=createPreviewLightingStore();
 const mat=m.createUser({name:'Emitter',color:'#ff8000',emissionStrength:4.5});m.assign(['body'],mat.id);
 const saved=exportProjectAppearance(m,l,scene);assert.equal(saved.contract,'rw.kernel.max.appearance/1.0');
 assert.equal(saved.userMaterials[0].emissionStrength,4.5);
 const fresh=createPreviewMaterialStore();fresh.loadProjectState(JSON.parse(JSON.stringify(saved)));
 assert.deepEqual(exportProjectAppearance(fresh,l,scene),saved);
 const native=validateNativeBeautyAppearance(createNativeBeautyAppearance(l,fresh));
 const wire=native.materials.find(x=>x.id===mat.id);
 assert.equal(wire.emissionStrength,4.5);assert.deepEqual(wire.baseColorLinear,hexToLinear('#ff8000'));
 fresh.editUser(mat.id,{emissionStrength:0});const legacy=exportProjectAppearance(fresh,l,scene);
 assert.equal(legacy.contract,'rw.kernel.max.appearance/1.0');assert(!('emissionStrength' in legacy.userMaterials[0]));
});
test('S131 reject malformed emission in project and native transport',()=>{
 const m=createPreviewMaterialStore(),l=createPreviewLightingStore();m.createUser({name:'Emitter',emissionStrength:2});
 const saved=exportProjectAppearance(m,l,scene);
 for(const invalid of [-1,17,NaN,null,'2']){
  const bad=structuredClone(saved);bad.userMaterials[0].emissionStrength=invalid;
  assert.throws(()=>normalizeProjectAppearance(bad));
  const native=createNativeBeautyAppearance(l,m);native.materials.at(-1).emissionStrength=invalid;
  assert.throws(()=>validateNativeBeautyAppearance(native));
 }
 assert.throws(()=>normalizeProjectAppearance({...saved,contract:'rw.kernel.max.appearance/0.4'}));
});
