import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {join,dirname,resolve} from 'node:path';
import {fileURLToPath} from 'node:url';
import {INT2_TEST_QA,INT2_TEST_CANDIDATE,
 interactiveInt2Request,interactiveInt2CaptureContext} from '../ui/modules/rw-rt-quality/interactive_int2.js';
import {checks,run} from '../scripts/int2_adaptive_primary_s89_source_qa.mjs';
import {INT0_QA} from '../ui/modules/rw-rt-quality/interactive_int0.js';
const root=resolve(dirname(fileURLToPath(import.meta.url)),'..');
const rd=p=>readFileSync(join(root,p),'utf8');

test('INT2 is one isolated TEST candidate; production QA mappings remain untouched',()=>{
 assert.equal(INT2_TEST_QA,164);
 assert.equal(INT2_TEST_CANDIDATE,'ADAPTIVE_PRIMARY_RAY_AA_2X2_HDR');
 assert.deepEqual([INT0_QA.MAIN_ADAPTIVE,INT0_QA.MAIN_OFF,INT0_QA.MAIN_TEMPORAL], [0,154,153]);
 for(const aa of ['OFF','TEMPORAL','ADAPTIVE']) {
  const a=interactiveInt2Request(false,aa),b=interactiveInt2Request(true,aa);
  assert.equal(a.qa,INT0_QA['MAIN_'+aa]);
  assert.equal(b.qa,164);assert.equal(b.temporal,'OFF_NO_STACKED_TAA');
  assert.equal(b.testCandidate,INT2_TEST_CANDIDATE);
 }
});
test('TEST provenance is only a requested intent; old QA and fake fence are rejected',()=>{
 const c=interactiveInt2CaptureContext(interactiveInt2Request(true));
 assert.equal(c.qaRequested,164);assert.equal(c.aa,'PRIMARY_RAY');
 assert.equal(c.temporal,'OFF_NO_STACKED_TAA');
 assert.equal(c.captureTruth,'REQUESTED_NOT_FENCED');
 assert.ok(!Object.hasOwn(c,'gpuFence')&&!Object.hasOwn(c,'gpuApplied'));
 assert.throws(()=>interactiveInt2CaptureContext({...interactiveInt2Request(true),qa:156}),/INT2_STALE/);
 assert.throws(()=>interactiveInt2CaptureContext({...interactiveInt2Request(true),testCandidate:'NONE'}),/INT2_STALE/);
 assert.throws(()=>interactiveInt2Request(false,'DLAA'),/INT0_AA_UNAVAILABLE/);
});
test('Physical candidate has no stacked TAA or post-RELAX color approximation',()=>{
 const b='engine/rw_kernel_gpu/backends/rt_beauty/';
 const host=rd(b+'rt1b_shared_device.h');
 const path=rd(b+'rt3c2_pathtrace.hlsl');
 assert.match(host,/control\[19\]\+=physicalTest\?rw_rt_int2::raygen_fraction\(diagnosticView\)/);
 assert.match(host,/const bool aaActive=physicalTest \|\|/);
 assert.match(host,/if\(interactive && rw_rt_aa0e3::temporal_lane\(diagnosticView\)\)/);
 assert.match(path,/if\(hardEdge\)\{[\s\S]*TraceRay\(Scene,RAY_FLAG_FORCE_OPAQUE,0xff,0,1,0,aaRay,extra\)/);
 assert.match(path,/extra.rayDepth=RW_RT_AA_RADIANCE_ONLY;/);
 assert.match(path,/radiance=physical\*0\.25f;/);
 assert.match(host,/\}else if\(rw_rt_int2::candidate\(diagnosticView\) \|\|/);
});
test('Source gate rejects missing camera geometry and fake build success',()=>{
 const b='engine/rw_kernel_gpu/backends/rt_beauty/';
 assert.equal(run().status,'PASS');
 let cases=checks({files:{[b+'rt3c2_pathtrace.hlsl']:rd(b+'rt3c2_pathtrace.hlsl').replace('extra.rayDepth=RW_RT_AA_RADIANCE_ONLY;','extra.rayDepth=0u;')}});
 assert.ok(cases.some(c=>c.id==='SEPARATE_2X2_REAL_TRACE'&&c.status==='FAIL'));
 cases=checks({files:{[b+'rt1b_shared_device.h']:rd(b+'rt1b_shared_device.h').replace('RW_INT2_ADAPTIVE_PRIMARY_UNAVAILABLE','TEST_SILENT_FALLBACK')}});
 assert.ok(cases.some(c=>c.id==='FAIL_CLOSED_IF_UNAVAILABLE'&&c.status==='FAIL'));
 cases=checks({files:{['src-tauri/src/rw_gpu_editor_adapter.rs']:rd('src-tauri/src/rw_gpu_editor_adapter.rs').replace('0|153|154|155|156|164|165|166|167|168','0|153|154|155|156')}});
 assert.ok(cases.some(c=>c.id==='BOUNDED_NATIVE_VALIDATION'&&c.status==='FAIL'));
});
test('S20F88 accepted GPU kernels remain pinned except explicitly approved S20F92 REBLUR packet fix',()=>{
 assert.equal(run().status,'PASS');
 assert.equal(run().tests.filter(x=>x.id.startsWith('ACCEPTED_SOURCE_PIN:')).length,5);
});
