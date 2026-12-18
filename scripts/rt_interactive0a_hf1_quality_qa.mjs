/** RT_INTERACTIVE_0A-HF1 fail-closed quality contract proof, source-only.
 * No GPU measurement, no UI diagnostics. Runs in release source preflight.
 */
import {readFileSync,writeFileSync,mkdirSync} from 'node:fs';
import {join,resolve,dirname} from 'node:path';
import {fileURLToPath} from 'node:url';
const ROOT=resolve(dirname(fileURLToPath(import.meta.url)),'..');
const read=p=>readFileSync(join(ROOT,p),'utf8');
export function qualityFixQa(){
 const h=read('engine/rw_kernel_gpu/backends/rt_beauty/rt1b_shared_device.h');
 const preset=read('engine/rw_kernel_gpu/backends/rt_beauty/rt6_quality_policy.h');
 const interactive=read('engine/rw_kernel_gpu/backends/rt_beauty/rw_rt_interactive_policy.h');
 const checks=[];
 const add=(name,passed)=>checks.push({name,pass:!!passed});
 add('RT6_AUTHORED_TARGET_PRESERVED',/const uint32_t qualityTarget=quality\?quality->target_spp:0u;/.test(h));
 add('NO_INTERACTIVE_ZERO_TARGET_OVERRIDE',!/qualityTarget\s*=\s*interactive\s*\?\s*0u/.test(h));
 add('QUALITY_V7_STRICT_VALIDATION',/rw_rt6_quality::valid\(quality->quality_preset,qualityTarget\)/.test(h));
 add('QUALITY_V10_CUSTOM_STRICT_VALIDATION',/rw_rt6_quality::valid_v10\(quality->quality_preset,qualityTarget\)/.test(h));
 add('PRESERVE_AUTHORED_BALANCED_128',/case Balanced:return 128/.test(preset));
 add('PRESERVE_CUSTOM_NONZERO_RANGE',/n>=16u&&n<=2048u&&n%16u==0u/.test(preset));
 add('CONVERGENCE_GATED_FOR_PROGRESSIVE_ONLY',/if\(!finalReference && rt3c2b_enabled_ && !rw_rt_interactive::bypasses_target_spp\(requestedProfile\) &&\s*rw_rt6_quality::converged\(samples_,qualityTarget\)\)/.test(h));
 add('INTERACTIVE_SPP_BYPASS_POLICY',/bypasses_target_spp\(Profile p\).*?p==Profile::Interactive/.test(interactive));
 add('INTERACTIVE_ONE_SPP_FRAME',/samples_=1u;pending_interactive_=true;/.test(h));
 add('DEFAULT_PRODUCTION_PROGRESSIVE',/text.empty\(\)\|\|text==L"PROGRESSIVE_RT"\?Profile::Progressive/.test(interactive));
 const errors=checks.filter(c=>!c.pass).map(c=>c.name);
 return {contract:'RW_KERNEL_GPU_RT_INTERACTIVE_0A_HF1_QUALITY_QA_0.1',
  status:errors.length?'FAIL':'PASS',scope:'RW_KERNEL_GPU_ONLY',measurementKind:'SOURCE_CONTRACT_ONLY',
  windowsRtxVerified:false,pixelParityVerified:false,checks,passed:checks.length-errors.length,
  total:checks.length,errors};
}
if(process.argv[1]&&resolve(process.argv[1])===fileURLToPath(import.meta.url)){
 const qa=qualityFixQa();const out=join(ROOT,'build','rt_interactive0a_hf1_quality_qa.json');
 mkdirSync(dirname(out),{recursive:true});writeFileSync(out,JSON.stringify(qa,null,2)+'\n');
 console.log(`[${qa.status}] RT_INTERACTIVE_0A-HF1 quality ${qa.passed}/${qa.total} -> ${out}`);
 if(qa.status!=='PASS')process.exitCode=1;
}
