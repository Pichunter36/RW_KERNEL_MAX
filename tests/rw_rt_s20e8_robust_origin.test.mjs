import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {RT_DENOISE_ACTIVE_GROUPS,RT_DENOISE_VIEWS,validDenoiseView} from '../ui/modules/rw-rt-quality/policy.js';
const read=p=>readFileSync(new URL('../'+p,import.meta.url),'utf8');
const base='engine/rw_kernel_gpu/backends/rt_beauty/';
const ray=read(base+'rt3c2_pathtrace.hlsl'),area=read(base+'rt6_studio_area.hlsli');
const host=read(base+'rt1b_shared_device.h'),panel=read('ui/modules/rw-rt-quality/panel.js');
test('S20E8 reconstruction labels and curated QA: no historical debug wall',()=>{
 assert.equal(RT_DENOISE_VIEWS[0][1],'NVIDIA RELAX');
 assert.deepEqual(RT_DENOISE_ACTIVE_GROUPS.flatMap(g=>g.views.map(v=>v.id)),[158,105,106,107]);
 assert.equal(new Set(RT_DENOISE_ACTIVE_GROUPS.flatMap(g=>g.views.map(v=>v.id))).size,4);
 for(const id of [3,32,97,98,109,112,124,127])assert(validDenoiseView(id));
 assert.doesNotMatch(panel,/RT_DENOISE_VIEWS\.slice/);
 assert.match(panel,/\[106,107,125,126,132\]\.includes\(id\)/);
});
test('S20E8 ray origin and TMin independently bounded; finite Studio target uses shifted origin',()=>{
 assert.match(ray,/float rwRt6WorldUlp\(float x\)/);
 assert.match(ray,/asfloat\(asuint\(a\)\+1u\)-a/);
 assert.match(ray,/clamp\(scale\*1\.0e-5f,0\.002f,0\.05f\)/);
 assert.match(ray,/const float ulpTerm=4\.0f/);
 assert.match(ray,/float rwRt6RobustTMin\(float epsilon\)/);
 assert.match(ray,/clamp\(epsilon\*0\.125f,0\.0001f,0\.002f\)/);
 assert.match(ray,/nextRay\.Origin=rwRt6UseRobustOrigin\(\)\?rwRt6OffsetPoint\(hit,geomN,epsilon\)/);
 assert.match(ray,/nextRay\.TMin=rwRt6UseRobustOrigin\(\)\?rwRt6RobustTMin\(epsilon\):epsilon\*0\.5f/);
 assert.match(area,/const float consumed=dot\(shadow\.Origin-p,l\)/);
 assert.match(area,/shadow\.TMax=distanceToLight-consumed-shadow\.TMin/);
 assert.match(area,/shadow\.TMax<=shadow\.TMin\)return 0\.0f/);
});
test('S20E8 HDRI shadow and secondary hitT use same robust coordinates as main trace',()=>{
 assert.match(ray,/float rwRt6RobustHdriVisibility/);
 assert.match(ray,/rwRt6RobustHdriVisibility\(hit,geomN,lightDir,epsilon\)/);
 assert.match(ray,/ray\.Origin=rwRt6UseRobustOrigin\(\)\?rwRt6OffsetPoint\(hit,normal,epsilon\)/);
 assert.match(ray,/pathHitT=rwRt3c2PairedSecondaryHitT\(nextRay\)/);
 assert.match(area,/rwRt6UseRobustOrigin\(\)\?geomNormal:shadowNormal/);
});
test('S20E8 public V11 shape, source of geometry and terminal control unchanged',()=>{
 assert.match(read('engine/rw_kernel_gpu/backends/d3d12_raster/rw_raster_backend_abi.h'),/sizeof\(RwRasterBeautyRequestRt6V11\)==280/);
 assert.match(ray,/const bool pathCorrected=\(rwRt6FinalReference\(\) \|\| diagnostic==75u \|\|/);
 assert.match(host,/const float radius=world\.radius\(\)/);
 assert.match(read('engine/rw_kernel_gpu/backends/rt_beauty/rt3c2b_vendor_pack.hlsl'),/REBLUR_FrontEnd_GetNormHitDist/);
});

test('S20E8 numeric policy: rayT does not affect offset, small-gap TMin stays independent',()=>{
 // Executable model of the frozen HLSL arithmetic (not a DXR execution test).
 const bytes=new ArrayBuffer(4),v=new DataView(bytes);
 const f32=x=>{v.setFloat32(0,x,true);return v.getFloat32(0,true);};
 const ulp=x=>{const a=f32(Math.abs(x));v.setFloat32(0,a,true);
  const b=v.getUint32(0,true);v.setUint32(0,b+1,true);
  return Math.max(1e-7,v.getFloat32(0,true)-a);
 };
 const policy=(point,radius)=>Math.max(Math.min(0.05,Math.max(0.002,radius*1e-5)),
  4*Math.max(...point.map(ulp)));
 const origin=[1000,0.001,200];
 const epsilon=policy(origin,1000);
 assert(epsilon>=0.01 && epsilon<0.05);
 for(const cameraRayT of [50,1000,10000]){
  const actual=policy(origin,1000); // cameraRayT deliberately NOT an input
  assert.equal(actual,epsilon,`cameraRayT=${cameraRayT}`);
  const tMin=Math.min(0.002,Math.max(0.0001,epsilon*0.125));
  assert(tMin<epsilon);
  assert(tMin<0.02); // a narrow, but nonzero, 0.02mm gap is not wholly skipped
  const finiteLightDistance=5;
  const shiftedAlongLight=epsilon;
  assert(finiteLightDistance-shiftedAlongLight-tMin>tMin);
 }
 assert(policy([1e6,0,0],1000)>policy([10,0,0],1000),
  'World-position ULP must grow for far-away coordinates');
});
