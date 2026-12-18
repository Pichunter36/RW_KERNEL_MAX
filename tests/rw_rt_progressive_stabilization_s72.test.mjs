import test from 'node:test';
import assert from 'node:assert/strict';
import {checks,run,sources} from '../scripts/rt_progressive_stabilization_s72_qa.mjs';
import {RT_DENOISE_ACTIVE_GROUPS,RT_INTERACTIVE_LANES} from '../ui/modules/rw-rt-quality/policy.js';
test('S20F72 public reconstruction QA158 and stable Interactive QA0',()=>{
 assert.deepEqual(RT_DENOISE_ACTIVE_GROUPS.flatMap(g=>g.views.map(v=>[v.id,v.label])),
  [[158,'NVIDIA RELAX'],[105,'NVIDIA REBLUR'],[106,'RW Spatial'],[107,'RAW FP32']]);
 assert.equal(RT_INTERACTIVE_LANES.MAIN_ADAPTIVE,0);
});
test('S20F72 render HLSL and UI guards',()=>assert.equal(run(),true));
test('S20F72 regression mutants are rejected',()=>{
 const s=sources();const cases=[
  ['PUBLIC_QA158_ONLY',{...s,policy:s.policy.replace("id:158,label:'NVIDIA RELAX'","id:159,label:'NVIDIA RELAX'")}],
  ['REBLUR_REQUIRES_RAW_EVIDENCE',{...s,compose:s.compose.replace('rawLum<max(0.20f,centerLum*1.70f)','rawLum<0.0f')}],
  ['REBLUR_QA105_ONLY',{...s,compose:s.compose.replace('(DebugView==105u ? rwReblurSpecularPinholeGuard(p) :','(DebugView==108u ? rwReblurSpecularPinholeGuard(p) :')}],
  ['SPATIAL_STRONG_ISOLATION',{...s,compose:s.compose.replace('comparableBrightCount<=1u','comparableBrightCount<=8u')}],
 ];for(const [id,v] of cases)assert.equal(checks(v).find(x=>x.id===id)?.ok,false,id);
});
// Behavioral reference for HLSL thresholds, not hardware proof.
const brightSpot=(center,ns)=>{
 const matching=ns.filter(n=>n>=0.60*center).length;
 const trimmed=(ns.reduce((a,b)=>a+b,0)-Math.max(...ns))/(ns.length-1);
 return ns.length>=4&&matching<=1&&center>0.06+1.75*trimmed?
  Math.min(center,0.05+1.45*trimmed):center;
};
test('S20F72 spatial guard rejects isolated bright spike, retains coherent highlight',()=>{
 assert.ok(brightSpot(4,[1,1,1,1,1,1,1,1])<1.6);
 assert.equal(brightSpot(4,[3.5,3.8,3.6,3.4,1,1,1,1]),4);
});
const darkSpot=(center,raw,ns)=>raw<Math.max(.2,center*1.7)?center:
 (ns.filter(n=>n>=Math.max(.3,center*2.3)).length>=6?center*.35+.65*(ns.reduce((a,b)=>a+b,0)/ns.length):center);
test('S20F72 REBLUR patch only fills isolated dark pinhole with raw HDR proof',()=>{
 assert.ok(darkSpot(.1,3,[2,2,2,2,2,2,2,2])>1);
 assert.equal(darkSpot(.1,.1,[2,2,2,2,2,2,2,2]),.1);
 assert.equal(darkSpot(.1,3,[2,2,2,.1,.1,.1,.1,.1]),.1);
});
