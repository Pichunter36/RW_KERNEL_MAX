/** Validate a REAL post-fence GPU-owned lifetime capture for RT_INTERACTIVE_0A.
 * No screenshot, NRD internal readback or pixel parity is inferred here.
 */
import {readFileSync,writeFileSync,mkdirSync} from 'node:fs';
import {resolve,dirname,join} from 'node:path';
import {fileURLToPath} from 'node:url';
const ROOT=resolve(dirname(fileURLToPath(import.meta.url)),'..');
const requiredPasses=['RAYGEN','VENDOR_PACK','NRD_BRIDGE','COMPOSE','PRESENT_COPY'];
export function validateCapture(data){
 const errors=[];const fail=(msg)=>errors.push(msg);
 if(!data||data.contract!=='RW_GPU_S20F1_LIFETIME_GRAPH_0.1'||
  data.gpuRuntimeMeasured!==true)fail('INVALID_POST_FENCE_GPU_CAPTURE');
 const all=Array.isArray(data?.samples)?data.samples:[];
 const selected=all.filter(s=>s.renderProfile==='INTERACTIVE_RT');
 if(selected.length<2)fail('NEED_AT_LEAST_TWO_INTERACTIVE_POST_FENCE_SNAPSHOTS');
 let continuous=0, reset=0, previous=null;
 for(const s of selected){
  if(!Number.isSafeInteger(s.completedFence)||s.completedFence<=0)fail('INVALID_FENCE');
  if(!Number.isInteger(s.stochasticSampleIndex)||s.stochasticSampleIndex<0)
   fail('STOCHASTIC_SAMPLE_INDEX_NOT_RECORDED');
  if(!Number.isInteger(s.nrdFrameIndex)||s.nrdFrameIndex<0 || ![0,1].includes(s.nrdHistoryReset))
   fail('NRD_TEMPORAL_RECEIPT_NOT_RECORDED');
  if(!s.rayTraced||s.reconstructionBackend!=='NVIDIA_RELAX'||s.diagnosticView!==0)
   fail('INELIGIBLE_INTERACTIVE_BACKEND');
  if(requiredPasses.some(pass=>!s.recordedPasses?.includes(pass)))fail('GPU_PIPELINE_INCOMPLETE');
  if(!Number.isFinite(s.internalWidth)||s.internalWidth<=0 ||
     !Number.isFinite(s.internalHeight)||s.internalHeight<=0)fail('BAD_RT_EXTENT');
  if(s.nrdHistoryReset===0){continuous++;if(s.nrdFrameIndex===0)fail('NRD_CONTINUE_WITH_ZERO_FRAME_INDEX');}
  else {reset++;if(s.nrdFrameIndex!==0)fail('NRD_RESET_NOT_AT_FRAME_ZERO');}
  if(previous){
   if(s.completedFence<=previous.completedFence || s.frameSequence<=previous.frameSequence)
    fail('NONMONOTONIC_FRAME_OR_FENCE');
   // Every accepted INTERACTIVE dispatch increments its independent RNG clock.
   if(s.stochasticSampleIndex<=previous.stochasticSampleIndex &&
      s.resourceGeneration===previous.resourceGeneration)
    fail('STOCHASTIC_FRAME_INDEX_NOT_ADVANCING');
  }
  previous=s;
 }
 if(selected.length>=2&&continuous<1)fail('NO_CONFIRMED_TEMPORAL_CONTINUATION');
 return {contract:'RW_KERNEL_GPU_RT_INTERACTIVE_0A_GPU_ACCEPTANCE_0.1',
  status:errors.length?'FAIL':'PASS',
  measurementKind:'POST_FENCE_PASS_AND_TEMPORAL_RECEIPTS_ONLY',
  gpuRuntimeMeasured:data?.gpuRuntimeMeasured===true,
  pixelParityVerified:false,objectMotionVerified:false,ghostingChecked:false,
  nrdTemporalInternalContentsVerified:false,aliasingApproved:false,
  snapshots: selected.length,temporalContinues:continuous,temporalResets:reset,
  backends:[...new Set(selected.map(s=>s.reconstructionBackend))],
  extents:[...new Set(selected.map(s=>`${s.internalWidth}x${s.internalHeight}`))],
  errors:[...new Set(errors)]};
}
if(process.argv[1]&&resolve(process.argv[1])===fileURLToPath(import.meta.url)){
 const inputArg=process.argv.find(x=>x.startsWith('--in='));
 const inPath=inputArg?resolve(inputArg.slice(5)):join(ROOT,'build','rt_interactive0a_gpu_lifetime.json');
 const output=join(ROOT,'build','rt_interactive0a_gpu_acceptance.json');
 let report;
 try{report=validateCapture(JSON.parse(readFileSync(inPath,'utf8')));}
 catch(err){report={contract:'RW_KERNEL_GPU_RT_INTERACTIVE_0A_GPU_ACCEPTANCE_0.1',
  status:'FAIL',pixelParityVerified:false,aliasingApproved:false,
  errors:[`CAPTURE_NOT_READABLE: ${err.code||err.message}`]};}
 mkdirSync(dirname(output),{recursive:true});
 writeFileSync(output,JSON.stringify(report,null,2)+'\n');
 console.log(`[${report.status}] Interactive GPU receipt -> ${output}`);
 if(report.status!=='PASS'){report.errors.forEach(e=>console.error('[FAIL] '+e));process.exitCode=1;}
}
