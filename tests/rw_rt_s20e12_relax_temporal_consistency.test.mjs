import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {RT_DENOISE_ACTIVE_GROUPS,RT_DENOISE_VIEWS,validDenoiseView} from '../ui/modules/rw-rt-quality/policy.js';
const get=p=>readFileSync(new URL('../'+p,import.meta.url),'utf8');
const base='engine/rw_kernel_gpu/backends/rt_beauty/';
const host=get(base+'rt1b_shared_device.h');
const hlsl=get(base+'rt3c2_pathtrace.hlsl');
const vendor=get(base+'rt3c2b_vendor_pack.hlsl');
const compose=get(base+'rt3c2b_compose.hlsl');
const policy=get(base+'rt6_relax_spatial_probe.h');
const bridge=get(base+'rt3c2b_nrd_bridge.cpp');
const reconstruction=get(base+'rw_rt_reconstruction_contract.h');
const hist=get(base+'rt6_mean_temporal_policy.h');
const subpixel=get(base+'rw_rt_subpixel_contract.h');

test('S20E12 bounded history 4/8/16 and spec-only 4 are applied by bridge settings',()=>{
 assert.match(policy,/mode<=12u/);
 assert.match(policy,/const uint32_t cap=mode==4u\?4u:\(mode==5u\?8u:16u\)/);
 assert.match(policy,/settings\.diffuseMaxAccumulatedFrameNum=cap/);
 assert.match(policy,/settings\.specularMaxAccumulatedFrameNum=cap/);
 assert.match(policy,/if\(mode==7u\)[\s\S]*?settings\.specularMaxAccumulatedFrameNum=4u/);
 assert.match(host,/diagnosticView==140u\?4u/);
 assert.match(host,/diagnosticView==141u\|\|diagnosticView==146u\?5u/);
 assert.match(host,/diagnosticView==142u\?6u/);
 assert.match(host,/diagnosticView==143u\?7u/);
 assert.match(bridge,/rw_rt6_relax_spatial_probe::apply\(frame->relaxSpatialProbe,relax\)/);
 assert.match(bridge,/b\.integration\.SetDenoiserSettings\(kRelaxId,&relax\)/);
});

test('S20E12 history cap does not fake a per-dispatch restart; old reset QA138 unchanged',()=>{
 assert.match(host,/const bool everyDispatchReset=diagnosticView==138u/);
 assert.match(host,/frame\.resetHistory=\(everyDispatchReset\|\|/);
 assert.match(bridge,/nrd::AccumulationMode::CLEAR_AND_RESTART:nrd::AccumulationMode::CONTINUE/);
 assert.match(hist,/diagnostic_view>=134u && diagnostic_view<=145u/);
 assert.doesNotMatch(hist,/diagnostic_view>=134u && diagnostic_view<=152u/);
 assert.match(host,/if\(frame\.resetHistory==0u\)\{[\s\S]*?worldToViewPrev/);
});

test('S20E12 per-lobe guides use independent cosine/VNDF distance probes and same RGB estimator',()=>{
 assert.match(host,/diagnosticView==144u\)\?83\.f/);
 assert.match(hlsl,/return qa==0u \|\| \(qa>=54u && qa<=57u\) \|\| qa==74u \|\| qa==82u \|\| qa==83u/);
 assert.match(hlsl,/if\(rt6QaHit==0u \|\| \(rt6QaHit>=54u && rt6QaHit<=82u\) \|\| rt6QaHit==84u \|\| rt6QaHit==85u\)/);
 assert.match(hlsl,/float3 diffDir=rwRt2CosineHemisphere\(n,diffRandom\)/);
 assert.match(hlsl,/float3 specDir=rwRtOpaqueSample\(n,v,rwOpaqueAlpha\(roughness\),baseSpec\.anisotropy,baseSpec\.tangent,specRandom\)/);
 assert.match(get("engine/rw_kernel_gpu/backends/shared/rw_opaque_microfacet_core.hlsli"),/float rwOpaqueAlpha\(float roughness\)\s*\{\s*const float a=roughness\*roughness;\s*return a>0\.0016f\?a:0\.0016f;/);
 assert.match(hlsl,/diffHitT=rwRt3c2FirstSecondaryHitT\(hit,n,diffDir,epsilon\)/);
 assert.match(hlsl,/rwRt3c2FirstSecondaryHitT\(hit,n,specDir,epsilon\)/);
 assert.match(hlsl,/rt6Qa>=54u && rt6Qa<=85u/); // mean still accumulates
 assert.match(vendor,/DiagnosticQa>=134u && DiagnosticQa<=145u/); // RGB same mean as 134
 assert.doesNotMatch(vendor,/DiagnosticQa==144u\)[\s\S]*?d\.xyz=/); // no new RGB formula
});

test('S20E12 single-sample QA146 controls for NRD double-history with identical history cap 8',()=>{
 assert.match(host,/diagnosticView==145u \|\| diagnosticView==146u \|\| diagnosticView==147u \|\| diagnosticView==149u \|\| diagnosticView==150u\)\?57\.f/);
 assert.match(host,/diagnosticView==141u\|\|diagnosticView==146u\?5u/);
 assert.match(vendor,/if\(DiagnosticQa==0u \|\| DiagnosticQa==157u \|\| DiagnosticQa==108u \|\|\s*\(\(DiagnosticQa>=134u && DiagnosticQa<=145u\) \|\| DiagnosticQa==147u \|\| \(DiagnosticQa>=148u && DiagnosticQa<=152u\)\)\)/);
 assert.doesNotMatch(vendor,/DiagnosticQa>=134u && DiagnosticQa<=152u/);
 assert.match(vendor,/d=SampleDiffuse\.Load\(int3\(p,0\)\)/);
 assert.match(vendor,/s=SampleSpecular\.Load\(int3\(p,0\)\)/);
 assert.match(subpixel,/qa>=105u&&qa<=152u/);
});

test('S20E12 QA145 NVIDIA validation is actually recorded, raw displayed and not bypassed by generic compose',()=>{
 assert.match(host,/diagnosticView==145u \|\| \(diagnosticView>=148u && diagnosticView<=151u\)\)\?1u:0u/);
 assert.match(host,/frame\.validationOutput=frame\.enableNrdValidation\?relax_validation_\.Get\(\):nullptr/);
 assert.match(bridge,/settings\.enableValidation=\(frame->enableNrdValidation==1u\)/);
 assert.match(bridge,/nrd::ResourceType::OUT_VALIDATION/);
 const i=compose.indexOf('if(DebugView==145u)return float4(NrdValidation.Load');
 const j=compose.indexOf('if(DebugView==0u || DebugView==157u || DebugView==158u || DebugView==159u || DebugView==163u || (DebugView>=105u && DebugView<=152u))');
 assert(i>0&&i<j,'validation must precede generic RELAX composition');
 assert.match(compose,/if\(DebugView==145u \|\| \(DebugView>=148u && DebugView<=151u\)\)\{[\s\S]*?OutColor\[p\]=sampleComposed\(clamp/);
});

test('S20E12 preserves motion/jitter temporal epoch and after-fence ownership',()=>{
 assert.match(hlsl,/current\+=RW_RT3B_CurrentJitter/);
 assert.match(hlsl,/RW_RT3B_PreviousWorldToClip/);
 assert.match(host,/frame\.cameraJitterPrev\[0\]=temporalPlan\.resetNrd\?current_jitter_\[0\]:previous_jitter_\[0\]/);
 assert.match(host,/std::memcpy\(frame\.worldToViewPrev,prev_world_to_view_\.data\(\)/);
 assert.match(host,/previous_jitter_=pending_jitter_/);
 assert.match(bridge,/rw_rt6_nrd_camera_motion::apply\(settings,frame->relaxSpatialProbe,frame->width,frame->height\)/);
 assert.match(bridge,/settings\.cameraJitterPrev\[0\]=frame->cameraJitterPrev\[0\]/);
});

test('S20E12 native-only remains independently reconstructable and no vendor ABI change',()=>{
 assert.match(host,/if\(!finalReference && !rr1dActive && rw_rt_reconstruction::external\(rtBackend\)\)/);
 assert.match(host,/record_vendor_pack\(list\.Get\(\),diagnosticView\)/);
 assert.match(reconstruction,/view==kRwSpatialView\?Backend::RwSpatial/);
 assert.match(reconstruction,/kRelaxNrdValidationView=145/);
 assert.match(get(base+'rt3c2b_private_bridge.h'),/constexpr uint32_t kAbi=0x83c2b00cu/);
 assert.doesNotMatch(get(base+'rt3c2_pathtrace.hlsl'),/#include "NRD\.hlsli"/);
});
