import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {RT_DENOISE_VIEWS,RT_DENOISE_ACTIVE_GROUPS,validDenoiseView} from '../ui/modules/rw-rt-quality/policy.js';
const read=path=>readFileSync(new URL('../'+path,import.meta.url),'utf8');
const base='engine/rw_kernel_gpu/backends/rt_beauty/';
const ray=read(base+'rt3c2_pathtrace.hlsl');
const studio=read(base+'rt6_studio_area.hlsli');
const native=read(base+'rt3c2b_native_compose.hlsl');
const compose=read(base+'rt3c2b_compose.hlsl');
test('S20E-2C Studio probe copies actual NEE source selection and rectangle coordinates',()=>{
 for(const salt of ['0x4ef0a9bdu','0x2b992ddfu','0x437a11e5u'])
  assert.equal(studio.split(salt).length,3,`Production and diagnostic must share ${salt}`);
 assert.match(studio,/bool rwRt6SampleActualStudioNeeTarget/);
 assert.match(studio,/const float3 position=centerHalf\.xyz\+/);
 assert.match(ray,/rwRt6SampleActualStudioNeeTarget\(hit,n,seed,shadowDir,distanceToLight\)/);
 assert.match(ray,/shadowTMax=distanceToLight-2\.0f\*epsilon/);
 assert.match(ray,/diagnostic==68u && rwRt6OriginStudio\(\)/);
 assert.match(ray,/if\(depth>=rwRt6MaxDepth\(\)\)\{payload\.color=0\.0f;return;\}/);
});
test('S20E-2C HDRI probe copies exact alias sample and infinite visibility segment',()=>{
 for(const salt of ['0x51ed270bu','0xc1b2d9abu','0xf8312623u','0x478d5c79u'])
  assert.equal(ray.split(salt).length,7,`HDRI sampler additionally shared by QA128 and TEST-only matched replay: ${salt}`);
 assert.match(ray,/diagnostic==69u && rwRt6OriginEnv\(\)/);
 assert.match(ray,/shadowTMax=1\.0e9f/);
});
test('S20E-2C probe returns nearest opaque blocker distance over the exact ray epsilon',()=>{
 assert.match(ray,/RW_RT6_MATCHED_SHADOW_PROBE = 0x10000000u/);
 assert.match(ray,/probe\.color=float3\(0\.0f,asfloat\(originInstance\),epsilon\)/);
 assert.match(ray,/min\(RayTCurrent\(\)\/epsilon,65504\.0f\)/);
 assert.match(ray,/if\(probe\.x<1\.5f\)return close\?float3\(1\.0f,0\.0f,0\.0f\):float3\(1\.0f,0\.0f,1\.0f\)/);
 assert.match(ray,/const bool close=probe\.y<=4\.0f/);
 assert.match(ray,/if\(\(diagnostic==68u \|\| diagnostic==69u\) && depth==1u\)/);
});
test('S20E-2C diagnostic RGB bypasses BSDF multiplication, material factors, and tone curve',()=>{
 assert.match(ray,/if\(categoricalMap && depth==0u\)matchedColor=max\(0\.0f,indirect\.color\)/);
 assert.match(ray,/if\(categoricalMap\)\{direct=matchedColor;diffuse=matchedColor;specular=0\.0f;\}/);
 assert.match(ray,/float3 demodDiffuse=categoricalMap\?max\(0\.0f,diffuse\)/);
 assert.match(compose,/if\(DebugView==119u \|\| DebugView==120u \|\| DebugView==124u\)\s*return saturate\(rwMeanSignal\(p,false\)\)/);
 assert.match(native,/return \(DebugView==119u \|\| DebugView==120u \|\| DebugView==124u \|\|[\s\S]*?DebugView==128u\)\?saturate\(linear\):tone\(linear\)/);
 assert.match(read(base+'rt1b_shared_device.h'),/diagnosticView>=108u && diagnosticView<=124u/);
});
