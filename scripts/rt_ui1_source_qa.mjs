/** RT_UI_1 release gate: source contract only, never masquerade as Windows RTX acceptance. */
import {readFileSync,writeFileSync,mkdirSync} from 'node:fs';
import {join,resolve,dirname} from 'node:path';
import {fileURLToPath} from 'node:url';
const root=resolve(dirname(fileURLToPath(import.meta.url)),'..');
const read=p=>readFileSync(join(root,p),'utf8');
export function rtUi1SourceQa(){
 const profile=read('ui/renderer/rt_render_profiles.js');
 const panel=read('ui/lighting_panel.js');
 const quality=read('ui/modules/rw-rt-quality/panel.js');
 const policy=read('ui/modules/rw-rt-quality/policy.js');
 const lighting=read('ui/modules/rw-lighting/panel.js');
 const bridge=read('ui/renderer/native_managed_viewport_bridge.js');
 const app=read('ui/app.js');
 const adapter=read('src-tauri/src/rw_gpu_editor_adapter.rs');
 const managed=read('src-tauri/src/rw_gpu_managed_viewport.rs');
 const dcomp=read('engine/rw_kernel_gpu/runtime/dcomp/rw_gpu_dcomp_session.cpp');
 const dcomph=read('engine/rw_kernel_gpu/runtime/dcomp/rw_gpu_dcomp_session_v1.h');
 const vp=read('engine/rw_kernel_gpu/adapters/raster_dcomp/rw08_viewport_host_abi.h');
 const raster=read('engine/rw_kernel_gpu/backends/d3d12_raster/raster_d3d12.cpp');
 const rt=read('engine/rw_kernel_gpu/backends/rt_beauty/rt1b_shared_device.h');
 const checks=[
  ['PROFILES_INTERACTIVE_EXPERIMENTAL',profile.includes("id:'INTERACTIVE_RT',label:'INTERACTIVE RT',state:'EXPERIMENTAL'")],
  ['PROFILES_FINAL_DISABLED',profile.includes("id:'FINAL_RENDER',label:'FINAL RENDER',state:'JOB'")],
  ['UNIFIED_UI_ORDER',panel.includes("root.append(group('VIEW MODE'),modeHost,profileHeading,profileHost,qualityHeading,qualityHost,")&&panel.includes("lightingHeading,lightingHost,effectsHost)")&&panel.includes("group('LIGHTING · SHARED')")],
  ['SHARED_LIGHTING_SINGLE_STORE',panel.includes('createCompactLightingPanel({host:lightingHost')&&!lighting.includes('qualityHost.append(')&&!lighting.includes('host.append(qualityHost)')],
  ['PROFILE_SWITCH_USER_ACTION',panel.includes('rtQuality.setProfile(profile.id)')&&panel.includes('onQualityChange()')&&panel.includes('button.disabled=!rtProfileCanActivate(profile.id)')],
  ['PROFILE_APPLIED_NOT_ASSUMED',panel.includes('updateRtProfileReceipt:(profile,sequence)=>')&&panel.includes('appliedProfile=verified?profile:null')&&panel.includes("b.classList.toggle('requested'")],
  ['INTERACTIVE_SEPARATE_PRESETS',policy.includes('RT_INTERACTIVE_PRESETS')&&quality.includes('RT_INTERACTIVE_PRESET_KEY')&&quality.includes("getScale:()=>activeProfile==='INTERACTIVE_RT'?(activeRuntimeMode()?.nativeScale?100:(interactiveAa==='DLAA'||interactiveAa==='PRIMARY'||interactiveAa==='EDGE_TEST')?100:interactiveConfig().scale)")],
  ['INTERACTIVE_RELAX_ONLY',quality.includes("debugView=0;")&&quality.includes("activeProfile==='INTERACTIVE_RT'&&id!==0")],
  ['PROGRESSIVE_CUSTOM_SPP_PRESERVED',quality.includes('customEnabled?customSpp:targetSpp(preset)')&&quality.includes('getTargetSpp:()=>effectiveTarget()')],
  ['JS_BRIDGE_PROFILE_INPUT',bridge.includes('rtRenderProfile:getRtRenderProfile()')&&app.includes('getRtRenderProfile:()=>lightingPanel.getRtRenderProfile()')],
  ['GPU_APPLIED_RECEIPT_UI',app.includes('lightingPanel.updateRtProfileReceipt(perf?.rtAppliedProfile,perf?.rtAppliedProfileSequence)')&&bridge.includes('rtAppliedProfile:')],
  ['RUST_STRICT_VALIDATION',adapter.includes('rt_render_profile:String')&&adapter.includes('RW_RT_UI_PROFILE_UNSUPPORTED_OR_RECONSTRUCTION_INVALID')],
  ['RUST_NATIVE_FFI_APPLY',managed.includes('rw_gpu_dcomp_session_set_rt_profile_v1')&&managed.includes('session.module.set_rt_profile(')],
  ['RUST_NATIVE_FFI_RECEIPT',managed.includes('rw_gpu_dcomp_session_rt_profile_receipt_v1')&&managed.includes('rt_applied_profile_sequence')],
  ['D3D12_TYPED_EXPORTS',dcomph.includes('rw_gpu_dcomp_session_set_rt_profile_v1')&&dcomph.includes('rw_gpu_dcomp_session_rt_profile_receipt_v1')&&vp.includes('rw08_host_set_rt_render_profile_v1')],
  ['D3D12_SINGLE_SESSION_PIPELINE',dcomp.includes('rw08_host_set_rt_render_profile_v1(')&&raster.includes('set_managed_render_profile(')&&rt.includes('managed_profile_')],
  ['GPU_PRESENT_APPLIED_PROOF',dcomp.includes('h.last_presented_rt_profile=')&&dcomp.includes('h.rt6_evidence.valid')&&dcomp.includes('h->rt6_source_state.settings_revision!=h->current->state.settings_revision')],
  ['INTERACTIVE_RESCHEDULE_PROGRESSIVE_CONVERGENCE',dcomp.includes('p.snapshot->rt_profile==1u||!rw_rt6_quality::converged(')],
  ['NO_D3D12_ALIASING',!rt.includes('CreatePlacedResource')&&!dcomp.includes('D3D12_RESOURCE_BARRIER_TYPE_ALIASING')],
  ['NO_NEW_EDITOR_DIAGNOSTICS',!panel.includes('GPU MEMORY')&&!panel.includes('Resource Lifetime Graph')&&!panel.includes('QA152')],
 ].map(([id,ok])=>({id,status:ok?'PASS':'FAIL'}));
 const errors=checks.filter(c=>c.status==='FAIL').map(c=>c.id);
 return {contract:'RW_KERNEL_GPU_RT_UI1_SOURCE_GATE_0.1',status:errors.length?'FAIL':'PASS',sourceOnly:true,windowsMsvcRtxVerified:false,rtAppliedOnRtxVerified:false,pixelParityVerified:false,lightingParityOnRtxVerified:false,tests:checks.length,passed:checks.length-errors.length,failed:errors.length,errors,checks};
}
if(process.argv[1]&&resolve(process.argv[1])===fileURLToPath(import.meta.url)){
 const report=rtUi1SourceQa(),path=join(root,'build/rt_ui1_source_qa.json');
 mkdirSync(dirname(path),{recursive:true});writeFileSync(path,JSON.stringify(report,null,2)+'\n');
 console.log(`[${report.status}] RT_UI_1 source QA ${report.passed}/${report.tests}`);
 for(const e of report.errors)console.error('[FAIL] '+e);
 if(report.status!=='PASS')process.exitCode=1;
}
