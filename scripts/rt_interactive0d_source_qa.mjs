/** RT_INTERACTIVE_0D source-only motion and metric bridge isolation gate. */
import {readFileSync,writeFileSync,mkdirSync} from 'node:fs';
import {join,dirname,resolve} from 'node:path';
import {fileURLToPath} from 'node:url';
const root=resolve(dirname(fileURLToPath(import.meta.url)),'..');
const base='engine/rw_kernel_gpu/backends/rt_beauty/';
const read=p=>readFileSync(join(root,p),'utf8');
export function qa(){
 const ray=read(base+'rt3c2_pathtrace.hlsl');
 const host=read(base+'rt1b_shared_device.h');
 const motion=read(base+'rt6_nrd_camera_motion_probe.h');
 const metric=read(base+'rt6_nrd_metric_space.h');
 const spatial=read(base+'rt6_relax_spatial_probe.h');
 const bridge=read(base+'rt3c2b_nrd_bridge.cpp');
 const policy=read(base+'rw_rt_interactive_policy.h');
 const checks=[
  ['ONLY_INTERACTIVE_PROBE_13',(host.includes('if(interactive)frame.relaxSpatialProbe=')&&host.includes('rw_rt_specular_firefly0a3::select_probe(true,diagnosticView,frame.relaxSpatialProbe);'))&&host.includes('(diagnosticView==0u || diagnosticView==148u || diagnosticView==152u || diagnosticView==157u || diagnosticView==158u || diagnosticView==159u || diagnosticView==160u || diagnosticView==161u || diagnosticView==163u)?9u')],
  ['METRIC_MATRICES_AND_DEPTH_FOR_13',metric.includes('kInteractive25DMotionProbe=13u')&&metric.includes('probe==kInteractive25DMotionProbe')&&metric.includes('return metric_depth_and_range(probe)?500.0f:500000.0f;')],
  ['VENDOR_PROBE_13_IS_ALLOWED',spatial.includes('mode<=12u || mode==kInteractive25DMotion')&&spatial.includes('kInteractive25DMotion=13u')],
  ['2D_PREVIOUS_BEHAVIOR_PRESERVED',motion.includes('s.motionVectorScale[0]=cameraOnly?0.0f:1.0f/float(width)')&&motion.includes('s.motionVectorScale[1]=cameraOnly?0.0f:1.0f/float(height)')],
  ['ONLY_2_5D_Z_SCALE_ENABLED',motion.includes('const bool interactive25D=probe==13u')&&motion.includes('s.motionVectorScale[2]=interactive25D?1.0f:0.0f')&&motion.includes('s.isMotionVectorInWorldSpace=cameraOnly')],
  ['PREVIOUS_OBJECT_MODEL_UID_PATH',ray.includes('mul(prior.previousModel,float4(objectLocal,1.0f))')&&host.includes('meta.instance_uid_hash')],
  ['PREVIOUS_DEPTH_BEFORE_MOTION',ray.includes('const float delta=previousViewZ-currentViewZ')&&ray.includes('depthDeltaMetres=delta*0.001f')],
  ['ORTHO_ACTUAL_VIEW_Z',ray.includes('RW_RT_PreviousInstances[recordCount-1u]')&&ray.includes('mul(previousCamera.previousModel,oldWorld)')&&!ray.includes('const float delta=oldClip.w-currentViewZ')],
  ['MV_WRITES_DEPTH_ONLY_IF_VALID',ray.includes('motionValid?motionDepthDeltaMetres:0.0f,motionValid?1.0f:0.0f')],
  ['REPROJECTED_IDENTITY_STILL_ENFORCED',ray.includes('RW_RT6_IdentityAnchor[uint2(samplePixel)]')&&ray.includes('(realtime && stableSample<0.999999f)')&&ray.includes('RW_RT3B_MotionVectors[pixel]=0.0f;')],
  ['NO_CHANGES_TO_VENDOR_API',bridge.includes('rw_rt6_nrd_camera_motion::apply(settings,frame->relaxSpatialProbe,frame->width,frame->height)')],
  ['NO_JITTER_REINTRODUCTION',policy.includes('return p!=Profile::Interactive')],
  ['NO_ALIASING_OR_NRD_ALLOC_OPTIMIZATION',!host.includes('CreatePlacedResource')&&!host.includes('D3D12_RESOURCE_BARRIER_TYPE_ALIASING')],
 ].map(([id,ok])=>({id,status:ok?'PASS':'FAIL'}));
 const errors=checks.filter(x=>x.status==='FAIL').map(x=>x.id);
 return {contract:'RW_KERNEL_GPU_RT_INTERACTIVE_0D_SOURCE_QA_0.1',status:errors.length?'FAIL':'PASS',sourceOnly:true,windowsDxcVerified:false,windowsRtxVerified:false,pixelParityVerified:false,temporalMotionQualityVerified:false,aliasingApproved:false,tests:checks.length,passed:checks.length-errors.length,errors,checks};
}
if(process.argv[1]&&resolve(process.argv[1])===fileURLToPath(import.meta.url)){
 const v=qa(),out=join(root,'build/rt_interactive0d_source_qa.json');
 mkdirSync(dirname(out),{recursive:true});writeFileSync(out,JSON.stringify(v,null,2)+'\n');
 console.log(`[${v.status}] RT_INTERACTIVE_0D GPU motion/metric source ${v.passed}/${v.tests}`);
 for(const e of v.errors)console.error('[FAIL] '+e);
 if(v.status!=='PASS')process.exitCode=1;
}
