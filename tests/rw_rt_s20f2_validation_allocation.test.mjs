import test from 'node:test';
import assert from 'node:assert/strict';
import {makeS20F2SourceQA} from '../scripts/s20f2_source_qa.mjs';
import {validateConditionalAllocation} from '../scripts/s20f2_validate_allocation.mjs';
const resource=(name,allocationBytes=65536)=>({name,allocationBytes,owner:'RT_SHARED_INTEGRATOR',
  aliasingApproved:false,firstWriteVerified:false,lastReadVerified:false,
  accessEvidence:'SOURCE_CONSERVATIVE_BOUND_NOT_SAMPLED',bindingScope:'QA_TEST',
  allocationLifetime:'RETAINED',signalLifetime:'FRAME',firstBindingCandidate:'RAYGEN_UAV',lastBindingCandidate:'COMPOSE'});
const frame=(view,includesValidation=false)=>({
 frameSequence:1,completedFence:10,renderWidth:16,renderHeight:16,internalWidth:16,internalHeight:16,
 renderScalePercent:100,rayTraced:true,renderProfile:'PROGRESSIVE_RT',
 reconstructionBackend:'NVIDIA_RELAX',diagnosticView:view,resourceGeneration:1,
 recordedPassMask:31,recordedPasses:['RAYGEN','VENDOR_PACK','NRD_BRIDGE','COMPOSE','PRESENT_COPY'],
 localCurrentUsageBytes:1048576,trackedAllocationBytes:includesValidation?131072:65536,
 resources:includesValidation?[resource('rt.hdr_mean'),resource('rt.validation')]:[resource('rt.hdr_mean')]
});
const capture=(...samples)=>({contract:'RW_GPU_S20F1_LIFETIME_GRAPH_0.1',status:'MEASURED',
 gpuRuntimeMeasured:true,resourceLifetimeMeasured:false,actualShaderAccessMeasured:false,
 aliasingApproved:false,scope:'RW_KERNEL_GPU_ONLY_NO_EDITOR_DIAGNOSTIC_UI',samples:samples.map((s,i)=>({...s,frameSequence:i+1,completedFence:10+i}))});
test('S20F_2A: GPU-only source includes typed null SRV and null barrier guards',()=>{
 const report=makeS20F2SourceQA();assert.equal(report.status,'PASS',JSON.stringify(report.cases));
});
test('S20F_2A: ordinary production QA excludes validation allocation',()=>{
 for(const view of [159,105,106,107]){
  const report=validateConditionalAllocation(capture(frame(view)));
  assert.equal(report.status,'PASS',JSON.stringify(report.errors));
  assert.equal(report.productionSamplesWithoutValidation,1);
  assert.equal(report.qaValidationSamples,0);
  const bad=validateConditionalAllocation(capture(frame(view,true)));
  assert.ok(bad.errors.some(e=>e.startsWith('VALIDATION_RESOURCE_UNNECESSARY')));
 }
});
test('S20F_2A: diagnostic QA requires allocated vendor validation texture',()=>{
 for(const view of [80,81,82,145,148,149,150,151]){
  const good=validateConditionalAllocation(capture(frame(0),frame(view,true)));
  assert.equal(good.status,'PASS',JSON.stringify(good.errors));
  const bad=validateConditionalAllocation(capture(frame(0),frame(view,false)));
  assert.ok(bad.errors.some(e=>e.startsWith('VALIDATION_RESOURCE_MISSING')));
 }
});
test('S20F_2A: matched RTX source baseline proves per-resource tracked delta, not DXGI delta',()=>{
 const existing=capture(frame(0,true));const next=capture(frame(0));
 const r=validateConditionalAllocation(next,{baseline:existing});
 assert.equal(r.status,'PASS',JSON.stringify(r.errors));assert.equal(r.matchedBaselineSnapshots,1);
 assert.equal(r.matchedBaselineChecks[0].trackedDifferenceBytes,65536);
 const notSaving=capture(frame(0));notSaving.samples[0].trackedAllocationBytes=131072;
 assert.equal(validateConditionalAllocation(notSaving,{baseline:existing}).status,'FAIL');
});
