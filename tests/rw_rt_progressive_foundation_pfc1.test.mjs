import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {validatePfc1} from '../scripts/rt_progressive_foundation_pfc1_source_qa.mjs';
const shader=readFileSync(new URL('../engine/rw_kernel_gpu/backends/rt_beauty/rt3c2_pathtrace.hlsl',import.meta.url),'utf8');
test('PFC-1 paired secondary hitT source route includes production 84/85 and Interactive 86',()=>{
 assert.deepEqual(validatePfc1(shader),[]);
});
test('PFC-1 negative mutation removing 84 catches original production bug',()=>{
 const changed=shader.replace('diagnostic==84u || diagnostic==85u || diagnostic==86u','diagnostic==86u');
 assert.notEqual(changed,shader);
 assert(validatePfc1(changed).includes('PFC1_GUIDE_PRODUCER_MISSING_QA_84'));
 assert(validatePfc1(changed).includes('PFC1_GUIDE_PRODUCER_MISSING_QA_85'));
});
test('PFC-1 negative mutation cannot drop 86 or move probe away from actual BSDF ray',()=>{
 const dropped=shader.replace('diagnostic==85u || diagnostic==86u','diagnostic==85u');
 assert(validatePfc1(dropped).includes('PFC1_GUIDE_PRODUCER_MISSING_QA_86'));
 const mismatched=shader.replace('pathHitT=rwRt3c2PairedSecondaryHitT(nextRay);','pathHitT=rwRt3c2PairedSecondaryHitT(specRay);');
 assert(validatePfc1(mismatched).includes('PFC1_PAIRED_PROBE_BRANCH_MISSING'));
});
