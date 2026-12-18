/** Optional diagnostic census: run every known runPortableCppQa translation unit,
 * without early exit on the first failure. Not a substitute for source or native gates.
 * Run inside x64 Native Tools Command Prompt for MSVC evidence.
 */
import {runPortableCppQa} from './portable_cpp_qa.mjs';
import {resolve,dirname} from 'node:path';
import {fileURLToPath} from 'node:url';
const root=resolve(dirname(fileURLToPath(import.meta.url)),'..');
const sources=Object.freeze([
  "tests/native/rw_s236_ggx_ms_portable.cpp",
  "tests/native/rw_perf_scene_update_portable.cpp",
  "tests/native/rw_material_execution_poc_portable.cpp",
  "engine/rw_kernel_gpu/backends/d3d12_raster/material_execution/optical_reference_fixture_portable.cpp",
  "tests/native/rw_regional_material_plan_portable.cpp",
  "engine/rw_kernel_gpu/backends/d3d12_raster/tests/rr_s119_camera_portable.cpp",
  "engine/rw_kernel_gpu/backends/d3d12_raster/tests/rr_s120_capture_portable.cpp",
  "engine/rw_kernel_gpu/backends/d3d12_raster/tests/rr_s122_projection_portable.cpp",
  "engine/rw_kernel_gpu/backends/d3d12_raster/tests/rt_dlaa_input_s95_portable.cpp",
  "engine/rw_kernel_gpu/backends/d3d12_raster/tests/rw_mat139_texture_portable.cpp",
  "engine/rw_kernel_gpu/backends/d3d12_raster/tests/rw_mat149_preview_revision_portable.cpp",
  "engine/rw_kernel_gpu/backends/d3d12_raster/tests/rw_mat153_reflection_maps_portable.cpp",
  "engine/rw_kernel_gpu/backends/d3d12_raster/tests/rw_mat154_reflection_cache_portable.cpp",
  "engine/rw_kernel_gpu/backends/d3d12_raster/tests/rw_mat158_material_records_portable.cpp",
  "engine/rw_kernel_gpu/backends/d3d12_raster/tests/rw_mat159_extended_material_records_portable.cpp",
  "engine/rw_kernel_gpu/backends/d3d12_raster/tests/rw_mat160_mapping_portable.cpp",
  "engine/rw_kernel_gpu/backends/d3d12_raster/tests/rw_mat162_address_modes_portable.cpp",
  "engine/rw_kernel_gpu/backends/d3d12_raster/tests/rw_mat174_beauty_emission_portable.cpp",
  "engine/rw_kernel_gpu/backends/d3d12_raster/tests/rw_mat177_emission_map_portable.cpp",
  "engine/rw_kernel_gpu/backends/d3d12_raster/tests/rw_mat178_authored_uv_portable.cpp",
  "engine/rw_kernel_gpu/backends/d3d12_raster/tests/rw_mat179_authored_uv_ingress_portable.cpp",
  "engine/rw_kernel_gpu/backends/d3d12_raster/tests/rw_mat180_authored_uv_draw_portable.cpp",
  "engine/rw_kernel_gpu/backends/d3d12_raster/tests/rw_mat181_authored_uv_route_portable.cpp",
  "engine/rw_kernel_gpu/backends/d3d12_raster/tests/rw_mat183_authored_frames_portable.cpp",
  "engine/rw_kernel_gpu/backends/d3d12_raster/tests/rw_mat184_authored_frame_ingress_portable.cpp",
  "engine/rw_kernel_gpu/backends/d3d12_raster/tests/rw_mat185_authored_raster_frames_portable.cpp",
  "engine/rw_kernel_gpu/backends/d3d12_raster/tests/rw_mat186_reflection_frames_portable.cpp",
  "engine/rw_kernel_gpu/backends/d3d12_raster/tests/rw_mat187_rt_frames_portable.cpp",
  "engine/rw_kernel_gpu/backends/d3d12_raster/tests/rw_mat194_image_residency_portable.cpp",
  "engine/rw_kernel_gpu/backends/d3d12_raster/tests/rw_mat196_immutable_payload_portable.cpp",
  "engine/rw_kernel_gpu/backends/d3d12_raster/tests/rw_mat200_repeat_axes_portable.cpp",
  "engine/rw_kernel_gpu/backends/d3d12_raster/tests/rw_mat201_gpu_record_portable.cpp",
  "engine/rw_kernel_gpu/backends/d3d12_raster/tests/rw_mat202_native_v8_portable.cpp",
  "engine/rw_kernel_gpu/backends/d3d12_raster/tests/rw_rc305_preview_sample_portable.cpp",
  "engine/rw_kernel_gpu/backends/rt_beauty/rw_final_preview_portable.cpp",
  "engine/rw_kernel_gpu/backends/rt_beauty/tests/rr_s117_portable.cpp",
  "engine/rw_kernel_gpu/backends/rt_beauty/tests/rr_s118_portable.cpp",
  "engine/rw_kernel_gpu/backends/rt_beauty/tests/rt_infrastructure_s112_portable.cpp",
  "engine/rw_kernel_gpu/backends/rt_beauty/tests/rt_int2_adaptive_primary_portable.cpp",
  "engine/rw_kernel_gpu/backends/rt_beauty/tests/rw_mat142_material_maps_portable.cpp",
  "engine/rw_kernel_gpu/backends/rt_beauty/tests/rw_mat148_primary_footprint_portable.cpp",
  "engine/rw_kernel_gpu/backends/rt_beauty/tests/rw_mat150_shared_uv_portable.cpp",
  "engine/rw_kernel_gpu/backends/rt_beauty/tests/rw_mat151_shared_frame_portable.cpp",
  "engine/rw_kernel_gpu/backends/rt_beauty/tests/rw_mat152_secondary_cone_portable.cpp",
  "engine/rw_kernel_gpu/backends/rt_beauty/tests/rw_mat165_layered_factors_portable.cpp",
  "engine/rw_kernel_gpu/backends/rt_beauty/tests/rw_mat166_raw_compare_portable.cpp",
  "engine/rw_kernel_gpu/backends/rt_beauty/tests/rw_mat167_relax_coat_portable.cpp",
  "engine/rw_kernel_gpu/backends/rt_beauty/tests/rw_mat168_interactive_relax_portable.cpp",
  "engine/rw_kernel_gpu/backends/rt_beauty/tests/rw_mat169_reblur_coat_portable.cpp",
  "engine/rw_kernel_gpu/backends/rt_beauty/tests/rw_mat170_rr_coat_portable.cpp",
  "engine/rw_kernel_gpu/backends/rt_beauty/tests/rw_mat171_spatial_coat_portable.cpp",
  "engine/rw_kernel_gpu/backends/rt_beauty/tests/rw_mat172_raw_emission_portable.cpp",
  "engine/rw_kernel_gpu/backends/rt_beauty/tests/rw_mat173_emission_color_portable.cpp",
  "engine/rw_kernel_gpu/backends/rt_beauty/tests/rw_mat175_rr_emission_portable.cpp",
  "engine/rw_kernel_gpu/backends/rt_beauty/tests/rw_mat176_primary_emission_portable.cpp",
  "engine/rw_kernel_gpu/runtime/dcomp/rw_final_job_portable.cpp",
  "engine/rw_kernel_gpu/runtime/dcomp/rw_final_material_portable.cpp",
  "engine/rw_kernel_gpu/runtime/dcomp/rw_final_texture_packet_portable.cpp",
  "tests/native/rw_artifact_ffi_portable.cpp",
  "tests/native/rw_artifact_stage_portable.cpp",
  "tests/native/rw_bc45_probe_tolerance_portable.cpp",
  "tests/native/rw_bc7_corpus_fixture_portable.cpp",
  "tests/native/rw_bc7_external_contract_portable.cpp",
  "tests/native/rw_bc7_probe_fixture_portable.cpp",
  "tests/native/rw_compiled_material_packet_portable.cpp",
  "tests/native/rw_material_resources_rc318_portable.cpp",
  "tests/native/rw_owned_compiled_scene_portable.cpp",
  "tests/native/rw_typed_preview_portable.cpp",
  "tests/native/rw_typed_texture_carrier_portable.cpp",
  "tests/native/rw_typed_texture_upload_portable.cpp",
  "tests/rw_mikk189_callback_adapter_portable.cpp"
]);
let pass=0,fail=0,unverified=0;
for(const source of sources){
 try{
  const status=runPortableCppQa({root,source:resolve(root,source),label:source});
  if(status==='PASS')++pass;else ++unverified;
 }catch(error){++fail;console.error('[FAIL] '+error.message);}
}
console.log(`[PORTABLE_CPP_CENSUS] total=${sources.length} PASS=${pass} FAIL=${fail} UNVERIFIED=${unverified}`);
if(fail||unverified)process.exitCode=1;
