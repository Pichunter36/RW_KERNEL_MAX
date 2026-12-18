import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {RT_DENOISE_ACTIVE_GROUPS,RT_DENOISE_VIEWS,validDenoiseView} from '../ui/modules/rw-rt-quality/policy.js';
const read=f=>readFileSync(new URL('../'+f,import.meta.url),'utf8');
const d='engine/rw_kernel_gpu/backends/rt_beauty/';
const shader=read(d+'rt3c2b_compose.hlsl');
const adapter=read(d+'rt3c2b_vendor_pack.hlsl');
const host=read(d+'rt1b_shared_device.h');
const contract=read(d+'rw_rt_reconstruction_contract.h');
const ps=read('scripts/build_nrd_release.ps1');
const probe=read(d+'rt6_nrd_atrous_probe.h');

test('S20E10: three RELAX A/B IDs are additive, exact, and no historical IDs are dropped',()=>{
 assert.equal(RT_DENOISE_VIEWS.length,164);
 assert.deepEqual(RT_DENOISE_VIEWS.map(([id])=>id),Array.from({length:164},(_,i)=>i));
 const qa=RT_DENOISE_ACTIVE_GROUPS.flatMap(g=>g.views.map(v=>v.id));
 assert.deepEqual(qa,[158,105,106,107]);
 for(const id of [134,135,136,137,138,139])assert(validDenoiseView(id));
 assert(validDenoiseView(160));
 assert.match(contract,/kRelaxMeanOriginalView=134/);
 assert.match(contract,/kRelaxMeanGateOffView=135/);
 assert.match(contract,/kRelaxMeanEdgeGuardView=136/);
});
test('S20E10: RELAX and REBLUR consume comparable FP32 means; untouched 000 remains single-sample',()=>{
 assert.match(adapter,/DiagnosticQa==108u \|\|\s*\(\(DiagnosticQa>=134u && DiagnosticQa<=145u\) \|\| DiagnosticQa==147u \|\| \(DiagnosticQa>=148u && DiagnosticQa<=152u\)\)/);
 assert.match(adapter,/d\.xyz=DiffuseMean\.Load/);
 assert.match(adapter,/s\.xyz=SpecularMean\.Load/);
 assert.match(adapter,/RELAX_FrontEnd_PackRadianceAndHitDist\(d.xyz,d.w\*hitScale,true\)/);
 assert.match(adapter,/DiagnosticQa==0u\s*\|\|/); // S20E_19 production uses metric mean
 assert.match(read(d+'rt6_mean_temporal_policy.h'),/diagnostic_view>=134u && diagnostic_view<=145u/);
 assert.match(read(d+'rw_rt_subpixel_contract.h'),/qa>=105u&&qa<=152u/);
 assert.match(host,/frame\.vendorAtrousProbe=rw_rt6_atrous_probe::from_view\(diagnosticView\)/);
 assert.match(host,/diagnosticView>=134u && diagnosticView<=138u\)\?57\.f/);
});
test('S20E10: real NVIDIA A-trous gate bypass is QA only with distinct private frame tag',()=>{
 assert.match(probe,/kS20E10GateOffMarker=0xE7000000u/);
 assert.match(probe,/return \(view==135u\|\|view==136u\)\?22u/);
 assert.match(ps,/rwQaTag == 0xE7000000u/);
 assert.match(ps,/rwGateBypass =/);
 assert.match(ps,/gIsLastPass == 1 && rwQaTag == 0xE7000000u/);
 assert.match(ps,/filteredSpecularIlluminationAndVariance\.a = 1793\.0f/);
 assert.match(ps,/RELAX_Atrous\.cs\.hlsl\.original/);
 assert.match(ps,/RW_NRD418_COMPAT_VENDOR_SDK_RESTORED_BYTE_FOR_BYTE/);
 assert.match(ps,/RW_NRD418_E4_COMPARE_MATERIALS_SHAPE_V1_ATROUS_WEIGHTS_V6_RELAX_GUARDED/);
});
test('S20E10: QA136 validates vendor execution and falls back to native only near canonical boundaries',()=>{
 assert.match(shader,/rwRelaxEdgeReliability\(int2 p\)/);
 assert.match(shader,/IdentityAnchor\.Load/);
 assert.match(shader,/CanonicalInstance\.Load/);
 assert.match(shader,/CanonicalShading\.Load/);
 assert.match(shader,/CanonicalGeometry\.Load/);
 assert.match(shader,/Coverage\.Load/);
 assert.match(shader,/const int stride=int\(1u<<ring\)/);
 assert.match(shader,/DebugView>=134u && DebugView<=152u/);
 assert.match(shader,/abs\(proof-1793\.0f\)>0\.25f/);
 assert.match(shader,/return float3\(1\.0f,0\.0f,1\.0f\)/);
 assert.match(shader,/return lerp\(safe,relax,rwRelaxEdgeReliability\(p\)\)/);
 assert.match(shader,/DebugView>=105u && DebugView<=152u/);
 assert.match(shader,/rwReconstructMean\(p,true\)/);
});
test('S20E10: QA136 boundary blends smoothly without confusing polygon density with a hard edge',()=>{
 // Pure arithmetic fixture for the shader's near-edge smoothstep and hard-edge rule.
 const blend=nearest=>{const t=Math.max(0,Math.min(1,(nearest-2)/30));return t*t*(3-2*t);};
 assert.equal(blend(1),0); assert.equal(blend(2),0);assert.equal(blend(32),1);
 assert(blend(8)>0&&blend(8)<blend(16)&&blend(16)<1);
 const unsafe=(faceDot,shadeDot)=>shadeDot<.70 || (faceDot<.65&&shadeDot<.90);
 // Smooth cylinder facets may have angular geometric normals but smooth shading.
 assert(!unsafe(Math.cos(Math.PI/8),.97));
 assert(!unsafe(Math.cos(Math.PI/4),.98));
 // A 90-degree hard corner remains excluded.
 assert(unsafe(0,0));
});
