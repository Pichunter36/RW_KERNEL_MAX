import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {resolve,join,dirname} from 'node:path';
import {fileURLToPath} from 'node:url';
import {rtInteractive0bSourceQa} from '../scripts/rt_interactive0b_source_qa.mjs';
const root=resolve(dirname(fileURLToPath(import.meta.url)),'..');
const file=p=>readFileSync(join(root,p),'utf8');
const b='engine/rw_kernel_gpu/backends/rt_beauty/';
test('RT_INTERACTIVE_0B GPU-only temporal source gate is conservative and source-only',()=>{
 const qa=rtInteractive0bSourceQa();assert.equal(qa.status,'PASS',qa.errors.join(', '));
 assert.equal(qa.windowsMsvcRtxVerified,false);assert.equal(qa.motionPixelCorrectnessVerified,false);
});
test('RT_INTERACTIVE_0B previous object transforms retain stable UID gates',()=>{
 const source=file(b+'rt1b_shared_device.h');
 assert.match(source,/temporalPacket->instances\[i\]/);
 assert.match(source,/meta\.history_valid/);
 assert.match(source,/previousDesc\.Buffer\.StructureByteStride=sizeof\(PreviousInstanceGpu\)/);
 assert.match(source,/rw_raster_temporal_metadata::Packet\* temporalPacket=nullptr/);
});
test('RT_INTERACTIVE_0B transforms do not invalidate entire denoiser epoch',()=>{
 const source=file(b+'rt1b_shared_device.h');
 assert.match(source,/if\(interactive\)hash=mix\(hash,&draw\.scene_revision/);
 assert.match(source,/if\(interactive\)hash=mix\(hash,inst\.model_column_major/);
 assert.match(source,/interactive\?interactiveMotionReady:/);
});
test('RT_INTERACTIVE_0B pixel history is read at reprojected previous location',()=>{
 const ray=file(b+'rt3c2_pathtrace.hlsl');
 assert.match(ray,/previousPixel=float2\(pixel\)\+0\.5f\+RW_RT3B_CurrentJitter\+motion\.xy/);
 assert.match(ray,/RW_RT6_IdentityAnchor\[uint2\(samplePixel\)\]/);
 assert.match(ray,/if\(!realtime\)RW_RT6_IdentityAnchor\[pixel\]=anchor/);
});
test('RT_INTERACTIVE_0B identity atlas is copied after RayGen, not overwritten during rays',()=>{
 const host=file(b+'rt1b_shared_device.h');
 assert(host.indexOf('list->CopyResource(rt6_identity_anchor_.Get(),rt6_canonical_[2].Get())') >
        host.indexOf('list->DispatchRays(&rays)'));
 assert.match(host,/D3D12_RESOURCE_STATE_COPY_DEST/);
});
test('RT_INTERACTIVE_0B existing NVIDIA RELAX, Progressive RT, editor buttons unmodified by runtime',()=>{
 const host=file(b+'rt1b_shared_device.h');
 assert.match(host,/if\(!finalReference && rt3c2b_enabled_ && !rw_rt_interactive::bypasses_target_spp/);
 assert.doesNotMatch(file('ui/renderer/rt_render_profiles.js'),/state:'SUPPORTED'.*INTERACTIVE_RT/);
});

// Synthetic post-fence receipts are source QA for the parser only.
// They never constitute GPU motion pixels or absence-of-ghosting evidence.
test('RT_INTERACTIVE_0B motion validator rejects missing captures, zero motion and systematic reset',async()=>{
 const {validateMotionCapture}=await import('../scripts/rt_interactive0b_validate_motion.mjs');
 assert.equal(validateMotionCapture(null).status,'FAIL');
 const s=(n,frames,resets)=>({frameSequence:n*64,completedFence:n*96,rayTraced:true,
  renderProfile:'INTERACTIVE_RT',reconstructionBackend:'NVIDIA_RELAX',
  recordedPasses:['RAYGEN','VENDOR_PACK','NRD_BRIDGE','COMPOSE','PRESENT_COPY'],
  objectMotionMetadata:1,objectMotionValidCount:8,objectMotionFrames:frames,
  objectMotionNrdResets:resets});
 const capture={contract:'RW_GPU_S20F1_LIFETIME_GRAPH_0.1',gpuRuntimeMeasured:true,
  samples:[s(1,0,0),s(2,15,0)]};
 const positive=validateMotionCapture(capture);
 assert.equal(positive.status,'PASS');assert.equal(positive.pixelParityVerified,false);
 capture.samples[1].objectMotionFrames=0;
 assert.equal(validateMotionCapture(capture).status,'FAIL');
 capture.samples[1].objectMotionFrames=15;
 capture.samples[1].objectMotionNrdResets=14;
 assert.equal(validateMotionCapture(capture).status,'FAIL');
 capture.samples[1].objectMotionNrdResets=0;
 capture.samples[1].objectMotionMetadata=0;
 assert.equal(validateMotionCapture(capture).status,'FAIL');
});
