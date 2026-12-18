/** R8-RC81-HF1: native full-frame presentation telemetry.
 * A full sample is recorded ONLY after the GPU fence-backed Present receipt
 * has been accepted by the viewport ACK. This is end-to-end native frame
 * latency, NOT a D3D12 hardware timestamp and NOT requestAnimationFrame Hz.
 * Overlay-only presents never count as rendered Beauty frames.
 */
export function createNativeViewportPerfMeter({windowMs=1500,idleMs=900}={}){
 if(!Number.isFinite(windowMs)||windowMs<100||!Number.isFinite(idleMs)||idleMs<100)
  throw Error('RW08_PERF_WINDOW_INVALID');
 let full=[],overlay=[],lastFullMs=null,lastFullAt=null,lastOverlayAt=null;
 function prune(now){
  const floor=now-windowMs;
  full=full.filter(s=>s.at>=floor);
  overlay=overlay.filter(t=>t>=floor);
 }
 function record({at,frameMs,overlayOnly=false}){
  if(!Number.isFinite(at)||!Number.isFinite(frameMs)||frameMs<0)
   throw Error('RW08_PERF_SAMPLE_INVALID');
  prune(at);
  if(overlayOnly){overlay.push(at);lastOverlayAt=at;}
  else{full.push({at,ms:frameMs});lastFullAt=at;lastFullMs=frameMs;}
 }
 function snapshot(at){
  if(!Number.isFinite(at))throw Error('RW08_PERF_TIME_INVALID');
  prune(at);
  const idle=lastFullAt===null||at-lastFullAt>idleMs;
  const n=full.length;
  const span=n>=2?full[n-1].at-full[0].at:0;
  const fullFps=!idle&&n>=2&&span>0?(n-1)*1000/span:null;
  const meanMs=n?full.reduce((total,s)=>total+s.ms,0)/n:null;
  return {idle,fullFps,meanMs,lastFullMs,fullSamples:n,overlaySamples:overlay.length,
   lastFullAgeMs:lastFullAt===null?null:Math.max(0,at-lastFullAt),
   lastOverlayAgeMs:lastOverlayAt===null?null:Math.max(0,at-lastOverlayAt)};
 }
 return {record,snapshot,reset(){full=[];overlay=[];lastFullMs=null;lastFullAt=null;lastOverlayAt=null;}};
}

export function nativeBeautyAaLabel(effects={}){
 if(effects?.dlssSr===true)return 'DLSS SR Quality';
 if(effects?.dlaa===true)return 'DLAA';
 if(effects?.aa===true)return 'Spatial AA';
 return 'AA Off';
}

/** Completion rate across a bounded run of sequential, ACK-confirmed frames.
 * Includes JS/IPC, native scene preparation, GPU fence and presentation.
 * It must never be presented as GPU-only shader execution time.
 */
export function summarizeNativePhases(records){
 // Optional CPU wall-clock phase evidence from the Windows native host.
 // Each stage reports separately because stages overlap and must not be summed.
 const names=['rustSceneCpuMs','nativePrepareCpuMs','beautyGpuMs','nativeRecordCpuMs','rasterFenceWaitCpuMs','producerCopyWaitCpuMs',
  'dxgiPresentCallMs','wryStaMs','rustPublishMs','rustTotalMs'];
 const summary={};
 for(const name of names){
  const valid=(records||[]).map(r=>r?.[name])
   .filter(v=>typeof v==='number'&&Number.isFinite(v)&&v>=0&&v<30000);
  if(valid.length)summary[name]=valid.reduce((a,b)=>a+b,0)/valid.length;
 }
 return summary;
}

export function summarizeNativeBenchmark(samples,elapsedMs,aa,phases=[]){
 if(!Array.isArray(samples)||!samples.length||!Number.isFinite(elapsedMs)||elapsedMs<=0)
  throw Error('RW08_BENCH_SAMPLES_INVALID');
 if(samples.some(v=>!Number.isFinite(v)||v<0))throw Error('RW08_BENCH_LATENCY_INVALID');
 const ordered=[...samples].sort((a,b)=>a-b);
 const meanMs=samples.reduce((a,b)=>a+b,0)/samples.length;
 return {aa,frames:samples.length,elapsedMs,fps:samples.length*1000/elapsedMs,
  meanMs,p95Ms:ordered[Math.ceil(ordered.length*.95)-1],
  phaseAverages:summarizeNativePhases(phases),
  scope:'ACK-confirmed full native frames; includes JS/IPC, GPU fence and Present (not GPU-only)'};
}
