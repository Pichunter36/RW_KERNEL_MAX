import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {RT_DENOISE_ACTIVE_GROUPS,RT_DENOISE_VIEWS,validDenoiseView} from '../ui/modules/rw-rt-quality/policy.js';
const file=p=>readFileSync(new URL('../'+p,import.meta.url),'utf8');
const base='engine/rw_kernel_gpu/backends/rt_beauty/';
const ray=file(base+'rt3c2_pathtrace.hlsl');
const vendor=file(base+'rt3c2b_vendor_pack.hlsl');
const host=file(base+'rt1b_shared_device.h');
const compose=file(base+'rt3c2b_compose.hlsl');
const native=file(base+'rt3c2b_native_compose.hlsl');
const contract=file(base+'rw_rt_reconstruction_contract.h');
const studio=file(base+'rt6_studio_area.hlsli');

test('S20E-1: six compact contiguous QA controls; historical registry and public V11 preserved',()=>{
 assert.equal(RT_DENOISE_VIEWS.length,164);
 assert.deepEqual(RT_DENOISE_VIEWS.slice(108,114).map(([id])=>id),[108,109,110,111,112,113]);
 assert.deepEqual(RT_DENOISE_VIEWS.slice(0,105).map(([id])=>id),Array.from({length:105},(_,i)=>i));
 for(const id of [108,109,110,111,112,113]) assert(validDenoiseView(id));
 assert.equal(validDenoiseView(133),true);
 assert.deepEqual(RT_DENOISE_ACTIVE_GROUPS.flatMap(g=>g.views.map(v=>v.id)).filter(v=>v>=108&&v<=113),[]);
 for(const id of [109,110,111,112,113])assert(validDenoiseView(id));
 assert.match(file('engine/rw_kernel_gpu/backends/d3d12_raster/rw_raster_backend_abi.h'),/sizeof\(RwRasterBeautyRequestRt6V11\)==280/);
});
test('S20E-1: REBLUR mean A/B reads existing persistent FP32 means through GPU SRV with barriers',()=>{
 assert.match(vendor,/if\(DiagnosticQa==0u \|\| DiagnosticQa==157u \|\| DiagnosticQa==108u \|\|\s*\(\(DiagnosticQa>=134u && DiagnosticQa<=145u\) \|\| DiagnosticQa==147u \|\| \(DiagnosticQa>=148u && DiagnosticQa<=152u\)\)\)/);
 assert.match(vendor,/d\.xyz=DiffuseMean\.Load/);
 assert.match(vendor,/s\.xyz=SpecularMean\.Load/);
 assert.match(vendor,/const float dh=REBLUR_FrontEnd_GetNormHitDist/);
 assert.match(host,/rt6_canonical_\[2\]\.Get\(\),rt6_radiance_mean_\[0\]\.Get\(\),rt6_radiance_mean_\[1\]\.Get\(\)/);
 assert.match(host,/for\(auto\* r:sources\)transition\(list,r,D3D12_RESOURCE_STATE_UNORDERED_ACCESS/);
 assert.match(host,/ranges\[1\]\.NumDescriptors=8/);
 assert.match(host,/hd\.NumDescriptors=11/);
 assert.match(host,/rw_rt_reconstruction::is_reblur\(qa\)/);
});
test('S20E-1: QA108 invalidates vendor history on new progressive-mean epoch',()=>{
 const h=file(base+'rt6_mean_temporal_policy.h');
 assert.match(h,/diagnostic_view==108u/);
 assert.match(h,/return mean_aov_view\(diagnostic_view\) && spp_before_dispatch==0u/);
 assert.match(host,/rw_rt6_mean_temporal::must_restart_nrd\(diagnosticView,samples_\)/);
});
test('S20E-1: QA109 computes diffuse/spec delta BEFORE ACES in linear signal units',()=>{
 assert.match(compose,/DebugView==109u/);
 assert.match(compose,/CurrentDiffuseSample : register\(t20\)/);
 assert.match(compose,/CurrentSpecularSample : register\(t21\)/);
 assert.match(compose,/abs\(incoming-reconstructed\)\*max\(material,0\.0f\)\*4\.0f/);
 assert.match(host,/ranges\[1\]\.NumDescriptors=25/);
 assert.match(host,/ID3D12Resource\* textures\[25\]/);
 assert.match(host,/ID3D12Resource\* inputs\[25\]/);
});
test('S20E-1: QA110/111 isolate primary NEE/secondary contributions ahead of HDR accumulation',()=>{
 const i=ray.indexOf('const float3 neeDirect=direct');
 const j=ray.indexOf('if(diagnostic==59u){');
 // S127 uses the same UAV as a FINAL-only primary base-color sample.
 const k=ray.indexOf('RW_RT6_SampleDiffuse[pixel]=float4(demodDiffuse,diffHitT);');
 assert(i>0&&j>i&&k>j);
 assert.match(ray,/direct=neeDirect;diffuse=neeDiffuse;specular=neeSpecular/);
 assert.match(ray,/direct-=neeDirect;diffuse-=neeDiffuse;specular-=neeSpecular/);
 assert.match(native,/const bool filter=DebugView==106u/);
});
test('S20E-1: QA112 no-shadow and QA113 ray bias isolated to physical diagnostic',()=>{
 assert.match(ray,/const bool noVisibility=\(diagnostic==61u\)\|\|\(diagnostic==63u&&depth>0u\)/);
 assert.match(ray,/const bool geometricBias=\(diagnostic==62u&&depth==0u\)\|\|\(diagnostic==64u\)/);
 assert.match(ray,/shadowOriginNormal=\(mappedNormal\|\|geometricBias\)\?geomN:n/);
 assert.match(ray,/noVisibility\?1\.0f:/);
 assert.match(ray,/hit\+shadowOriginNormal\*epsilon/);
 assert.match(studio,/const float visibility=noVisibility\?1\.0f:rwRt6SegmentVisibility/);
 assert.doesNotMatch(ray,/RELAX_FrontEnd_|REBLUR_FrontEnd_|NRD_MaterialFactors\(/);
});
test('S20E-1: no opaque restoration of legacy FINAL/000 and physical RAW path is unfiltered',()=>{
 assert.match(host,/\(diagnosticView==133u\)\?54\.f/);
 assert.match(host,/\(diagnosticView==106u\)\?55\.f/);
 assert.match(host,/\(diagnosticView==107u\)\?56\.f/);
 assert.match(ray,/if\(rt6QaHit==0u \|\| \(rt6QaHit>=54u && rt6QaHit<=82u\) \|\| rt6QaHit==84u \|\| rt6QaHit==85u\)[\s\S]*?\}else\{[\s\S]*?rwRt3c2FirstSecondaryHitT/);
 assert.match(native,/const bool filter=DebugView==106u/);
 assert.match(host,/if\(!finalReference && !rr1dActive && rw_rt_reconstruction::external\(rtBackend\)\)/);
});
