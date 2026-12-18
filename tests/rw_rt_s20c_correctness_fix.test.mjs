import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
const load=path=>readFileSync(new URL('../'+path,import.meta.url),'utf8');
const ray=load('engine/rw_kernel_gpu/backends/rt_beauty/rt3c2_pathtrace.hlsl');
const compose=load('engine/rw_kernel_gpu/backends/rt_beauty/rt3c2b_compose.hlsl');
const host=load('engine/rw_kernel_gpu/backends/rt_beauty/rt1b_shared_device.h');
const within=(text,a,b)=>{
 const start=text.indexOf(a);const end=text.indexOf(b,start+a.length);
 assert(start>=0&&end>start,`missing section ${a}`);
 return text.slice(start,end);
};

test('S20C F1 sky: miss value is captured after primary TraceRay and before compose',()=>{
 const gen=within(ray,'void RW_RT_RayGen() {','[shader("miss")]');
 assert(gen.indexOf('TraceRay(Scene')<gen.indexOf('const uint skyQa'));
 assert.match(gen,/payload\.rayDepth\s*&\s*RW_RT2_MISS_FLAG/);
 assert.match(gen,/skyQa>=54u\&\&skyQa<=82u/);
 assert.match(gen,/RW_RT6_ProgressiveDiffuseMean\[pixel\]=float4\(radiance,1\.0f\)/);
 const lin=within(compose,'float3 rwReconstructionLinear(int2 p){','float4 sampleComposed');
 assert(lin.indexOf('CanonicalInstance.Load')<lin.indexOf('REBLUR_BackEnd_Unpack'));
 assert.match(lin,/return max\(rwMeanSignal\(p,false\),0\.0f\)/);
 assert.match(compose,/DebugView>=105u \&\& DebugView<=152u/);
});

test('S20C F2: QA105..107 first-secondary distance uses exact sampled direction, not independent lobe probes',()=>{
 const segment=within(ray,'float pathHitT=0.0f;','if(depth==0u){');
 assert.match(segment,/rwRt3c2PairedSecondaryHitT\(nextRay\)/);
 assert.match(segment,/diagnostic>=54u && diagnostic<=82u/);
 const guides=within(ray,'const uint rt6QaHit=rwRt3bQaView();','#ifdef RW_RT3C2B');
 assert.match(guides,/diffHitT=pathHitT/);
 assert.match(guides,/specHitT=rwRt6ProgressiveVndfStudioCandidate\(\)\?dedicatedSpecHitT:pathHitT/);
 assert.match(guides,/specHitT=specularProposalTest\?dedicatedSpecHitT:pathHitT/);
 // Historical diagnostic QA modes still retain independent probes.
 assert.match(guides,/else\s*\{[\s\S]*?float2 diffRandom/);
 assert.match(guides,/rwRt3c2FirstSecondaryHitT\(hit,n,diffDir,epsilon\)/);
 assert.match(guides,/rwRt3c2FirstSecondaryHitT\(hit,n,specDir,epsilon\)/);
});

test('S20C F3: build/upload of face normals is keyed on vertex, index, corner normals and offsets',()=>{
 assert.match(host,/std::vector<Surface> material_payload_exact_/);
 assert.match(host,/StreamBinding normal_payload_binding_/);
 const h=within(host,'uint64_t normalsContentHash=kHashOffset;','// S19E: identify only standalone');
 for(const s of ['m.positions_xyz','m.indices','xyzNormals.data()','meshOffsets.data()'])assert(h.includes(s));
 assert.match(host,/same_records\(material_payload_exact_,typed\)/);
 assert.match(host,/surfaces_->GetDesc\(\).Width!=surfaceBytes/);
 const normals=within(host,'if(!normals_||normals_->GetDesc().Width!=normalBytes||!normal_payload_binding_.matches(derivedStreamGeneration,normalBytes)){' ,'ComPtr<ID3D12GraphicsCommandList4> list;');
 assert.match(normals,/for\(uint32_t j=0;j<mesh.index_count;j\+=3u\)/);
 assert.match(normals,/normal_payload_binding_=\{derivedStreamGeneration,normalBytes\}/);
});

test('S20C F4: 3840x2160 internal and present are no longer rejected by source extent guard',()=>{
 assert.match(host,/uint64_t\(width\)\*height>8'847'360u/);
 assert.match(host,/uint64_t\(presentW\)\*presentH>8'847'360u/);
 assert(3840*2160<=8847360);
});

test('S20C F5: new QA upscale never bilinearly blends across InstanceIDs or in sRGB',()=>{
 const branch=within(compose,'if(DebugView==0u || DebugView==157u || DebugView==158u || DebugView==159u || DebugView==163u || (DebugView>=105u && DebugView<=152u)){','float4 a=lerp(sampleComposed');
 assert.match(branch,/CanonicalInstance.Load\(int3\(q,0\)\)!=centerId/);
 assert.match(branch,/abs\(z-centerZ\)>max\(0\.5f,0\.005f\*centerZ\)/);
 assert.match(branch,/dot\(centerN,n\)<0\.65f/);
 assert.match(branch,/rgb\+=weights\[i\]\*rwReconstructionLinear\(q\)/);
 assert.match(branch,/float4\(encode\(weightSum>1\.0e-7f/);
 assert(!branch.includes('sampleComposed('));
});

test('S20C F6: native exposure after convergence dispatches compositor but does not increment SPP',()=>{
 assert.match(host,/const bool displayOnlyExposure=diagnosticView==0u \|\|[\s\S]*?diagnosticView>=105u && diagnosticView<=152u/);
 assert.match(host,/if\(displayOnlyExposure\)add\(&beauty\.environment,sizeof\(float\)\*5u\)/);
 const converged=within(host,'if(!finalReference && rt3c2b_enabled_ && !rw_rt_interactive::bypasses_target_spp(requestedProfile) &&','view.constants[3]=float(samples_)');
 assert.match(converged,/last_compose_exposure_!=beauty.exposure/);
 assert.match(converged,/record_compose\(stable.Get\(\),draw,beauty,view,diagnosticView\)/);
 assert(!converged.includes('DispatchRays'));
 assert(!converged.includes('++samples_'));
 assert.match(host,/D3D12_RESOURCE_BARRIER composeBarrier\{\}/);
});

test('S20C: unchanged public Beauty V11, no host editor denoiser ownership',()=>{
 const abi=load('engine/rw_kernel_gpu/backends/d3d12_raster/rw_raster_backend_abi.h');
 assert(!/CanonicalGeometry|rwReconstructionLinear|diffHitT=pathHitT/.test(abi));
 assert(!/rwReconstructionLinear|REBLUR_BackEnd/.test(load('ui/modules/rw-rt-quality/policy.js')));
});
