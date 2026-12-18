import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {dirname,resolve,join} from 'node:path';
import {fileURLToPath} from 'node:url';
import {RT_RENDER_PROFILES,rtProfileCanActivate,RT_NATIVE_VIEW_MODE} from '../ui/renderer/rt_render_profiles.js';
import {RT_INTERACTIVE_PRESETS,RT_INTERACTIVE_PRESET_KEY,targetSpp} from '../ui/modules/rw-rt-quality/policy.js';
import {rtUi1SourceQa} from '../scripts/rt_ui1_source_qa.mjs';
const root=resolve(dirname(fileURLToPath(import.meta.url)),'..');
const read=p=>readFileSync(join(root,p),'utf8');
test('RT_UI_1 native view mode stays one Ray Traced mode; Final Render fail-closed',()=>{
 assert.equal(RT_NATIVE_VIEW_MODE,'beauty-progressive');
 assert.equal(RT_RENDER_PROFILES.length,3);
 assert.equal(rtProfileCanActivate('INTERACTIVE_RT'),true);
 assert.equal(rtProfileCanActivate('PROGRESSIVE_RT'),true);
 assert.equal(rtProfileCanActivate('FINAL_RENDER'),false);
 assert.equal(rtProfileCanActivate('GARBAGE'),false);
});
test('RT_UI_1 three Interactive presets map to valid RT6 quality while using 1 SPP/frame',()=>{
 assert.deepEqual(Object.keys(RT_INTERACTIVE_PRESETS),['PERFORMANCE','BALANCED','QUALITY']);
 assert.equal(RT_INTERACTIVE_PRESETS.PERFORMANCE.scale,100);
 assert.equal(RT_INTERACTIVE_PRESETS.BALANCED.scale,100);
 assert.equal(RT_INTERACTIVE_PRESETS.QUALITY.scale,100);
 for(const item of Object.values(RT_INTERACTIVE_PRESETS))assert(targetSpp(item.gpuPreset)>0);
 assert.match(RT_INTERACTIVE_PRESET_KEY,/interactive/i);
});
test('RT_UI_1 panel has one shared lighting store and one top-level Quality panel',()=>{
 const ui=read('ui/lighting_panel.js'),lighting=read('ui/modules/rw-lighting/panel.js');
 assert.match(ui,/root\.append\(group\('VIEW MODE'\),modeHost,profileHeading,profileHost,qualityHeading,qualityHost,/);
 assert.match(ui,/lightingHeading,lightingHost,effectsHost\)/);
 assert.match(ui,/getRtRenderProfile:\(\)=>requestedProfile/);
 assert.doesNotMatch(lighting,/host\.append\(qualityHost\)/);
});
test('RT_UI_1 temporal history separated on managed profile changes',()=>{
 const rt=read('engine/rw_kernel_gpu/backends/rt_beauty/rt1b_shared_device.h');
 assert.match(rt,/managed_profile_!=rw_rt_interactive::Profile::Invalid/);
 assert.match(rt,/if\(interactive!=interactive_active_\)/);
});
test('RT_UI_1 native switch applies before GPU prepare; Present receipt not UI optimism',()=>{
 const src=read('engine/rw_kernel_gpu/runtime/dcomp/rw_gpu_dcomp_session.cpp');
 assert(src.indexOf('rw08_host_set_rt_render_profile_v1(') < src.indexOf('rw08_host_set_effects_v1('));
 assert.match(src,/rw_gpu_dcomp_session_rt_profile_receipt_v1/);
 assert.match(src,/h\.last_presented_rt_profile=/);
});
test('RT_UI_1 GPU-only feature in source has no additional GPU test view',()=>{
 const app=read('ui/app.js');
 assert.match(app,/updateRtProfileReceipt\(perf\?\.rtAppliedProfile,perf\?\.rtAppliedProfileSequence\)/);
 const source=read('ui/renderer/rt_render_profiles.js');
 assert.doesNotMatch(source,/GPU QA|DEBUG VIEW|S20F_2/);
});
