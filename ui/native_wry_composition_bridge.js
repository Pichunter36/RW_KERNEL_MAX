/** RC18 P4: ONE ordinary Tauri invoke path; renderer owns no document or UI.
 * The existing WebGL canvas becomes an interaction-only overlay ONLY after a
 * successful native DXR present with zero pixel readback. No RC17 shims.
 */
import {computeViewportProjection} from './viewport_projection.js';
import {wryGpuTargetSize,WRY_QUALITY_MODES} from './native_wry_quality_policy.js';
import {nativeGpuHardwareMs,wryGpuSampleCount} from './native_wry_gpu_timing.js';
import {isWryViewportPresentable} from './native_wry_viewport_lifecycle.js';

export function wryNativeFrameInput(viewport,host,{deviceScale=1,qualityMode='auto',interactive=false,submitMs=null}={}) {
 if(!isWryViewportPresentable(host))throw Error('RC18_WRY_VIEWPORT_SUSPENDED');
 const rect=host.getBoundingClientRect();
 const cssWidth=Math.max(1,host.clientWidth||rect.width);
 const cssHeight=Math.max(1,host.clientHeight||rect.height);
 const scale=Number(deviceScale);
 // WebGL interaction canvas currently caps DPR at 2. Do not silently present
 // a differently scaled DXR visual when the monitor/zoom exceeds that limit.
 if(!Number.isFinite(scale)||scale<0.5||scale>2){
  throw Error('RC18_WRY_DPI_OUTSIDE_SUPPORTED_RANGE');
 }
 // The canvas projection uses clientWidth/clientHeight in CSS layout units.
 // DComp, however, covers the actual painted CSS border box, which may be
 // stretched by WebView zoom or a layout transform. Mixing these spaces
 // shifts the native image progressively as the window grows.
 const physicalCssWidth=Number(rect.width),physicalCssHeight=Number(rect.height);
 if(!Number.isFinite(physicalCssWidth)||!Number.isFinite(physicalCssHeight)||
    physicalCssWidth<=0||physicalCssHeight<=0){
  throw Error('RC18_WRY_VIEWPORT_PHYSICAL_BOUNDS_INVALID');
 }
 const viewWidth=Math.max(1,Math.round(physicalCssWidth*scale));
 const viewHeight=Math.max(1,Math.round(physicalCssHeight*scale));
 if(viewWidth>8192||viewHeight>8192){
  throw Error('RC18_WRY_VIEWPORT_EXCEEDS_NATIVE_BUDGET');
 }
 // P18: bounded D3D12 output is promoted to the full physical viewport by
 // Wry's IDCompositionScaleTransform. There is no WebGL substitution at 4K.
 // Use floor on the downscale to guarantee <= 2,073,600 pixels even when
 // fractional aspect ratios would round both axes upward.
 // RT aspect must follow the WebGL projection's CSS layout aspect,
 // NOT the composed border-box aspect. DComp's independent X/Y scales
 // apply the final CSS-to-HWND stretch after the native projection.
 const cameraPixelsWidth=Math.max(1,Math.round(cssWidth*scale));
 const cameraPixelsHeight=Math.max(1,Math.round(cssHeight*scale));
 const render=wryGpuTargetSize(cameraPixelsWidth,cameraPixelsHeight,
   {mode:qualityMode,interactive,submitMs});
 const width=render.width,height=render.height;
 const {info}=computeViewportProjection({...viewport.getView(),width:cssWidth,height:cssHeight});
 return {
  width,height,viewWidth,viewHeight,
  left:Math.round(rect.left*scale),top:Math.round(rect.top*scale),
  // Native DXR C++ defines orthographic verticalHalfSpan = length(camera_up).
  // WebGL/HTML already uses info.verticalHalfSpan = CSS height/(2*k).
  // Passing a unit up vector made DXR ~27.78x larger at zoom=1 while the
  // WebGL gizmo and selection bounds stayed correctly scaled. Direction is
  // still unit up for perspective; no GPU wire/ABI changes are required.
  camera:{origin:info.origin,target:info.focus,
   up:info.projection==='ortho'
    ? info.up.map(component=>component*info.verticalHalfSpan)
    : info.up,
   projection:info.projection==='ortho'?1:0},
 };
}

// Native overlay activation requires the *complete* GPU result, not a partial
// or stale JSON response. Production authority remains in Rust DocumentState.
export function assertNativeWryPresent(report,args,currentRevision=null,requireBeauty=false){
 const gpu=report?.gpu;
 if(report?.contract!=='rw.kernel.max.wry-native-frame/0.1'||
    gpu?.contract!=='rw.kernel.gpu.d3d12-composition-present/0.1'||
    gpu?.transferredPixelBytes!==0||
    gpu?.width!==args.width||gpu?.height!==args.height||
    (report.viewportWidth!=null&&report.viewportWidth!==args.viewWidth)||
    (report.viewportHeight!=null&&report.viewportHeight!==args.viewHeight)||
    !Number.isSafeInteger(report.documentRevision)||report.documentRevision<1||
    !Number.isSafeInteger(gpu?.fenceCompletedValue)||gpu.fenceCompletedValue<1||
    !Number.isSafeInteger(gpu?.samples)||gpu.samples<1||
    (args.sampleCount!==undefined&&gpu.samples!==args.sampleCount)){
  throw Error('RC18_WRY_NATIVE_PRESENT_NOT_CONFIRMED');
 }
 if(requireBeauty&&(
     !['pbr-studio-hdr','pbr-lights'].includes(report.shadingMode)||
     !Number.isSafeInteger(report.appearanceRevision)||report.appearanceRevision<1)){
  throw Error('RC18_WRY_PBR_PRESENT_NOT_CONFIRMED');
 }
 if(currentRevision!==null&&report.documentRevision!==currentRevision){
  throw Error('RC18_WRY_FRAME_STALE_RELATIVE_TO_DOCUMENT');
 }
 return true;
}

export function createNativeWryCompositionBridge({invoke,viewport,host,onStatus=()=>{},deviceScale=()=>globalThis.devicePixelRatio||1,currentRevision=()=>null,getAppearance=null}) {
 let enabled=false,active=false,disposed=false,pending=false,inFlight=false,suspended=false,budgetSuspended=false;
 let previewItems=[];let previousPresentAt=0,rollingPresentHz=null,lastInvokeMs=null;
 let generation=0,resizeTimer=null,settleTimer=null;
 let qualityMode='auto',interactionActive=false,lastHardwareMs=null;
 let lastError='',lastFrame=null;
 let captureRequest=null,captureSequence=0;
 const notify=(reason)=>onStatus({enabled,active,reason,lastFrame,presentHz:rollingPresentHz,invokeMs:lastInvokeMs,
  qualityMode,interactive:interactionActive,hardwareGpuMs:lastHardwareMs});
 async function drain(){
  if(disposed||!enabled||inFlight||!pending||resizeTimer!==null||suspended)return;
  if(!isWryViewportPresentable(host)){suspended=true;notify('VIEWPORT_PAUSED');return;}
  pending=false;inFlight=true;
  const requestGeneration=generation;
  const invokedAt=Date.now();
  try {
   const args=wryNativeFrameInput(viewport,host,{deviceScale:deviceScale(),qualityMode,
    interactive:interactionActive});
   args.sampleCount=wryGpuSampleCount({mode:qualityMode,interactive:interactionActive,
    gpuMs:lastHardwareMs==null?null:lastHardwareMs/Math.max(1,lastFrame?.gpu?.samples||1)});
   // Preview material/lighting metadata only. Mesh geometry remains Rust-owned.
   const appearance=getAppearance?.();
   if(appearance!==null&&appearance!==undefined)args.appearance=appearance;
   if(previewItems.length)args.previewItems=previewItems.map(x=>({...x}));
   const activeCapture=captureRequest;
   if(activeCapture)args.captureRequest={requestId:activeCapture.id,
      centerU:activeCapture.u,centerV:activeCapture.v,size:activeCapture.size};
   const report=await invoke('rc18_wry_native_frame',args);
   if(disposed||!enabled)return; // in-flight completion after Close/Dispose
   if(!isWryViewportPresentable(host)){suspended=true;pending=true;notify('VIEWPORT_PAUSED');return;}
   if(requestGeneration!==generation){
    // Never attribute ROI samples from an obsolete camera to a newer view.
    if(activeCapture && captureRequest===activeCapture){
      captureRequest=null;
      activeCapture.reject(Error('RW_PFC2C_CAMERA_CHANGED_DURING_CAPTURE'));
    }
    pending=true;notify('FRAME_SUPERSEDED');return;
   }
   assertNativeWryPresent(report,args,currentRevision(),appearance!=null);
   lastFrame=report;lastError='';
   if(activeCapture && captureRequest===activeCapture){
      captureRequest=null;
      const result=report.captureReport;
      if(result?.status==='FENCED_CAPTURE')activeCapture.resolve(result);
      else activeCapture.reject(Error(result?.error||'RW_PFC2C_CAPTURE_RESULT_MISSING'));
   }
   lastHardwareMs=nativeGpuHardwareMs(report);
   budgetSuspended=false;
   const now=Date.now();lastInvokeMs=now-invokedAt;
   if(previousPresentAt>0){const dt=now-previousPresentAt; if(dt>0&&dt<3000){const hz=1000/dt;rollingPresentHz=rollingPresentHz==null?hz:rollingPresentHz*.7+hz*.3;}}
   previousPresentAt=now;
   if(!active){active=true;document.documentElement.classList.add('rw-wry-native');viewport.setNativeActive(true);}
   notify('PRESENT_OK');
  }catch(error){
   if(disposed)return;
   // An obsolete request may fail because its dimensions/camera were replaced.
   // Do not poison the current rendering session with its old error.
   if(requestGeneration!==generation){pending=true;notify('FRAME_SUPERSEDED');return;}
   lastError=String(error?.message||error);
   // Busy/resize failures retry this same capture. Other failures are
   // surfaced to the user, never silently marked as successful.
   if(captureRequest && !/RC18_WRY_(GPU_PRESENT_BUSY|RESIZE_SETTLING|SCENE_PREPARATION_BUSY)/.test(lastError)){
     captureRequest.reject(Error(lastError));captureRequest=null;
   }
   if(lastError.includes('RC18_WRY_VIEWPORT_EXCEEDS_NATIVE_BUDGET')){
    // Only EXTREME (>8192px) native viewports use a nonfatal fallback.
    // Ordinary 4K is scaled in DirectComposition, not WebGL.
    budgetSuspended=true;pending=false;
    if(active){active=false;document.documentElement.classList.remove('rw-wry-native');viewport.setNativeActive(false);}
    notify('VIEWPORT_BUDGET_LIMITED');return;
   }
   if(lastError.includes('RC18_WRY_VIEWPORT_SUSPENDED')||!isWryViewportPresentable(host)){
    suspended=true;pending=true;notify('VIEWPORT_PAUSED');return;
   }
   // Document edit while GPU was working is normal. Requeue the latest
   // revision instead of displaying a stale native frame or fatal error.
   if(lastError.includes('RC18_WRY_FRAME_STALE_RELATIVE_TO_DOCUMENT')||
      lastError.includes('RC18_WRY_DOCUMENT_STALE_BEFORE_OPEN')||
      lastError.includes('RC18_WRY_FRAME_SUPERSEDED_BEFORE_PRESENT')||
      lastError.includes('RC18_WRY_DOCUMENT_STALE_BEFORE_PRESENT')||
      lastError.includes('RC18_WRY_DOCUMENT_CHANGED_DURING_PRESENT')){
    // Revision churn is routine during pointerup. The previous native visual
    // remains attached: keep its last valid pixels until the new Present.
    // Deactivating the WebGL overlay here briefly exposes an empty viewport.
    pending=true;notify('SCENE_STALE');return;
   }
   if(lastError.includes('RC18_WRY_SCENE_PREPARATION_BUSY')||
      lastError.includes('RC18_WRY_GPU_PRESENT_BUSY')||
      lastError.includes('RC18_WRY_RESIZE_SETTLING')){
    // Another GPU scene rebuild is already running. Avoid a microtask spin
    // while preserving the newest camera/document intent.
    pending=true;notify('SCENE_PREPARING');
    await new Promise(resolve=>setTimeout(resolve,40));
    return;
   }
   const emptyScene=lastError.includes('RC18_WRY_NO_RENDERABLE_OBJECTS');
   if(active){active=false;document.documentElement.classList.remove('rw-wry-native');viewport.setNativeActive(false);}
   // No silent backend substitution: show the reason whenever DXR stops.
   notify(emptyScene?'EMPTY_SCENE':'GPU_ERROR: '+lastError);
  }finally{
   inFlight=false;
   if(pending&&!disposed&&!suspended)queueMicrotask(drain);
  }
 }
 function captureHdrRoi({u,v,size=128}={}){
  if(disposed||!enabled||!active)return Promise.reject(Error('RW_PFC2C_WRY_NATIVE_NOT_ACTIVE'));
  if(captureRequest)return Promise.reject(Error('RW_PFC2C_CAPTURE_ALREADY_PENDING'));
  if(!Number.isFinite(u)||!Number.isFinite(v)||u<0||u>1||v<0||v>1||![64,128,256].includes(size))
   return Promise.reject(Error('RW_PFC2C_ROI_INVALID'));
  return new Promise((resolve,reject)=>{
    captureRequest={id:++captureSequence,u,v,size,resolve,reject};
    schedule({interactive:false});
  });
 }
 function schedule({interactive=true}={}){
  if(disposed||!enabled)return;
  if(interactive){
   interactionActive=true;
   if(settleTimer!==null)clearTimeout(settleTimer);
   // After movement stops, refine SAMPLES without changing GPU dimensions.
   settleTimer=setTimeout(()=>{
    settleTimer=null;if(disposed||!enabled)return;
    interactionActive=false;schedule({interactive:false});
   },280);
  }
  generation++;pending=true;
  if(budgetSuspended)return;
  if(!isWryViewportPresentable(host)){suspended=true;notify('VIEWPORT_PAUSED');return;}
  suspended=false;queueMicrotask(drain);
 }
 // Native resize events are a burst. Supersede the old frame immediately,
 // but make exactly ONE native request after the last window/layout change.
 function scheduleResize(){
  if(disposed||!enabled)return;
  budgetSuspended=false;generation++;pending=true;
  if(resizeTimer!==null){clearTimeout(resizeTimer);resizeTimer=null;}
  if(settleTimer!==null){clearTimeout(settleTimer);settleTimer=null;}
  interactionActive=false;
  if(!isWryViewportPresentable(host)){suspended=true;notify('VIEWPORT_PAUSED');return;}
  suspended=false;
  resizeTimer=setTimeout(()=>{resizeTimer=null;queueMicrotask(drain);},350);
 }
 async function start(){
  if(!invoke||disposed)return false;
  try{
   // The patched Wry creation callback may be queued after Tauri setup.
   // A compiled feature alone is never sufficient to activate native DXR.
   for(let attempt=0;attempt<15&&!disposed;attempt++){
    const status=await invoke('rc18_wry_native_status');
    if(disposed)return false;
    if(status?.contract!=='rw.kernel.max.wry-native-status/0.1'){
     throw Error('RC18_WRY_STATUS_CONTRACT_INVALID');
    }
    if(status.enabled===true){
     enabled=true;notify('NATIVE_WRY_VERIFIED');schedule({interactive:false});return true;
    }
    if(status.compiled!==true)return false; // ordinary non-native Tauri
    if(status.controllerState!=='PENDING'){
     throw Error('RC18_WRY_CONTROLLER_'+String(status.controllerState||'UNVERIFIED'));
    }
    await new Promise(resolve=>setTimeout(resolve,40));
   }
   if(!disposed)throw Error('RC18_WRY_CONTROLLER_PROBE_TIMEOUT');
   return false;
  }catch(error){
   enabled=false;
   lastError=String(error?.message||error);
   notify('GPU_ERROR: '+lastError);
   return false;
  }
 }
function setTransformPreview(items){
  if(disposed)return;
  // Transient authoring overlay: never creates a Document mutation or Undo entry.
  previewItems=(items||[]).map(x=>({id:x.id,position:[...x.position],rotation:[...x.rotation],scale:[...x.scale]}));
  schedule();
 }
 function clearTransformPreview({scheduleFrame=true}={}){
  if(disposed)return;
  previewItems=[];
  if(scheduleFrame)schedule();
 }
 function setQualityMode(next){
  if(!WRY_QUALITY_MODES.includes(next))throw Error('RC18_WRY_QUALITY_MODE_INVALID');
  if(qualityMode===next)return;
  qualityMode=next;interactionActive=false;
  if(settleTimer!==null){clearTimeout(settleTimer);settleTimer=null;}
  notify('QUALITY_MODE_CHANGED');schedule({interactive:false});
 }
 function dispose(){
  if(captureRequest){captureRequest.reject(Error('RW_PFC2C_CAPTURE_CANCELLED'));captureRequest=null;}
  disposed=true;generation++;pending=false;previewItems=[];
  if(settleTimer!==null){clearTimeout(settleTimer);settleTimer=null;}
  if(resizeTimer!==null){clearTimeout(resizeTimer);resizeTimer=null;}
  document.documentElement.classList.remove('rw-wry-native');
  if(active){active=false;viewport.setNativeActive(false);}}
 return {start,schedule,scheduleResize,captureHdrRoi,setTransformPreview,clearTransformPreview,setQualityMode,dispose,getStatus:()=>({enabled,active,lastError,lastFrame,presentHz:rollingPresentHz,invokeMs:lastInvokeMs,budgetSuspended,qualityMode,interactive:interactionActive,hardwareGpuMs:lastHardwareMs})};
}
