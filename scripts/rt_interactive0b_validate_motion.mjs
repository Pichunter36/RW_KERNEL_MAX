/** GPU-only RT_INTERACTIVE_0B RTX receipts. No image/video inference. */
import {readFileSync,writeFileSync,mkdirSync} from 'node:fs';
import {resolve,dirname,join} from 'node:path';
import {fileURLToPath} from 'node:url';
const ROOT=resolve(dirname(fileURLToPath(import.meta.url)),'..');
export function validateMotionCapture(input){
 const errors=[];
 const samples=Array.isArray(input?.samples)?input.samples:[];
 const rt=samples.filter(s=>s?.rayTraced===true&&s?.renderProfile==='INTERACTIVE_RT');
 if(!input||input.contract!=='RW_GPU_S20F1_LIFETIME_GRAPH_0.1'||input.gpuRuntimeMeasured!==true)
    errors.push('MISSING_REAL_POST_FENCE_GPU_CAPTURE');
 if(rt.length<2)errors.push('AT_LEAST_TWO_INTERACTIVE_SNAPSHOTS_REQUIRED');
 let lastFence=-1,lastFrame=-1,lastMoving=-1,lastResets=-1;
 for(const [i,s] of rt.entries()){
  if(!Number.isSafeInteger(s.completedFence)||s.completedFence<=lastFence||
     !Number.isSafeInteger(s.frameSequence)||s.frameSequence<=lastFrame)
       errors.push('GPU_FENCE_OR_FRAME_NOT_MONOTONIC');
  lastFence=s.completedFence;lastFrame=s.frameSequence;
  if(s.reconstructionBackend!=='NVIDIA_RELAX'||!Array.isArray(s.recordedPasses)||
     !['RAYGEN','VENDOR_PACK','NRD_BRIDGE','COMPOSE','PRESENT_COPY'].every(x=>s.recordedPasses.includes(x)))
       errors.push('INVALID_INTERACTIVE_GPU_PIPELINE');
  // The first snapshot can legitimately be the RESET frame before an accepted
  // previous image exists. All subsequent snapshots require stable UID metadata.
  if((i>0&&s.objectMotionMetadata!==1)||
     !Number.isInteger(s.objectMotionValidCount)||s.objectMotionValidCount<0)
       errors.push('STABLE_UID_TEMPORAL_METADATA_NOT_VERIFIED');
  for(const k of ['objectMotionFrames','objectMotionNrdResets'])
   if(!Number.isSafeInteger(s[k])||s[k]<0)errors.push('MISSING_MOTION_COUNTER_'+k);
  if(Number.isInteger(s.objectMotionFrames)&&s.objectMotionFrames<lastMoving)
      errors.push('MOVING_FRAME_COUNTER_REGRESSED');
  if(Number.isInteger(s.objectMotionNrdResets)&&s.objectMotionNrdResets<lastResets)
      errors.push('MOTION_NRD_RESET_COUNTER_REGRESSED');
  lastMoving=s.objectMotionFrames;lastResets=s.objectMotionNrdResets;
 }
 const observed=rt.at(-1)?.objectMotionFrames??0;
 const resets=rt.at(-1)?.objectMotionNrdResets??0;
 if(!Number.isSafeInteger(observed)||observed===0)errors.push('NO_MOVING_OBJECT_FRAMES_OBSERVED');
 // A one-off reset can occur at a legitimate scene/material epoch. Repeated
 // reset on moving frames is not normal temporal accumulation.
 if(Number.isSafeInteger(observed)&&Number.isSafeInteger(resets)&&resets>1&&
    resets*2>=observed)errors.push('NRD_HISTORY_RESTARTS_ON_MOVING_OBJECTS');
 return {contract:'RW_GPU_RT_INTERACTIVE_0B_MOTION_ACCEPTANCE_0.1',
  status:errors.length?'FAIL':'PASS',measurementKind:'POST_FENCE_MOTION_AND_NRD_RESET_RECEIPTS',
  gpuRuntimeMeasured:input?.gpuRuntimeMeasured===true,interactiveSamples:rt.length,
  movingFramesObserved:observed,movingHistoryResets:resets,
  sourceOnly:false,pixelParityVerified:false,ghostingVerified:false,
  perPixelMotionValuesCaptured:false,aliasingApproved:false,errors:[...new Set(errors)]};
}
if(process.argv[1]&&resolve(process.argv[1])===fileURLToPath(import.meta.url)){
 const inArg=process.argv.find(a=>a.startsWith('--in='));
 const input=resolve(ROOT,inArg?inArg.slice(5):'build/rt_interactive0b_gpu_lifetime.json');
 const out=resolve(ROOT,'build/rt_interactive0b_motion_acceptance.json');
 let data=null;try{data=JSON.parse(readFileSync(input,'utf8'));}catch{}
 const report=validateMotionCapture(data);
 mkdirSync(dirname(out),{recursive:true});writeFileSync(out,JSON.stringify(report,null,2)+'\n');
 console.log(`[${report.status}] RT_INTERACTIVE_0B motion capture -> ${out}`);
 report.errors.forEach(e=>console.error('[FAIL] '+e));
 if(report.status!=='PASS')process.exitCode=1;
}
