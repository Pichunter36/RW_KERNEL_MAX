import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
const read=p=>readFileSync(new URL('../'+p,import.meta.url),'utf8');
const adapter=read('engine/rw_kernel_gpu/backends/rt_beauty/rt3c2b_vendor_pack.hlsl');
test('S19B radial segments authored for cylinder and frustum via canonical registry',()=>{
 const defs=JSON.parse(read('engine/rw_kernel/src/primitive_definitions.json'));
 for(const operationId of ['rw.operation.primitive.cylinder','rw.operation.primitive.frustum']){
  const def=defs.definitions.find(o=>o.operationId===operationId);
  assert.ok(def);assert.deepEqual(def.fields.find(f=>f.id==='segments'),
   {id:'segments',label:'Radial Segments',initial:48,min:3,max:256,valueType:'integer'});
 }
 const operations=read('engine/rw_kernel/src/primitive_operations.rs');
 assert.match(operations,/PRIMITIVE_RADIAL_SEGMENTS_RANGE/);
 assert.match(operations,/segments:radial/);
 const builders=read('engine/rw_kernel/src/geometry_builders.rs');
 assert.match(builders,/cylinder_with_radial_segments/);
 assert.match(builders,/mesh_with_radial_segments/);
});
test('S19B geometric normal guide is diagnostic-only and FP32 normal buffer matches SRV/UAV formats',()=>{
 const rt=read('engine/rw_kernel_gpu/backends/rt_beauty/rt1b_shared_device.h');
 assert.match(rt,/normals\[start\+j\]\.xyz\[3\]=nx/);
 assert.match(rt,/normals\[start\+j\+1u\]\.xyz\[3\]=ny/);
 assert.match(rt,/normals\[start\+j\+2u\]\.xyz\[3\]=nz/);
 // The S19C format probe replaces the fixed R10 resource with a QA-selected typed resource.
 assert.match(rt,/normal_guide_format_,DXGI_FORMAT_R32G32B32A32_FLOAT/);
 const shader=read('engine/rw_kernel_gpu/backends/rt_beauty/rt3c2_pathtrace.hlsl');
 assert.match(shader,/const float3 nrdGuide=\(rt6Qa==40u\)\?geomN:/);
 assert.match(shader,/RW_RT6_SampleGuide\[pixel\]=float4\(nrdGuide,guideRoughness\)/);
 assert.match(adapter,/NRD_FrontEnd_PackNormalAndRoughness\(guide.xyz/);
 assert.match(shader,/RW_RT6_ReferenceNormal\[pixel\]=float4\(n,roughness\)/);
 const compose=read('engine/rw_kernel_gpu/backends/rt_beauty/rt3c2b_compose.hlsl');
 for(const n of [56,57])assert.match(compose,new RegExp('DebugView=='+n+'u'));
 assert.match(compose,/DebugView==58u/);
 assert.match(compose,/DebugView>=59u && DebugView<=61u/);
 assert.match(compose,/float3\(errX,errY,max\(errX,errY\)\)\*256\.0f/);
 assert.match(compose,/if\(DebugView==51u\)/);
});

test('S19B editable radial segments update canonical graph and reject invalid values',async()=>{
 const {defaultPrimitiveGraph,applyPreviewCommand,PREVIEW_OPERATIONS}=await import('../ui/construction_model.js');
 for(const op of ['rw.operation.primitive.cylinder','rw.operation.primitive.frustum']){
  const old=defaultPrimitiveGraph(op);
  assert.equal(old.nodes.find(n=>n.id==='primitive').parameters.segments,48);
  assert.ok(old.interfaceParameters.some(p=>p.owner?.parameterId==='segments'));
  let g=applyPreviewCommand(old,'construction.set_parameter',{nodeId:'primitive',parameter:'segments',value:128},PREVIEW_OPERATIONS);
  assert.equal(g.nodes.find(n=>n.id==='primitive').parameters.segments,128);
  assert.equal(g.interfaceParameters.find(p=>p.owner?.parameterId==='segments').defaultValue,128);
  for(const bad of [2,257,3.5])assert.throws(()=>applyPreviewCommand(g,'construction.set_parameter',
   {nodeId:'primitive',parameter:'segments',value:bad},PREVIEW_OPERATIONS),/PARAMETER_OUT_OF_RANGE/);
  // Historical graph: old primitive lacks the field and its owner. It should
  // remain editable without forcibly migrating or re-tessellating on load.
  const legacy=structuredClone(old);delete legacy.nodes.find(n=>n.id==='primitive').parameters.segments;
  legacy.interfaceParameters=legacy.interfaceParameters.filter(p=>p.owner?.parameterId!=='segments');
  g=applyPreviewCommand(legacy,'construction.set_parameter',
   {nodeId:'primitive',parameter:'segments',value:64},PREVIEW_OPERATIONS);
  assert.equal(g.nodes.find(n=>n.id==='primitive').parameters.segments,64);
 }
});
