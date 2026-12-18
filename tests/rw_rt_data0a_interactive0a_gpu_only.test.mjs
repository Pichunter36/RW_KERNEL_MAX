import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {resolve,dirname,join} from 'node:path';
import {fileURLToPath} from 'node:url';
import {sourceQa} from '../scripts/rt_data0a_source_qa.mjs';
import {validateCapture} from '../scripts/rt_interactive0a_validate_capture.mjs';
const ROOT=resolve(dirname(fileURLToPath(import.meta.url)),'..');
const file=(p)=>readFileSync(join(ROOT,p),'utf8');
const B='engine/rw_kernel_gpu/backends/rt_beauty/';
function gpuData(){
 const resource={name:'rt.composed',allocationBytes:1024,aliasingApproved:false};
 const sample=(n)=>({frameSequence:n*64,completedFence:n*96,rayTraced:true,
  renderProfile:'INTERACTIVE_RT',reconstructionBackend:'NVIDIA_RELAX',diagnosticView:0,
  internalWidth:1920,internalHeight:1080,resourceGeneration:1,
  recordedPasses:['RAYGEN','VENDOR_PACK','NRD_BRIDGE','COMPOSE','PRESENT_COPY'],
  stochasticSampleIndex:n*64-1,nrdFrameIndex:n*64-1,nrdHistoryReset:0,resources:[resource]});
 return {contract:'RW_GPU_S20F1_LIFETIME_GRAPH_0.1',gpuRuntimeMeasured:true,samples:[sample(1),sample(2)]};
}
test('RT_DATA_0A: explicit GPU-only AOV contract exposes missing DLSS/motion/VDB instead of inventing them',()=>{
 const qa=sourceQa();assert.equal(qa.status,'PASS',JSON.stringify(qa.errors));
 assert(qa.signals.some(s=>s.id==='MOTION_PER_OBJECT_PREV_TRANSFORMS'&&s.exists));
 assert(qa.signals.some(s=>s.id==='VDB_VOLUME_TRANSMITTANCE'&&!s.exists));
 assert(qa.signals.some(s=>s.id==='DIFFUSE_CURRENT'&&s.exists));
});
test('RT_INTERACTIVE_0A: no editor or public ABI modifications; opt-in exists only inside GPU host',()=>{
 const host=file(B+'rt1b_shared_device.h'),policy=file(B+'rw_rt_interactive_policy.h');
 assert.match(host,/RW_GPU_RT_RENDER_PROFILE/);
 assert.match(policy,/eligible\(Profile p,uint32_t diagnosticView/);
 assert.match(host,/if\(interactive!=interactive_active_\)\{\s*reset_progressive_history\(\)/);
 assert.match(host,/if\(pending_interactive_\)\{\s*\+\+interactive_frame_index_/);
 assert.doesNotMatch(file('ui/renderer/rt_render_profiles.js'),/state:'SUPPORTED'.*INTERACTIVE_RT/);
});
test('RT_INTERACTIVE_0A: per-frame current demodulated input, metric guide, no progressive HDR mixing',()=>{
 const ray=file(B+'rt3c2_pathtrace.hlsl'),pack=file(B+'rt3c2b_vendor_pack.hlsl');
 assert.match(ray,/if\(rt6Qa==86u\)\{[\s\S]*?RW_RT6_ProgressiveDiffuseMean\[pixel\]=float4\(demodDiffuse,1\.0f\)/);
 assert.match(ray,/if\(rwRt3bQaView\(\)==86u\)\{[\s\S]*?LinearHDRAccum\[pixel\]=float4\(radiance,1\.0f\)/);
 assert.match(ray,/if\(rt6Qa==86u\)RW_RT3B_ViewZ\[pixel\]=physicalViewZ\*0\.001f/);
 assert.match(pack,/if\(DiagnosticQa==153u \|\| DiagnosticQa==156u\)\{[\s\S]*?PackedDiffuse\[p\]=RELAX_FrontEnd_PackRadianceAndHitDist\(d\.xyz,d\.w\*0\.001f,true\)/);
 assert.doesNotMatch(file('ui/lighting_panel.js'),/RW_GPU_RT_RENDER_PROFILE/);
});
test('RT_INTERACTIVE_0A: accepted post-fence fake receipts prove validation contract, not pixel parity',()=>{
 const report=validateCapture(gpuData());assert.equal(report.status,'PASS');
 assert.equal(report.pixelParityVerified,false);assert.equal(report.aliasingApproved,false);
});
test('RT_INTERACTIVE_0A: reject missing runtime data, wrong backend, missing NRD and frozen stochastic index',()=>{
 assert.equal(validateCapture(null).status,'FAIL');
 const wrong=gpuData();wrong.samples[0].reconstructionBackend='RW_SPATIAL';
 assert.equal(validateCapture(wrong).status,'FAIL');
 const frozen=gpuData();frozen.samples[1].stochasticSampleIndex=frozen.samples[0].stochasticSampleIndex;
 assert.equal(validateCapture(frozen).status,'FAIL');
 const missing=gpuData();missing.samples[0].recordedPasses=['RAYGEN','COMPOSE','PRESENT_COPY'];
 assert.equal(validateCapture(missing).status,'FAIL');
});

// HF1 for actual Windows rc=-14: the interactive sampler is infinite,
// but authored Quality V7/V10 remains strictly validated before GPU dispatch.
test('RT_INTERACTIVE_0A-HF1: authored RT6 quality SPP is validated, not rewritten to zero',()=>{
 const host=file(B+'rt1b_shared_device.h');
 const policy=file(B+'rt6_quality_policy.h');
 assert.match(host,/const uint32_t qualityTarget=quality\?quality->target_spp:0u;/);
 assert.doesNotMatch(host,/qualityTarget\s*=\s*interactive\s*\?\s*0u/);
 assert.match(host,/rw_rt6_quality::valid_v10\(quality->quality_preset,qualityTarget\)/);
 assert.match(host,/rw_rt6_quality::valid\(quality->quality_preset,qualityTarget\)/);
 assert.match(policy,/target\(std::uint32_t preset\)/);
 assert.match(policy,/case Balanced:return 128/);
});
test('RT_INTERACTIVE_0A-HF1: convergence reuse is progressive-only and 1-SPP RayGen remains active',()=>{
 const host=file(B+'rt1b_shared_device.h');
 assert.match(host,/if\(!finalReference && rt3c2b_enabled_ && !rw_rt_interactive::bypasses_target_spp\(requestedProfile\) &&\s*rw_rt6_quality::converged\(samples_,qualityTarget\)\)/);
 assert.match(host,/if\(interactive\)\{[\s\S]*?samples_=1u;pending_interactive_=true;/);
 assert.match(host,/quality_reused_last_frame_=true;\s*return;/);
});
