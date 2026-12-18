import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync,mkdtempSync,rmSync} from 'node:fs';
import {tmpdir} from 'node:os';
import {join} from 'node:path';
import {RT_RENDER_PROFILES,rtProfileForNativeMode,rtProfileCanActivate} from '../ui/renderer/rt_render_profiles.js';
import {VIEW_MODE_DESCRIPTORS} from '../ui/renderer/viewport_toolbar_state.js';
import {generateS20F0ACensus} from '../scripts/s20f0a_resource_census.mjs';
import {parseNodeTestSummary,runS20F0AAutomatedQA} from '../scripts/s20f0a_json_preflight.mjs';
const read=p=>readFileSync(new URL('../'+p,import.meta.url),'utf8');
test('S20F_0A + RT_UI_1: Ray Traced keeps native ABI; renderer profile is an independently confirmed GPU state',()=>{
 assert.equal(VIEW_MODE_DESCRIPTORS.find(v=>v.key==='0').id,'beauty-progressive');
 assert.equal(VIEW_MODE_DESCRIPTORS.find(v=>v.key==='0').label,'Ray Traced');
 assert.deepEqual(RT_RENDER_PROFILES.map(x=>x.id),['INTERACTIVE_RT','PROGRESSIVE_RT','FINAL_RENDER']);
 assert.equal(rtProfileForNativeMode('beauty-progressive'),'PROGRESSIVE_RT');
 assert.equal(rtProfileForNativeMode('beauty'),null);
 assert.equal(rtProfileCanActivate('PROGRESSIVE_RT'),true);
 assert.equal(rtProfileCanActivate('INTERACTIVE_RT'),true);
 assert.equal(rtProfileCanActivate('FINAL_RENDER'),false);
 assert.match(read('ui/lighting_panel.js'),/button\.disabled=!rtProfileCanActivate\(profile\.id\)/);
 assert.match(read('ui/lighting_panel.js'),/profileHost\.hidden=rtProfileForNativeMode\(activeMode\)===null/);
 assert.match(read('src-tauri/src/rw_gpu_editor_adapter.rs'),/beauty-progressive/);
});
test('S20F_0A: Diagnostics hides obsolete early hardware test buttons, keeps GPU probe and trace JSON',()=>{
 const app=read('ui/app.js');
 const body=app.slice(app.indexOf('function nativeGpuDiagnosticsMarkup(){'),app.indexOf('function syncPositionInputs('));
 assert.doesNotMatch(body,/TEST HARDWARE BLAS\/TLAS|START DXR SESSION|TEST FIRST DXR FRAME|TEST INCREMENTAL TLAS|data-gpu-debug-frame|data-gpu-incremental-frame|data-gpu-session-frame/);
 assert.match(body,/data-gpu-probe/);assert.match(body,/data-gpu-trace-copy/);
 assert.match(body,/providerDiagnostics\(providerRegistry\)/);
 assert.match(body,/data-operation-provider-toggle/);
});
test('S20F_0A: resource inventory is a source model only; cannot be mistaken for runtime VRAM report',()=>{
 const report=generateS20F0ACensus({timestamp:'2026-11-20T00:00:00Z'});
 assert.equal(report.status,'PASS');assert.equal(report.gpuRuntimeMeasured,false);
 assert.equal(report.measurementKind,'SOURCE_MODEL_ESTIMATE');
 assert.equal(report.textureCount,25);
 assert.deepEqual(report.logicalInternalBytesPerPixel,{minimum:244,maximum:252});
 assert.equal(report.estimates.length,9);
 assert(report.estimates.every(x=>x.logicalMaxMiB>=x.logicalMinMiB));
 assert.equal(report.estimates.find(x=>x.resolution==='4K'&&x.renderScalePercent===100).logicalMaxMiB,2025);
});

// Regression: Windows/TTY node:test can output the spec reporter (ℹ rather than #).
// Never block a valid release because of a presentation-only reporter difference.
test('S20F_0A HF1: TAP and Windows spec summaries both validate complete skipped/pass totals',()=>{
 const tap='1..331\n# tests 331\n# pass 330\n# fail 0\n# cancelled 0\n# skipped 1\n# todo 0\n';
 const spec='✔ valid test\nℹ tests 331\nℹ suites 0\nℹ pass 330\nℹ fail 0\nℹ cancelled 0\nℹ skipped 1\nℹ todo 0\n';
 for(const sample of [tap,spec]){
  assert.deepEqual(parseNodeTestSummary(sample),{total:331,pass:330,fail:0,skipped:1,cancelled:0,todo:0,summaryValid:true});
 }
 assert.equal(parseNodeTestSummary('ℹ tests 331\nℹ pass 330\nℹ fail 0\nℹ skipped 0\n').summaryValid,false);
 assert.equal(parseNodeTestSummary('✔ test passed without final summary').summaryValid,false);
 assert.equal(parseNodeTestSummary('ℹ tests 2\nℹ pass 1\nℹ fail 1\nℹ skipped 0\n').fail,1);
});
test('S20F_0A HF2: JSON QA executes node:test directly, never nested stdio inherit',()=>{
 const auto=read('scripts/s20f0a_json_preflight.mjs');
 assert.match(auto,/spawnSync\(process\.execPath,\['--test','--test-reporter=tap',\.\.\.smokePaths\(root\)\]/);
 assert.match(auto,/stdio:\['ignore','pipe','pipe'\]/);
 assert.doesNotMatch(auto,/spawnSync\(process\.execPath,\['scripts\/run_smoke_js_tests\.mjs'/);
 assert.match(auto,/NODE_TEST_SUMMARY_INVALID/);
 assert.match(auto,/launchPolicy:'DIRECT_CHILD_CAPTURE'/);
});
test('S20F_0A HF2: a captured Windows TAP run produces real JSON plus raw log',()=>{
 const dir=mkdtempSync(join(tmpdir(),'rw-s20f0a-hf2-'));
 try{
  const out=join(dir,'qa.json');
  const result=runS20F0AAutomatedQA({outputFile:out,executeTests:()=>({
   status:0,signal:null,stderr:'',stdout:'1..3\n# tests 3\n# pass 2\n# fail 0\n# cancelled 0\n# skipped 1\n# todo 0\n'})});
  assert.equal(result.status,'PASS');assert.equal(result.tests.summaryValid,true);
  assert.equal(result.tests.skipped,1);assert.equal(result.tests.launchPolicy,'DIRECT_CHILD_CAPTURE');
  assert.equal(JSON.parse(readFileSync(out,'utf8')).tests.total,3);
  assert.match(readFileSync(join(dir,'s20f0a_node_tests.tap.log'),'utf8'),/# skipped 1/);
 }finally{rmSync(dir,{recursive:true,force:true});}
});
test('S20F_0A HF2: missing inherited stdout or abnormal exit FAIL CLOSED with JSON reasons',()=>{
 const dir=mkdtempSync(join(tmpdir(),'rw-s20f0a-hf2-'));
 try{
  for(const [id,runner,reason] of [
   ['missing-output',()=>({status:0,signal:null,stdout:'',stderr:''}),'NODE_TEST_SUMMARY_INVALID'],
   ['exit-error',()=>({status:1,signal:null,stdout:'1..1\n# tests 1\n# pass 1\n# fail 0\n# skipped 0\n# cancelled 0\n# todo 0\n',stderr:''}),'SMOKE_EXIT_NOT_ZERO'],
   ['spawn-error',()=>{throw Error('simulated process launch failure');},'SMOKE_SPAWN_ERROR'],
   ['failed-test',()=>({status:1,signal:null,stdout:'1..1\n# tests 1\n# pass 0\n# fail 1\n# skipped 0\n# cancelled 0\n# todo 0\n',stderr:''}),'NODE_TEST_FAILURES']
  ]){
   const out=join(dir,id+'.json');
   const report=runS20F0AAutomatedQA({outputFile:out,executeTests:runner});
   assert.equal(report.status,'FAIL');
   assert(report.errors.some(x=>x.includes(reason)),id);
   assert.equal(JSON.parse(readFileSync(out,'utf8')).status,'FAIL');
  }
 }finally{rmSync(dir,{recursive:true,force:true});}
});
