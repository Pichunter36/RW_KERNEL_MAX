import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {RT_DENOISE_VIEWS,RT_DENOISE_ACTIVE_GROUPS,validDenoiseView} from '../ui/modules/rw-rt-quality/policy.js';
const load=p=>readFileSync(new URL('../'+p,import.meta.url),'utf8');
const host=load('engine/rw_kernel_gpu/backends/rt_beauty/rt1b_shared_device.h');
const ray=load('engine/rw_kernel_gpu/backends/rt_beauty/rt3c2_pathtrace.hlsl');
const composite=load('engine/rw_kernel_gpu/backends/rt_beauty/rt3c2b_compose.hlsl');
const contract=load('engine/rw_kernel_gpu/backends/rt_beauty/rw_rt_reconstruction_contract.h');

const adapter=load('engine/rw_kernel_gpu/backends/rt_beauty/rt3c2b_vendor_pack.hlsl');
test('S20B: canonical physical sidecar UAV/SRV layout is typed, owner is RW_KERNEL_GPU',()=>{
 for(const [name,register] of [['CanonicalShading',12],['CanonicalGeometry',13],['CanonicalInstance',14],['CanonicalHitT',15]]){
  assert.match(ray,new RegExp('RW_RT6_'+name+'\\s*:\\s*register\\(u'+register+'\\)'));
  assert.match(composite,new RegExp('\\b'+name+'\\s*:\\s*register\\(t'+(register+1)+'\\)'));
 }
 assert.match(ray,/RW_RT6_CanonicalInstance\[p\]=0xffffffffu/);
 assert.match(ray,/RW_RT6_CanonicalInstance\[pixel\]=InstanceID\(\)/);
 assert.match(ray,/RW_RT6_CanonicalGeometry\[pixel\]=float4\(geomN,max\(0\.0f,viewZ\)\)/);
 assert.match(ray,/RW_RT6_CanonicalHitT\[pixel\]=float2\(diffHitT,rrMirrorHitT>0\.0f\?rrMirrorHitT:specHitT\)/);
 assert.match(host,/rt6_canonical_\[i\]=create/);
 assert.match(host,/hd\.NumDescriptors=rt3c2b_enabled_\?rw_rt_material_maps::heap_count/);
 assert.match(host,/r\.NumDescriptors=rt3c2b_enabled_\?24u/);
 assert.match(host,/ranges\[1\]\.BaseShaderRegister=6u/);
 assert.match(host,/r\.NumDescriptors=rt3c2b_enabled_\?24u/);
 assert.match(host,/ranges\[1\]\.NumDescriptors=25/);
 assert.match(host,/d\.NumDescriptors=26;d\.Flags/);
 assert.match(host,/DXGI_FORMAT_R32_UINT/);
 assert.match(host,/DXGI_FORMAT_R32G32_FLOAT/);
 assert.match(host,/barrier\.UAV\.pResource=canonical\.Get\(\)/);
 assert.match(host,/ID3D12Resource\* inputs\[25\]/);
 assert.match(host,/ID3D12Resource\* textures\[25\]/);
 assert.doesNotMatch(load('engine/rw_kernel_gpu/backends/d3d12_raster/rw_raster_backend_abi.h'),/CanonicalShading|CanonicalInstance/);
});

test('S20B: independent native reconstruction reads canonical guides and instance IDs, never NRD unpack',()=>{
 const a=composite.indexOf('float3 rwReconstructMean(int2 p,bool specular){');
 const b=composite.indexOf('// One low-resolution composite sample.',a);
 assert(a>=0&&b>a);
 const fn=composite.slice(a,b);
 for(const v of ['CanonicalShading.Load','CanonicalGeometry.Load','CanonicalInstance.Load','centerId','midpoint','centerFace','centerRoughness'])assert(fn.includes(v),v);
 assert.doesNotMatch(fn,/NRD_FrontEnd_|RELAX_|REBLUR_/);
 assert.match(fn,/CanonicalInstance\.Load\(int3\(q,0\)\)!=centerId/);
 assert.match(fn,/CanonicalInstance\.Load\(int3\(midpoint,0\)\)!=centerId/);
 assert.match(fn,/dot\(centerFace,normalize\(geometry\.xyz\)\)<0\.65f/);
 assert.match(host,/if\(!finalReference && !rr1dActive && rw_rt_reconstruction::external\(rtBackend\)\)/);
});

test('S20B: REBLUR transport remains distinct from RELAX while RAW bypasses both',()=>{
 const bridge=load('engine/rw_kernel_gpu/backends/rt_beauty/rt3c2b_nrd_bridge.cpp');
 for(const name of ['REBLUR_DIFFUSE_SPECULAR','RELAX_DIFFUSE_SPECULAR','hitDistanceParameters'])assert(bridge.includes(name));
 assert.match(adapter,/REBLUR_FrontEnd_GetNormHitDist/);
 assert.match(adapter,/REBLUR_FrontEnd_PackRadianceAndNormHitDist/);
 assert.match(composite,/REBLUR_BackEnd_UnpackRadianceAndNormHitDist/);
 assert.match(host,/if\(!pending_native_only_\)nrd_temporal_\.commit/);
 assert.match(host,/nrd_temporal_\.invalidate\(\);\s*pending_fenced_history_=false/);
});
