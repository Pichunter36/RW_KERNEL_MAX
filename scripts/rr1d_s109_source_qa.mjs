/** RR-1D live diagnostic candidate: static integration, NOT Windows/RTX acceptance. */
import {readFileSync} from 'node:fs';
import {resolve} from 'node:path';
const root=resolve(import.meta.dirname,'..');
const read=p=>readFileSync(resolve(root,p),'utf8');
const rt=read('engine/rw_kernel_gpu/backends/rt_beauty/rt1b_shared_device.h');
const ray=read('engine/rw_kernel_gpu/backends/rt_beauty/rt3c2_pathtrace.hlsl');
const raster=read('engine/rw_kernel_gpu/backends/d3d12_raster/raster_d3d12.cpp');
const sdk=read('engine/rw_kernel_gpu/backends/d3d12_raster/rw_raster_nvidia_streamline.h');
const ui=read('ui/modules/rw-rt-quality/panel.js');
let count=0;
const gate=(ok,name)=>{if(!ok)throw Error('RR1D_SOURCE_FAIL:'+name);count++;};
gate(!raster.includes('RW_GPU_RR1D_FRAME_PROBE')&&raster.includes('rr_activation_available()'), 'explicit_sdk_optin');
gate(raster.includes('RW_RR1D_INTERACTIVE_RT_REQUIRED')&&raster.includes('nvidia_proxy_present_observed'), 'valid_mode_and_present');
gate(raster.includes('nvidia_dlaa_requested=nvidia_streamline.status().dlss_supported')&&raster.includes('prepared_dlaa_camera'), 'native_camera_transport');
gate(raster.includes('rr_optimal_render_extent(')&&raster.includes('rr1d_quality'), 'exact_nvidia_input_extent');
gate(raster.includes('rr1d_last_quality')&&raster.includes('release_frame_resources()'), 'history_resets_on_quality_resize');
gate(rt.includes('rr1dWidth>=draw.width')&&rt.includes('internalW=rr1dActive?rr1dWidth'), 'rr1d_exact_internal_extent');
gate(rt.includes('rr1b_guides_.record(')&&rt.includes('rr1d_frame_recorded_=rr1dActive'), 'real_primary_hit_guide_pack');
gate(rt.includes('f.noisy_hdr=hdr_.Get()')&&rt.includes('rr1b_guides_.output(Rr1bGuideProducer::Motion)'), 'same_frame_raw_hdr_and_motion');
gate(rt.includes('if(!finalReference && !rr1dActive && rw_rt_reconstruction::external(rtBackend))')&&rt.includes('if(!finalReference && !rr1dActive){\n            record_compose('), 'bypass_nrd_and_own_post_aa');
gate(rt.includes('if(!rtDlaaTest && !rr1dActive)')&&raster.includes('rr1d_frame_output=true'), 'skip_rt_sdr_copy_and_route_nvidia_output');
gate(raster.includes('evaluate_rr_frame(list.Get(),f,sdkCamera,')&&sdk.includes('evaluate_(sl::kFeatureDLSS_RR'), 'true_nvidia_rr_evaluation');
gate(raster.includes('nvidia_dlaa_output.Get(),false,true)')&&raster.includes('nvidia_dlaa_frame_output||rr1d_frame_output'), 'native_hdr_postprocess');
gate(raster.includes('RW_RR1D_SDK_EVALUATED_PENDING_FENCE')&&raster.includes('submit();'), 'same_shared_fence_present');
gate(!ui.includes('NVIDIA_DLSS_RR')&&raster.includes('RW_RR2B_READY_GPU_UNVERIFIED'), 'artist_button_remains_unaccepted_pilot');
gate(!raster.includes('sl::kFeatureDLSS_RR')&&rt.includes('rr1dActive'), 'sdk_isolation_and_no_production_default');
// S20F115: GPU-private flag must select raw geometric MV, NOT another UI lane.
const rrFlag='0.15625f';
gate(rt.includes('if(rr1dActive)control[19]+='+rrFlag+';')&&rt.includes('else control[19]+=physicalTest?') && ray.includes('return rwRt3bQaView()==86u && frac(RW_RT3B_Control.w)=='+rrFlag+';'), 'rr_private_selector_matches_shader');
gate(ray.includes('if(realtime && !rwRt6RayReconstruction() && previousValid && currentId!=0xffffffffu)') && ray.includes('if(!rwRt6RayReconstruction() && ((realtime && stableSample<0.999999f)'), 'rr_never_reads_nrd_previous_depth_or_erases_raw_mv');
for(const fn of ['rwRt6SpecularTest','rwRt6PolishedStudioTest']){
 const body=ray.split('bool '+fn+'(){')[1].split('}')[0];
 gate(body.includes('if(rwRt6RayReconstruction())return true;'), 'rr_preserves_'+fn);
}
gate(!ray.split('bool rwRt6ConfidenceLane(){')[1].split('}')[0].includes('rwRt6RayReconstruction()')&& !ray.split('bool rwRt6ConfidenceLane(){')[1].split('}')[0].includes(rrFlag),'rr_does_not_write_nrd_confidence_uav');
gate(raster.includes('RW_RR_TEMPORAL_INPUT;')&&raster.includes('unsigned(sdkCamera.reset)'),'normal_runtime_temporal_receipt');
console.log(`[PASS] RR-1D S20F109 structural gates ${count}/${count} (Windows/MSVC/DXC/RTX UNVERIFIED)`);
