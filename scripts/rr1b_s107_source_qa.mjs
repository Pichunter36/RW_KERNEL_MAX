/** RR-1B Source QA: validate real but opt-in GPU guide pack without requiring DXC on Linux.
 * MSVC/DXC/RTX acceptance remains a separate mandatory Windows gate.
 */
import {readFileSync} from 'node:fs';
import {resolve} from 'node:path';
const root=resolve(import.meta.dirname,'..');
const get=p=>readFileSync(resolve(root,p),'utf8');
const b='engine/rw_kernel_gpu/backends/rt_beauty/';
const shader=get(b+'rt_rr1b_guide_pack.hlsl');
const pack=get(b+'rt_rr1b_guide_producer.h');
const host=get(b+'rt1b_shared_device.h');
const native=get('engine/rw_kernel_gpu/backends/d3d12_raster/raster_d3d12.cpp');
const build=get('engine/rw_kernel_gpu/backends/d3d12_raster/build_raster.bat');
const stage=get('scripts/stage_rt4_native_viewport.mjs');
const ui=get('ui/modules/rw-rt-quality/panel.js');
let passed=0;
function verify(condition,label){if(!condition)throw Error('RR1B_QA_FAIL:'+label);passed++;}
verify(shader.includes('SourceNoisyHDR')&&shader.includes('SourceIdentity')&&shader.includes('SourceMaterials'), 'same_hit_noisy_material_input');
verify(/OutDiffuseAlbedo\[pixel\]=float4\(diffuse/.test(shader)&&/OutSpecularAlbedo\[pixel\]=float4\(spec/.test(shader),'material_outputs');
verify(shader.includes('rr1bIntegratedSpecular')&&get(b+'rw_rr_opaque_guide.hlsli').includes('M4=float3x3')&&shader.includes('rw_rr_opaque_guide.hlsli')&&!shader.includes('RW_RT3C2B_DiffFactor'), 'brdf_integrated_no_nrd_factor');
verify(shader.includes('OutNormalRoughness')&&shader.includes('OutLinearDepth')&&shader.includes('OutSpecularHitT'),'geometry_depth_hit_distance');
verify(shader.includes('OutMotion[pixel]=-motion.xy')&&shader.includes('rr1bSkyMotion')&&shader.includes('OutValidity[pixel]'),'dense_motion_and_validity');
verify(shader.includes('OutDiffuseAlbedo[pixel]=0.0f')&&shader.includes('id==0xffffffffu')&&shader.includes('specT>0.0f'),'miss_clear_no_stale');
verify(pack.includes('class Rr1bGuideProducer')&&pack.includes('void record(')&&pack.includes('RW_RR1B_GUIDE_PSO_FAILED'),'real_d3d12_pack');
verify(pack.includes('D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE')&&pack.includes('SetComputeRoot32BitConstants(2,rw_rr_guide_binding::kConstantWords'),'state_and_constants');
verify(!native.includes('RW_GPU_RR1B_GUIDE_PROBE')&&get(b+'rt_canonical_init_policy.h').includes('ptr(a.rrGuides),a.rrGuides.size()')&&get(b+'rt_canonical_init_policy.h').includes('rw_raster_rr1b_guide_pack.dxil'),'explicit_opt_in_no_cold_start');
verify(host.includes('if(rr1dActive && interactive && rr1b_guides_.configured())')&&host.includes('rt6_canonical_[0].Get()')&&host.includes('hdr_.Get()')&&host.includes('list->SetDescriptorHeaps(1,primaryHeap)'), 'post_dxr_before_nrd_restore_heap');
verify(build.includes('"%SRC%..\\rt_beauty\\rt_rr1b_guide_pack.hlsl"')&&stage.includes("['rw_raster_rr1b_guide_pack.dxil','rw08_shaders/rw_raster_rr1b_guide_pack.dxil']"),'compiled_and_staged');
verify(!/slEvaluateFeature|kFeatureDLSS_RR/.test(pack)&&!ui.includes("NVIDIA_DLSS_RR"),'no_fake_rr_output_or_enabled_ui');
console.log(`[PASS] RR-1B S20F107 source contract ${passed}/${passed} (DXC/RTX UNVERIFIED)`);
