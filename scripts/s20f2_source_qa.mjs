/** S20F_2A source-only checks. Windows RTX acceptance remains mandatory. */
import {readFileSync,writeFileSync,mkdirSync} from 'node:fs';
import {join,dirname,resolve} from 'node:path';
import {fileURLToPath} from 'node:url';
const root=resolve(dirname(fileURLToPath(import.meta.url)),'..');
export function makeS20F2SourceQA(){
 const host=readFileSync(join(root,'engine/rw_kernel_gpu/backends/rt_beauty/rt1b_shared_device.h'),'utf8');
 const policy=readFileSync(join(root,'engine/rw_kernel_gpu/backends/rt_beauty/rw_s20f2_validation_policy.h'),'utf8');
 const checks=[
  ['policy_isolated_in_gpu',policy.includes('namespace rw_s20f2') && host.includes('rw_s20f2::needs_validation(view)')],
  ['lazy_gpu_allocation_only',/void update_validation_surface\(uint32_t view\)/.test(host) && /if\(needed\)\{\s*relax_validation_=create/.test(host)],
  ['production_surface_is_not_unconditionally_allocated',/setup_vendor_pack_descriptors\(\);[\s\S]*?relax_validation_\.Reset\(\);[\s\S]*?setup_compose_descriptors\(\);/.test(host)],
  ['update_after_image_and_before_gpu_commands',host.indexOf('update_validation_surface(diagnosticView)')>host.indexOf('ensure_image(internalW,internalH') && host.indexOf('update_validation_surface(diagnosticView)')<host.indexOf('const auto add=')],
  ['null_typed_srv_abi_slot_12',/s\.Format=DXGI_FORMAT_R8G8B8A8_UNORM;[\s\S]+?write_compose_srv\(12u,relax_validation_\.Get\(\),s\)/.test(host) && /void write_compose_srv\([\s\S]+?auto source=compose_cpu_heap_->GetCPUDescriptorHandleForHeapStart\(\);source\.ptr\+=SIZE_T\(slot\)\*step;[\s\S]+?auto dest=compose_heap_->GetCPUDescriptorHandleForHeapStart\(\);dest\.ptr\+=SIZE_T\(slot\)\*step;[\s\S]+?CreateShaderResourceView\(resource,&view,source\);\s*device_->CopyDescriptorsSimple\(1u,dest,source/.test(host) && /d\.NumDescriptors=26/.test(host)],
  ['null_barrier_guard_both_directions',(host.match(/for\(auto\* input:inputs\)if\(input\)transition/g)||[]).length===2],
  ['nrd_validation_wiring_retained',/frame\.validationOutput=frame\.enableNrdValidation\?relax_validation_\.Get\(\):nullptr/.test(host)],
  ['history_and_aliasing_unchanged',/nrd_temporal_\.invalidate\(\)/.test(host) && !/CreatePlacedResource|D3D12_RESOURCE_BARRIER_TYPE_ALIASING/.test(host)],
  ['legacy_diagnostic_modes_retained',/view>=80u&&view<=82u/.test(policy)&&/view>=148u&&view<=151u/.test(policy)],
 ].map(([name,ok])=>({name,status:ok?'PASS':'FAIL'}));
 return {contract:'RW_GPU_S20F2A_SOURCE_QA_0.1',status:checks.every(c=>c.status==='PASS')?'PASS':'FAIL',
   gpuRuntimeMeasured:false,pixelParityVerified:false,resourceLifetimeMeasured:false,aliasingApproved:false,cases:checks};
}
if(process.argv[1]&&resolve(process.argv[1])===fileURLToPath(import.meta.url)){
 const report=makeS20F2SourceQA();const out=join(root,'build','s20f2_source_qa.json');
 mkdirSync(dirname(out),{recursive:true});writeFileSync(out,JSON.stringify(report,null,2)+'\n');
 console.log(`[${report.status}] S20F_2A source QA ${report.cases.length} cases -> ${out}`);
 for(const c of report.cases)if(c.status==='FAIL')console.error('[FAIL] '+c.name);
 if(report.status!=='PASS')process.exitCode=1;
}
