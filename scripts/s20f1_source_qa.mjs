/** S20F_1 source contract QA: new instrumentation is GPU-owned, read-only and
 * does not touch editor/Host UI. True device lifetime needs separate PIX proof.
 */
import {readFileSync,writeFileSync,mkdirSync} from 'node:fs';
import {join,dirname,resolve} from 'node:path';
import {fileURLToPath} from 'node:url';
const root=resolve(dirname(fileURLToPath(import.meta.url)),'..');
const rel={
 lifetime:'engine/rw_kernel_gpu/backends/d3d12_raster/rw_s20f1_lifetime_graph.h',
 reporter:'engine/rw_kernel_gpu/backends/d3d12_raster/rw_s20f0b_memory_telemetry.h',
 raster:'engine/rw_kernel_gpu/backends/d3d12_raster/raster_d3d12.cpp',
 rt:'engine/rw_kernel_gpu/backends/rt_beauty/rt1b_shared_device.h'
};
export function makeS20F1SourceQA(read=key=>readFileSync(join(root,rel[key]),'utf8')){
 const g=read('lifetime'),h=read('reporter'),r=read('raster'),t=read('rt');
 const checks=[
  ['owned_by_gpu_only',/namespace rw_s20f1/.test(g)&&/rw_s20f1_lifetime_graph.h/.test(t)&&/rw_s20f1_lifetime_graph.h/.test(h)],
  ['optional_environment_variable',/GetEnvironmentVariableW\(L"RW_GPU_S20F1_LIFETIME_JSON"/.test(h)],
  ['post_fence_observation',r.indexOf('s20f0b_memory.sample(')>r.indexOf('if(use_rt1b)rt1b.on_gpu_fence_completed();') && r.indexOf('if(use_rt1b)rt1b.on_gpu_fence_completed();')>r.indexOf('        submit();')],
  ['real_record_receipts',/s20f1_pass_mask_\|=rw_s20f1::kRayGen/.test(t)&&/s20f1_pass_mask_\|=rw_s20f1::kVendorPack/.test(t)&&/s20f1_pass_mask_\|=rw_s20f1::kNrdBridge/.test(t)&&/s20f1_pass_mask_\|=rw_s20f1::kCompose/.test(t)&&/s20f1_pass_mask_\|=rw_s20f1::kPresentCopy/.test(t)],
  ['canonical_rt_backend_from_view',/s20f1_backend_=static_cast<uint32_t>\(finalReference\?rw_rt_reconstruction::Backend::RawFp32:rw_rt_reconstruction::from_view\(diagnosticView\)\)/.test(t)],
  ['image_generation_increment_on_reallocation',/\+\+s20f1_generation_/.test(t)&&/s20f1_resource_generation\(\)/.test(t)],
  ['exact_scale_from_quality_request',/s20f1_scale_percent_=scale;/.test(t)&&/s20f1_render_scale\(\)/.test(r)],
  ['two_distinct_lifetimes',/allocationLifetime/.test(h)&&/signalLifetime/.test(h)],
  ['all_resources_aliasing_forbidden',/constexpr bool aliasing_approved\(std::string_view\) noexcept \{return false;\}/.test(g)&&/\\"aliasingApproved\\":false/.test(h)],
  ['not_claiming_shader_proof',/\\"actualShaderAccessMeasured\\":false/.test(h)&&/\\"resourceLifetimeMeasured\\":false/.test(h)],
  ['no_gpu_mutations_in_reporter',!/(CreateCommittedResource|CreatePlacedResource|ResourceBarrier|ExecuteCommandLists|CreateCommandQueue|\bMap\s*\()/.test(h)],
  ['backwards_compatible_s20f0b_report',/RW_GPU_S20F0B_D3D12_MEMORY_0.1/.test(h)&&/S20F0B_MEMORY_JSON/.test(h)],
  ['atomic_output_and_bounded_history',/MoveFileExW\(temp.c_str\(\),lifetimeOutput_\.c_str\(\),MOVEFILE_REPLACE_EXISTING\|MOVEFILE_WRITE_THROUGH\)/.test(h)&&/samples_\.size\(\)>=64u/.test(h)],
  ['no_user_interface_control_added',!/(panel\.js|diagnostics\.js|document\.querySelector|createElement\()/i.test(g+h)],
 ].map(([id,ok])=>({id,status:ok?'PASS':'FAIL'}));
 return {contract:'RW_KERNEL_GPU_S20F1_SOURCE_QA_0.1',status:checks.every(c=>c.status==='PASS')?'PASS':'FAIL',
   sourceOnly:true,windowsGpuRuntimeAcceptance:'PENDING',pixelParityVerified:false,
   resourceLifetimeMeasured:false,aliasingApproved:false,cases:checks};
}
if(process.argv[1]&&resolve(process.argv[1])===fileURLToPath(import.meta.url)){
 const report=makeS20F1SourceQA();const out=join(root,'build','s20f1_source_qa.json');
 mkdirSync(dirname(out),{recursive:true});writeFileSync(out,JSON.stringify(report,null,2)+'\n');
 console.log(`[${report.status}] S20F_1 source ownership/contracts -> ${out}`);
 for(const c of report.cases)if(c.status==='FAIL')console.error('[FAIL] '+c.id);
 if(report.status!=='PASS')process.exitCode=1;
}
