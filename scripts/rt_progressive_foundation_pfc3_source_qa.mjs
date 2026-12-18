/** S20F70 PFC-3: source wiring and isolation QA. RTX/real DXC separate. */
import {readFileSync} from 'node:fs';
import {resolve,dirname} from 'node:path';
import {fileURLToPath} from 'node:url';
const root=resolve(dirname(fileURLToPath(import.meta.url)),'..');
const read=p=>readFileSync(resolve(root,p),'utf8');
export function check(src){
 const checks=[
 ['PFC3 QA163 retained within bounded QA174 validation',x=>x.ui.includes('n<=163')&&x.ui.includes("[163,'PFC-3")&&x.host.includes('transportView>rw_rt_modes::kRrLastDebug')&&x.dcomp.includes('diagnostic_view>rw_rt_modes::kRrLastDebug')&&x.rust.includes('rt_diagnostic_view>175')],
 ['accepted QA158/159 unchanged',x=>x.ui.includes("[158,'PROGRESSIVE QUALITY")&&x.ui.includes("id:158,label:'NVIDIA RELAX'")&&x.host.includes('(diagnosticView==105u || diagnosticView==106u || diagnosticView==157u || diagnosticView==158u || diagnosticView==159u || diagnosticView==160u)?84.25f:')],
 ['new fractional selector preserved',x=>x.host.includes('(diagnosticView==163u)?84.5f:')&&x.ray.includes('frac(RW_RT3B_Control.w)==0.5f')],
 ['paired dedicated estimator remains',x=>x.ray.includes('rwRt6ProgressiveVndfStudioCandidate()?dedicatedSpecHitT:pathHitT')],
 ['Studio/Other means shared with QA161 without new AOV',x=>x.host.includes('if(diagnosticView==161u || diagnosticView==163u)ensure_qa161_studio_signals()')&&x.ray.includes('RW_RT6_OtherSpecularMean[pixel]=float4(')],
 ['Studio means still analytic replacement',x=>x.ray.includes('studioDirectFinal=replacement;')&&x.ray.includes('studioSample=studioDirectFinal/max(specFactor,0.02f)')],
 ['Other is subtracted before NRD in ray integrator',x=>x.ray.includes('const bool pfc3OtherInput=rt6Qa==84u && frac(RW_RT3B_Control.w)==0.5f;')&&x.ray.includes('max((specular-studioDirectFinal)/max(specFactor,0.02f),0.0f):demodSpecular')],
 ['Total FP32 mean remains untouched',x=>x.ray.includes('const float3 sampleSpecular=demodSpecular;')&&x.ray.indexOf('const float3 sampleSpecular=demodSpecular;')<x.ray.indexOf('const bool pfc3OtherInput=')],
 ['QA163 vendor current input with metric hitT',x=>x.pack.includes('DiagnosticQa==163u)?0.001f')&&!x.pack.includes('DiagnosticQa==163u){ // QA0-identical accumulated')],
 ['Separate Other RELAX and Studio reconstruction',x=>x.comp.includes('float3 rwPfc3ReconstructionLinear(int2 p)')&&x.comp.includes('const float3 studioReconstructed=rwPfc3StudioDirect(p);')&&x.comp.includes('otherDenoised+studioReconstructed')],
 ['No full FP32 hybrid in QA163',x=>x.comp.includes('if(DebugView==163u)return rwPfc3ReconstructionLinear(p);')&&!x.comp.slice(x.comp.indexOf('float3 rwPfc3ReconstructionLinear('),x.comp.indexOf('float3 rwReconstructionLinear(')).includes('rwProgressiveStudioHybridSpecular')],
 ['Hard-edge guards and sample alpha checks',x=>x.comp.includes('CanonicalInstance.Load(int3(q,0))!=id')&&x.comp.includes('IdentityAnchor.Load(int3(q,0))!=anchor')&&x.comp.includes('if(studio.a<0.5f || other.a<0.5f)')],
 ['Mixed/sky physical HDR fallback unchanged',x=>x.comp.includes('return max(PhysicalMeanHDR.Load(int3(p,0)).rgb,0.0f);')],
 ['Anti-Firefly same probe as QA158',x=>x.probe.includes('qa==163u')&&x.host.includes('diagnosticView==163u)?9u:')],
 ['Compose handles QA163 at native and scaled resolutions',x=>x.comp.split('DebugView==163u').length>=4],
 ['QA161/PFC3 slots unchanged; S176 separate slot',x=>x.host.includes('d.NumDescriptors=26')&&x.host.includes('ranges[2].BaseShaderRegister=24u')&&x.host.includes('primary_emission_uav')&&x.host.includes('auto h=heap_->GetCPUDescriptorHandleForHeapStart();h.ptr+=stride*(30u+i)')],
 ];
 let failures=0;
 for(const [name,fn] of checks){if(fn(src))console.log('[PASS] PFC3 '+name);else{console.error('[FAIL] PFC3 '+name);failures++;}}
 console.log(`[PFC3] ${checks.length-failures}/${checks.length}`);
 return failures;
}
if(process.argv[1]&&resolve(process.argv[1])===fileURLToPath(import.meta.url)){
 const base='engine/rw_kernel_gpu/backends/rt_beauty/';
 const src={ui:read('ui/modules/rw-rt-quality/policy.js'),host:read(base+'rt1b_shared_device.h'),ray:read(base+'rt3c2_pathtrace.hlsl'),pack:read(base+'rt3c2b_vendor_pack.hlsl'),comp:read(base+'rt3c2b_compose.hlsl'),probe:read(base+'rt_specular_firefly0a3_policy.h'),dcomp:read('engine/rw_kernel_gpu/runtime/dcomp/rw_gpu_dcomp_session.cpp'),rust:read('src-tauri/src/rw_gpu_editor_adapter.rs')};
 process.exitCode=check(src)?1:0;
}
