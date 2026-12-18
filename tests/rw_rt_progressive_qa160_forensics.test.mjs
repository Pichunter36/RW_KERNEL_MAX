import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
const read=p=>readFileSync(new URL('../'+p,import.meta.url),'utf8');
test('QA160 compositor preserves original QA159 hybrid and shows 2x2 GPU forensic channels',()=>{
 const s=read('engine/rw_kernel_gpu/backends/rt_beauty/rt3c2b_compose.hlsl');
 assert.match(s,/float4 rwQa160Atlas\(uint2 displayPixel\)/);
 assert.match(s,/if\(DebugView==160u\)\{OutColor\[p\]=rwQa160Atlas\(p\);return;\}/);
 assert.match(s,/AccumulatedSpecularFP32\.Load\(int3\(p,0\)\)\.rgb/);
 assert.match(s,/rwQa1601RelaxBeauty\(p\)/);
 assert.match(s,/rwQa1601FireflyMap\(p\)/);
 assert.match(s,/linearColor=rwReconstructionLinear\(p\)/);
 assert.match(s,/meanLum>0\.25f/);
 assert.match(s,/ratio>4\.0f/);
 assert.match(s,/if\(neighborCount>=4u\)/); // no hidden change to QA159 clipping
 assert.match(s,/if\(DebugView==159u \|\| DebugView==160u\)/);
});
test('QA160 internal diagnostic remains addressable but hidden from Progressive UI',()=>{
 const s=read('ui/modules/rw-rt-quality/policy.js');
 assert.match(s,/\[160,'PROGRESSIVE QA160/);
 assert.match(s,/validDenoiseView=n=>Number\.isInteger\(n\)&&n>=0&&n<=163/);
 assert.match(s,/id:158,label:'NVIDIA RELAX'/);
 assert.doesNotMatch(s.slice(s.indexOf('export const RT_DENOISE_ACTIVE_GROUPS=')),/id:160,label:/);
});
