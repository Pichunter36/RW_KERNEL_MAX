import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {lightingSourceFlags,nextLegacyLightingMode,presetMatches} from '../ui/modules/rw-lighting/presentation_policy.js';
import {LIGHT_PRESETS,createPreviewLightingStore} from '../ui/preview_lighting.js';
const code=readFileSync(new URL('../ui/modules/rw-lighting/panel.js',import.meta.url),'utf8');
test('three legacy combinations map onto Studio + HDRI independent UI toggles',()=>{
 assert.deepEqual(lightingSourceFlags('STUDIO'),{studio:true,hdri:false});
 assert.deepEqual(lightingSourceFlags('STUDIO_HDRI'),{studio:true,hdri:true});
 assert.deepEqual(lightingSourceFlags('HDRI'),{studio:false,hdri:true});
 assert.equal(nextLegacyLightingMode('STUDIO','TOGGLE_HDRI'),'STUDIO_HDRI');
 assert.equal(nextLegacyLightingMode('STUDIO_HDRI','TOGGLE_STUDIO'),'HDRI');
 assert.equal(nextLegacyLightingMode('HDRI','TOGGLE_STUDIO'),'STUDIO_HDRI');
 assert.equal(nextLegacyLightingMode('STUDIO_HDRI','TOGGLE_HDRI'),'STUDIO');
 assert.equal(nextLegacyLightingMode('HDRI','TOGGLE_HDRI'),'HDRI');
 assert.equal(nextLegacyLightingMode('STUDIO','TOGGLE_STUDIO'),'STUDIO');
 assert.throws(()=>nextLegacyLightingMode('STUDIO','SCENE'),/ACTION_UNKNOWN/);
});
test('compact lamp editor reads only existing real fields, no fake Scene operations',()=>{
 assert.match(code,/scene.disabled=true/);
 assert.match(code,/createArtistHDRILibrary/);
 assert.match(code,/if\(progressive\)\{/);
 assert.match(code,/slider\(details,'Width'/);
 assert.match(code,/picker.dataset.lightColor=key/);
 assert.match(code,/if\(progressive\)\{const rig/);
 assert.match(code,/\[\['KEY','key'\],\['FILL','fill'\],\['RIM','rim'\]\]/);
 assert.match(code,/\.setLighting\(patch\)/);
 assert.doesNotMatch(code,/dispatch\(\{type:'ADD_LIGHT'/);
});
test('preset CUSTOM status is derived, not added to strict Appearance 0.1',()=>{
 const store=createPreviewLightingStore();
 assert.equal(presetMatches(store.getLighting(),LIGHT_PRESETS),'Studio');
 store.setLighting({key:4});
 assert.equal(presetMatches(store.getLighting(),LIGHT_PRESETS),'CUSTOM');
 store.setPreset('Soft');
 assert.equal(presetMatches(store.getLighting(),LIGHT_PRESETS),'Soft');
 assert.equal('custom' in store.getLighting(),false);
});
