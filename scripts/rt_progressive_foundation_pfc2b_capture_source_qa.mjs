/** S20F63 PFC-2B opt-in, bounded, post-fence numeric HDR ROI capture source gate. */
import {readFileSync} from 'node:fs';
import {resolve,join,dirname} from 'node:path';
import {fileURLToPath} from 'node:url';
const root=resolve(dirname(fileURLToPath(import.meta.url)),'..');
const b='engine/rw_kernel_gpu/backends/rt_beauty/';
export const sources=()=>({
 host:readFileSync(join(root,b+'rt1b_shared_device.h'),'utf8'),
 metrics:readFileSync(join(root,b+'rt_pfc2b_metrics.h'),'utf8'),
 ray:readFileSync(join(root,b+'rt3c2_pathtrace.hlsl'),'utf8'),
 pack:readFileSync(join(root,b+'rt3c2b_vendor_pack.hlsl'),'utf8')
});
export const checks=(s)=>[
 ['OPT_IN_PATH',s.host.includes('RW_GPU_PFC2B_CAPTURE_DIR')&&s.host.includes('if(n==0u)return;')],
 ['ONCE_PER_SESSION',s.host.includes('if(pfc2_done_)return;')&&s.host.includes('pfc2_done_=true;')&&s.host.includes('if(interactive||!rt3c2b_enabled_||pfc2_pending_)return;')],
 ['BOUNDED_ROI',s.host.includes('rw>256u||rh>256u')&&s.host.includes('RW_PFC2B_CAPTURE_BUDGET_EXCEEDED')],
 ['EXPLICIT_SPP',s.host.includes('RW_GPU_PFC2B_CAPTURE_SPP')&&s.host.includes('captureSpp<requested')&&s.host.includes('requested=captureSpp')],
 ['RECORD_AFTER_COMPOSE',s.host.indexOf('pfc2_record_capture(list.Get(),diagnosticView,interactive,false,finalReference,finalAdaptive);')>s.host.indexOf('record_compose(list.Get(),draw,beauty,view,diagnosticView);')],
 ['BORROWED_LIST_ONLY',s.host.includes('CopyTextureRegion(&dst,0u,0u,0u,&src,&roiBox);')&&!s.host.includes('pfc2_queue_')],
 ['READ_AFTER_FENCE',s.host.includes('if(pfc2_pending_){\n            try{pfc2_finish_capture();}')&&s.host.indexOf('void pfc2_finish_capture()')<s.host.indexOf('void on_gpu_fence_completed()')],
 ['KEEP_SOURCE_STATES',s.host.includes('D3D12_RESOURCE_STATE_COPY_SOURCE,\n                D3D12_RESOURCE_STATE_UNORDERED_ACCESS);')],
 ['NO_INTERACTIVE_READBACK',s.host.includes('if(interactive||!rt3c2b_enabled_||pfc2_pending_)return;')],
 ['PHYSICAL_RAW',s.host.includes('add("physical_hdr",hdr_.Get()')&&s.ray.includes('LinearHDRAccum[pixel]=float4(mean,1)')],
 ['CURRENT_AND_MEAN',s.host.includes('add("current_diffuse"')&&s.host.includes('add("mean_specular"')],
 ['HITT_MM',s.host.includes('add("hit_t_mm"')&&s.host.includes('std::max(px[0],px[1])*0.001f')],
 ['RELAX_AND_FACTORS',s.host.includes('add("relax_specular"')&&s.host.includes('add("specular_factor"')],
 ['STUDIO_ONLY_QA161_AND_QA163',s.host.includes('if(qa==161u || qa==163u){\n            add("studio_direct_mean"')],
 ['NO_MEAN_MUTATION',!s.host.includes('pfc2_filter_source')&&s.host.includes('D3D12_RESOURCE_STATE_UNORDERED_ACCESS);')],
 ['METRICS_HANDLE_NONFINITE',s.metrics.includes('if(!std::isfinite(v)){++s.nonfinite;continue;}')],
 ['HALF_TO_FLOAT',s.metrics.includes('fp16_to_fp32')&&s.host.includes('rw_pfc2b::fp16_to_fp32(v)')],
 ['MACHINE_REPORT',s.host.includes('RW_PFC2B_CAPTURE_0.1')&&s.host.includes('float32_le_interleaved')],
 ['NRD_MEAN_POLICY_PRESERVED',s.pack.includes('if(DiagnosticQa==0u || DiagnosticQa==157u')]
].map(([id,ok])=>({id,ok}));
export function run(){const c=checks(sources());return {total:c.length,passed:c.filter(x=>x.ok).length,cases:c};}
if(process.argv[1]&&resolve(process.argv[1])===fileURLToPath(import.meta.url)){
 const r=run();console.log(`[${r.passed===r.total?'PASS':'FAIL'}] PFC-2B ${r.passed}/${r.total}`);
 for(const c of r.cases)if(!c.ok)console.error('FAIL',c.id);
 if(r.passed!==r.total)process.exitCode=1;
}
