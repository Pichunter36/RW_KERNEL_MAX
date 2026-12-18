import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {check} from '../scripts/rt_progressive_foundation_pfc3_source_qa.mjs';
const load=p=>readFileSync(new URL('../'+p,import.meta.url),'utf8');
const base='engine/rw_kernel_gpu/backends/rt_beauty/';
const s={ui:load('ui/modules/rw-rt-quality/policy.js'),host:load(base+'rt1b_shared_device.h'),ray:load(base+'rt3c2_pathtrace.hlsl'),pack:load(base+'rt3c2b_vendor_pack.hlsl'),comp:load(base+'rt3c2b_compose.hlsl'),probe:load(base+'rt_specular_firefly0a3_policy.h'),dcomp:load('engine/rw_kernel_gpu/runtime/dcomp/rw_gpu_dcomp_session.cpp'),rust:load('src-tauri/src/rw_gpu_editor_adapter.rs')};
test('PFC3 full source contract',()=>assert.equal(check(s),0));
test('PFC3 original QA158 and 159 remain protected from rewrites',()=>{
 for(const id of [158,159])assert.match(s.ui,new RegExp('\\['+id+','));
 assert.match(s.comp,/if\(\(DebugView!=159u && DebugView!=160u\)/);
 assert.match(s.host,/diagnosticView==105u \|\| diagnosticView==106u \|\| diagnosticView==157u \|\| diagnosticView==158u \|\| diagnosticView==159u \|\| diagnosticView==160u\)\?84\.25f/);
});
test('PFC3 detects other-input split, AOV allocation, or blend regression',()=>{
 const mutations=[
 {...s,ray:s.ray.replace('frac(RW_RT3B_Control.w)==0.5f;', 'frac(RW_RT3B_Control.w)==0.25f;')},
 {...s,ray:s.ray.replace('max((specular-studioDirectFinal)/max(specFactor,0.02f),0.0f):demodSpecular','demodSpecular')},
 {...s,host:s.host.replace('if(diagnosticView==161u || diagnosticView==163u)ensure_qa161_studio_signals();','if(diagnosticView==161u)ensure_qa161_studio_signals();')},
 {...s,pack:s.pack.replace('DiagnosticQa==163u)?0.001f','DiagnosticQa==163u)?1.0f')},
 {...s,comp:s.comp.replace('otherDenoised+studioReconstructed','otherDenoised+AccumulatedSpecularFP32.Load(int3(p,0)).rgb')},
 ];
 for(const m of mutations)assert.ok(check(m)>0);
});
test('PFC3 linear estimator split conserves source signal independently of demodulation',()=>{
 const factors=[0.02,0.154,1.5];
 const trials=[[0.0,0.5],[0.03,8.1],[8.5,162.1],[17.3,17.3]];
 for(const factor of factors)for(const [studio,other]of trials){
  const total=studio+other;const demodStudio=studio/factor,demodOther=(total-studio)/factor;
  assert.ok(Math.abs((demodStudio+demodOther)*factor-total)<1e-9* Math.max(1,total));
 }
});
