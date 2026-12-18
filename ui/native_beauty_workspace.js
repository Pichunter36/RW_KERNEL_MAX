/** RW 0.7 native-only viewport integration.
 * The old WebGL navigation substitution is removed. This uses binary ArrayBuffer for displayed RGBA8 frames. The DXR backend
 * accumulates HDR on GPU with one readback per presentation batch (v2 backend).
 * No mesh or GPU-specific type belongs to the editor UI.
 */
import {gpuBackends,requireHardwareGpuBackend,startNativeBeautyRender,nextNativeBeautyFrame,cancelNativeGpuSession} from './native_gpu_backend_bridge.js';
import {prepareNativeBeautyScene,createNativeBeautyAppearance} from './native_beauty_bridge.js';
import {nativeGpuQualityFrameSize} from './viewport_projection.js';
import {createGpuViewportTrace,parseDxrStageCpuTimes,parseDxrLightTransport,recommendNativeSampleBatch} from './native_gpu_trace.js';
import {shouldPresentSupersededNativeFrame} from './native_gpu_camera_presentation.js';
import {createNativePresentMeter} from './native_gpu_present_meter.js';

export function createNativeBeautyWorkspace(host,{invoke,viewport,lightingStore,materialStore,message=()=>{},onModeChange=()=>{}}){
 const panel=document.createElement('section');
 panel.className='rw-native-beauty rw-native-viewport-mode';
 panel.hidden=true;panel.setAttribute('aria-label','Native GPU renderer surface');
 panel.innerHTML='<div class="rw-native-beauty-canvas"><canvas width="640" height="480" data-beauty-image hidden></canvas></div><span class="rw-native-live-status" role="status" aria-live="polite" data-beauty-status></span>';
 host.appendChild(panel);
 const image=panel.querySelector('[data-beauty-image]');
 const status=panel.querySelector('[data-beauty-status]');
 let active=false,session=null,busy=false,pending=false,starting=false,serial=0;
 let sceneRevision=null,appearanceEpoch=0,appliedAppearanceEpoch=0;
 let lastFrame=null,cameraEpoch=0,resizeTimer=null,qualityTimer=null;
 let drawnCameraEpoch=-1,lastCameraKey=null,lastCameraAt=0,lastPresentedAt=0;
 let stationarySampleBudget=1;
 const trace=createGpuViewportTrace();
 const presentationMeter=createNativePresentMeter();
 const clock=()=>globalThis.performance?.now?.()??Date.now();
 const cameraKey=()=>{const v=viewport.getView();return JSON.stringify([v.yaw,v.pitch,v.zoom,v.pan,v.projection,v.width,v.height]);};
 const isNative=()=>!panel.hidden;
 function setViewMode(mode){const native=mode==='native';panel.hidden=!native;
  host.dataset.renderMode=native?'native':'realtime';
  viewport.setNativeActive?.(native);onModeChange(mode);}
 const setStatus=text=>{status.textContent=text;};
 const frameSize=(moving=true)=>{const v=viewport.getView();
  return nativeGpuQualityFrameSize(v.width,v.height,moving);};
 function draw(frame){
  const ctx=image.getContext('2d');if(!ctx)throw Error('RW_GPU_BEAUTY_CANVAS_UNAVAILABLE');
  if(image.width!==frame.width||image.height!==frame.height){image.width=frame.width;image.height=frame.height;}
  ctx.putImageData(new ImageData(frame.rgba8,frame.width,frame.height),0,0);
  image.hidden=false;
  // Do not keep the multi-megabyte JSON pixel array in UI inspection state.
  const {rgba8:discardedPixels,...metadata}=frame;
  lastFrame=metadata;
  setStatus(`Native GPU · ${frame.samples}/${frame.targetSamples} · ${frame.shadingMode}`);
  panel.classList.remove('rw-native-updating');
 }
 async function pump(){
  if(busy||!active||!session)return;
  busy=true;const run=serial;
  try{
   while(active&&serial===run&&pending){
    pending=false;
    if(appearanceEpoch!==appliedAppearanceEpoch){
     const epoch=appearanceEpoch;
     // PBR changes use the resident GPU scene: DO NOT prepare/rebuild geometry.
     await invoke('native_beauty_set_appearance',{
      appearance:createNativeBeautyAppearance(lightingStore,materialStore)});
     if(!active||serial!==run)break;
     appliedAppearanceEpoch=epoch;
    }
    const originalCameraEpoch=cameraEpoch;
    const submittedView=viewport.getView();
    const submittedCameraAt=lastCameraAt;
    // When the camera has not yet produced an image, submit one sample for
    // responsiveness; after that batch stationary refinement to reduce IPC.
    const moving=clock()-lastCameraAt<180;
    const desiredSize=frameSize(moving);
    const budget=moving?1:(drawnCameraEpoch===cameraEpoch?stationarySampleBudget:1);
    const requestedAt=clock();
    trace.note('gpuStepsSubmitted');
    const frame=await nextNativeBeautyFrame(invoke,session,submittedView,budget,desiredSize);
    const invokeRoundtripMs=clock()-requestedAt;
    if(!active||serial!==run)break;
    const superseded=originalCameraEpoch!==cameraEpoch;
    const frameAgeMs=clock()-requestedAt;
    const displayable=!superseded||shouldPresentSupersededNativeFrame(submittedView,viewport.getView(),frameAgeMs);
    if(displayable){
     const paintStart=clock();draw(frame);const paintEnd=clock();
     trace.push({cameraEpoch:originalCameraEpoch,currentCameraEpoch:cameraEpoch,cameraSuperseded:superseded,
      frameAgeMs:+(paintEnd-requestedAt).toFixed(3),projection:submittedView.projection,
      width:frame.width,height:frame.height,samples:frame.samples,batchSamples:frame.trace?.batchSamples??1,
      sceneBuilds:frame.sceneBuilds,blasBuilt:frame.blasBuilt,tlasBuilds:frame.tlasBuilds,
      fenceCompletedValue:frame.fenceCompletedValue,
      ipcRoundtripMs:+invokeRoundtripMs.toFixed(3),canvasPaintMs:+(paintEnd-paintStart).toFixed(3),
      inputToPresentMs:submittedCameraAt?+(paintEnd-submittedCameraAt).toFixed(3):null,
      presentIntervalMs:lastPresentedAt?+(paintEnd-lastPresentedAt).toFixed(3):null,
      kernelGpu:frame.trace??null,dxrCpuStages:parseDxrStageCpuTimes(frame.diagnostic),
      gpuAccumulation:frame.trace?.gpuAccumulation===true,
      dxrLightTransport:parseDxrLightTransport(frame.diagnostic),
      nativeBackendDiagnostic:frame.diagnostic,binaryFrameBytes:frame.binaryFrameBytes,
      hostAndTransportRemainderMs:+Math.max(0,invokeRoundtripMs-(frame.trace?.totalMs??0)).toFixed(3)});
     presentationMeter.record(paintEnd,{renderWidth:frame.width,renderHeight:frame.height,
      viewportWidth:submittedView.width,viewportHeight:submittedView.height,dpr:globalThis.devicePixelRatio||1});
     lastPresentedAt=paintEnd;drawnCameraEpoch=originalCameraEpoch;
     stationarySampleBudget=recommendNativeSampleBatch(frame.trace,invokeRoundtripMs);
     if(superseded){
      // A recent DXR frame keeps motion visible. Only the most recent camera
      // may accumulate stationary samples; the next GPU request uses it.
      pending=true;setStatus('Native GPU · moving');
     }else if(!frame.completed)pending=true;
    }else{
     trace.note('supersededFramesDiscarded');
     pending=true;setStatus('Native GPU · camera updating');
    }
   }
  }catch(error){
   if(active&&serial===run){
    const code=String(error);
    if(code.includes('RW_GPU_BEAUTY_APPEARANCE_SUPERSEDED')){
     pending=true;
    }else if(/RW_GPU_BEAUTY_(DOCUMENT_CHANGED|SCENE_STALE|APPEARANCE_STALE)/.test(code)){
     try{
      await prepareNativeBeautyScene(invoke,lightingStore,materialStore);
      if(active&&serial===run){session=await startNativeBeautyRender(invoke,session.backendId,16,frameSize());
       appliedAppearanceEpoch=appearanceEpoch;pending=true;}
     }catch(recovery){if(active&&serial===run)await markNativeError(recovery);}
    }else await markNativeError(error);
   }
  }finally{busy=false;if(active&&pending)void pump();}
 }
 async function markNativeError(error){
  active=false;pending=false;session=null;trace.fail(error);presentationMeter.reset();
  // Do not silently activate WebGL. NATIVE GPU remains the selected mode,
  // with explicit diagnostic until the user selects REALTIME or retries.
  panel.classList.add('rw-native-failed');
  setStatus('Native GPU unavailable · '+String(error));
  message('NATIVE GPU · '+String(error),true);
  await cancelNativeGpuSession(invoke).catch(()=>{});
 }
 async function start(){
  if(!invoke){setViewMode('native');setStatus('Native GPU requires Windows Tauri');return;}
  if(starting||active)return;
  starting=true;const run=++serial;setViewMode('native');
  panel.classList.remove('rw-native-failed');panel.classList.add('rw-native-updating');
  image.hidden=true;lastFrame=null;lastPresentedAt=0;
  lastCameraKey=cameraKey();lastCameraAt=clock();drawnCameraEpoch=-1;stationarySampleBudget=1;
  if(qualityTimer!==null)clearTimeout(qualityTimer);
  qualityTimer=setTimeout(()=>{qualityTimer=null;
   if(active&&isNative()){pending=true;if(!busy)void pump();}
  },190);
  trace.clear();presentationMeter.reset();setStatus('Preparing Native GPU…');
  try{
   const catalog=await gpuBackends(invoke);
   const backend=requireHardwareGpuBackend(catalog,'dxr');
   const epoch=appearanceEpoch;
   await prepareNativeBeautyScene(invoke,lightingStore,materialStore);
   if(serial!==run)return;
   session=await startNativeBeautyRender(invoke,backend.id,16,frameSize(true));
   if(serial!==run){await cancelNativeGpuSession(invoke);return;}
   appliedAppearanceEpoch=epoch;
   sceneRevision=session.documentRevision;active=true;pending=true;
  }catch(error){if(serial===run)await markNativeError(error);}
  finally{starting=false;if(active)void pump();}
 }
 function invalidate(){if(active){pending=true;panel.classList.add('rw-native-updating');
  if(!busy)void pump();}}
 function notifyDocument(revision){if(sceneRevision!==revision){sceneRevision=revision;invalidate();}}
 function notifyCamera(){if(!isNative())return;
  const next=cameraKey();
  if(next===lastCameraKey)return; // preset notification with identical camera
  lastCameraKey=next;lastCameraAt=clock();cameraEpoch++;trace.note('cameraEvents');
  if(qualityTimer!==null)clearTimeout(qualityTimer);
  qualityTimer=setTimeout(()=>{qualityTimer=null;
   if(active&&isNative()){pending=true;if(!busy)void pump();}
  },190);
  setStatus('Native GPU · camera updating');invalidate();
  // No 110 ms idle timer and NO Realtime/WebGL frame substitution.
 }
 function notifyAppearance(){appearanceEpoch++;invalidate();}
 async function stop({close=true}={}){
  ++serial;active=false;pending=false;session=null;starting=false;
  presentationMeter.reset();
  if(resizeTimer!==null){clearTimeout(resizeTimer);resizeTimer=null;}
  if(qualityTimer!==null){clearTimeout(qualityTimer);qualityTimer=null;}
  panel.classList.remove('rw-native-updating','rw-native-failed');
  if(close)setViewMode('realtime');
  setStatus('Native GPU inactive');
  if(invoke)await cancelNativeGpuSession(invoke).catch(()=>{});
 }
 function notifyResize(){if(!isNative())return;
  if(resizeTimer!==null)clearTimeout(resizeTimer);
  resizeTimer=setTimeout(()=>{resizeTimer=null;
   if(!isNative()||!active)return;
   // v2 changes GPU output only; retains scene, AS, RTPSO and device.
   pending=true;if(!busy)void pump();
  },230);
 }
 const unsubscribe=viewport.subscribeCameraChange?.(notifyCamera)||(()=>{});
 const observer=typeof ResizeObserver!=='undefined'?new ResizeObserver(notifyResize):null;
 observer?.observe(host);
 return {show(){if(!active)void start();},toggle(){if(!active)void start();else void stop({close:true});},start,stop,
   isOpen:isNative,notifyDocument,notifyCamera,notifyAppearance,
   getSnapshot:()=>({active,starting,sceneRevision,frame:lastFrame}),
   getTrace:()=>trace.snapshot(),clearTrace:()=>trace.clear(),
   getPresentationMetrics:()=>presentationMeter.snapshot(clock()),
   dispose(){unsubscribe();observer?.disconnect();void stop({close:true});panel.remove();}};
}
