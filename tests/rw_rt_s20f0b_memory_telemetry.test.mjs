import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {validateCapture} from '../scripts/s20f0b_validate_capture.mjs';
import {makeS20F0BSourceQA} from '../scripts/s20f0b_source_qa.mjs';
const read=key=>readFileSync(new URL('../engine/rw_kernel_gpu/backends/'+(
 key==='reporter'?'d3d12_raster/rw_s20f0b_memory_telemetry.h':
 key==='raster'?'d3d12_raster/raster_d3d12.cpp':'rt_beauty/rt1b_shared_device.h'),import.meta.url),'utf8');
test('S20F_0B: telemetry is opt-in, fence-owned, read-only and does not change render ABI',()=>{
 const report=makeS20F0BSourceQA();assert.equal(report.status,'PASS');
 assert.equal(report.gpuRuntimeMeasured,false);
 assert(report.cases.length>=12);
});
test('S20F_0B: contract gate rejects lost fence ordering and GPU mutations',()=>{
 const normal={reporter:read('reporter'),raster:read('raster'),rt:read('rt')};
 for(const [label,patch] of [
  ['GPU mutating', {...normal,reporter:normal.reporter+'\n CreatePlacedResource();'}],
  ['lost DXGI adapter matching',{...normal,reporter:normal.reporter.replace('EnumAdapterByLuid(device->GetAdapterLuid()','EnumAdapterByLuid(badLuid') }],
  ['unsafe fence order',{...normal,raster:normal.raster.replace('if(use_rt1b)rt1b.on_gpu_fence_completed();','/* callback moved */')}]
 ]){
  const report=makeS20F0BSourceQA(key=>patch[key]);
  assert.equal(report.status,'FAIL',label);
 }
});

test('S20F_0B: hardware capture validator requires real DXGI values, complete records and completed fence',()=>{
 const valid={contract:'RW_GPU_S20F0B_D3D12_MEMORY_0.1',status:'MEASURED',gpuRuntimeMeasured:true,
  trackedAllocationIsTotalVram:false,resourceLifetimeMeasured:false,
  samples:[{completedFence:4,trackedAllocationBytes:65536,trackedResourceCount:1,
   local:{budgetBytes:10_000_000,currentUsageBytes:4_000_000},
   resources:[{name:'rt.output',allocationBytes:65536}]}]};
 assert.equal(validateCapture(valid).status,'PASS');
 assert.equal(validateCapture({...valid,gpuRuntimeMeasured:false}).status,'FAIL');
 assert.equal(validateCapture({...valid,samples:[]}).status,'FAIL');
 assert.equal(validateCapture({...valid,samples:[{...valid.samples[0],local:null}]}).status,'FAIL');
 assert.equal(validateCapture({...valid,samples:[{...valid.samples[0],completedFence:0}]}).status,'FAIL');
 assert.equal(validateCapture({...valid,trackedAllocationIsTotalVram:true}).status,'FAIL');
});
