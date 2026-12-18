import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {resolve,dirname} from 'node:path';
import {fileURLToPath} from 'node:url';
const root=resolve(dirname(fileURLToPath(import.meta.url)),'..');
const read=p=>readFileSync(resolve(root,p),'utf8');
const b='engine/rw_kernel_gpu/backends/rt_beauty/';
const pack=read(b+'rt3c2b_vendor_pack.hlsl');
const compose=read(b+'rt3c2b_compose.hlsl');
const native=read(b+'rt1b_shared_device.h');
const bridge=read(b+'rt3c2b_nrd_bridge.cpp');
const policy=read(b+'rt_int2_adaptive_primary_policy.h');

test('REBLUR + Temporal HDR export accepts selected reconstruction, not only RELAX debug 0',()=>{
 const section=compose.slice(compose.indexOf('void rtAaHdrExport('),compose.indexOf('void viewerHdrBeautyExport('));
 assert.match(section,/DebugView!=0u\s*&&\s*DebugView!=165u/);
 assert.match(section,/SourceWidth!=Width\s*\|\|\s*SourceHeight!=Height/);
 assert.match(section,/rwReconstructionLinear\(int2\(pixel\)\)/);
 assert.match(compose,/DebugView>=165u && DebugView<=168u/);
 assert.match(compose,/REBLUR_BackEnd_UnpackRadianceAndNormHitDist/);
 assert.match(native,/rw_rt_aa0e3::temporal_lane\(diagnosticView\)/);
 // Negative control: former S20F91 branch made EVERY REBLUR Temporal frame magenta.
 const broken=section.replace('DebugView!=0u && DebugView!=165u','DebugView!=0u');
 assert.doesNotMatch(broken,/DebugView!=0u\s*&&\s*DebugView!=165u/);
});

test('Interactive RELAX legacy and OFF routes pack paired CURRENT radiance, not progressive mean',()=>{
 assert.match(native,/record_vendor_pack\(list\.Get\(\),rw_rt_int2::vendor_pack_qa\(diagnosticView\)\)/);
 assert.match(policy,/qa==0u\s*\|\|\s*qa==153u\s*\|\|\s*qa==154u\s*\|\|\s*qa==155u/);
 assert.match(policy,/qa==156u\s*\|\|\s*qa==kAdaptivePrimaryRelax\s*\|\|/);
 assert.match(pack,/DiagnosticQa==0u\s*\|\|\s*DiagnosticQa==157u/); // old progressive mean remains
 assert.match(pack,/DiagnosticQa==153u\s*\|\|\s*DiagnosticQa==156u/);
 assert.match(native,/if\(interactive\)record_vendor_pack/);
});

test('REBLUR hit-distance units align: Interactive metre ViewZ, Progressive QA105 metric, archived mm unchanged',()=>{
 const shader=read(b+'rt3c2_pathtrace.hlsl');
 assert.match(shader,/if\(rt6Qa==86u\)RW_RT3B_ViewZ\[pixel\]=physicalViewZ\*0\.001f/);
 assert.match(pack,/metricReblur=\(DiagnosticQa==105u \|\| \(DiagnosticQa>=165u && DiagnosticQa<=168u\) \|\| \(DiagnosticQa==170u \|\| DiagnosticQa==172u \|\| DiagnosticQa==174u\)\)/);
 assert.match(pack,/unit=metricReblur\?0\.001f:1\.0f/);
 assert.match(pack,/params=float3\(metricReblur\?3\.0f:3000\.0f,0\.1f,20\.0f\)/);
 assert.match(pack,/max\(d\.w,0\.0f\)\*unit/);
 assert.match(pack,/max\(geometry\.w,0\.0f\)\*unit/);
 assert.match(bridge,/metricReblur=reblur && rw_rt6_nrd_metric_space::metric_depth_and_range\(frame->relaxSpatialProbe\)/);
 assert.match(bridge,/kReblurHitA\*0\.001f/);
 assert.match(bridge,/rw_rt_reconstruction::kReblurHitA;/);
 // S169 fixes QA105 and the normalized Interactive probe (14 -> 13).
 assert.match(native,/if\(!interactive && diagnosticView==105u\)frame.relaxSpatialProbe=9u/);
 assert.match(native,/if\(interactive\)frame\.relaxSpatialProbe=/);
 assert.match(native,/frame\.reconstructionBackend=static_cast<uint32_t>\(rtBackend\)/);
});

test('No invented edge blur; physical subpixel TEST and material/scene limits preserved',()=>{
 assert.match(compose,/Mixed subpixel coverage and misses/);
 assert.match(compose,/PhysicalMeanHDR\.Load\(int3\(p,0\)\)\.rgb/);
 assert.match(native,/const bool physicalTest=rw_rt_int2::candidate\(diagnosticView\)/);
 assert.match(pack,/if\(Mode==1u\)/);
});
