/** Validate an ACTUAL Windows telemetry JSON; this is not GPU visual acceptance. */
import {readFileSync,writeFileSync,mkdirSync} from 'node:fs';
import {join,dirname,resolve} from 'node:path';
import {fileURLToPath} from 'node:url';
const root=resolve(dirname(fileURLToPath(import.meta.url)),'..');
export function validateCapture(data){
 const errors=[];
 if(data?.contract!=='RW_GPU_S20F0B_D3D12_MEMORY_0.1')errors.push('CONTRACT_MISMATCH');
 if(data?.gpuRuntimeMeasured!==true||data?.status!=='MEASURED')errors.push('DXGI_NOT_MEASURED');
 if(data?.trackedAllocationIsTotalVram!==false||data?.resourceLifetimeMeasured!==false)
  errors.push('MEMORY_SCOPE_MISLABELED');
 if(!Array.isArray(data?.samples)||data.samples.length===0)errors.push('NO_SAMPLES');
 else {
  let previousFence=0;
  for(const [index,s] of data.samples.entries()){
   if(!Number.isSafeInteger(s.completedFence)||s.completedFence<=0||s.completedFence<previousFence)
    errors.push(`FENCE_INVALID:${index}`);
   previousFence=s.completedFence;
   if(!Number.isSafeInteger(s.trackedAllocationBytes)||s.trackedAllocationBytes<0||
      !Array.isArray(s.resources)||s.trackedResourceCount!==s.resources.length)
    errors.push(`TRACKED_RESOURCE_INVALID:${index}`);
   if(!s.local||!Number.isSafeInteger(s.local.budgetBytes)||s.local.budgetBytes<=0||
      !Number.isSafeInteger(s.local.currentUsageBytes)||s.local.currentUsageBytes<0)
    errors.push(`DXGI_LOCAL_INVALID:${index}`);
   if(s.resources?.some(r=>!r.name||!Number.isSafeInteger(r.allocationBytes)||r.allocationBytes<=0))
    errors.push(`RESOURCE_RECORD_INVALID:${index}`);
  }
 }
 return {contract:'RW_GPU_S20F0B_CAPTURE_ACCEPTANCE_0.1',status:errors.length?'FAIL':'PASS',
  checkKind:'GPU_MEMORY_MEASUREMENT_ONLY',pixelParityVerified:false,windowsD3D12ExecutionVerified:errors.length===0,
  samples:Array.isArray(data?.samples)?data.samples.length:0,errors};
}
if(process.argv[1]&&resolve(process.argv[1])===fileURLToPath(import.meta.url)){
 const src=process.argv.find(v=>v.startsWith('--in='))?.slice(5)||join(root,'build','s20f0b_gpu_memory.json');
 const out=process.argv.find(v=>v.startsWith('--out='))?.slice(6)||join(root,'build','s20f0b_gpu_memory_acceptance.json');
 let report;
 try{report=validateCapture(JSON.parse(readFileSync(resolve(src),'utf8')));}
 catch(e){report={contract:'RW_GPU_S20F0B_CAPTURE_ACCEPTANCE_0.1',status:'FAIL',errors:['CAPTURE_READ_FAILED:'+e.message]};}
 mkdirSync(dirname(resolve(out)),{recursive:true});writeFileSync(resolve(out),JSON.stringify(report,null,2)+'\n');
 console.log(`[${report.status}] S20F_0B capture acceptance JSON: ${out}`);
 for(const e of report.errors??[])console.error('[FAIL] '+e);
 if(report.status!=='PASS')process.exitCode=1;
}
