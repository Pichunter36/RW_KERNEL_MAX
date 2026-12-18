import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {dirname,resolve,join} from 'node:path';
import {fileURLToPath} from 'node:url';
import {RT_INTERACTIVE_PRESETS,targetSpp} from '../ui/modules/rw-rt-quality/policy.js';
import {readSmoothAnglePreference} from '../ui/modules/rw-shading/smooth_angle.js';
import {rtUi2SourceQa} from '../scripts/rt_ui2_source_qa.mjs';
const root=resolve(dirname(fileURLToPath(import.meta.url)),'..');
const read=p=>readFileSync(join(root,p),'utf8');
test('RT_UI_2 all Interactive presets use native resolution without an unimplemented upscaler',()=>{
 assert.deepEqual(Object.keys(RT_INTERACTIVE_PRESETS),['PERFORMANCE','BALANCED','QUALITY']);
 assert.deepEqual(Object.values(RT_INTERACTIVE_PRESETS).map(p=>p.scale),[100,100,100]);
 assert.deepEqual(Object.values(RT_INTERACTIVE_PRESETS).map(p=>p.depth),[2,3,4]);
 for(const p of Object.values(RT_INTERACTIVE_PRESETS))assert(targetSpp(p.gpuPreset)>0);
});
test('RT_UI_2 Smooth Angle removed from artist settings but its stored value is preserved',()=>{
 const s=read('ui/modules/rw-lighting/panel.js');
 const host=read('ui/lighting_panel.js');
 assert.doesNotMatch(s,/SHADING · SMOOTH ANGLE/);
 assert.doesNotMatch(host,/createSmoothAngleControl\(/);
 assert.match(host,/getSmoothAngle:\(\)=>smoothAngle\.getAngle\(\)/);
 const store={getItem:key=>key.endsWith('smoothAngle.v1')?'72':null};
 assert.equal(readSmoothAnglePreference(store),72);
 assert.equal(readSmoothAnglePreference({getItem:()=> 'oops'}),25);
});
