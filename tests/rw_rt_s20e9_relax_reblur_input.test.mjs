import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {RT_DENOISE_ACTIVE_GROUPS,RT_DENOISE_VIEWS,validDenoiseView} from '../ui/modules/rw-rt-quality/policy.js';
const read=p=>readFileSync(new URL('../'+p,import.meta.url),'utf8');
const root='engine/rw_kernel_gpu/backends/rt_beauty/';
const ray=read(root+'rt3c2_pathtrace.hlsl');
const adapter=read(root+'rt3c2b_vendor_pack.hlsl');
const bridge=read(root+'rt3c2b_nrd_bridge.cpp');
const host=read(root+'rt1b_shared_device.h');
const compose=read(root+'rt3c2b_compose.hlsl');
const contract=read(root+'rw_rt_reconstruction_contract.h');
const temporal=read(root+'rt6_mean_temporal_policy.h');

test('S20E9: 000 RELAX obtains hitT from EXACT executed BSDF ray rather than independent probes',()=>{
 assert.match(ray,/float rwRt3c2PairedSecondaryHitT\(RayDesc pathRay\)/);
 assert.match(ray,/TraceRay\(Scene,RAY_FLAG_FORCE_OPAQUE,0xff,0,1,0,pathRay,probe\)/);
 assert.match(ray,/if\(depth==0u && !aaOnly &&\s*\(diagnostic==0u \|\| \(diagnostic>=54u && diagnostic<=82u\) \|\|\s*diagnostic==84u \|\| diagnostic==85u \|\| diagnostic==86u\)\)\s*pathHitT=rwRt3c2PairedSecondaryHitT\(nextRay\)/);
 assert.match(ray,/if\(rt6QaHit==0u \|\| \(rt6QaHit>=54u && rt6QaHit<=82u\) \|\| rt6QaHit==84u \|\| rt6QaHit==85u\)\{[\s\S]*?diffHitT=pathHitT;\s*specHitT=rwRt6ProgressiveVndfStudioCandidate\(\)\?dedicatedSpecHitT:pathHitT/);
 assert.match(ray,/else\{[\s\S]*?float2 diffRandom=/); // archived diagnostics only
});
test('S20E9: RELAX packing and NRD guide resource contracts are unchanged',()=>{
 assert.match(adapter,/RELAX_FrontEnd_PackRadianceAndHitDist\(d.xyz,d.w\*hitScale,true\)/);
 assert.match(adapter,/RELAX_FrontEnd_PackRadianceAndHitDist\(s.xyz,s.w\*hitScale,true\)/);
 assert.match(adapter,/NRD_FrontEnd_PackNormalAndRoughness\(guide.xyz,roughness,0.0f\)/);
 assert.match(bridge,/nrd::Denoiser::RELAX_DIFFUSE_SPECULAR/);
 assert.match(bridge,/frame->inputs\[2\]->GetDesc\(\)/);
 assert.match(bridge,/DXGI_FORMAT_R32G32B32A32_FLOAT/);
 for(const key of ['IN_DIFF_RADIANCE_HITDIST','IN_SPEC_RADIANCE_HITDIST','IN_NORMAL_ROUGHNESS','IN_VIEWZ','IN_MV']) assert(bridge.includes(`nrd::ResourceType::${key}`));
 assert.match(bridge,/rw_rt6_relax_spatial_probe::apply\(frame->relaxSpatialProbe,relax\)/);
});
test('S20F71: 105 uses current RGB and paired hitT; 108 retains old FP32 mean',()=>{
 assert.match(adapter,/if\(DiagnosticQa==0u \|\| DiagnosticQa==157u \|\| DiagnosticQa==108u \|\|\s*\(\(DiagnosticQa>=134u && DiagnosticQa<=145u\) \|\| DiagnosticQa==147u \|\| \(DiagnosticQa>=148u && DiagnosticQa<=152u\)\)\)\{/);
 assert.match(adapter,/d.xyz=DiffuseMean.Load\(int3\(p,0\)\).xyz/);
 assert.match(adapter,/s.xyz=SpecularMean.Load\(int3\(p,0\)\).xyz/);
 assert.doesNotMatch(adapter,/DiagnosticQa==105u \|\| DiagnosticQa==108u/);
 assert.doesNotMatch(adapter,/if\(DiagnosticQa==133u\)/);
 assert.match(adapter,/REBLUR_FrontEnd_GetNormHitDist/);
 assert.match(adapter,/REBLUR_FrontEnd_PackRadianceAndNormHitDist/);
 assert.match(ray,/rt6Qa>=54u && rt6Qa<=85u/); // means now include QA105 internal 54
 assert.match(ray,/rwRt3bQaView\(\)>=54u && rwRt3bQaView\(\)<=85u/); // sky initialization
});
test('S20E9: epoch reset of 105/108 but original 133 retains single-sample NRD motion history',()=>{
 assert.match(temporal,/diagnostic_view==105u \|\| diagnostic_view==108u/);
 assert.match(temporal,/mean_aov_view\(diagnostic_view\) && spp_before_dispatch==0u/);
 assert.match(host,/rw_rt6_mean_temporal::must_restart_nrd\(diagnosticView,samples_\)/);
 assert.match(host,/\(diagnosticView==133u\)\?54.f/);
 assert.match(host,/diagnosticView==105u \|\| diagnosticView==106u/);
 assert.match(contract,/return view==105u\|\|view==108u\|\|view==109u\|\|view==133u/);
 assert.match(compose,/DebugView==105u \|\| DebugView==108u \|\| DebugView==133u/);
});
test('S20E9: paired hitT and REBLUR promotion modify no public Beauty V11 ABI',()=>{
 const abi=read('engine/rw_kernel_gpu/backends/d3d12_raster/rw_raster_backend_abi.h');
 assert.match(abi,/sizeof\(RwRasterBeautyRequestRt6V11\)==280/);
 assert.doesNotMatch(abi,/kReblurSingleSampleReferenceView|PairedSecondaryHitT/);
 assert.match(bridge,/reblurSettings.hitDistanceParameters.A=metricReblur\?/);
 assert.match(bridge,/rw_rt_reconstruction::kReblurHitA\*0\.001f/);
 assert.match(bridge,/rw_rt_reconstruction::kReblurHitA;/); // Historical Progressive baseline retained
 assert.match(bridge,/reblurSettings.hitDistanceParameters.B=rw_rt_reconstruction::kReblurHitB/);
 assert.match(bridge,/reblurSettings.hitDistanceParameters.C=rw_rt_reconstruction::kReblurHitC/);
});
