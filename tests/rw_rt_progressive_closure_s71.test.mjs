import test from 'node:test';
import assert from 'node:assert/strict';
import {checks,run,sources} from '../scripts/rt_progressive_closure_s71_qa.mjs';
import {RT_DENOISE_ACTIVE_GROUPS,RT_INTERACTIVE_LANES} from '../ui/modules/rw-rt-quality/policy.js';
test('S20F71 public reconstruction choices',()=>{
 assert.deepEqual(RT_DENOISE_ACTIVE_GROUPS.flatMap(g=>g.views.map(v=>[v.id,v.label])),
  [[158,'NVIDIA RELAX'],[105,'NVIDIA REBLUR'],[106,'RW Spatial'],[107,'RAW FP32']]);
 assert.equal(RT_INTERACTIVE_LANES.MAIN_ADAPTIVE,0);
});
test('S20F71 cross-layer source contracts',()=>assert.equal(run(),true));
test('S20F71 fail-closed mutants for REBLUR and isolated HDR spike',()=>{
 const s=sources();const cases=[
  ['REBLUR_SAMPLE_RGB_NOT_MEAN',{...s,pack:s.pack.replace('DiagnosticQa==157u || DiagnosticQa==108u ||','DiagnosticQa==157u || DiagnosticQa==105u || DiagnosticQa==108u ||')}],
  ['MATCHED_ESTIMATOR',{...s,host:s.host.replace('diagnosticView==105u || diagnosticView==106u ||','diagnosticView==106u ||')}],
  ['SPATIAL_EXCLUDE_CENTER_AND_HIGH_NEIGHBOR',{...s,compose:s.compose.replace('(otherLumSum-otherLumMax)/float(otherCount-1u)','otherLumSum/float(otherCount)')}],
  ['SPATIAL_GEOMETRIC_GATES',{...s,compose:s.compose.replace('CanonicalInstance.Load(int3(q,0))!=centerId','false')}],
  ['DEFAULT_158',{...s,panel:s.panel.replace('advancedOpen=false,debugView=158,nativeOnly=false','advancedOpen=false,debugView=0,nativeOnly=false')}],
 ];
 for(const [id,mutation] of cases){assert.equal(checks(mutation).find(c=>c.id===id)?.ok,false,id);}
});
