/** S20F99 / AA-2: physical primary-ray AA promoted to a dedicated production
 * UI choice, with the archived TEST lanes removed from artist-facing controls.
 * Does not attest Windows/DXC/RTX quality or GPU timings.
 */
import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {resolve} from 'node:path';
import {fileURLToPath} from 'node:url';
import {resolveInteractiveRequest,interactiveCaptureContext,INTERACTIVE_QA,INTERACTIVE_AA} from '../ui/modules/rw-rt-quality/interactive_modes.js';
const root=resolve(fileURLToPath(new URL('..',import.meta.url)));
const read=p=>readFileSync(resolve(root,p),'utf8');
const rt='engine/rw_kernel_gpu/backends/rt_beauty/';

test('AA-2 production primary routes exactly RELAX QA164 / REBLUR QA168 without stacking AA',()=>{
 assert(INTERACTIVE_AA.includes('PRIMARY'));
 for(const [reconstruction,qa] of [['NVIDIA_RELAX',164],['NVIDIA_REBLUR',168]]){
  const request=resolveInteractiveRequest(reconstruction,'PRIMARY');
  assert.equal(request.qa,qa);
  assert.equal(request.aaCandidate,null);
  assert.equal(request.temporal,'OFF_PHYSICAL_PRIMARY_ONLY');
  assert.equal(interactiveCaptureContext(request).qaRequested,qa);
  assert.equal(interactiveCaptureContext(request).captureTruth,'REQUESTED_NOT_FENCED');
  assert.equal(INTERACTIVE_QA[reconstruction].PRIMARY,qa);
 }
 assert.throws(()=>resolveInteractiveRequest('DLSS_RR','PRIMARY'),/RECONSTRUCTION_UNAVAILABLE/);
 assert.throws(()=>interactiveCaptureContext({...resolveInteractiveRequest('NVIDIA_RELAX','PRIMARY'),qa:168}),/STALE_REQUEST/);
});

test('retired physical AA remains internally routable but has no artist-facing button',()=>{
 const ui=read('ui/modules/rw-rt-quality/panel.js');
 assert.doesNotMatch(ui,/\['PRIMARY','ADAPTIVE PRIMARY-RAY'/);
 assert.doesNotMatch(ui,/\['ADAPTIVE','ADAPTIVE · LEGACY'/);
 assert.doesNotMatch(ui,/\['EDGE_TEST','TEST'/);
 assert.match(ui,/getScale:\(\)=>activeProfile==='INTERACTIVE_RT'/);
 assert.match(ui,/interactiveAa=mode;update\(\);onChange\(\)/);
 assert.doesNotMatch(ui,/reconstructionTest=|\['MAIN','MAIN'/);
});

test('physical coverage means four real linear HDR paths only on 2x2 identity/crease transitions',()=>{
 const shader=read(rt+'rt3c2_pathtrace.hlsl');
 const comp=read(rt+'rt3c2b_compose.hlsl');
 for(const x of ['rwRtAaVisibility(rwRtAaCameraRay(pixel,offsets[k],dimensions))',
   'hardEdge=hardEdge||!rwRtAaEqual(centerVis,subVis[k]);',
   'if(hardEdge){','extra.rayDepth=RW_RT_AA_RADIANCE_ONLY;',
   'TraceRay(Scene,RAY_FLAG_FORCE_OPAQUE,0xff,0,1,0,aaRay,extra);',
   'radiance=physical*0.25f;','RW_RT6_Coverage[pixel]=float2(hitFraction*0.25f'])
  assert(shader.includes(x),`missing true RT_AA_0D path: ${x}`);
 assert.match(comp,/if\(\(DebugView>=165u && DebugView<=168u\)/);
 assert.match(comp,/return max\(PhysicalMeanHDR\.Load\(int3\(p,0\)\)\.rgb,0\.0f\);/);
 assert.match(comp,/REBLUR_BackEnd_UnpackRadianceAndNormHitDist/);
});

test('GPU production transport selects the correct vendor input and rejects broken physical resources',()=>{
 const policy=read(rt+'rt_int2_adaptive_primary_policy.h');
 const modes=read(rt+'rt_interactive_modes_policy.h');
 const native=read(rt+'rt1b_shared_device.h');
 const rtAA=read(rt+'rt_aa0e3_lane_policy.h');
 assert.match(modes,/kRelaxPrimary=164u/);
 assert.match(modes,/kReblurPrimary=168u/);
 assert.match(policy,/vendor_pack_qa\(168u\)==168u/);
 assert.match(policy,/vendor_pack_qa\(164u\)==153u/);
 assert.match(policy,/compose_qa\(164u\)==0u/);
 assert.match(policy,/compose_qa\(168u\)==168u/);
 assert.match(native,/rw_rt_int2::candidate\(diagnosticView\) \|\| rw_rt_modes::dlaa\(diagnosticView\)\) && scale!=100u\)/);
 assert.match(native,/RW_INT2_ADAPTIVE_PRIMARY_NATIVE_1X_REQUIRED/);
 assert.match(native,/if\(physicalTest && \(aaOff \|\| !rt3c2b_enabled_ \|\| !crease_surface_groups_\)\)/);
 assert.match(native,/RW_INT2_ADAPTIVE_PRIMARY_UNAVAILABLE/);
 assert.match(native,/control\[19\]\+=physicalTest\?rw_rt_int2::raygen_fraction\(diagnosticView\)/);
 assert.match(native,/\}else if\(rw_rt_int2::candidate\(diagnosticView\) \|\|/);
 assert.doesNotMatch(rtAA,/temporal_lane\(164u\)|temporal_lane\(168u\)/);
 assert.match(native,/if\(interactive && rw_rt_aa0e3::temporal_lane\(diagnosticView\)\)/);
});

test('DLAA, legacy, Progressive, history QA and native QA validation stay available',()=>{
 const modes=read(rt+'rt_interactive_modes_policy.h');
 for(const [recon,expected] of [['NVIDIA_RELAX',{OFF:154,ADAPTIVE:0,TEMPORAL:153,DLAA:169,TEST:171}],
                                ['NVIDIA_REBLUR',{OFF:166,ADAPTIVE:167,TEMPORAL:165,DLAA:170,TEST:172}]])
  for(const [aa,qa] of Object.entries(expected))assert.equal(INTERACTIVE_QA[recon][aa],qa);
 assert.match(modes,/constexpr bool dlaa_test\(uint32_t qa\)/);
 assert.match(read('src-tauri/src/rw_gpu_editor_adapter.rs'),/rt_diagnostic_view>175/);
 assert.match(read('engine/rw_kernel_gpu/runtime/dcomp/rw_gpu_dcomp_session.cpp'),/diagnostic_view>rw_rt_modes::kRrLastDebug/);
 const panel=read('ui/modules/rw-rt-quality/panel.js');
 assert.match(panel,/progressiveProgressText\(nativeProgress\.snapshot\(\),effectiveTarget\(\)\)/);
 assert.match(panel,/nativeProgress\.accept\(telemetry\)/);
});
