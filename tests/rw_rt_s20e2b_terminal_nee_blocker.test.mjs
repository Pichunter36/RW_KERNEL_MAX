import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {RT_DENOISE_VIEWS,RT_DENOISE_ACTIVE_GROUPS,validDenoiseView} from '../ui/modules/rw-rt-quality/policy.js';
const read=path=>readFileSync(new URL('../'+path,import.meta.url),'utf8');
const gpu='engine/rw_kernel_gpu/backends/rt_beauty/';
const ray=read(gpu+'rt3c2_pathtrace.hlsl');
const host=read(gpu+'rt1b_shared_device.h');
const contract=read(gpu+'rw_rt_reconstruction_contract.h');
const native=read(gpu+'rt3c2b_native_compose.hlsl');
const compose=read(gpu+'rt3c2b_compose.hlsl');
test('S20E-2B terminal NEE is enabled only for QA116/117, not FINAL or QA107',()=>{
 assert.match(ray,/const bool terminalNee=\(diagnostic==65u \|\| diagnostic==66u\)/);
 assert.match(ray,/const bool terminalOnly=\(diagnostic==66u\)/);
 assert.match(ray,/const bool sampleNee=!blockerMap && !categoricalMap && \(!terminalOnly \|\| depth==rwRt6MaxDepth\(\)\)/);
 assert.match(ray,/rwRt6OriginEnv\(\) &&[\s\S]*?depth<rwRt6MaxDepth\(\) \|\| terminalNee \|\| pathCorrected\)/);
 assert.match(ray,/rwRt6OriginStudio\(\) &&[\s\S]*?depth<rwRt6MaxDepth\(\) \|\| terminalNee \|\| pathCorrected\)/);
 assert.match(ray,/bsdfCompetitor=depth<rwRt6MaxDepth\(\) && rwLightBsdfSupported/);
 assert.match(ray,/float mis=bsdfCompetitor\?rwRt2PowerWeight\(pdfLight,pdfBsdf\):1\.0f/);
 assert.match(ray,/if\(depth<rwRt6MaxDepth\(\)\)\{\s*float specProbability/); // NO extra BSDF bounce
 assert.match(read('engine/rw_kernel_gpu/backends/d3d12_raster/raster_d3d12.cpp'),/rt1b\.initialize\(device\.Get\(\),rt_dxil\.data\(\),rt_dxil\.size\(\),5u,true,true,true/);
 assert.match(ray,/const uint qa=rwRt3bQaView\(\);[\s\S]*?payload\.color=\(qa==66u\|\|qa==67u\|\|qa==68u\|\|qa==69u\|\|qa==73u\|\|[\s\S]*?pathEventMap\|\|!rwRt6KeepRadianceDepth\(qa,missDepth\)\)\?0\.0f/);
});
test('S20E-2B first secondary blocker probe distinguishes self, other and clear',()=>{
 assert.match(ray,/RW_RT6_BLOCKER_PROBE = 0x20000000u/);
 assert.match(ray,/probe\.color=float3\(0\.0f,asfloat\(originInstance\),0\.0f\)/);
 assert.match(ray,/TraceRay\(Scene,RAY_FLAG_FORCE_OPAQUE,0xff,0,1,0,ray,probe\)/);
 assert.match(ray,/if\(\(payload\.rayDepth & RW_RT6_BLOCKER_PROBE\)!=0u\)\{\s*payload\.color=float3\(0\.0f,0\.0f,1\.0f\)/);
 assert.match(ray,/const uint originInstance=asuint\(payload\.color\.y\)/);
 assert.match(ray,/payload\.color=InstanceID\(\)==originInstance\?/);
 assert.match(ray,/if\(diagnostic==67u && depth==1u\)/);
 assert.match(ray,/maxT=distance-2\.0f\*epsilon/); // finite Studio segment
 assert.match(ray,/maxT=1\.0e9f/); // HDRI
 assert.match(ray,/if\(blockerMap && \(indirect\.rayDepth&RW_RT2_MISS_FLAG\)!=0u\)\s*incoming=0\.0f/);
 // Categorical visualization never changes the real primary/secondary NEE predicates.
 assert.match(ray,/const bool sampleNee=!blockerMap/);
});
test('S20E-2B history, raw FP32 progressive means, sky and portable mode remain enabled',()=>{
 assert.match(ray,/skyQa>=54u&&skyQa<=82u/);
 assert.match(ray,/rt6QaHit>=54u && rt6QaHit<=82u/);
 assert.match(ray,/rt6Qa>=54u && rt6Qa<=85u/);
 assert.match(native,/PhysicalMeanHDR/);
 assert.match(compose,/PhysicalMeanHDR/);
 assert.match(read('ui/modules/rw-rt-quality/panel.js'),/RT_DENOISE_ACTIVE_GROUPS/); // QA125..132 remain V11-only
});
