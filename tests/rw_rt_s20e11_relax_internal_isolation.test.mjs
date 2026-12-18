import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {RT_DENOISE_ACTIVE_GROUPS,RT_DENOISE_VIEWS,validDenoiseView} from '../ui/modules/rw-rt-quality/policy.js';
const get=p=>readFileSync(new URL('../'+p,import.meta.url),'utf8');
const rt='engine/rw_kernel_gpu/backends/rt_beauty/';
const host=get(rt+'rt1b_shared_device.h'),path=get(rt+'rt3c2_pathtrace.hlsl');
const pack=get(rt+'rt3c2b_vendor_pack.hlsl'),compose=get(rt+'rt3c2b_compose.hlsl');
const bridge=get(rt+'rt3c2b_nrd_bridge.cpp');

test('S20E11: QA137 specular prepass OFF only; unchanged original RELAX QA134',()=>{
 const policy=get(rt+'rt6_relax_spatial_probe.h');
 assert.match(host,/frame\.relaxSpatialProbe=\(diagnosticView==0u \|\| diagnosticView==148u \|\| diagnosticView==152u \|\| diagnosticView==157u \|\| diagnosticView==158u \|\| diagnosticView==159u \|\| diagnosticView==160u \|\| diagnosticView==161u \|\| diagnosticView==163u\)\?9u:\(diagnosticView==150u\?10u:\(diagnosticView==151u\?11u:\(diagnosticView==149u\?12u:\(diagnosticView==137u\?1u:/);
 assert.match(policy,/if\(mode==1u\|\|mode==2u\) settings\.specularPrepassBlurRadius=0\.0f/);
 assert.match(bridge,/rw_rt6_relax_spatial_probe::apply\(frame->relaxSpatialProbe,relax\)/);
 assert.match(host,/frame\.vendorAtrousProbe=rw_rt6_atrous_probe::from_view\(diagnosticView\)/);
 assert.match(get(rt+'rt6_nrd_atrous_probe.h'),/view==135u\|\|view==136u/);
});

test('S20E11: QA138 resets frameIndex/history/jitter/matrices every dispatch',()=>{
 assert.match(host,/const bool everyDispatchReset=diagnosticView==138u/);
 assert.match(host,/frame\.resetHistory=\(everyDispatchReset\|\|/);
 assert.match(host,/if\(everyDispatchReset\|\|diagnosticView==7u.*\)frame\.frameIndex=0u/);
 assert.match(host,/if\(everyDispatchReset\)\{\s*frame\.cameraJitterPrev\[0\]=frame\.cameraJitter\[0\]/);
 assert.match(host,/if\(frame\.resetHistory==0u\)\{[\s\S]*?else\{\s*std::memcpy\(frame\.worldToViewPrev,frame\.worldToView/);
 assert.match(bridge,/settings\.accumulationMode=frame->resetHistory\?/);
 assert.match(get(rt+'rt6_mean_temporal_policy.h'),/diagnostic_view>=134u && diagnostic_view<=145u/);
});

test('S20E11: QA139 path keeps same physical sampling, uses internal 82, and reuses mean alpha',()=>{
 assert.match(host,/diagnosticView>=134u && diagnosticView<=138u\)\?57\.f:\(diagnosticView==139u\)\?82\.f/);
 assert.match(path,/return qa==0u \|\| \(qa>=54u && qa<=57u\) \|\| qa==74u \|\| qa==82u/);
 assert.match(path,/rt6QaHit>=54u && rt6QaHit<=82u/);
 assert.match(path,/if\(depth==0u && !aaOnly &&\s*\(diagnostic==0u \|\| \(diagnostic>=54u && diagnostic<=82u\) \|\|\s*diagnostic==84u \|\| diagnostic==85u \|\| diagnostic==86u\)\)/);
 assert.match(path,/const float meanDiffuseHitT=oldDiffuseMean\.w\+\(diffHitT-oldDiffuseMean\.w\)\*weight/);
 assert.match(path,/rt6Qa==82u\?meanDiffuseHitT:1\.0f/);
 assert.match(path,/rt6Qa==82u\?stableHitT:/);
 assert.match(pack,/if\(DiagnosticQa==139u\)\{\s*d\.w=DiffuseMean\.Load\(int3\(p,0\)\)\.w;\s*s\.w=SpecularMean\.Load\(int3\(p,0\)\)\.w/);
 assert.match(pack,/RELAX_FrontEnd_PackRadianceAndHitDist\(d\.xyz,d\.w\*hitScale,true\)/);
});

test('S20E11: QA139 mean is by dispatch, not conditional on hit, and no new AOV/ABI',()=>{
 const mean=values=>values.reduce((sum,x,i)=>sum+(x-sum)/(i+1),0);
 assert.equal(mean([0,0,0]),0);
 assert(Math.abs(mean([5,0,15])-(20/3))<1e-6);
 assert(Math.abs(mean([0,10,0,20])-7.5)<1e-6);
 assert.match(path,/if\(rwRt3bQaView\(\)==13u.*rt6Qa>=54u && rt6Qa<=85u/);
 assert.match(path,/RW_RT6_ProgressiveDiffuseMean\[pixel\]=float4\(demodDiffuse/);
 assert.match(pack,/DiagnosticQa>=134u && DiagnosticQa<=145u/);
 assert.match(compose,/if\(DebugView>=134u && DebugView<=152u\)/);
 assert.match(compose,/if\(DebugView==135u \|\| DebugView==136u\)/); // Only gate-off modes check NVIDIA patch proof
 assert.match(compose,/DebugView>=105u && DebugView<=152u/);
 assert.match(get(rt+'rt3c2b_private_bridge.h'),/constexpr uint32_t kAbi=0x83c2b00cu/);
 assert.match(get('engine/rw_kernel_gpu/backends/d3d12_raster/rw_raster_backend_abi.h'),/sizeof\(RwRasterBeautyRequestRt6V11\)==280/);
});

test('S20E11: no NRD dependency in native QA; ordinary NVIDIA and REBLUR remain distinct',()=>{
 assert.match(host,/if\(!finalReference && !rr1dActive && rw_rt_reconstruction::external\(rtBackend\)\)/);
 assert.match(host,/record_vendor_pack\(list\.Get\(\),diagnosticView\)/);
 assert.match(pack,/DiagnosticQa==108u/);
 assert.match(pack,/if\(Mode==1u\)\{/);
 assert.match(get(rt+'rw_rt_reconstruction_contract.h'),/is_reblur\(uint32_t view\).*view==133u/);
 assert.match(get(rt+'rw_rt_subpixel_contract.h'),/qa>=105u&&qa<=152u/);
});
