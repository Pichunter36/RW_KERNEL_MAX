/** S20F_2A: validate conditional ownership from existing post-fence GPU capture.
 * Does NOT prove pixel parity, live shader access, or D3D12 aliasing.
 */
import {readFileSync,writeFileSync,mkdirSync} from 'node:fs';
import {resolve,dirname,join} from 'node:path';
import {fileURLToPath} from 'node:url';
import {validateLifetime} from './s20f1_validate_lifetime.mjs';
const root=resolve(dirname(fileURLToPath(import.meta.url)),'..');
const requiresValidation=view=>[80,81,82,145,148,149,150,151].includes(view);
export function validateConditionalAllocation(data,{baseline=null}={}){
 const previous=validateLifetime(data),errors=[...previous.errors];
 const matched=[];let absent=0,present=0;
 const baselines=new Map((baseline?.samples||[]).map(s=>[
   [s.renderWidth,s.renderHeight,s.renderScalePercent,s.reconstructionBackend,s.diagnosticView].join(':'),s]));
 if(previous.status==='PASS')for(const [i,s] of data.samples.entries()){
   if(!s.rayTraced)continue;
   const res=s.resources.find(r=>r.name==='rt.validation');
   const needed=requiresValidation(s.diagnosticView);
   if(needed && !res)errors.push(`VALIDATION_RESOURCE_MISSING:${i}:QA${s.diagnosticView}`);
   if(!needed && res)errors.push(`VALIDATION_RESOURCE_UNNECESSARY:${i}:QA${s.diagnosticView}`);
   if(needed)present++;else absent++;
   const key=[s.renderWidth,s.renderHeight,s.renderScalePercent,s.reconstructionBackend,s.diagnosticView].join(':');
   const b=baselines.get(key);
   if(b){
     const old=b.resources.find(r=>r.name==='rt.validation');
     if(old && !needed)matched.push({frameSequence:s.frameSequence,view:s.diagnosticView,
       baselineValidationBytes:old.allocationBytes,trackedDifferenceBytes:b.trackedAllocationBytes-s.trackedAllocationBytes,
       validDifference:b.trackedAllocationBytes-s.trackedAllocationBytes===old.allocationBytes});
   }
 }
 if(previous.status!=='PASS')errors.push('BASE_LIFETIME_CAPTURE_INVALID');
 if(!absent)errors.push('NO_PRODUCTION_CAPTURE');
 if(matched.some(m=>!m.validDifference))errors.push('MATCHED_ALLOCATION_DELTA_INVALID');
 return {contract:'RW_GPU_S20F2A_CONDITIONAL_VALIDATION_ACCEPTANCE_0.1',
    status:errors.length?'FAIL':'PASS',samples:data?.samples?.length||0,
    productionSamplesWithoutValidation:absent,qaValidationSamples:present,
    matchedBaselineSnapshots:matched.length,matchedBaselineChecks:matched,
    acceptanceScope:'CONDITIONAL_QA_ALLOCATION_AND_POST_FENCE_REPORT_ONLY',
    pixelParityVerified:false,resourceLifetimeMeasured:false,aliasingApproved:false,errors};
}
if(process.argv[1]&&resolve(process.argv[1])===fileURLToPath(import.meta.url)){
 const input=process.argv.find(a=>a.startsWith('--in='))?.slice(5)||join(root,'build','s20f1_gpu_lifetime.json');
 const base=process.argv.find(a=>a.startsWith('--baseline='))?.slice(11);
 const out=process.argv.find(a=>a.startsWith('--out='))?.slice(6)||join(root,'build','s20f2a_allocation_acceptance.json');
 let report;
 try{report=validateConditionalAllocation(JSON.parse(readFileSync(resolve(input),'utf8')),
   {baseline:base?JSON.parse(readFileSync(resolve(base),'utf8')):null});}
 catch(e){report={contract:'RW_GPU_S20F2A_CONDITIONAL_VALIDATION_ACCEPTANCE_0.1',
   status:'FAIL',errors:['INPUT_ERROR:'+e.message]};}
 mkdirSync(dirname(resolve(out)),{recursive:true});writeFileSync(resolve(out),JSON.stringify(report,null,2)+'\n');
 console.log(`[${report.status}] S20F_2A conditional allocation: ${out}`);
 for(const e of report.errors||[])console.error('[FAIL] '+e);
 if(report.status!=='PASS')process.exitCode=1;
}
