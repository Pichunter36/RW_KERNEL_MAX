import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {RT_DENOISE_VIEWS,validDenoiseView} from '../ui/modules/rw-rt-quality/policy.js';
const read=path=>readFileSync(new URL('../'+path,import.meta.url),'utf8');
const dir='engine/rw_kernel_gpu/backends/rt_beauty/';

test('S20E16 QA148: native NVIDIA validation is populated on the same metric dispatch',()=>{
 const host=read(dir+'rt1b_shared_device.h');
 const bridge=read(dir+'rt3c2b_nrd_bridge.cpp');
 assert.match(host,/frame\.enableNrdValidation=\(\(diagnosticView>=80u && diagnosticView<=82u\) \|\| diagnosticView==145u \|\| \(diagnosticView>=148u && diagnosticView<=151u\)\)\?1u:0u/);
 assert.match(host,/frame\.validationOutput=frame\.enableNrdValidation\?relax_validation_\.Get\(\):nullptr/);
 assert.match(bridge,/settings\.enableValidation=\(frame->enableNrdValidation==1u\)/);
 assert.match(bridge,/snapshot\.SetResource\(nrd::ResourceType::OUT_VALIDATION,resource\(frame->validationOutput\)\)/);
});

test('S20E16 QA148: four GPU resource panels bypass RELAX ordinary composition and resampling',()=>{
 const shader=read(dir+'rt3c2b_compose.hlsl');
 assert.match(shader,/float4 rwS20E16MetricAtlas\(int2 p\)/);
 for(const token of ['ViewZ.Load','PhysicalMeanHDR.Load','rwRelaxLinear(src)','NrdValidation.Load'])
  assert.ok(shader.slice(shader.indexOf('float4 rwS20E16MetricAtlas'),shader.indexOf('float4 sampleComposed')).includes(token),token);
 assert.match(shader,/if\(DebugView>=148u && DebugView<=151u\)return rwS20E16MetricAtlas\(p\)/);
 assert.ok(shader.indexOf('if(DebugView>=148u && DebugView<=151u)return rwS20E16MetricAtlas(p);')<
           shader.indexOf('if(DebugView==0u || DebugView==157u || DebugView==158u || DebugView==159u || DebugView==163u || (DebugView>=105u && DebugView<=152u))'));
 assert.match(shader,/if\(DebugView==145u \|\| \(DebugView>=148u && DebugView<=151u\)\)/);
});

test('S20E16 QA148 remains diagnostic only: original production and RELAX mean IDs retained',()=>{
 const names=Object.fromEntries(RT_DENOISE_VIEWS);
 assert.equal(names[0],'NVIDIA RELAX');
 assert.ok(names[134].includes('RELAX PROGRESSIVE'));
 assert.ok(names[148].includes('COHERENT METRES'));
 assert.equal(validDenoiseView(148),true);
 assert.equal(validDenoiseView(164),false);
 const host=read(dir+'rt1b_shared_device.h');
 assert.match(host,/frame\.relaxSpatialProbe=\(diagnosticView==0u \|\| diagnosticView==148u \|\| diagnosticView==152u \|\| diagnosticView==157u \|\| diagnosticView==158u \|\| diagnosticView==159u \|\| diagnosticView==160u \|\| diagnosticView==161u \|\| diagnosticView==163u\)\?9u/);
 assert.match(read(dir+'rt3c2b_vendor_pack.hlsl'),/const float hitScale=\(DiagnosticQa==0u \|\| DiagnosticQa==148u \|\| DiagnosticQa==152u \|\| DiagnosticQa==157u \|\| DiagnosticQa==158u \|\| DiagnosticQa==159u \|\| DiagnosticQa==160u \|\| DiagnosticQa==161u \|\| DiagnosticQa==163u\)\?0\.001f:1\.0f/);
});
