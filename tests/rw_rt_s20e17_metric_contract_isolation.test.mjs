import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {RT_DENOISE_ACTIVE_GROUPS,RT_DENOISE_VIEWS,validDenoiseView} from '../ui/modules/rw-rt-quality/policy.js';
const text=p=>readFileSync(new URL('../'+p,import.meta.url),'utf8');
const base='engine/rw_kernel_gpu/backends/rt_beauty/';
const host=text(base+'rt1b_shared_device.h');
const shader=text(base+'rt3c2_pathtrace.hlsl');
const vendor=text(base+'rt3c2b_vendor_pack.hlsl');
const bridge=text(base+'rt3c2b_nrd_bridge.cpp');
const atlas=text(base+'rt3c2b_compose.hlsl');
const metric=text(base+'rt6_nrd_metric_space.h');

test('S20E17: external QA148 is NEVER compared against internal shader diagnostic 148',()=>{
 assert.match(host,/\(diagnosticView==0u \|\| diagnosticView==148u \|\| diagnosticView==152u\)\?84\.f/);
 assert.match(host,/\(diagnosticView==151u\)\?85\.f/);
 assert.match(host,/diagnosticView==149u \|\| diagnosticView==150u\)\?57\.f/);
 assert.doesNotMatch(shader,/rt6Qa==148u|rwRt3bQaView\(\)==148u/);
 assert.match(shader,/physicalViewZ\*\(\(rt6Qa==84u \|\| rt6Qa==85u\)\?0\.001f:1\.0f\)/);
 assert.match(shader,/rwRt3bQaView\(\)==84u \|\| rwRt3bQaView\(\)==85u/);
 // New internal IDs must keep exactly the same BSDF sample, origin policy, and FP32 means as QA134.
 assert.match(shader,/qa==84u \|\| qa==85u/);
 assert.match(shader,/rt6QaHit==84u \|\| rt6QaHit==85u/);
 assert.match(shader,/rt6Qa<=85u/);
 assert.match(shader,/skyQa==84u \|\| skyQa==85u/);
});

test('S20E17: per-probe metric matrix, depth/range and hitT stages are isolated',()=>{
 assert.match(metric,/kProbe=9u/);
 assert.match(metric,/kMatrixOnlyProbe=10u/);
 assert.match(metric,/kDepthOnlyProbe=11u/);
 assert.match(metric,/kMillimetreBaselineProbe=12u/);
 assert.match(metric,/probe==kProbe\|\|probe==kMatrixOnlyProbe/);
 assert.match(metric,/probe==kProbe\|\|probe==kDepthOnlyProbe/);
 assert.match(bridge,/metric_matrices\(frame->relaxSpatialProbe\)/);
 assert.match(bridge,/settings\.denoisingRange=rw_rt6_nrd_metric_space::denoising_range/);
 assert.match(host,/diagnosticView==150u\?10u/);
 assert.match(host,/diagnosticView==151u\?11u/);
 assert.match(host,/diagnosticView==149u\?12u/);
 assert.match(vendor,/const float hitScale=\(DiagnosticQa==0u \|\| DiagnosticQa==148u \|\| DiagnosticQa==152u \|\| DiagnosticQa==157u \|\| DiagnosticQa==158u \|\| DiagnosticQa==159u \|\| DiagnosticQa==160u \|\| DiagnosticQa==161u \|\| DiagnosticQa==163u\)\?0\.001f:1\.0f/);
 assert.match(vendor,/DiagnosticQa>=148u && DiagnosticQa<=152u/);
 assert.match(text(base+'rt6_relax_spatial_probe.h'),/mode<=12u/);
});

test('S20E17: all four diagnostics show actual GPU inputs, outputs and validation; original 134 unaffected',()=>{
 assert.match(host,/diagnosticView>=148u && diagnosticView<=151u/);
 assert.match(atlas,/if\(DebugView>=148u && DebugView<=151u\)return rwS20E16MetricAtlas\(p\)/);
 for(const v of ['ViewZ.Load','PhysicalMeanHDR.Load','rwRelaxLinear(src)','NrdValidation.Load'])
  assert.ok(atlas.slice(atlas.indexOf('float4 rwS20E16MetricAtlas'),atlas.indexOf('float4 sampleComposed')).includes(v));
 assert.match(atlas,/DebugView==148u \|\| DebugView==151u\?500\.0f:500000\.0f/);
 assert.match(bridge,/nrd::ResourceType::IN_VIEWZ/);
 assert.match(bridge,/nrd::ResourceType::OUT_VALIDATION/);
 assert.match(text(base+'rt6_mean_temporal_policy.h'),/diagnostic_view>=148u && diagnostic_view<=152u/);
});
