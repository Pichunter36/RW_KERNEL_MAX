import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {RT_DENOISE_ACTIVE_GROUPS,RT_DENOISE_VIEWS,validDenoiseView} from '../ui/modules/rw-rt-quality/policy.js';
const read=p=>readFileSync(new URL('../'+p,import.meta.url),'utf8');
const b='engine/rw_kernel_gpu/backends/rt_beauty/';

test('S20E18: QA152 uses exactly the same metric raygen and hit-distance path as QA148',()=>{
 const host=read(b+'rt1b_shared_device.h'),ray=read(b+'rt3c2_pathtrace.hlsl');
 const vendor=read(b+'rt3c2b_vendor_pack.hlsl');
 assert.match(host,/\(diagnosticView==0u \|\| diagnosticView==148u \|\| diagnosticView==152u\)\?84\.f/);
 assert.match(host,/frame\.relaxSpatialProbe=\(diagnosticView==0u \|\| diagnosticView==148u \|\| diagnosticView==152u \|\| diagnosticView==157u \|\| diagnosticView==158u \|\| diagnosticView==159u \|\| diagnosticView==160u \|\| diagnosticView==161u \|\| diagnosticView==163u\)\?9u/);
 assert.match(ray,/physicalViewZ\*\(\(rt6Qa==84u \|\| rt6Qa==85u\)\?0\.001f:1\.0f\)/);
 assert.match(ray,/rwRt3bQaView\(\)==84u \|\| rwRt3bQaView\(\)==85u/);
 assert.match(vendor,/DiagnosticQa>=148u && DiagnosticQa<=152u/);
 assert.match(vendor,/\(DiagnosticQa==0u \|\| DiagnosticQa==148u \|\| DiagnosticQa==152u \|\| DiagnosticQa==157u \|\| DiagnosticQa==158u \|\| DiagnosticQa==159u \|\| DiagnosticQa==160u \|\| DiagnosticQa==161u \|\| DiagnosticQa==163u\)\?0\.001f:1\.0f/);
 assert.match(vendor,/RELAX_FrontEnd_PackRadianceAndHitDist\(d.xyz,d.w\*hitScale,true\)/);
 assert.match(read(b+'rt6_nrd_metric_space.h'),/kProductionCandidateProbe=kProbe/);
});

test('S20E18: only vendor metric transforms and range; no change to native mm contracts',()=>{
 const m=read(b+'rt6_nrd_metric_space.h'), bridge=read(b+'rt3c2b_nrd_bridge.cpp');
 for(const fragment of ['metric_matrices(frame->relaxSpatialProbe)',
  'convert(settings.worldToViewMatrix,settings.viewToClipMatrix)',
  'convert(settings.worldToViewMatrixPrev,settings.viewToClipMatrixPrev)',
  'denoising_range(frame->relaxSpatialProbe)']) assert.ok(bridge.includes(fragment));
 assert.match(m,/return probe==kProbe\|\|probe==kMatrixOnlyProbe/);
 assert.match(m,/return probe==kProbe\|\|probe==kDepthOnlyProbe/);
 assert.match(read(b+'rt6_mean_temporal_policy.h'),/diagnostic_view>=148u && diagnostic_view<=152u/);
 assert.match(read(b+'rw_rt_subpixel_contract.h'),/qa>=105u&&qa<=152u/);
 const host=read(b+'rt1b_shared_device.h');
 assert.match(host,/add\(&diagnosticView,sizeof\(diagnosticView\)\)/); // NRD epoch changes on switch
 assert.match(host,/frame\.enableNrdValidation=\(\(diagnosticView>=80u && diagnosticView<=82u\) \|\| diagnosticView==145u \|\| \(diagnosticView>=148u && diagnosticView<=151u\)\)\?1u:0u/);
 assert.match(read(b+'rt3c2b_vendor_pack.hlsl'),/params=float3\(metricReblur\?3\.0f:3000\.0f,0\.1f,20\.0f\)/); // Progressive REBLUR mm remains; Interactive metric
});

test('S20E18: QA152 composes full-screen RELAX, QA148..151 retain 4-way forensic atlas',()=>{
 const c=read(b+'rt3c2b_compose.hlsl');
 assert.match(c,/if\(DebugView>=134u && DebugView<=152u\)/);
 assert.match(c,/if\(DebugView>=148u && DebugView<=151u\)return rwS20E16MetricAtlas\(p\)/);
 assert.match(c,/if\(DebugView==0u \|\| DebugView==157u \|\| DebugView==158u \|\| DebugView==159u \|\| DebugView==163u \|\| \(DebugView>=105u && DebugView<=152u\)\)/);
 assert.ok(c.indexOf('if(DebugView>=148u && DebugView<=151u)return rwS20E16MetricAtlas(p)')<
           c.indexOf('if(DebugView==0u || DebugView==157u || DebugView==158u || DebugView==159u || DebugView==163u || (DebugView>=105u && DebugView<=152u))'));
 assert.match(c,/if\(DebugView!=136u\)return relax/);
 assert.doesNotMatch(c,/if\(DebugView>=148u && DebugView<=152u\)return rwS20E16MetricAtlas/);
});

test('S20E18: QA152 cannot dispatch NRD in native-only build',()=>{
 const panel=read('ui/modules/rw-rt-quality/panel.js');
 assert.match(panel,/nativeOnly&&!\(\[106,107,125,126,132\]\.includes\(id\)\)/);
 const policy=read('ui/modules/rw-rt-quality/policy.js');
 assert.match(policy,/\[152,'S20E18 RELAX METRIC \/ FULL-SCREEN PRODUCTION CANDIDATE'\]/);
 assert.match(read(b+'rw_rt_reconstruction_contract.h'),/view==kRawFp32View\?Backend::RawFp32:Backend::Relax/);
});
