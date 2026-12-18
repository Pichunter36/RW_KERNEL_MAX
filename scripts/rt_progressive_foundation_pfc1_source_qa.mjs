/** S20F61 PFC-1: paired secondary hitT production route coherence; source gate, not hardware proof. */
import {readFileSync} from 'node:fs';
import {resolve,dirname} from 'node:path';
import {fileURLToPath} from 'node:url';
const root=resolve(dirname(fileURLToPath(import.meta.url)),'..');
const source=readFileSync(resolve(root,'engine/rw_kernel_gpu/backends/rt_beauty/rt3c2_pathtrace.hlsl'),'utf8');
export function validatePfc1(source){
 const failures=[];
 const region=source.split('float pathHitT=0.0f;')[1]?.split('HitPayload indirect;')[0]??'';
 const match=region.match(/if\(depth==0u && !aaOnly &&\s*\(([^]*?)\)\)\s*pathHitT=rwRt3c2PairedSecondaryHitT\(nextRay\);/);
 if(!match)failures.push('PFC1_PAIRED_PROBE_BRANCH_MISSING');
 else{
  const expr=match[1];
  for(const qa of [0,54,82,84,85,86]){
   // Only evaluate exact integer-literal ranges/atoms allowed by the frozen source gate.
   const atoms=expr.match(/diagnostic==\d+u|\(diagnostic>=\d+u && diagnostic<=\d+u\)/g)??[];
   const matches=atoms.some(atom=>{
    let m=atom.match(/^diagnostic==(\d+)u$/);if(m)return qa===Number(m[1]);
    m=atom.match(/^\(diagnostic>=(\d+)u && diagnostic<=(\d+)u\)$/);
    return !!m && qa>=Number(m[1]) && qa<=Number(m[2]);
   });
   if(!matches)failures.push(`PFC1_GUIDE_PRODUCER_MISSING_QA_${qa}`);
  }
  for(const qa of [83,87]){
   const atoms=expr.match(/diagnostic==\d+u|\(diagnostic>=\d+u && diagnostic<=\d+u\)/g)??[];
   if(atoms.some(atom=>{
    let m=atom.match(/^diagnostic==(\d+)u$/);if(m)return qa===Number(m[1]);
    m=atom.match(/^\(diagnostic>=(\d+)u && diagnostic<=(\d+)u\)$/);
    return !!m&&qa>=Number(m[1])&&qa<=Number(m[2]);
   }))failures.push(`PFC1_UNINTENDED_PROBE_QA_${qa}`);
  }
 }
 const consumer=source.split('const uint rt6QaHit=rwRt3bQaView();')[1]?.split('#ifdef RW_RT3C2B')[0]??'';
 if(!/rt6QaHit==84u \|\| rt6QaHit==85u/.test(consumer)||!/diffHitT=pathHitT;/.test(consumer)||!/specHitT=rwRt6ProgressiveVndfStudioCandidate\(\)\?dedicatedSpecHitT:pathHitT;/.test(consumer))
  failures.push('PFC1_GUIDE_CONSUMER_MISMATCH');
 if(!region.includes('nextRay.Direction=l;')||!source.includes('TraceRay(Scene,RAY_FLAG_FORCE_OPAQUE,0xff,0,1,0,nextRay,indirect);'))
  failures.push('PFC1_PROBE_PATH_PAIRING_MISSING');
 return failures;
}
if(process.argv[1]&&resolve(process.argv[1])===fileURLToPath(import.meta.url)){
 const failures=validatePfc1(source);
 if(failures.length){for(const x of failures)console.error('[FAIL]',x);process.exitCode=1;}
 else console.log('[PASS] PFC-1 production paired hitT producer/consumer + source branch gate');
}
