import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {RT_DENOISE_VIEWS,RT_DENOISE_ACTIVE_GROUPS,validDenoiseView} from '../ui/modules/rw-rt-quality/policy.js';
const read = p => readFileSync(new URL('../'+p,import.meta.url),'utf8');
const root='engine/rw_kernel_gpu/backends/rt_beauty/';
const ray=read(root+'rt3c2_pathtrace.hlsl');
const host=read(root+'rt1b_shared_device.h');
const native=read(root+'rt3c2b_native_compose.hlsl');
const contract=read(root+'rw_rt_reconstruction_contract.h');

test('S20E-2A QA114 disables only secondary NEE visibility, QA112 remains all depths',()=>{
 assert.match(ray,/noVisibility=\(diagnostic==61u\)\|\|\(diagnostic==63u&&depth>0u\)/);
 assert.match(ray,/noVisibility\?1\.0f:/);
 assert.match(ray,/shadowOriginNormal,noVisibility,geomN,geometryNeeGate,\s*cardTotal/);
 const conditional=ray.slice(ray.indexOf('const bool noVisibility='),ray.indexOf('uint seed=',ray.indexOf('const bool noVisibility=')));
 assert(!conditional.includes('depth==0u && diagnostic==63u'));
});
test('S20E-2A QA115 changes ray origins at all hit depths, QA113 only first hit',()=>{
 assert.match(ray,/geometricBias=\(diagnostic==62u&&depth==0u\)\|\|\(diagnostic==64u\)/);
 assert.match(ray,/shadowOriginNormal=\(mappedNormal\|\|geometricBias\)\?geomN:n/);
 assert.match(ray,/hit\+shadowOriginNormal\*epsilon/);
 assert.match(ray,/pathHitT=rwRt3c2PairedSecondaryHitT\(nextRay\)/);
 assert.match(read(root+'rt6_studio_area.hlsli'),/shadowNormal,bool noVisibility/);
});
test('S20E-2A new diagnostics preserve historical FINAL and S20E first seven QA controls',()=>{
 assert.deepEqual(RT_DENOISE_VIEWS.slice(0,114).map(([id])=>id),Array.from({length:114},(_,i)=>i));
 assert.match(read('engine/rw_kernel_gpu/backends/d3d12_raster/rw_raster_backend_abi.h'),/sizeof\(RwRasterBeautyRequestRt6V11\)==280/);
 assert.match(read(root+'rt3c2b_compose.hlsl'),/DebugView>=110u && DebugView<=123u/);
 assert.match(read(root+'rt3c2b_compose.hlsl'),/DebugView==119u \|\| DebugView==120u \|\| DebugView==124u/);
 assert.match(ray,/const bool geometricBias=\(diagnostic==62u&&depth==0u\)\|\|\(diagnostic==64u\)/);
});
