import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {RT_DENOISE_VIEWS,RT_DENOISE_ACTIVE_GROUPS,validDenoiseView} from '../ui/modules/rw-rt-quality/policy.js';
const read=p=>readFileSync(new URL('../'+p,import.meta.url),'utf8');
const base='engine/rw_kernel_gpu/backends/rt_beauty/';
const ray=read(base+'rt3c2_pathtrace.hlsl');
const studio=read(base+'rt6_studio_area.hlsli');
const contract=read(base+'rw_rt_reconstruction_contract.h');
const compose=read(base+'rt3c2b_compose.hlsl');
const native=read(base+'rt3c2b_native_compose.hlsl');
const host=read(base+'rt1b_shared_device.h');
test('S20E-2E-A: BSDF A/B rejects geometrically forbidden sampled directions without resampling or PDF changes',()=>{
 assert.match(ray,/geometryBsdfGate=mappedNormal\|\|\(diagnostic==70u \|\| diagnostic==72u\)/);
 assert.match(ray,/geometryBsdfValid=!geometryBsdfGate \|\| dot\(geomN,l\)>1\.0e-5f/);
 assert.match(ray,/if\(rwLightBsdfSupported\(pdf,nl,geometryBsdfValid\)&&survives\)/);
 assert.match(ray,/float3 energy=incoming\*\(nl\/pdf\)/);
 assert.match(ray,/float3 l=lobe==2\?rwOpaqueCoatDirection\(n,v,coatParams,u\)/);
 const lobes=read('engine/rw_kernel_gpu/backends/shared/rw_opaque_lobes.hlsli');
 assert.match(lobes,/if\(!rwOpaqueCoatSupported\(dot\(n,v\),dot\(n,l\),dot\(cn,v\),dot\(cn,l\)\)\)return float3\(0,0,0\)/);
 assert.match(ray,/const int lobe=rwOpaqueSelectLobe\(choice,specProbability,coatProbability,false\);/);
 assert.match(read("engine/rw_kernel_gpu/backends/shared/rw_opaque_lobes.hlsli"),/if\(rwOpaquePickCoat\(choice,pCoat\)\)return 2;/);
 assert.match(ray,/const bool geometryBsdfGate=mappedNormal\|\|\(diagnostic==70u \|\| diagnostic==72u\)/);
 assert.doesNotMatch(ray,/while\s*\(\s*!geometryBsdfValid/);
});
test('S20E-2E-A: NEE geometry side is guarded separately for HDRI and Studio, with identical light sampling',()=>{
 assert.match(ray,/geometryNeeGate=mappedNormal\|\|\(diagnostic==71u \|\| diagnostic==72u\)/);
 assert.match(ray,/geometryNeeValid=!geometryNeeGate \|\| dot\(geomN,lightDir\)>1\.0e-5f/);
 assert.match(ray,/float visibility=!geometryNeeValid\?0\.0f:/);
 assert.match(ray,/shadowOriginNormal,noVisibility,geomN,geometryNeeGate/);
 assert.match(studio,/float3 shadowNormal,bool noVisibility,float3 geomNormal,bool geometrySideGate/);
 assert.match(studio,/if\(geometrySideGate && dot\(geomNormal,l\)<=1\.0e-5f\)return/);
 for(const salt of ['0x4ef0a9bdu','0x2b992ddfu','0x437a11e5u'])
  assert(studio.includes(salt));
});
test('S20E-2E-A: QA124 counts exact first-secondary invalid directions with no radiometric factors',()=>{
 assert.match(ray,/const bool hemisphereEventMap=\(diagnostic==73u\)/);
 assert.match(ray,/if\(hemisphereEventMap && depth==1u\)/);
 assert.match(ray,/const bool badBsdf=pdf>1\.0e-9f && dot\(n,l\)>1\.0e-5f &&/);
 assert.match(ray,/dot\(geomN,l\)<=1\.0e-5f/);
 assert.match(ray,/rwRt6SampleActualStudioNeeTarget\(hit,n,seed,lightDir,distanceToLight\)/);
 assert.match(ray,/payload\.color=float3\(badBsdf\?1\.0f:0\.0f,badNee\?1\.0f:0\.0f,1\.0f\)/);
 assert.match(ray,/const bool categoricalMap=matchedMap \|\| hemisphereEventMap/);
 assert.match(ray,/if\(categoricalMap && depth==0u\)matchedColor=max\(0\.0f,indirect\.color\)/);
 assert.match(ray,/demodDiffuse=categoricalMap\?max\(0\.0f,diffuse\)/);
 for(const shader of [compose,native])
  assert.match(shader,/DebugView==119u \|\| DebugView==120u \|\| DebugView==124u/);
 assert.match(compose,/return saturate\(rwMeanSignal\(p,false\)\)/);
 assert.match(native,/return saturate\(signal\(p,false\)\)/);
});
test('S20E-2E-A: legacy FINAL physical predicates and vendor adapter ABI remain fixed',()=>{
 assert.match(ray,/geometryBsdfGate=mappedNormal\|\|\(diagnostic==70u \|\| diagnostic==72u\)/);
 assert.match(ray,/geometryNeeGate=mappedNormal\|\|\(diagnostic==71u \|\| diagnostic==72u\)/);
 assert.match(ray,/const bool terminalNee=\(diagnostic==65u \|\| diagnostic==66u\)/);
 assert.match(ray,/const bool geometricBias=\(diagnostic==62u&&depth==0u\)\|\|\(diagnostic==64u\)/);
 assert.match(read(base+'rt3c2b_vendor_pack.hlsl'),/REBLUR_FrontEnd_GetNormHitDist/);
 assert.match(read(base+'rw_rt_reconstruction_contract.h'),/constexpr Backend from_view\(uint32_t view\)/);
 assert.match(read(base+'rw_rt_reconstruction_contract.h'),/view==kRawFp32View\?Backend::RawFp32/);
 assert.match(read('ui/modules/rw-rt-quality/policy.js'),/\[0,'NVIDIA RELAX'\]/);
});
