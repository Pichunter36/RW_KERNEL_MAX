/** S20F_1: fail-closed validator for Windows POST-FENCE lifetime receipts.
 * This validates REPORTING ONLY, NOT actual shader access, pixel parity, or aliasing.
 */
import {readFileSync,writeFileSync,mkdirSync} from 'node:fs';
import {join,dirname,resolve} from 'node:path';
import {fileURLToPath} from 'node:url';
const root=resolve(dirname(fileURLToPath(import.meta.url)),'..');
const bit={RAYGEN:1,VENDOR_PACK:2,NRD_BRIDGE:4,COMPOSE:8,PRESENT_COPY:16};
const names=['RAYGEN','VENDOR_PACK','NRD_BRIDGE','COMPOSE','PRESENT_COPY'];
const backends=new Set(['NVIDIA_RELAX','NVIDIA_REBLUR','RW_SPATIAL','RAW_FP32']);
const positive=v=>Number.isSafeInteger(v)&&v>0;
export function validateLifetime(data){
 const errors=[];
 if(data?.contract!=='RW_GPU_S20F1_LIFETIME_GRAPH_0.1')errors.push('CONTRACT_MISMATCH');
 if(data?.status!=='MEASURED'||data?.gpuRuntimeMeasured!==true)errors.push('DXGI_RUNTIME_NOT_MEASURED');
 if(data?.resourceLifetimeMeasured!==false||data?.actualShaderAccessMeasured!==false||
    data?.aliasingApproved!==false)errors.push('UNSUPPORTED_LIFETIME_OR_ALIASING_CLAIM');
 if(data?.scope!=='RW_KERNEL_GPU_ONLY_NO_EDITOR_DIAGNOSTIC_UI')errors.push('GPU_SCOPE_INVALID');
 if(!Array.isArray(data?.samples)||!data.samples.length)errors.push('NO_SAMPLES');
 else{
  let lastFence=0,lastFrame=0;
  for(const [i,s] of data.samples.entries()){
   if(!positive(s.frameSequence)||s.frameSequence<=lastFrame||
      !positive(s.completedFence)||s.completedFence<=lastFence)errors.push(`FENCE_OR_FRAME_INVALID:${i}`);
   lastFence=s.completedFence;lastFrame=s.frameSequence;
   if(!positive(s.renderWidth)||!positive(s.renderHeight)||
      !positive(s.internalWidth)||!positive(s.internalHeight)||
      ![50,75,100].includes(s.renderScalePercent))errors.push(`EXTENT_OR_SCALE_INVALID:${i}`);
   else if(s.rayTraced&&(s.internalWidth!==Math.ceil(s.renderWidth*s.renderScalePercent/100)||
           s.internalHeight!==Math.ceil(s.renderHeight*s.renderScalePercent/100)))
    errors.push(`INTERNAL_SCALE_MISMATCH:${i}`);
   if(!Number.isSafeInteger(s.resourceGeneration)||s.resourceGeneration<0)
    errors.push(`GENERATION_INVALID:${i}`);
   if(!Number.isSafeInteger(s.recordedPassMask)||s.recordedPassMask<0||s.recordedPassMask>31||
       !Array.isArray(s.recordedPasses)||
       JSON.stringify(s.recordedPasses)!==JSON.stringify(names.filter(n=>(s.recordedPassMask&bit[n])!==0)))
    errors.push(`PASS_RECEIPTS_INVALID:${i}`);
   if(s.rayTraced){
    if(s.renderProfile!=='PROGRESSIVE_RT'||!backends.has(s.reconstructionBackend)||
       !(s.recordedPassMask&bit.PRESENT_COPY))errors.push(`RT_BACKEND_OR_PASS_INVALID:${i}`);
    const vendor=s.reconstructionBackend.startsWith('NVIDIA_');
    if(!vendor&&(s.recordedPassMask&(bit.NRD_BRIDGE|bit.VENDOR_PACK)))errors.push(`NATIVE_HAS_VENDOR_PASS:${i}`);
    if(vendor && (s.recordedPassMask&bit.RAYGEN) &&
       !(s.recordedPassMask&bit.NRD_BRIDGE))errors.push(`VENDOR_MISSING_NRD_PASS:${i}`);
   }else if(s.renderProfile!=='RASTER'||s.reconstructionBackend!=='NONE'||s.recordedPassMask!==0)
    errors.push(`RASTER_PASS_INVALID:${i}`);
   if(!Number.isSafeInteger(s.trackedAllocationBytes)||s.trackedAllocationBytes<0||
      !Number.isSafeInteger(s.localCurrentUsageBytes)||s.localCurrentUsageBytes<=0||
      !Array.isArray(s.resources)||!s.resources.length)errors.push(`RESOURCE_LIST_INVALID:${i}`);
   else{
    const seen=new Set();let total=0;
    for(const r of s.resources){
     if(typeof r.name!=='string'||!r.name||seen.has(r.name)||!positive(r.allocationBytes))
      errors.push(`RESOURCE_BAD_NAME_OR_SIZE:${i}`);
     seen.add(r.name);total+=r.allocationBytes;
     if(!['RT_SHARED_INTEGRATOR','RASTER_SESSION'].includes(r.owner)||
        r.aliasingApproved!==false||r.firstWriteVerified!==false||r.lastReadVerified!==false||
        r.accessEvidence!=='SOURCE_CONSERVATIVE_BOUND_NOT_SAMPLED'||
        !r.bindingScope||!r.allocationLifetime||!r.signalLifetime||
        !r.firstBindingCandidate||!r.lastBindingCandidate)
      errors.push(`RESOURCE_RISK_MISLABELED:${i}:${r.name}`);
    }
    if(total!==s.trackedAllocationBytes)errors.push(`RESOURCE_TOTAL_MISMATCH:${i}`);
   }
  }
 }
 return {contract:'RW_GPU_S20F1_LIFETIME_ACCEPTANCE_0.1',status:errors.length?'FAIL':'PASS',
  checkKind:'POST_FENCE_RECORDING_AND_CONSERVATIVE_OWNERSHIP_ONLY',
  resourceLifetimeMeasured:false,pixelParityVerified:false,aliasingApproved:false,
  samples:Array.isArray(data?.samples)?data.samples.length:0,errors};
}
if(process.argv[1]&&resolve(process.argv[1])===fileURLToPath(import.meta.url)){
 const src=process.argv.find(v=>v.startsWith('--in='))?.slice(5)||join(root,'build','s20f1_gpu_lifetime.json');
 const out=process.argv.find(v=>v.startsWith('--out='))?.slice(6)||join(root,'build','s20f1_gpu_lifetime_acceptance.json');
 let report;
 try{report=validateLifetime(JSON.parse(readFileSync(resolve(src),'utf8')));}
 catch(e){report={contract:'RW_GPU_S20F1_LIFETIME_ACCEPTANCE_0.1',status:'FAIL',errors:['CAPTURE_READ_FAILED:'+e.message]};}
 mkdirSync(dirname(resolve(out)),{recursive:true});writeFileSync(resolve(out),JSON.stringify(report,null,2)+'\n');
 console.log(`[${report.status}] S20F_1 lifetime capture acceptance JSON: ${out}`);
 for(const e of report.errors??[])console.error('[FAIL] '+e);
 if(report.status!=='PASS')process.exitCode=1;
}
