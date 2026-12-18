/** RT_MOTION_0F-4B2 previous-space matched lighting confidence acceptance.
 * Source/test gate only. NVIDIA DXC + Windows/RTX must be accepted separately.
 */
import {readFileSync} from 'node:fs';
import {join,resolve,dirname} from 'node:path';
import {fileURLToPath} from 'node:url';
const root=resolve(dirname(fileURLToPath(import.meta.url)),'..');
const rd=p=>readFileSync(join(root,p),'utf8');
export function source(){
 const dir='engine/rw_kernel_gpu/backends/rt_beauty/';
 return {host:rd(dir+'rt1b_shared_device.h'),ray:rd(dir+'rt3c2_pathtrace.hlsl'),
  filter:rd(dir+'rt_motion0f4b2_history_confidence.hlsl'),
  raster:rd('engine/rw_kernel_gpu/backends/d3d12_raster/raster_d3d12.cpp'),
  batch:rd('engine/rw_kernel_gpu/backends/d3d12_raster/build_raster.bat'),
  stage:rd('scripts/stage_rt4_native_viewport.mjs'),
  panel:rd('ui/modules/rw-rt-quality/panel.js')};
}
export function checks({host,ray,filter,raster,batch,stage,panel}){
 const gate=[
  ['MAIN_TEST_ISOLATION',host.includes('const bool neutralConfidenceLane=interactive &&')&&host.includes('diagnosticView==0u || (diagnosticView>=153u && diagnosticView<=156u)')&&host.includes('if(rt6_previous_nee_ready_)record_rt6_previous_space_confidence(list.Get());')&&ray.includes('if((RW_RT6_LightReserved.z&0x80000000u)!=0u){')],
  ['ACCEPTED_MAIN_GEOMETRY',ray.includes('reprojectedIdentity=acceptedIdentity && matchedDepthWeight>=0.5f;')&&ray.includes('matchedIdentityWeight>=0.5f;')],
  ['EXACT_SEED_STORAGE',ray.includes('RW_RT6_CurrentNeeSeed[pixel]=seed;')&&host.includes('list->CopyResource(rt6_previous_nee_seed_.Get(),rt6_current_nee_seed_.Get());')],
  ['MISSING_SEED_CLEARED',host.includes('const uint32_t missing[4]={0xffffffffu')&&host.includes('list->ClearUnorderedAccessViewUint(gpu,cpu,resources[i],i==0u?missing:zero')],
  ['PREVIOUS_UV_SCATTER',ray.includes('InterlockedMax(RW_RT6_PreviousGradientDiffuse[selectedTap]')&&ray.includes('InterlockedMax(RW_RT6_PreviousGradientSpecular[selectedTap]')&&ray.includes('rwRt6GradientCode(gradientD)')],
  ['VALID_MATCH_BEFORE_WRITE',ray.includes('previousSeed!=0xffffffffu')&&ray.includes('RW_RT6_IdentityAnchor[candidate]!=InstanceID()')&&ray.indexOf('RW_RT6_IdentityAnchor[candidate]!=InstanceID()')<ray.indexOf('InterlockedMax(RW_RT6_PreviousGradientDiffuse[selectedTap]')&&ray.indexOf('previousSeed!=0xffffffffu')<ray.indexOf('InterlockedMax(RW_RT6_PreviousGradientDiffuse[selectedTap]')],
  ['ATOMIC_GRADIENT_SENTINEL',ray.includes('1u+min(65534u,uint(round(clamp(gradient,0.0f,16.0f)*4095.875f)))')&&filter.includes('if(code==0u)continue;')],
  ['DXR_UAV_TABLE_AND_SRV_OFFSETS',host.includes('r.NumDescriptors=rt3c2b_enabled_?24u:')&&host.includes('ranges[1].OffsetInDescriptorsFromTableStart=24u;')&&host.includes('ranges[1].NumDescriptors=6u;')],
  ['DXR_HEAP_AND_UAV_MATCH',host.includes('hd.NumDescriptors=rt3c2b_enabled_?rw_rt_material_maps::heap_count:')&&host.includes('gpuUav.ptr+=stride*(22u+i);')&&host.includes('gpu.ptr+=uint64_t(stride)*(30u+i);')],
  ['T6_T11_SHIFTED_TO_NON_OVERLAP',host.includes('previousSrv.ptr+=24u*')&&host.includes('groupsSrv.ptr+=25u*')&&host.includes('h.ptr+=26u*')&&host.includes('h.ptr+=stride*(27u+i);')&&host.includes('oldSeed.ptr+=stride*29u;')],
  ['CPU_ONLY_TYPED_CLEAR',host.includes('cpu.Flags=D3D12_DESCRIPTOR_HEAP_FLAG_NONE;')&&host.includes('rt6_gradient_clear_cpu_heap_->GetCPUDescriptorHandleForHeapStart()')&&host.includes('ClearUnorderedAccessViewUint')],
  ['ID_DEPTH_NORMAL_BILATERAL',filter.includes('PreviousId.Load')&&filter.includes('PreviousViewZ.Load')&&filter.includes('PreviousGeometry.Load')&&filter.includes('dot(centerN,n)<0.9f')&&filter.includes('max(0.025f,0.02f*centerZ)')],
  ['FILTERED_PREVIOUS_SPACE',filter.includes('previous-space')&&filter.includes('return total>0.0f?sum/total:-1.0f;')&&filter.includes('ConfidenceDiffuse[pixel]')&&filter.includes('ConfidenceSpecular[pixel]')],
  ['EMPTY_PAIR_NEUTRAL',filter.includes('(d<0.0f)?1.0f')&&filter.includes('(s<0.0f)?1.0f')],
  ['RELAX_SEPARATE_LOBES',host.includes('frame.confidenceInputs[i]=rt6_neutral_confidence_[i].Get()')&&host.includes('frame.enableHistoryConfidence=1u;')],
  ['PSO_LAZY_CONFIDENCE',host.includes('if(rt6_confidence_pso_)return;')&&host.includes('RT_MOTION0F4B2_TEST_CONFIDENCE_DXIL_MISSING')&&host.includes('if(rt6_previous_nee_ready_)record_rt6_previous_space_confidence')],
  ['PREVIOUS_COPY_AFTER_FILTER',host.indexOf('record_rt6_previous_space_confidence(list.Get())')<host.indexOf('list->CopyResource(rt6_previous_geometry_.Get(),rt6_canonical_[1].Get());')&&host.indexOf('record_rt6_previous_space_confidence(list.Get())')<host.indexOf('list->CopyResource(rt6_previous_viewz_.Get(),rt3b_aov_[3].Get());')&&host.indexOf('record_rt6_previous_space_confidence(list.Get())')<host.indexOf('list->CopyResource(rt6_identity_anchor_.Get(),rt6_canonical_[2].Get());')],
  ['GPU_FENCE_PUBLICATION',host.includes('if(rt6_pending_nee_snapshot_)rt6_previous_nee_ready_=true;')&&host.includes('previous_stochastic_valid_=true;')],
  ['BUILD_DXC_SM65',batch.includes('rt_motion0f4b2_history_confidence.hlsl')&&batch.includes('rw_raster_rt_motion0f4b2_history_confidence.dxil')&&batch.includes('-T cs_6_5 -E main')],
  ['BOTH_LAZY_AND_LEGACY_STARTUP',raster.includes('shaders/L"rw_raster_rt_motion0f4b2_history_confidence.dxil"')&&raster.includes('shader_directory/L"rw_raster_rt_motion0f4b2_history_confidence.dxil"')],
  ['DEPLOY_INCLUDED',stage.includes("'rw_raster_rt_motion0f4b2_history_confidence.dxil','rw08_shaders/rw_raster_rt_motion0f4b2_history_confidence.dxil'")],
  ['SINGLE_TEST_BUTTON',panel.includes("'TEST'")&&panel.includes("motionTest.title='Experimental Adaptive Primary-Ray AA")&&panel.includes('interactiveInt2Request(interactiveLane===')&&!panel.includes('TEST MOTION')],
  ['PUBLIC_API_UNCHANGED',!host.includes('CreateCommandQueue(')&&!filter.includes('IN_DIFF_CONFIDENCE')],
 ];
 return gate.map(([id,valid])=>({id,status:valid?'PASS':'FAIL'}));
}
export function run(){const cases=checks(source());return {status:cases.every(x=>x.status==='PASS')?'PASS':'FAIL',tests:cases.length,passed:cases.filter(c=>c.status==='PASS').length,cases,sourceOnly:true,windowsDxcVerified:false,windowsRtxVerified:false};}
if(process.argv[1]&&resolve(process.argv[1])===fileURLToPath(import.meta.url)){
 const x=run();console.log(`[${x.status}] RT_MOTION_0F-4B2 source ${x.passed}/${x.tests}`);
 for(const c of x.cases)if(c.status==='FAIL')console.error('[FAIL]',c.id);
 if(x.status!=='PASS')process.exitCode=1;
}
