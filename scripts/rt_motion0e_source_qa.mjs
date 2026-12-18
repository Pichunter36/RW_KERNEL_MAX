/** RT_MOTION_0E private motion/view and bilinear identity footprint source QA. */
import {readFileSync,writeFileSync,mkdirSync} from 'node:fs';
import {join,resolve,dirname} from 'node:path';
import {fileURLToPath} from 'node:url';
const root=resolve(dirname(fileURLToPath(import.meta.url)),'..');
const dir='engine/rw_kernel_gpu/backends/rt_beauty/';
const read=p=>readFileSync(join(root,p),'utf8');
export function sources(){return {
 ray:read(dir+'rt3c2_pathtrace.hlsl'),host:read(dir+'rt1b_shared_device.h'),
 guide:read(dir+'rt_motion0e_guide_contract.h'),bridge:read(dir+'rt3c2b_nrd_bridge.cpp'),
 policy:read(dir+'rw_rt_interactive_policy.h'),compose:read(dir+'rt3c2b_compose.hlsl')};}
export function checks({ray,host,guide,bridge,policy,compose}){
 return [
 ['PREVIOUS_VIEW_IN_SAME_T6_RECORD',ray.includes('RW_RT_PreviousInstances[recordCount-1u]')&&ray.includes('RW_RT_PreviousInstances.GetDimensions(recordCount,recordStride)')],
 ['T6_HAS_SENTINEL_PLUS_ONE',host.includes('previousObjects.push_back(previousCamera);')&&host.includes('previousDesc.Buffer.NumElements=draw.instance_count+1u;')],
 ['SENTINEL_WRITTEN_ON_EVERY_INTERACTIVE',host.includes('rw_rt_motion0e::publish_previous_camera(previousCamera,')&&host.includes('prev_world_to_view_.data(),interactiveMotionReady')],
 ['SOURCE_MATRIX_FROM_FENCED_FRAME',host.includes('prev_world_to_view_=pending_world_to_view_')&&host.includes('previous_world_to_clip_=pending_world_to_clip_')],
 ['INVALID_HISTORY_FAILED_CLOSED',ray.includes('if(previousCamera.historyValid==0u){valid=false;return 0.0f;}')&&guide.includes('record.historyValid=1u;')],
 ['PREVIOUS_MODEL_UID_PRESERVED',ray.includes('mul(prior.previousModel,float4(objectLocal,1.0f))')&&host.includes('meta.instance_uid_hash')],
 ['METRIC_PREV_MINUS_CURRENT',ray.includes('const float delta=previousViewZ-currentViewZ;')&&ray.includes('depthDeltaMetres=delta*0.001f;')],
 ['PREVIOUS_DEPTH_FROM_TRUE_VIEW',ray.includes('const float4 oldView=mul(previousCamera.previousModel,oldWorld)')&&ray.includes('const float previousViewZ=oldView.z;')],
 ['NO_ORTHO_CLIPW_DEPTH',!ray.includes('const float delta=oldClip.w-currentViewZ')&&ray.includes('const float4 oldClip=mul(RW_RT3B_PreviousWorldToClip,oldWorld)')],
 ['NO_FABRICATED_INVALID_VIEW',guide.includes('record=Record{};')&&guide.includes('if(valid && previousView)')],
 ['BILINEAR_FOOTPRINT_FOUR_TAPS',ray.includes('tap<4u;')&&ray.includes('const float2 sampleSpace=previousPixel-0.5f;')],
 ['NO_SEARCH_OUTSIDE_FOOTPRINT',ray.includes('const int2 samplePixel=basePixel+tapOffset;')&&ray.includes('if(wx*wy>0.0001f')],
 ['NO_FALSE_POSITIVE_ID',ray.includes('if(candidateId==currentId)')&&ray.includes('reprojectedIdentity=true;')],
 ['MV_INVALIDATION_STILL_GATED',ray.includes('(realtime && stableSample<0.999999f)')&&ray.includes('RW_RT3B_MotionVectors[pixel]=0.0f;')],
 ['ROOT_SIGNATURE_UNCHANGED',host.includes('p[8].Constants.Num32BitValues=rt3c2b_enabled_?24u:20u;')&&host.includes('ranges[1].NumDescriptors=6u;')],
 ['NRD_MM_M_CONTRACT',bridge.includes('rw_rt6_nrd_camera_motion::apply(settings,frame->relaxSpatialProbe')&&bridge.includes('rw_rt6_nrd_metric_space::convert(settings.worldToViewMatrix')],
 ['COMPOSE_HISTORY_SPLIT_PRESERVED',ray.includes('RW_RT6_Coverage[pixel]=realtime?float2(hitSample,1.0f):coverage;')&&compose.includes('return rwRelaxLinear(p)+rwPrimaryEmission(p);')],
 ['INTERACTIVE_JITTER_STILL_DISABLED',policy.includes('return p!=Profile::Interactive')],
 ['NO_NEW_GPU_ROOT_RESOURCE',!host.includes('SetComputeRootShaderResourceView(11')&&!host.includes('CreatePlacedResource')],
 ['NO_VENDOR_API_CHANGE',bridge.includes('nrd::ResourceType::IN_MV')],
 ].map(([id,pass])=>({id,status:pass?'PASS':'FAIL'}));
}
export function qa(){const cases=checks(sources());const errors=cases.filter(x=>x.status!=='PASS').map(x=>x.id);
 return {contract:'RW_KERNEL_GPU_RT_MOTION_0E_SOURCE_QA_0.1',status:errors.length?'FAIL':'PASS',
 sourceOnly:true,windowsDxcVerified:false,windowsRtxVerified:false,visualMotionQualityVerified:false,
 tests:cases.length,passed:cases.length-errors.length,errors,cases};}
if(process.argv[1]&&resolve(process.argv[1])===fileURLToPath(import.meta.url)){
 const result=qa(),file=join(root,'build/rt_motion0e_source_qa.json');mkdirSync(dirname(file),{recursive:true});
 writeFileSync(file,JSON.stringify(result,null,2)+'\n');
 console.log(`[${result.status}] RT_MOTION_0E ${result.passed}/${result.tests}`);
 if(result.errors.length){for(const e of result.errors)console.error('[FAIL]',e);process.exitCode=1;}
}
