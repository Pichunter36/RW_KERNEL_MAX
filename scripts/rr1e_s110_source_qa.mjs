/** RR-1E pilot source guard; not Windows GPU visual acceptance. */
import {readFileSync} from 'node:fs';
import {resolve} from 'node:path';
const root=resolve(import.meta.dirname,'..');
const rd=p=>readFileSync(resolve(root,p),'utf8');
const policy=rd('engine/rw_kernel_gpu/backends/rt_beauty/rt_interactive_modes_policy.h');
const rt=rd('engine/rw_kernel_gpu/backends/rt_beauty/rt1b_shared_device.h');
const raster=rd('engine/rw_kernel_gpu/backends/d3d12_raster/raster_d3d12.cpp');
const ui=rd('ui/modules/rw-rt-quality/panel.js');
const modes=rd('ui/modules/rw-rt-quality/interactive_modes.js');
const rust=rd('src-tauri/src/rw_gpu_editor_adapter.rs');
const dcomp=rd('engine/rw_kernel_gpu/runtime/dcomp/rw_gpu_dcomp_session.cpp');
const sdk=rd('engine/rw_kernel_gpu/backends/d3d12_raster/rw_raster_nvidia_streamline.h');
const check=(ok,label)=>{if(!ok)throw Error('RR1E_SOURCE_FAIL:'+label);console.log('[PASS] RR1E '+label);};
check(policy.includes('kRrPilot=175u')&&policy.includes('constexpr bool rr(uint32_t qa)'),'unique_rr_lane');
check(!modes.includes("reconstruction==='NVIDIA_DLSS_RR'?175")&&modes.includes('NVIDIA_REBLUR'),'no_rr_ui_qa');
check(!ui.includes('NVIDIA_DLSS_RR')&&ui.includes('setUnavailableReconstructions'),'engine_status_driven_ui');
check(ui.includes("['DLAA','NVIDIA DLAA'")&&ui.includes("['TEMPORAL','TEMPORAL AA'"),'accepted_aa_preserved');
check(rd('engine/rw_kernel_gpu/src/reconstruction.rs').includes('requires_runtime_readiness'),'rr_admission_runtime_gated');
check(raster.includes('rr1eSelected=rtDiagnostic&&rw_rt_modes::rr')&&
 raster.includes('rr1dActive=rr1eSelected&&use_rt1b')&&
 !raster.includes('rr1dActive=rr1eSelected&&rr1d_frame_probe'), 'pilot_qa175_is_only_selector');
check(raster.includes('RW_RT_RECONSTRUCTION_UNAVAILABLE:DLSS_RR:SDK_UNSUPPORTED')&&
 raster.includes('RW_RR1E_HISTORY_RELEASE_ON_EXIT_FAILED'), 'real_sdk_fail_closed_or_stale_history');
check(rt.includes('if(!finalReference && !rr1dActive && rw_rt_reconstruction::external(rtBackend))')&&
 rt.includes('if(!finalReference && !rr1dActive){\n            record_compose('),'rr_bypasses_nrd_compose');
check(raster.includes('evaluate_rr_frame(list.Get(),f,sdkCamera,')&&
 sdk.includes('evaluate_(sl::kFeatureDLSS_RR'), 'real_sdk_evaluate_not_fake');
check(rust.includes('rt_diagnostic_view>175')&&dcomp.includes('diagnostic_view>rw_rt_modes::kRrLastDebug')&&
 rt.includes('transportView>rw_rt_modes::kRrLastDebug')&&rt.includes('canonical_view(transportView)'),'native_transport_bounds_and_canonical_rr_lane');
check(raster.includes('rr1d_last_quality')&&raster.includes('release_frame_resources()'),'quality_and_mode_reset');
console.log('[PASS] RR-1E pilot 11/11 source gates; RTX acceptance OPEN');
