/** RT_UI_2 / RT_INTERACTIVE_0C: fail-closed source contract only. */
import {readFileSync,writeFileSync,mkdirSync} from 'node:fs';
import {join,resolve,dirname} from 'node:path';
import {fileURLToPath} from 'node:url';
const root=resolve(dirname(fileURLToPath(import.meta.url)),'..');
const read=p=>readFileSync(join(root,p),'utf8');
export function rtUi2SourceQa(){
 const quality=read('ui/modules/rw-rt-quality/panel.js');
 const policy=read('ui/modules/rw-rt-quality/policy.js');
 const panel=read('ui/lighting_panel.js');
 const lighting=read('ui/modules/rw-lighting/panel.js');
 const smooth=read('ui/modules/rw-shading/smooth_angle.js');
 const runtime=read('engine/rw_kernel_gpu/backends/rt_beauty/rt1b_shared_device.h');
 const rtPolicy=read('engine/rw_kernel_gpu/backends/rt_beauty/rw_rt_interactive_policy.h');
 const profiles=read('ui/renderer/rt_render_profiles.js');
 const checks=[
  ['CONTEXT_QUALITY_SELECTION',quality.includes('row.hidden=interactive;interactiveRow.hidden=!interactive')],
  ['CONTEXT_RECONSTRUCTION',quality.includes('interactiveReconstructionPane.hidden=!interactive;reconstruction.hidden=interactive')],
  ['INTERACTIVE_ADVANCED_HIDDEN',quality.includes('advanced.hidden=interactive')],
  ['INTERACTIVE_RELAX_REAL',quality.includes('interactiveReconstructionButtons')&&quality.includes('interactiveAaButtons')&&quality.includes('getInteractiveIntent:')],
  ['DLSS_RR_HONEST_PILOT',!quality.includes("['DLAA','DLAA'")&&quality.includes("['TEMPORAL','TEMPORAL AA'")&&!quality.includes("['PRIMARY','ADAPTIVE PRIMARY-RAY'")&&!quality.includes('NVIDIA_DLSS_RR')&&quality.includes('setUnavailableReconstructions')&&!quality.includes('reconstructionTest=')],
  ['PROGRESSIVE_FOUR_REAL_BACKENDS',policy.includes("id:105,label:'NVIDIA REBLUR")&&policy.includes("id:106,label:'RW Spatial'")&&policy.includes("id:107,label:'RAW FP32'")],
  ['INTERACTIVE_NATIVE_RESOLUTION',/PERFORMANCE:Object.freeze\(\{gpuPreset:'BALANCED',scale:100,depth:2\}\)/.test(policy)&&/BALANCED:Object.freeze\(\{gpuPreset:'HIGH',scale:100,depth:3\}\)/.test(policy)&&/QUALITY:Object.freeze\(\{gpuPreset:'ULTRA',scale:100,depth:4\}\)/.test(policy)],
  ['NO_SUBNATIVE_INTERACTIVE',!policy.includes("PERFORMANCE:Object.freeze({gpuPreset:'FAST',scale:50")],
  ['SMOOTH_UI_REMOVED',!lighting.includes('SHADING · SMOOTH ANGLE')&&!panel.includes('createSmoothAngleControl(')],
  ['SMOOTH_NATIVE_POLICY_PRESERVED',panel.includes('readSmoothAnglePreference(uiStorage)')&&smooth.includes('export function readSmoothAnglePreference(storage)')&&panel.includes('getSmoothAngle:()=>smoothAngle.getAngle()')],
  ['STOCHASTIC_INDEX_ADVANCES',runtime.includes('interactive_frame_index_')&&runtime.includes('pending_interactive_=true')],
  ['INTERACTIVE_JITTER_INDEPENDENT',runtime.includes('rw_rt_interactive::subpixel_jitter_enabled(requestedProfile)')&&rtPolicy.includes('p!=Profile::Interactive')],
  ['PROGRESSIVE_JITTER_PRESERVED',runtime.includes('rw_rt_subpixel::sample(samples_,rw_rt_subpixel::enabled(diagnosticView))')],
  ['GPU_PROFILE_RECEIPT_PRESERVED',panel.includes('updateRtProfileReceipt:(profile,sequence)=>')],
  ['SHARED_LIGHTING_PRESERVED',panel.includes("group('LIGHTING · SHARED')")&&panel.includes('createCompactLightingPanel({host:lightingHost')],
  ['FINAL_NOT_FAKE',profiles.includes("id:'FINAL_RENDER',label:'FINAL RENDER',state:'JOB'")],
 ].map(([name,ok])=>({name,status:ok?'PASS':'FAIL'}));
 const errors=checks.filter(x=>x.status!=='PASS').map(x=>x.name);
 return {contract:'RW_KERNEL_GPU_RT_UI2_INTERACTIVE0C_SOURCE_0.1',status:errors.length?'FAIL':'PASS',sourceOnly:true,
  windowsRtxVerified:false,pixelStabilityVerified:false,aiReconstructionConnected:false,tests:checks.length,
  passed:checks.length-errors.length,failed:errors.length,errors,checks};
}
if(process.argv[1]&&resolve(process.argv[1])===fileURLToPath(import.meta.url)){
 const report=rtUi2SourceQa(),out=join(root,'build/rt_ui2_source_qa.json');
 mkdirSync(dirname(out),{recursive:true});writeFileSync(out,JSON.stringify(report,null,2)+'\n');
 console.log(`[${report.status}] RT_UI_2 source QA ${report.passed}/${report.tests}`);
 for(const e of report.errors)console.error('[FAIL] '+e);
 if(report.status!=='PASS')process.exitCode=1;
}
