import {decodeNativeGpuBinaryFrame} from './native_gpu_binary_frame.js';
/** RW_KERNEL_GPU public status/selection interface. No DXR or OptiX imports.
 * Consumers can swap a finished backend by ID; incomplete GPU backends
 * cannot disrupt the established WebGL2 viewport.
 */
export async function gpuBackends(invoke){
 if(typeof invoke!=='function')throw Error('RW_GPU_INVOKE_REQUIRED');
 const value=await invoke('native_gpu_backends');
 if(value?.contract!=='rw.kernel.gpu.registry/1'||!Array.isArray(value.backends))throw Error('RW_GPU_REGISTRY_RESPONSE_INVALID');
 return value;
}
/** Resolve a hardware renderer using its public registry contract, not the
 * application's knowledge of a DLL. Preserve original probe/load diagnostics. */
export function requireHardwareGpuBackend(catalog,backendId='dxr'){
 if(!/^[a-z0-9-]{1,64}$/.test(backendId))throw Error('RW_GPU_BACKEND_ID_INVALID');
 const backend=catalog?.backends?.find(b=>b?.id===backendId);
 if(backend?.moduleLoaded&&backend.hardwareRtSupported)return backend;
 const details=backend
  ? `moduleLoaded=${Boolean(backend.moduleLoaded)};hardwareRtSupported=${Boolean(backend.hardwareRtSupported)};pipelineReady=${Boolean(backend.pipelineReady)};diagnostic=${String(backend.diagnostic||'none').slice(0,500)}`
  : `backend=${backendId};diagnostic=BACKEND_NOT_REGISTERED`;
 throw Error(`RW_GPU_NO_HARDWARE_BACKEND: ${details}`);
}
export async function selectGpuBackend(invoke,backendId){
 if(typeof invoke!=='function')throw Error('RW_GPU_INVOKE_REQUIRED');
 if(!/^[a-z0-9-]{1,64}$/.test(backendId))throw Error('RW_GPU_BACKEND_ID_INVALID');
 return invoke('native_gpu_select_backend',{backendId});
}
export async function nativeGpuScenePlan(invoke){
 if(typeof invoke!=='function')throw Error('RW_GPU_INVOKE_REQUIRED');
 return invoke('native_gpu_scene_plan');
}

/** Hardware AS diagnostic only, not backend activation or a Beauty frame. */
export async function nativeGpuBuildScene(invoke,backendId){
 if(typeof invoke!=='function')throw Error('RW_GPU_INVOKE_REQUIRED');
 if(!/^[a-z0-9-]{1,64}$/.test(backendId))throw Error('RW_GPU_BACKEND_ID_INVALID');
 await invoke('native_beauty_prepare_scene');
 const result=await invoke('native_gpu_build_scene',{backendId});
 if(result?.contract!=='rw.kernel.gpu.build/1'||result.hardwareUploadComplete!==true||result.pipelineReady!==false)
  throw Error('RW_GPU_BUILD_RESULT_INVALID');
 return result;
}

/** Explicit first DXR frame, separate from the established Beauty backend.
 * This request carries no triangles or DXR handles over IPC.
 */
export async function nativeGpuDebugFrame(invoke,backendId){
 if(typeof invoke!=='function')throw Error('RW_GPU_INVOKE_REQUIRED');
 if(!/^[a-z0-9-]{1,64}$/.test(backendId))throw Error('RW_GPU_BACKEND_ID_INVALID');
 await invoke('native_beauty_prepare_scene');
 const frame=await invoke('native_gpu_render_debug_frame',{backendId});
 if(frame?.contract!=='rw.kernel.gpu.debug-frame/1'||frame.backendId!==backendId||
   frame.width!==320||frame.height!==240||frame.samples!==1||
   !Array.isArray(frame.rgba8)||frame.rgba8.length!==320*240*4||
   !Number.isFinite(frame.fenceCompletedValue)||frame.fenceCompletedValue<1)
  throw Error('RW_GPU_DEBUG_FRAME_INVALID');
 return frame;
}

/** N1.2b: compact, host-agnostic native session API. The host transfers no
 * geometry, device pointers or D3D objects: only status and RGBA8 frames.
 */
export async function startNativeGpuSession(invoke,backendId,targetSamples=16){
 if(typeof invoke!=='function')throw Error('RW_GPU_INVOKE_REQUIRED');
 if(!/^[a-z0-9-]{1,64}$/.test(backendId))throw Error('RW_GPU_BACKEND_ID_INVALID');
 if(!Number.isInteger(targetSamples)||targetSamples<1||targetSamples>32)throw Error('RW_GPU_SESSION_SAMPLES_INVALID');
 await invoke('native_beauty_prepare_scene');
 const result=await invoke('native_gpu_session_start',{backendId,targetSamples});
 if(result?.contract!=='rw.kernel.gpu.session/1'||result.backendId!==backendId||
    result.width!==320||result.height!==240||result.targetSamples!==targetSamples||
    result.phase!=='running'||!Number.isSafeInteger(result.generation))throw Error('RW_GPU_SESSION_START_INVALID');
 return result;
}
export async function nextNativeGpuSessionFrame(invoke,session){
 const frame=await invoke('native_gpu_session_step');
 if(frame?.contract!=='rw.kernel.gpu.session-frame/1'||frame.backendId!==session.backendId||
    frame.generation!==session.generation||frame.documentRevision!==session.documentRevision||
    frame.width!==session.width||frame.height!==session.height||
    !Number.isInteger(frame.samples)||frame.samples<1||frame.samples>session.targetSamples||
    frame.targetSamples!==session.targetSamples||frame.completed!==(frame.samples===session.targetSamples)||
    !Array.isArray(frame.rgba8)||frame.rgba8.length!==frame.width*frame.height*4||
    !Number.isFinite(frame.fenceCompletedValue)||frame.fenceCompletedValue<1 ||
    frame.sceneBuilds!==1||!Number.isInteger(frame.blasBuilt)||frame.blasBuilt<1||frame.tlasBuilds!==1)
   throw Error('RW_GPU_SESSION_FRAME_INVALID');
 return frame;
}
export async function cancelNativeGpuSession(invoke){
 if(typeof invoke!=='function')throw Error('RW_GPU_INVOKE_REQUIRED');
 return invoke('native_gpu_session_cancel');
}

/** N1.3a transform-only TLAS rebuild diagnostic. Three RGBA8 images are from
 * one GPU scene: before, moved instance, and camera-only change. No Mesh IPC.
 */
export async function nativeGpuIncrementalDiagnostic(invoke,backendId){
 if(typeof invoke!=='function')throw Error('RW_GPU_INVOKE_REQUIRED');
 if(!/^[a-z0-9-]{1,64}$/.test(backendId))throw Error('RW_GPU_BACKEND_ID_INVALID');
 await invoke('native_beauty_prepare_scene');
 const data=await invoke('native_gpu_incremental_diagnostic',{backendId});
 const validImage=frame=>frame?.contract==='rw.kernel.gpu.debug-frame/1'&&
  frame.backendId===backendId&&frame.width===320&&frame.height===240&&
  frame.samples===1&&Array.isArray(frame.rgba8)&&frame.rgba8.length===320*240*4&&
  Number.isFinite(frame.fenceCompletedValue)&&frame.fenceCompletedValue>=1;
 if(data?.contract!=='rw.kernel.gpu.incremental/1'||data.backendId!==backendId||
    data.sceneBuilds!==1||!Number.isInteger(data.blasBuilt)||data.blasBuilt<1||
    data.update?.contract!=='rw.kernel.gpu.incremental-update/1'||
    data.update.blasRebuilt!==0||data.update.tlasBuilds!==2||
    data.cameraOnlyTlasBuilds!==2||data.update.transformRevision!==1||
    !Number.isInteger(data.transformChangedPixels)||data.transformChangedPixels<1||
    !Number.isInteger(data.cameraChangedPixels)||data.cameraChangedPixels<1||
    !Number.isFinite(data.update.fenceCompletedValue)||data.update.fenceCompletedValue<1||
    !validImage(data.before)||!validImage(data.afterTransform)||!validImage(data.afterCamera))
  throw Error('RW_GPU_INCREMENTAL_DIAGNOSTIC_INVALID');
 return data;
}


/** R6-RC18: working Beauty view. Only compact orbit values and finished RGBA8
 * frames cross IPC as binary ArrayBuffer; no geometry, DXR handles or JS-side BLAS construction.
 */
export async function startNativeBeautyRender(invoke,backendId,targetSamples=16,dimensions={width:640,height:480}){
 if(typeof invoke!=='function')throw Error('RW_GPU_BEAUTY_NATIVE_ONLY');
 if(!/^[a-z0-9-]{1,64}$/.test(backendId))throw Error('RW_GPU_BACKEND_ID_INVALID');
 if(!Number.isInteger(targetSamples)||targetSamples<1||targetSamples>32)
  throw Error('RW_GPU_BEAUTY_SAMPLE_BUDGET_INVALID');
 if(!Number.isInteger(dimensions.width)||!Number.isInteger(dimensions.height)||
    dimensions.width<1||dimensions.height<1||dimensions.width>2048||dimensions.height>2048||
    dimensions.width*dimensions.height>2073600)
  throw Error('RW_GPU_BEAUTY_FRAME_DIMENSIONS_INVALID');
 const session=await invoke('native_gpu_beauty_session_start',{backendId,targetSamples,...dimensions});
 if(session?.contract!=='rw.kernel.gpu.session/1'||session.backendId!==backendId||
    session.width!==dimensions.width||session.height!==dimensions.height||session.phase!=='running'||
    !Number.isSafeInteger(session.generation)||session.targetSamples!==targetSamples)
  throw Error('RW_GPU_BEAUTY_SESSION_CONTRACT_INVALID');
 return session;
}
export async function nextNativeBeautyFrame(invoke,session,view,maxSamples=null,renderSize=null){
 if(maxSamples!==null&&(!Number.isInteger(maxSamples)||maxSamples<1||maxSamples>4))
  throw Error('RW_GPU_BATCH_BUDGET_INVALID');
 if(typeof invoke!=='function')throw Error('RW_GPU_BEAUTY_NATIVE_ONLY');
 const orbit={yaw:view?.yaw,pitch:view?.pitch,zoom:view?.zoom,pan:view?.pan,
   projection:view?.projection,width:view?.width,height:view?.height};
 if(![orbit.yaw,orbit.pitch,orbit.zoom,orbit.width,orbit.height,...(Array.isArray(orbit.pan)?orbit.pan:[])]
    .every(Number.isFinite)||!['ortho','persp'].includes(orbit.projection)||
    !Array.isArray(orbit.pan)||orbit.pan.length!==2||orbit.zoom<=0||orbit.width<1||orbit.height<1)
  throw Error('RW_GPU_BEAUTY_VIEW_INVALID');
 if(renderSize && (!Number.isInteger(renderSize.width)||!Number.isInteger(renderSize.height)||
    renderSize.width<1||renderSize.height<1||renderSize.width>2048||renderSize.height>2048||
    renderSize.width*renderSize.height>2073600))
  throw Error('RW_GPU_OUTPUT_SIZE_INVALID');
 const sizeArgs=renderSize?{renderWidth:renderSize.width,renderHeight:renderSize.height}:{};
 const args=maxSamples===null?{view:orbit,generation:session.generation,...sizeArgs}:
  {view:orbit,maxSamples,generation:session.generation,...sizeArgs};
 const binary=await invoke('native_gpu_beauty_session_step_binary',args);
 const frame=decodeNativeGpuBinaryFrame(binary);
 if(frame?.contract!=='rw.kernel.gpu.session-frame/1'||frame.backendId!==session.backendId||
    frame.generation!==session.generation||frame.width!==(renderSize?.width??session.width)||
    frame.height!==(renderSize?.height??session.height)||frame.samples<1||frame.samples>session.targetSamples||
    frame.targetSamples!==session.targetSamples||!(frame.rgba8 instanceof Uint8ClampedArray)||
    frame.rgba8.length!==frame.width*frame.height*4||frame.fenceCompletedValue<1||
    frame.sceneBuilds<1||frame.blasBuilt<1||frame.tlasBuilds<1||
    !['debug','pbr-studio-hdr','pbr-lights'].includes(frame.shadingMode))
  throw Error('RW_GPU_BEAUTY_FRAME_CONTRACT_INVALID');
 return frame;
}
