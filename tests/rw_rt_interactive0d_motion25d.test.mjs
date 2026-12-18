import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {resolve,dirname,join} from 'node:path';
import {fileURLToPath} from 'node:url';
import {qa} from '../scripts/rt_interactive0d_source_qa.mjs';
const root=resolve(dirname(fileURLToPath(import.meta.url)),'..');
const rt='engine/rw_kernel_gpu/backends/rt_beauty/';
const load=x=>readFileSync(join(root,rt+x),'utf8');
test('RT_INTERACTIVE_0D 2.5D motion source gates fail closed and make no pixel claims',()=>{
 const result=qa();assert.equal(result.status,'PASS',result.errors.join(','));
 assert.equal(result.windowsRtxVerified,false);assert.equal(result.pixelParityVerified,false);
});
test('RT_INTERACTIVE_0D previous-current depth delta stays metric in both projections',()=>{
 assert.match(load('rt3c2_pathtrace.hlsl'),/const float delta=previousViewZ-currentViewZ/);
 assert.match(load('rt3c2_pathtrace.hlsl'),/depthDeltaMetres=delta\*0\.001f/);
 assert.match(load('rt1b_shared_device.h'),/if\(interactive\)frame\.relaxSpatialProbe=\s*rw_rt_specular_firefly0a3::select_probe\(true,diagnosticView,frame\.relaxSpatialProbe\);/);
});
test('RT_INTERACTIVE_0D keeps original Progressive 2D and metric QA000 path',()=>{
 assert.match(load('rt6_nrd_camera_motion_probe.h'),/s\.motionVectorScale\[2\]=interactive25D\?1\.0f:0\.0f/);
 assert.match(load('rt6_nrd_metric_space.h'),/kInteractive25DMotionProbe=13u/);
 assert.match(load('rt1b_shared_device.h'),/\(diagnosticView==0u \|\| diagnosticView==148u \|\| diagnosticView==152u \|\| diagnosticView==157u \|\| diagnosticView==158u \|\| diagnosticView==159u \|\| diagnosticView==160u \|\| diagnosticView==161u \|\| diagnosticView==163u\)\?9u/);
});
test('RT_INTERACTIVE_0D uses existing reprojected identity and no global UI switches',()=>{
 assert.match(load('rt3c2_pathtrace.hlsl'),/RW_RT6_IdentityAnchor\[uint2\(samplePixel\)\]/);
 assert.match(load('rt3c2_pathtrace.hlsl'),/\(realtime && stableSample<0\.999999f\)/);
});
