/** RW_KERNEL_GPU viewport trace ledger — diagnostics only, no render ownership.
 * Durations are CPU wall-clock measurements; fenceWait is NOT GPU execution
 * timing. Readback bytes are RGBA8; interactive presentation uses bounded binary IPC.
 */
export const GPU_VIEWPORT_TRACE_CONTRACT='rw.kernel.gpu.viewport-trace/0.2';
export function parseDxrStageCpuTimes(diagnostic){
 const output={};
 for(const [key,field] of [['recordCpuMs','recordCpuMs'],
   ['fenceWaitCpuMs','fenceWaitCpuMs'],['readbackCpuMs','readbackCpuMs'],
   ['gpuDispatchMs','gpuDispatchMs']]){
  const token=String(diagnostic||'').split(';').find(part=>part.startsWith(key+'='));
  const value=token?Number(token.slice(key.length+1)):NaN;
  if(Number.isFinite(value)&&value>=0)output[field]=value;
 }
 return output;
}
// Backend feature disclosure is diagnostic metadata, not a promise of speed.
export function parseDxrLightTransport(diagnostic){
 const raw=String(diagnostic||'');
 if(!raw.startsWith('RW_GPU_DXR_GPU_HDR_BATCH_V2;'))return null;
 const tokens=Object.fromEntries(raw.split(';').slice(1).map(part=>part.split('='))
  .filter(entry=>entry.length===2));
 return {shadowRays:tokens.shadows==='1',reflectionBounce:tokens.reflectionBounce==='1',
  worldLights:tokens.worldLights==='1'};
}
export function createGpuViewportTrace(limit=48){
 if(!Number.isInteger(limit)||limit<1||limit>512)throw Error('GPU_TRACE_LIMIT_INVALID');
 const frames=[];let error=null;
 const stats={cameraEvents:0,gpuStepsSubmitted:0,framesPresentedExact:0,
  framesPresentedSuperseded:0,supersededFramesDiscarded:0};
 return {
  note(event){if(!(event in stats))throw Error('GPU_TRACE_EVENT_UNKNOWN: '+event);stats[event]++;},
  push(row){frames.push({...row});if(frames.length>limit)frames.splice(0,frames.length-limit);
   stats[row.cameraSuperseded?'framesPresentedSuperseded':'framesPresentedExact']++;},
  fail(message){error=String(message);},
  clear(){frames.length=0;error=null;for(const key of Object.keys(stats))stats[key]=0;},
  snapshot(){return {contract:GPU_VIEWPORT_TRACE_CONTRACT,transport:'RGBA8_BINARY_V1',
   gpuHardwareTimingAvailable:frames.some(f=>Number.isFinite(f.dxrCpuStages?.gpuDispatchMs)),
   error,stats:{...stats},frames:frames.map(f=>({...f}))};}
 };
}

/** Keep Native presentation responsive: larger CPU/IPC savings must not
 * turn one slow DXR sample into a 4-sample, multi-second UI freeze.
 * All timings are CPU wall measurements; no GPU timestamp assumption.
 */
export function recommendNativeSampleBatch(frameTrace,invokeRoundtripMs){
 const samples=frameTrace?.batchSamples;
 const renderWall=frameTrace?.gpuCallWallMs;
 const fullWall=frameTrace?.totalMs;
 if(!Number.isFinite(samples)||samples<1||!Number.isFinite(renderWall)||renderWall<0||
    !Number.isFinite(fullWall)||fullWall<0||!Number.isFinite(invokeRoundtripMs)||invokeRoundtripMs<0)
  return 1;
 const msPerSample=renderWall/samples;
 const transportMs=Math.max(0,invokeRoundtripMs-fullWall);
 // Keep each batch's estimated DXR wall within ~50ms; batch only when
 // presentation/IPC dominates GPU execution.
 if(msPerSample<=12&&transportMs>=20)return 4;
 if(msPerSample<=24&&transportMs>=12)return 2;
 return 1;
}
