/** RC68 reproducible GPU A/B route. No DOM mouse simulation, WebGL fallback,
 * synthetic geometry, or persisted Document/Undo changes outside real commands.
 * Must be invoked ONLY after Rust opt-in status and native viewport readiness. */
const pause=ms=>new Promise(resolve=>setTimeout(resolve,ms));
const must=(v,why)=>{if(!v)throw Error('RC68_'+why);return v;};
export const QA_CONTRACT='RW08_RC68_TEMPORAL_AUTO_QA_0.1';
export function qaPose(i,finalProfile=false){
 if(!Number.isInteger(i)||i<0||i>200)throw Error('RC68_POSE_INDEX');
 // Identical deterministic 105-sample script in all 4 independent processes.
 // Includes a static warmup, slow orbit, fast orbit, camera cut and settled hold.
 const yaw=i<25?.62:i<65?.62+(i-25)*.024:i<85?1.58+(i-65)*.10:i<93?-.55+(i-85)*.38:2.11;
 const pitch=i<25?.55:i<65?.48+.14*Math.sin((i-25)*.08):i<85?.56+.20*Math.sin((i-65)*.17):i<93?.30:.55;
 return {yaw,pitch,zoom:finalProfile?2.55:.9,pan:[0,0],projection:'persp'};
}
export const QA_CAPTURE_STEPS=Object.freeze([32,60,76,99,100]);

export async function runTemporalAutoQa({invoke,dispatch,viewport,bridge,setQaEffects,setQaMaterial,
   sourceTypes,onError=()=>{}}){
 const status=await invoke('rw08_temporal_auto_status');
 if(!status?.enabled)return false;
 must(status.contract===QA_CONTRACT&&['RC65','RC66','DLAA'].includes(status.variant)&&
      typeof status.msaa4==='boolean','CONFIG_INVALID');
 const dlaaMode=status.variant==='DLAA';
 // DLAA executes at native 1x; MSAA4 and the RC65/66 quality capture protocol
 // are not compatible with the NVIDIA SDK input/output contract.
 must(!dlaaMode||status.msaa4===false,'DLAA_REQUIRES_MSAA_OFF');
 const finalProfile=status.finalProfile===true;
 let step=0,lastSequence=null,captures=[];
 async function command(action,frameSequence=null,metadata=null){
  return invoke('rw08_temporal_auto_control',{action,step:step++,frameSequence,metadata});
 }
 async function nextPresent(previous,timeoutMs=20000){
  const t0=Date.now();
  while(Date.now()-t0<timeoutMs){
   const state=bridge.getStatus();
   if(state.lastError)throw Error('RC68_GPU_'+state.lastError);
   const seq=state.last?.frameSequence;
   if(Number.isInteger(seq)&&seq>=0&&seq!==previous&&state.last.drawCalls>0&&state.last.mode==='beauty')return seq;
   await pause(35);
  }
  throw Error('RC68_GPU_PRESENT_TIMEOUT last='+String(previous));
 }
 try {
  must(Array.isArray(sourceTypes)&&sourceTypes.some(v=>v.typeId==='rw.geometry.cylinder'&&v.available!==false),
       'CANONICAL_CYLINDER_PROVIDER_MISSING');
  must(viewport&&typeof viewport.setDiagnosticCameraPose==='function','CAMERA_API_MISSING');
  const cleared=await dispatch('document.new');
  must(cleared&&Array.isArray(cleared.objects)&&cleared.objects.length===0,'DOCUMENT_RESET_FAILED');
  const created=await dispatch('object.create',null,
    {typeId:'rw.geometry.cylinder',name:'RC68 CANONICAL QA CYLINDER'});
  must(created&&Array.isArray(created.objects)&&created.objects.length===1&&
       created.objects[0].typeId==='rw.geometry.cylinder','CYLINDER_CREATE_FAILED');
  must(typeof setQaMaterial==='function','MATERIAL_ASSIGNMENT_API_MISSING');
  setQaMaterial(created.objects[0].id);
  // Leave all additional spatial effects OFF. Only the AA bit differs by case.
  must(typeof setQaEffects==='function','TEMPORARY_EFFECTS_NOT_AVAILABLE');
  setQaEffects({aa:status.msaa4,ao:false,shadows:false,reflections:false});
  const start=Date.now();
  while(!bridge.getStatus().active&&Date.now()-start<18000)await pause(40);
  must(bridge.getStatus().active,'VIEWPORT_NOT_ACTIVE');
  // RC75-HF4: initial viewport can be orthographic. For NVIDIA DLAA, install
  // the first real perspective camera BEFORE Beauty issues its first GPU draw.
  // RC68 A/B behaviour is unchanged; subsequent poses still run in the loop.
  if(dlaaMode)viewport.setDiagnosticCameraPose(qaPose(0,finalProfile));
  bridge.setMode('beauty');bridge.setGridVisible(false);
  await command('record',null,{event:'cylinder-created',objectId:created.objects[0].id,
    sceneRevision:created.revision,msaa4:status.msaa4});
  // RC68 retains exactly 105 camera poses and its five RC67 captures.
  // NVIDIA DLAA uses an independent 24-frame camera sweep, with no
  // reconstructed-HDR/quality capture requirements. SDK/fence evidence is
  // separately validated by run_nvidia_dlaa_gpu_qa.mjs.
  const totalFrames=dlaaMode?24:105;
  for(let i=0;i<totalFrames;i++){
   const pose=qaPose(dlaaMode?Math.min(i*5,104):i,finalProfile);
   const pendingCapture=(!dlaaMode&&QA_CAPTURE_STEPS.includes(i))?
     await command('capture',null,{poseIndex:i,pose}):null;
   if(pendingCapture)must(typeof pendingCapture.captureToken==='string'&&
     pendingCapture.captureToken.startsWith('RW08RC68_'),'CAPTURE_TOKEN_MISSING');
   const before=bridge.getStatus().last?.frameSequence??null;
   viewport.setDiagnosticCameraPose(pose);
   const after=await nextPresent(before);
   must(lastSequence===null||after>lastSequence,'FRAME_SEQUENCE_NOT_MONOTONIC');
   lastSequence=after;
   if(pendingCapture){
    const verified=await command('verify',after,{poseIndex:i,pose,
      captureToken:pendingCapture.captureToken,sceneRevision:created.revision});
    const gpu=verified?.gpuFrameSequence,receipt=verified?.captureReceipt;
    must(Number.isSafeInteger(gpu)&&gpu>=1&&
      receipt===`RW08_RC67_QUALITY_${gpu}_receipt.json`&&
      verified.nativePresentSequence===after,'CAPTURE_GPU_NATIVE_CORRELATION');
    captures.push({gpuFrameSequence:gpu,nativePresentSequence:after,
      captureToken:pendingCapture.captureToken,captureReceipt:receipt,poseIndex:i,pose});
   }
   if([24,64,84,92,104].includes(i))
    await command('record',after,{event:'segment-finished',poseIndex:i,pose});
  }
  must(captures.length===(dlaaMode?0:QA_CAPTURE_STEPS.length),'CAPTURE_COUNT');
  await command('finish',lastSequence,{frames:totalFrames,captures,
   cylinderType:'rw.geometry.cylinder',msaa4:status.msaa4,variant:status.variant,
   dlaaMode,finalProfile});
 }catch(error){
  onError(error);
  try{await command('fail',lastSequence,{reason:String(error?.message||error),captures})}
  catch(e){onError(e)}
 }
 return true;
}
