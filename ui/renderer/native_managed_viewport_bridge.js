import {isTextureDraft,projectTextureDraft} from '../material_texture_live.js';
/** RC82-S3 — STATE commands only. No JS-driven frame/PRESENT/ACK loop.
 * RW_KERNEL_GPU C++ owns its worker, temporal history and native benchmark.
 * Polling stats (4Hz) is telemetry, never a render trigger.
 */
import {nativeViewportState} from './native_viewport_camera.js';
import {validateNativePreview,validateNativeGizmoLines,validateNativeDirectGeometryPreview} from './native_interaction_frame.js';
import {validateNativeBeautyAppearance} from './native_beauty_input.js';
import {nativeTextureTransport,nativeSceneMaterialInput,requiresComposition,FINAL_SNAPSHOT_MAP_INPUTS,rtTextureView} from './native_base_color_input.js';
import {isMaterialAwareMode} from './visual_mode_policy.js';
import {normalizeModeEffects} from '../viewport_effects.js';
import {nativeBeautyAaLabel} from './native_viewport_perf_meter.js';

export function createRwGpuManagedViewportBridge({invoke,host,viewport,
 selection=()=>[],getAppearance=()=>null,getMaterialPreview=()=>null,getTextureDrafts=()=>null,getEnvironmentRotation=()=>0,
 getEnvironmentAssetId=()=>'',getEffects=()=>({}),getRtQualityPreset=()=> 'BALANCED',getRtQualityDepth=()=>3,getRtQualityScale=()=>100,getRtQualityTargetSpp=()=>128,getRtDiagnosticView=()=>0,getRtInteractiveIntent=()=>null,getRtRenderProfile=()=> 'PROGRESSIVE_RT',getSmoothAngle=()=>25,
 onStatus=()=>{},onNativeOnlyDeployment=()=>{},deviceScale=()=>globalThis.devicePixelRatio||1}={}){
 if(typeof invoke!=='function'||!host||!viewport)throw Error('RC82_S3_INPUT_INVALID');
 let enabled=false,active=false,disposed=false,busy=false,epoch=0,flushed=0,queued=false;
 let unavailableReconstructions=[];
 const runtimeReconstructionSelected=()=>unavailableReconstructions.some(d=>d.id===getRtInteractiveIntent()?.reconstruction);
 let progressiveAvailable=false,startupMode=null,progressiveState="NOT_OPEN",progressiveDiagnostic="";
 let progressiveFrameState="NOT_SELECTED",progressiveFrameDiagnostic="";
 // RT-STARTUP-1: watchdog is armed by the *observed native stage*, not by
 // clicking a mode or constructing the scene. Long cold DXR prepare is not
 // misreported as a 15-second DirectComposition first-Present failure.
 let firstFrameWatchStage='',firstFrameWatchSince=0,lastFramePollTime=0;
 const resetFirstFrameWatch=()=>{firstFrameWatchStage='';firstFrameWatchSince=0;lastFramePollTime=0;};
 const firstFrameTimeout=diagnostic=>{
  const stage=diagnostic==='RW_RT5_FRAME_PENDING_WAIT_VISUAL'?'WAIT_VISUAL':
   diagnostic==='RW_RT5_FRAME_PENDING_PUBLISHING'?'PUBLISHING':'PREPARING';
  const now=Date.now();
  // A suspended/hidden WebView cannot prove an unresponsive GPU stage.
  if(stage!==firstFrameWatchStage || (lastFramePollTime>0 && now-lastFramePollTime>2500)){
   firstFrameWatchStage=stage;firstFrameWatchSince=now;
  }
  lastFramePollTime=now;
  const limit=stage==='WAIT_VISUAL'?15000:stage==='PUBLISHING'?45000:120000;
  if(now-firstFrameWatchSince<limit)return '';
  return stage==='WAIT_VISUAL'?'RW_RT5_FRAME_FIRST_PRESENT_TIMEOUT_15000MS:WAIT_VISUAL':
   stage==='PUBLISHING'?'RW_RT5_FRAME_PUBLISH_TIMEOUT_45000MS':
   'RW_RT5_FRAME_PREPARATION_TIMEOUT_120000MS';
 };
 let progressiveRasterFallback=false,progressiveRasterFailure="";
 let mode='solid',gridVisible=true,transientTransforms=[],transientGeometry=null;
 let poll=null,resizeTimer=null,last=null,lastError='',stats=null,benchmark=null;
 let lastAccepted=0,previousPollTime=0,previousPollFrames=0;
 let statsPollBusy=false;
 // Only direct geometry deformation requires temporary Raster; ordinary transforms stay DXR.
 const temporaryRaster=()=>mode==='beauty-progressive'&&transientGeometry!==null;
 const renderMode=()=>progressiveRasterFallback||temporaryRaster()?'beauty':mode;
 const status=(reason)=>{
  const perf=perfSnapshot();
  // A queued/accepted editor update is not a native accumulation sample.
  // Only a fresh stats poll (or its native frame-error receipt) may update SPP.
  if(!['NATIVE_STATS','PRESENT_OK','RT_PENDING'].includes(reason) &&
     !(reason==='GPU_ERROR'&&progressiveFrameState==='FAILED'))perf.rtTelemetry=null;
  onStatus({reason,enabled,active,mode,renderMode:renderMode(),directPreviewRaster:temporaryRaster(),
   progressiveRasterFallback,progressiveRasterFailure,gridVisible,last,lastError,
   progressiveState,progressiveDiagnostic,progressiveFrameState,progressiveFrameDiagnostic,unavailableReconstructions,
   presentHz:null,perf});
 };
 function perfSnapshot(){
  const running=stats?.benchmarkActive===true;
  const finished=stats?.benchmarkDone===true&&!running;
  const aa=nativeBeautyAaLabel(getEffects(mode));
  return {fullFps:null,lastFullMs:stats?.lastFrameMs??null,
   meanMs:stats?.lastFrameMs??null,fullSamples:stats?.acceptedFrames??0,
   // PROG-SPP-2: Only native DComp receipts describe accumulation. The JS
   // viewport update epoch is NOT the accumulation epoch; never fabricate a
   // zero-epoch PENDING receipt on camera, grid or other UI events.
   rtTelemetry:mode==='beauty-progressive'&&!temporaryRaster()&&!progressiveRasterFallback?
     (stats?.rtProgress??null):null,
   rtAppliedProfile:stats?.rtAppliedProfile??null,rtAppliedProfileSequence:stats?.rtAppliedProfileSequence??null,
   benchmark:running?{running:true,aa,frames:stats?.benchmarkFrames??0}:
    finished?{running:false,aa,fps:stats?.benchmarkFps??null,
     frames:stats?.benchmarkFrames??0,scope:'NATIVE C++ E2E: zero per-frame JS IPC',
     phaseAverages:{beautyGpuMs:stats?.averageGpuMs,
      nativePresentCallMs:stats?.averagePresentMs}}:
    benchmark?{running:false,aa,error:benchmark}:null};
 }
 function buildInput(){
  const vp=nativeViewportState(host,viewport,epoch,{deviceScale:deviceScale()});
  const v=vp.camera.view;
  const actualMode=renderMode();
  const materialPreview=isMaterialAwareMode(actualMode)?getMaterialPreview():null;
  const appearance=isMaterialAwareMode(actualMode)?validateNativeBeautyAppearance(getAppearance(materialPreview)):null;
  const rtIntent=actualMode==='beauty-progressive'?getRtInteractiveIntent():null;
  const textureDrafts=getTextureDrafts();
  const renderedTextures=materialPreview&&isTextureDraft(materialPreview.changes)?{...projectTextureDraft(textureDrafts,materialPreview.id,materialPreview.changes),...(textureDrafts?.generatorSources?{generatorSources:textureDrafts.generatorSources}:{}),...(textureDrafts?.materialComposition?{materialComposition:textureDrafts.materialComposition,compositionProject:textureDrafts.compositionProject}:{}),...(textureDrafts?.surfaceProject?{surfaceProject:textureDrafts.surfaceProject}:{})}:textureDrafts;
  const graphRequired=requiresComposition(renderedTextures,appearance??{assignments:Object.fromEntries((renderedTextures?.compositionProject?.assignments??[]).map(a=>[a.objectId,a.materialId]))});
  const baseColorTextures=actualMode==='beauty'||actualMode==='beauty-progressive'&&(graphRequired||rtTextureView(getRtRenderProfile(),getRtDiagnosticView(),rtIntent))?nativeSceneMaterialInput(renderedTextures,appearance,FINAL_SNAPSHOT_MAP_INPUTS,materialPreview,true):null;
  const compositionRequired=graphRequired||!!baseColorTextures?.compositionScene;
  const configured=normalizeModeEffects(actualMode,getEffects(actualMode));
  const effects=appearance?.lighting?.mode==='HDRI'&&configured.shadows?
    normalizeModeEffects(mode,{...configured,shadows:false}):configured;
  return {width:vp.rect.width,height:vp.rect.height,left:vp.rect.x,top:vp.rect.y,
   viewportEpoch:vp.epoch,mode:actualMode,viewProjection:vp.camera.viewProjectionD3D,
   cameraView:v,cameraProjection:vp.camera.projection,
   cameraPosition:appearance?[0,1,2].map(i=>-(v[4*i]*v[12]+v[4*i+1]*v[13]+v[4*i+2]*v[14])):null,
   grid:gridVisible,selectionIds:selection(),
   previewTransforms:validateNativePreview(transientTransforms),
   previewGeometry:validateNativeDirectGeometryPreview(transientGeometry),
   gizmoLines:validateNativeGizmoLines(viewport.getNativeGizmoLines?.({deviceScale:deviceScale()})||[]),
   appearance,...(compositionRequired?{compositionRequired:true}:{}),...(materialPreview?{materialPreviewActive:true}:{}),...nativeTextureTransport(baseColorTextures),rtRenderProfile:getRtRenderProfile(),rtQualityPreset:getRtQualityPreset(),rtQualityDepth:getRtQualityDepth(),rtQualityScalePercent:getRtQualityScale(),rtQualityTargetSpp:getRtQualityTargetSpp(),rtDiagnosticView:getRtDiagnosticView(),rtReconstruction:rtIntent,smoothAngleDegrees:getSmoothAngle(),environmentRotationDeg:appearance?getEnvironmentRotation():0,
   environmentAssetId:appearance?getEnvironmentAssetId():'',effects};
 }
 function queue(){
  if(disposed||!enabled)return;
  epoch++;queued=true;
  if(!busy)queueMicrotask(flush);
 }
 async function flush(){
  if(busy||disposed||!enabled||!queued)return;
  if(host.clientWidth<=0||host.clientHeight<=0||document.hidden)return;
  busy=true;
  try{
   while(queued&&!disposed&&enabled){
    queued=false;
    const input=buildInput();
    const result=await invoke('rw_gpu_managed_update',{input});
    if(result?.contract!=='rw.gpu.managed-update/1')throw Error('RC82_S3_UPDATE_RECEIPT_INVALID');
    last={...result,drawCalls:result.instanceCount*(mode==='solid-wire'?2:1),
      effectsApplied:normalizeModeEffects(input.mode,getEffects(input.mode)),frameSequence:stats?.acceptedFrames??0,
      nvidiaDlaaApplied:stats?.lastDlaa===true,nvidiaSrApplied:stats?.lastSr===true};
    flushed=input.viewportEpoch;active=true;lastError='';
    viewport.setExternalRendererActive(true);
    if(input.mode==='beauty-progressive'){
     const rt=await invoke('rw_gpu_managed_rt_status');
     if(rt?.contract!=='rw.gpu.rt5-status/1'||rt.state!=='READY')
      throw Error('RW_RT5_B_PROGRESSIVE_NOT_READY_AFTER_UPDATE:'+String(rt?.diagnostic||'NO_NATIVE_STATUS'));
     unavailableReconstructions=rt.unavailableReconstructions||[];progressiveState=rt.state;progressiveDiagnostic=rt.diagnostic||'';
    }
    status('SESSION_UPDATED');
   }
  }catch(error){
   lastError=String(error?.message||error);
   // Do not publish a fake Progressive success. Keep a visible persistent
   // error and explicitly restore the last Raster selection after a failed
   // editor update; never destroy the native session or its Wry visual.
   if(mode==='beauty-progressive'&&!temporaryRaster()&&!progressiveRasterFallback){
    progressiveDiagnostic=lastError;
    try{
     const rt=await invoke('rw_gpu_managed_rt_status');
     if(rt?.contract==='rw.gpu.rt5-status/1'){
      unavailableReconstructions=rt.unavailableReconstructions||[];progressiveState=rt.state;
      progressiveAvailable=rt.selectable===true;
      progressiveDiagnostic=rt.diagnostic||lastError;
     }
    }catch{/* preserve original typed native error */}
    // Object Scale can emit rapidly superseded transient transforms. A single
    // rejected PREVIEW update is not proof of DXR device loss. Keep the user's
    // requested Progressive mode and the last published frame until the next
    // transform/commit update. A failure after preview completion remains fatal.
    const previewTransient=transientTransforms.length>0&&transientGeometry===null;
    const hardDeviceError=/DEVICE_REMOVED|DEVICE_HUNG|DXGI_ERROR|RT5_FRAME_OUTPUT_FAILED|RT_SELECT|GPU_DEVICE_LOST/i.test(lastError);
    if(previewTransient&&!hardDeviceError&&progressiveState==='READY'){
     progressiveFrameDiagnostic='RW_RT6_TRANSFORM_PREVIEW_UPDATE_REJECTED:'+lastError;
     status('RT_TRANSFORM_PREVIEW_RETRY');return;
    }
    if(runtimeReconstructionSelected()){progressiveFrameState='FAILED';progressiveFrameDiagnostic=lastError;status('GPU_ERROR');return;}
    progressiveRasterFallback=true;progressiveRasterFailure=lastError;
    progressiveFrameState='FAILED';progressiveFrameDiagnostic=lastError;queued=true;
   }
   status('GPU_ERROR');
  }finally{busy=false;if(queued&&!disposed&&enabled)queueMicrotask(flush);}
 }
 async function pollStats(){
  if(disposed||!enabled||document.hidden||statsPollBusy)return;
  statsPollBusy=true;
  const requestedMode=mode;
  try{
   const next=await invoke('rw_gpu_managed_stats');
   if(disposed||!enabled||requestedMode!==mode)return;
   if(next?.contract!=='rw.gpu.managed-stats/1')throw Error('RC82_S3_STATS_RECEIPT_INVALID');
   stats=next;
   if(mode==='beauty-progressive'&&!temporaryRaster()&&!progressiveRasterFallback){
    // RT5-B2: a READY DXR/NRD pipeline is not proof of even one DComp Present.
    progressiveFrameState=next.progressiveFrameState||'UNKNOWN';
    progressiveFrameDiagnostic=next.progressiveFrameDiagnostic||'RW_RT5_FRAME_STATUS_NOT_REPORTED';
    // Native GPU_PREPARE / visual wait / publish are distinct lifecycle stages.
    // Failure receipts always take precedence over the phase watchdog.
    const timedOut=progressiveFrameState==='PENDING'?
      firstFrameTimeout(progressiveFrameDiagnostic):'';
    const stale=Boolean(timedOut);
    if(progressiveFrameState!=='PENDING')resetFirstFrameWatch();
    if(progressiveFrameState==='FAILED'||progressiveFrameState==='UNKNOWN'||stale){
     // A transient Scale update can fail during drag without a lost device.
     // Do not permanently change View Mode before the authoritative commit.
     if(transientTransforms.length>0&&transientGeometry===null&&!stale){
      progressiveFrameDiagnostic='RW_RT6_TRANSIENT_TRANSFORM_FRAME_REJECTED:'+progressiveFrameDiagnostic;
      status('RT_TRANSFORM_PREVIEW_RETRY');return;
     }
     lastError=stale?timedOut:
       'RW_RT5_FRAME_OUTPUT_FAILED:'+progressiveFrameDiagnostic;
     progressiveDiagnostic=lastError;
     // Preserve the DComp visual and restore a real raster snapshot;
     // never falsely label the last valid image as an RT Present.
     if(runtimeReconstructionSelected()){
      try{const rt=await invoke('rw_gpu_managed_rt_status');unavailableReconstructions=rt.unavailableReconstructions||[];}catch{/* preserve frame error */}
      status('GPU_ERROR');return;
     }
     progressiveRasterFallback=true;progressiveRasterFailure=lastError;
    progressiveFrameState='FAILED';progressiveFrameDiagnostic=lastError;queued=true;
     status('GPU_ERROR');queue();return;
    }
    if(progressiveFrameState==='PENDING' && firstFrameWatchSince>0 &&
       Date.now()-firstFrameWatchSince>=2500){status('RT_PENDING');return;}
   }
   if(next.acceptedFrames!==lastAccepted){
    lastAccepted=next.acceptedFrames;
    if(last){last={...last,frameSequence:lastAccepted,
      nvidiaDlaaApplied:next.lastDlaa,nvidiaSrApplied:next.lastSr};}
    status('PRESENT_OK');
   }else status('NATIVE_STATS');
  }catch(e){
   const reason=String(e?.message||e);
   if(!reason.includes('SESSION_MISSING')){lastError=reason;status('GPU_ERROR');}
  }finally{statsPollBusy=false;}
 }
 async function start(){
  if(disposed)return false;
  const probe=await invoke('rw_gpu_managed_status');
  if(probe?.contract!=='rw.gpu.managed-status/1'||!probe.enabled)return false;
  // Must run before queue/flush: native-only cannot submit QA000 without NRD.
  if(probe.nativeOnly===true)onNativeOnlyDeployment();
  enabled=true;
  progressiveAvailable=probe.progressiveAvailable===true;
  startupMode=probe.startupProgressive===true&&progressiveAvailable?'beauty-progressive':
    (probe.startupBeauty===true?'beauty':null);
  if(startupMode){mode=startupMode;resetFirstFrameWatch();}
  document.documentElement.classList.add('rw08-native-viewport');
  viewport.setExternalRendererActive(true);
  queue();
  await flush();
  if(lastError)throw Error(lastError);
  // First frame opens the real hardware session. Probe it; do not label a
  // command-line flag or a missing module as DXR/NRD hardware READY.
  const rt=await invoke('rw_gpu_managed_rt_status');
  if(rt?.contract!=='rw.gpu.rt5-status/1')throw Error('RW_RT5_B_STATUS_CONTRACT_MISSING');
  unavailableReconstructions=rt.unavailableReconstructions||[];progressiveState=rt.state;progressiveDiagnostic=rt.diagnostic||'';
  progressiveAvailable=rt.selectable===true;
  poll=setInterval(pollStats,250);
  status('NATIVE_SCHEDULER_READY');
  return true;
 }
 async function stop(){
  if(disposed)return;
  disposed=true;enabled=false;queued=false;
  if(poll!==null){clearInterval(poll);poll=null;}
  if(resizeTimer!==null){clearTimeout(resizeTimer);resizeTimer=null;}
  for(let i=0;i<200&&busy;i++)await new Promise(resolve=>setTimeout(resolve,10));
  if(busy)throw Error('RC82_S3_STOP_UPDATE_BUSY');
  await invoke('rw_gpu_managed_stop');
  active=false;
  document.documentElement.classList.remove('rw08-native-viewport');
  viewport.setExternalRendererActive(false);
 }
 function captureHdrRoi({u,v,size}){
  if(!enabled||!active||mode!=='beauty-progressive'||renderMode()!=='beauty-progressive'||
     progressiveFrameState!=='PRESENTED')
    return Promise.reject(Error('RW_PFC2D_PROGRESSIVE_DXR_NOT_PRESENTED'));
  if(!Number.isFinite(u)||!Number.isFinite(v)||u<0||u>1||v<0||v>1||![64,128,256].includes(size))
    return Promise.reject(Error('RW_PFC2D_INVALID_ROI'));
  return invoke('rw_gpu_managed_capture_hdr_roi',{centerU:u,centerV:v,size});
 }
 function startBenchmark(){
  if(!enabled||!active||mode!=='beauty')throw Error('RC82_S3_BENCH_REQUIRES_NATIVE_BEAUTY');
  if(busy||queued)throw Error('RC82_S3_BENCH_REQUIRES_IDLE_STATE');
  benchmark=null;
  invoke('rw_gpu_managed_benchmark').then(()=>status('BENCH_STARTED'))
    .catch(e=>{benchmark='BENCH ABORTED: '+String(e?.message||e);status('GPU_ERROR');});
 }
 function setMode(next){
  if(!['solid','wire','depth','solid-wire','solid-feature','hidden-line','x-ray','ghost','clay','beauty','beauty-progressive'].includes(next))
   throw Error('RW08_I5_MODE_UNSUPPORTED');
  if(next==='beauty-progressive'&&!progressiveAvailable)
   throw Error('RW_RT5_B_PROGRESSIVE_UNAVAILABLE:'+progressiveDiagnostic);
  if(next==='beauty-progressive'&&(mode!=='beauty-progressive'||progressiveRasterFallback)){
   resetFirstFrameWatch();
   progressiveFrameState='PENDING';progressiveFrameDiagnostic='RW_RT5_FRAME_WAITING_FOR_FIRST_PRESENT';
  }
  // Selection retry is explicit; preserve chosen View Mode on native DXR errors.
  progressiveRasterFallback=false;progressiveRasterFailure='';
  mode=next;stats=null;lastAccepted=0;queue();
 }
 function setGridVisible(value){if(typeof value!=='boolean')throw Error('RC82_S3_GRID_INVALID');
  if(gridVisible!==value){gridVisible=value;queue();}}
 function scheduleResize(){if(!enabled)return;
  if(resizeTimer!==null)clearTimeout(resizeTimer);
  resizeTimer=setTimeout(()=>{resizeTimer=null;queue();},120);
 }
 function resetAfterDirectPreview(wasRaster){
  if(wasRaster&&!temporaryRaster()&&!progressiveRasterFallback&&mode==='beauty-progressive'){
   resetFirstFrameWatch();progressiveFrameState='PENDING';
   progressiveFrameDiagnostic='RW_RT6_DIRECT_PREVIEW_PROGRESSIVE_RESUMING';stats=null;lastAccepted=0;
  }
 }
 function setTransformPreview(items){transientTransforms=validateNativePreview(items);queue();}
 function clearTransformPreview(){
  const wasTransient=transientTransforms.length>0;
  transientTransforms=[];
  if(wasTransient&&mode==='beauty-progressive'&&!progressiveRasterFallback){
   resetFirstFrameWatch();progressiveFrameState='PENDING';
   progressiveFrameDiagnostic='RW_RT6_TRANSFORM_COMMIT_PROGRESSIVE_RESUMING';
  }
  queue();
 }
 function setDirectFormPreview(geometry,transforms){
  const g=validateNativeDirectGeometryPreview(geometry);
  const t=validateNativePreview(transforms);
  if(!g||t.length!==1||t[0].id!==g.objectId)throw Error('RW08_I6C_DIRECT_PREVIEW_TRANSFORM_MISMATCH');
  transientGeometry=g;transientTransforms=t;queue();
 }
 function clearDirectFormPreview(){const was=temporaryRaster();transientGeometry=null;transientTransforms=[];
  resetAfterDirectPreview(was);queue();}
 return {start,stop,startBenchmark,captureHdrRoi,setMode,setGridVisible,
  schedule:queue,scheduleCamera:queue,scheduleOverlay:queue,scheduleResize,
  setTransformPreview,clearTransformPreview,setDirectFormPreview,clearDirectFormPreview,
  getStatus:()=>({enabled,active,mode,renderMode:renderMode(),progressiveRasterFallback,progressiveRasterFailure,
   gridVisible,last,lastError,presentHz:null,
    viewModes:['solid','wire','depth','solid-wire','solid-feature','hidden-line','x-ray','ghost','clay','beauty',...(progressiveAvailable?['beauty-progressive']:[])],
    startupMode,progressiveState,progressiveDiagnostic,progressiveFrameState,progressiveFrameDiagnostic,unavailableReconstructions,
    perf:perfSnapshot()})};
}
