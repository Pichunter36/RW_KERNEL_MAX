import test from 'node:test';
import assert from 'node:assert/strict';
import {sunModeProjection,sunModeLayout} from '../ui/renderer/viewport_sun_modes.js';
import {VIEW_MODE_DESCRIPTORS} from '../ui/renderer/viewport_toolbar_state.js';

test('sun displays every authoritative GPU mode once, with keys 1–0',()=>{
 const states=sunModeProjection({nativeReady:true,supportedModes:VIEW_MODE_DESCRIPTORS.map(m=>m.id),mode:'solid'});
 assert.equal(states.length,VIEW_MODE_DESCRIPTORS.length);
 assert.deepEqual(states.map(s=>s.id),VIEW_MODE_DESCRIPTORS.map(m=>m.id));
 assert.equal(states.map(s=>s.key).join(''),'1234567890');
 assert.equal(states.filter(s=>s.selected).length,1);
});
test('unsupported provider modes are disabled, not hidden or falsely active',()=>{
 const states=sunModeProjection({nativeReady:true,supportedModes:['solid','wire'],mode:'wire'});
 assert.equal(states.find(s=>s.id==='wire').selected,true);
 assert.equal(states.find(s=>s.id==='wire').disabled,false);
 assert.equal(states.find(s=>s.id==='beauty-progressive').disabled,true);
 assert.equal(states.find(s=>s.id==='solid').disabled,false);
});
test('non-native provider disables the entire chooser',()=>{
 const states=sunModeProjection({nativeReady:false,supportedModes:['solid'],mode:'solid'});
 assert.equal(states.every(s=>s.disabled),true);
});
test('missing provider capability never permits a mode',()=>{
 assert.equal(sunModeProjection({mode:'solid'}).every(s=>s.disabled),true);
});
test('full-height viewport keeps single quiet text column',()=>{
 assert.deepEqual(sunModeLayout(1000,650),{twoColumns:false,scroll:false,maxHeight:null});
});
test('short wide viewport reduces vertical extent with two columns',()=>{
 assert.deepEqual(sunModeLayout(450,250),{twoColumns:true,scroll:false,maxHeight:null});
});
test('short narrow viewport scrolls rather than sending modes offscreen',()=>{
 assert.deepEqual(sunModeLayout(280,240),{twoColumns:false,scroll:true,maxHeight:185});
});
test('no renderer changes are imported into mode UI',async()=>{
 const fs=await import('node:fs');const source=fs.readFileSync(new URL('../ui/renderer/viewport_sun_modes.js',import.meta.url),'utf8');
 assert.equal(source.includes('nativeBeauty'),false);assert.equal(source.includes('render_viewer'),false);
 assert.equal(source.includes('setNativeMode('),false);
});
