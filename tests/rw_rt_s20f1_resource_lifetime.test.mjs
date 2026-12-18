import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {makeS20F1SourceQA} from '../scripts/s20f1_source_qa.mjs';
import {validateLifetime} from '../scripts/s20f1_validate_lifetime.mjs';
const root = new URL('../',import.meta.url);
const load=n=>readFileSync(new URL(n,root),'utf8');
const paths={lifetime:'engine/rw_kernel_gpu/backends/d3d12_raster/rw_s20f1_lifetime_graph.h',
 reporter:'engine/rw_kernel_gpu/backends/d3d12_raster/rw_s20f0b_memory_telemetry.h',
 raster:'engine/rw_kernel_gpu/backends/d3d12_raster/raster_d3d12.cpp',
 rt:'engine/rw_kernel_gpu/backends/rt_beauty/rt1b_shared_device.h'};
const source=Object.fromEntries(Object.entries(paths).map(([k,v])=>[k,load(v)]));
const fixture=()=>({contract:'RW_GPU_S20F1_LIFETIME_GRAPH_0.1',status:'MEASURED',
 gpuRuntimeMeasured:true,resourceLifetimeMeasured:false,actualShaderAccessMeasured:false,aliasingApproved:false,
 scope:'RW_KERNEL_GPU_ONLY_NO_EDITOR_DIAGNOSTIC_UI',samples:[{
 frameSequence:5,completedFence:7,renderWidth:100,renderHeight:100,internalWidth:75,internalHeight:75,
 renderScalePercent:75,rayTraced:true,renderProfile:'PROGRESSIVE_RT',reconstructionBackend:'NVIDIA_RELAX',
 diagnosticView:0,resourceGeneration:2,recordedPassMask:31,
 recordedPasses:['RAYGEN','VENDOR_PACK','NRD_BRIDGE','COMPOSE','PRESENT_COPY'],
 localCurrentUsageBytes:1000000,trackedAllocationBytes:65536,
 resources:[{name:'rt.mean.diffuse',allocationBytes:65536,owner:'RT_SHARED_INTEGRATOR',
  allocationLifetime:'RETAINED_BY_RT_INTEGRATOR_UNTIL_RESET_OR_RESIZE',signalLifetime:'CROSS_FRAME_HISTORY',
  bindingScope:'RAYGEN_AOV_POSSIBLE_VENDOR_OR_COMPOSITOR_INPUT',accessEvidence:'SOURCE_CONSERVATIVE_BOUND_NOT_SAMPLED',
  firstBindingCandidate:'RAYGEN_UAV',lastBindingCandidate:'COMPOSE_SRV_BOUND_OR_EARLIER',
  firstWriteVerified:false,lastReadVerified:false,aliasingApproved:false}]
 }]});
test('S20F_1: GPU-only pass receipts and conservative ownership source contract',()=>{
 const q=makeS20F1SourceQA();assert.equal(q.status,'PASS');assert(q.cases.length>=14);
});
test('S20F_1: source QA catches unsafe aliasing, removal of fence or fake shader proof',()=>{
 for(const [name,changes] of [
  ['allow aliasing',{lifetime:source.lifetime.replace('return false;','return true;')}],
  ['break fence',{raster:source.raster.replace('if(use_rt1b)rt1b.on_gpu_fence_completed();','/* gone */')}],
  ['fake lifetime',{reporter:source.reporter.replace('actualShaderAccessMeasured\\":false','actualShaderAccessMeasured\\":true')}]
 ]){
  const input={...source,...changes};assert.equal(makeS20F1SourceQA(k=>input[k]).status,'FAIL',name);
 }
});
test('S20F_1: Windows JSON validator rejects forged measurements, bad pass order, unsafe reuse',()=>{
 const f=fixture();assert.equal(validateLifetime(f).status,'PASS');
 for(const [name,data] of [
  ['fake GPU',{...f,gpuRuntimeMeasured:false}],
  ['fake alias',{...f,aliasingApproved:true}],
  ['fake shader access',{...f,actualShaderAccessMeasured:true}],
  ['wrong scale',{...f,samples:[{...f.samples[0],internalWidth:50}]}],
  ['no vendor dispatch',{...f,samples:[{...f.samples[0],recordedPassMask:25,recordedPasses:['RAYGEN','COMPOSE','PRESENT_COPY']}]}],
  ['unproved reuse',{...f,samples:[{...f.samples[0],resources:[{...f.samples[0].resources[0],aliasingApproved:true}]}]}],
  ['bad fence',{...f,samples:[{...f.samples[0],completedFence:0}]}]
 ])assert.equal(validateLifetime(data).status,'FAIL',name);
});
test('S20F_1: native never claims a vendor dispatch, converged copy-only is accepted',()=>{
 const f=fixture();let s={...f.samples[0],reconstructionBackend:'RW_SPATIAL',recordedPassMask:25,
  recordedPasses:['RAYGEN','COMPOSE','PRESENT_COPY']};
 assert.equal(validateLifetime({...f,samples:[s]}).status,'PASS');
 s={...s,recordedPassMask:16,recordedPasses:['PRESENT_COPY']};
 assert.equal(validateLifetime({...f,samples:[s]}).status,'PASS');
});
