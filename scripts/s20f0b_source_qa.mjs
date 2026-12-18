/** S20F_0B fail-closed source/wiring checks, not a surrogate for Windows DXGI samples. */
import {readFileSync,writeFileSync,mkdirSync} from 'node:fs';
import {join,dirname,resolve} from 'node:path';
import {fileURLToPath} from 'node:url';
const root=resolve(dirname(fileURLToPath(import.meta.url)),'..');
const rel={reporter:'engine/rw_kernel_gpu/backends/d3d12_raster/rw_s20f0b_memory_telemetry.h',
 raster:'engine/rw_kernel_gpu/backends/d3d12_raster/raster_d3d12.cpp',
 rt:'engine/rw_kernel_gpu/backends/rt_beauty/rt1b_shared_device.h'};
export function makeS20F0BSourceQA(read=key=>readFileSync(join(root,rel[key]),'utf8')){
 const h=read('reporter'),r=read('raster'),t=read('rt');
 const cases=[
  ['opt_in_off_by_default',/GetEnvironmentVariableW\(L"RW_GPU_S20F0B_MEMORY_JSON"/.test(h)&&/if\(!enabled\(\)\|\|!device\|\|!completedFence\)return/.test(h)],
  ['dxgi_same_adapter_luid',/EnumAdapterByLuid\(device->GetAdapterLuid\(\)/.test(h)],
  ['dxgi_local_and_nonlocal',/DXGI_MEMORY_SEGMENT_GROUP_LOCAL/.test(h)&&/DXGI_MEMORY_SEGMENT_GROUP_NON_LOCAL/.test(h)],
  ['actual_resource_allocation_info',/GetResourceAllocationInfo\(0,1,&desc\)/.test(h)],
  ['no_gpu_mutation_in_reporter',!/(CreateCommittedResource|CreatePlacedResource|ResourceBarrier|ExecuteCommandLists|CreateCommandQueue|\bMap\s*\()/.test(h)],
  ['partial_scope_marked',/trackedAllocationIsTotalVram\\":false/.test(h)&&/resourceLifetimeMeasured\\":false/.test(h)],
  ['failed_capture_cannot_throw_into_renderer',/void sample\([\s\S]*?\)noexcept/.test(h)&&/catch\(\.\.\.\)/.test(h)],
  ['bounded_sampling_and_history',/frame%64u/.test(h)&&/samples_\.size\(\)>=64u/.test(h)],
  ['post_fence_wiring',r.indexOf('s20f0b_memory.sample(')>r.indexOf('if(use_rt1b)rt1b.on_gpu_fence_completed();')&&r.indexOf('if(use_rt1b)rt1b.on_gpu_fence_completed();')>r.indexOf('        submit();')],
  ['both_raster_and_rt_census',/emit\("raster.color"/.test(r)&&/rt1b\.enumerate_memory_resources\(emit\)/.test(r)&&/void enumerate_memory_resources\(/.test(t)],
  ['report_is_atomic_replace',/MoveFileExW\(temp\.c_str\(\),output_\.c_str\(\),MOVEFILE_REPLACE_EXISTING\|MOVEFILE_WRITE_THROUGH\)/.test(h)],
  ['no_global_gpu_abi_change',!/RW_GPU_S20F0B_MEMORY_JSON/.test(read('rt'))],
 ].map(([id,ok])=>({id,status:ok?'PASS':'FAIL'}));
 return {contract:'RW_KERNEL_GPU_S20F0B_SOURCE_QA_0.1',status:cases.every(c=>c.status==='PASS')?'PASS':'FAIL',
  gpuRuntimeMeasured:false,measurementKind:'SOURCE_CONTRACT_CHECK',windowsHardwareAcceptance:'PENDING',
  cases};
}
if(process.argv[1]&&resolve(process.argv[1])===fileURLToPath(import.meta.url)){
 const report=makeS20F0BSourceQA();
 const out=resolve(root,'build','s20f0b_source_qa.json');
 mkdirSync(dirname(out),{recursive:true});writeFileSync(out,JSON.stringify(report,null,2)+'\n');
 console.log(`[${report.status}] S20F_0B source telemetry contracts -> ${out}`);
 for(const c of report.cases)if(c.status!=='PASS')console.error('[FAIL] '+c.id);
 if(report.status!=='PASS')process.exitCode=1;
}
