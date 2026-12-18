import test from 'node:test';
import assert from 'node:assert/strict';
import {checks,sources,run} from '../scripts/rt_progressive_foundation_pfc2b_capture_source_qa.mjs';
const pass=(s,id)=>checks(s).find(x=>x.id===id)?.ok;
test('PFC-2B opt-in ROI and after-fence capture source invariants',()=>{
 const result=run();assert.equal(result.passed,result.total,JSON.stringify(result.cases.filter(x=>!x.ok)));
});
test('PFC-2B source mutations reject missing fence and new hidden default readback',()=>{
 const s=sources();
 assert.equal(pass({...s,host:s.host.replace('if(n==0u)return;','')},'OPT_IN_PATH'),false);
 assert.equal(pass({...s,host:s.host.replace('if(pfc2_pending_){\n            try{pfc2_finish_capture();}','if(pfc2_pending_){')},'READ_AFTER_FENCE'),false);
 assert.equal(pass({...s,host:s.host.replace('if(interactive||!rt3c2b_enabled_||pfc2_pending_)return;','')},'NO_INTERACTIVE_READBACK'),false);
});
