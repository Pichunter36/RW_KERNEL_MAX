import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
const source=file=>readFileSync(new URL(`../${file}`,import.meta.url),'utf8');

test('RT6-2A HF: only an accepted settled DXR Present requests another sample',()=>{
 const s=source('engine/rw_kernel_gpu/runtime/dcomp/rw_gpu_dcomp_session.cpp');
 const settle=s.slice(s.indexOf('void settle('),s.indexOf('RW_GPU_DCOMP_API int32_t rw_gpu_dcomp_session_begin_update_v1'));
 assert.match(settle,/if\(accepted\)\{/);
 assert.match(settle,/rw_rt6_quality::converged\(h\.rt6_evidence\.rt_dispatch_samples,target\)/);
 assert.match(settle,/h\.rt6_evidence\.valid==1u/);
 assert.match(settle,/current->state\.camera_revision==source\.camera_revision/);
 assert.match(settle,/rw_gpu_session_request_frame_v1\(h\.scheduler\)/);
 assert.match(settle,/rw08_host_temporal_history_settle_v1/);
 assert.doesNotMatch(settle,/rw_gpu_session_set_target_fps_v1/);
});

test('RT_UI_1: Render Quality is top-level and Lighting stays shared',()=>{
 const host=source('ui/lighting_panel.js');
 const lighting=source('ui/modules/rw-lighting/panel.js');
 assert.match(host,/createRtQualityPanel\(\{host:qualityHost/);
 assert.match(host,/createCompactLightingPanel\(\{host:lightingHost,qualityHost/);
 assert.match(host,/root\.append\(group\('VIEW MODE'\),modeHost,profileHeading,profileHost,qualityHeading,qualityHost,/);
 assert.doesNotMatch(lighting,/qualityArea\.append/);
 assert.doesNotMatch(lighting,/if\(progressive&&qualityHost\)/);
 assert.match(host,/getRtRenderProfile/);
});

test('Studio/Environment/Rig editors persist collapsed default separately from lamp state',()=>{
 const lighting=source('ui/modules/rw-lighting/panel.js');
 assert.match(lighting,/let showStudioLights=false,showEnvironment=false,showRig=false/);
 assert.match(lighting,/saved\?\.studioLights===true/);
 assert.match(lighting,/saved\?\.environment===true/);
 assert.match(lighting,/saved\?\.rig===true/);
 for(const name of ['LIGHTS · STUDIO','ENVIRONMENT','RIG TRANSFORM'])
  assert.ok(lighting.includes(`foldSection('${name}'`),`missing ${name}`);
 assert.match(lighting,/aria-expanded/);
 assert.match(lighting,/const pres=section\('QUICK PRESETS'\)/);
 assert.match(lighting,/const source=section\('LIGHT SOURCE'\)/);
});
