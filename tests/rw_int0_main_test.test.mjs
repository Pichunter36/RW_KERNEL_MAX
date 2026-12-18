import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {resolve,dirname,join} from 'node:path';
import {fileURLToPath} from 'node:url';
import {INT0_CONTRACT,INT0_CANDIDATE,INT0_DEFAULT,INT0_QA,
 interactiveInt0Intent,interactiveInt0SwitchLane,interactiveInt0CaptureContext} from '../ui/modules/rw-rt-quality/interactive_int0.js';
import {RT_INTERACTIVE_LANES} from '../ui/modules/rw-rt-quality/policy.js';
import {createRtQualityPanel} from '../ui/modules/rw-rt-quality/panel.js';
const root=resolve(dirname(fileURLToPath(import.meta.url)),'..');
const read=p=>readFileSync(join(root,p),'utf8');

test('INT0 fixed accepted MAIN and isolated TEST private QA matrix',()=>{
 assert.equal(INT0_CONTRACT,'RW_INTERACTIVE_MAIN_TEST_0.1');
 assert.deepEqual(INT0_QA,RT_INTERACTIVE_LANES);
 assert.deepEqual(INT0_DEFAULT,{lane:'MAIN',aa:'TEMPORAL'});
 assert.equal(INT0_CANDIDATE,'NONE');
 assert.deepEqual([['MAIN','TEMPORAL',153],['MAIN','OFF',154],['MAIN','ADAPTIVE',0],
   ['TEST','TEMPORAL',156],['TEST','OFF',155]].map(([lane,aa,qa])=>interactiveInt0Intent(lane,aa).qa),[153,154,0,156,155]);
});
test('INT0 does not advertise TEST-only unaccepted DLAA or ADAPTIVE',()=>{
 for(const [lane,aa] of [['TEST','ADAPTIVE'],['TEST','DLAA'],['MAIN','DLAA'],['TEST','WRONG'],['WRONG','OFF']])
  assert.throws(()=>interactiveInt0Intent(lane,aa),/INT0_/);
});
test('INT0 switching lanes always returns accepted HDR Temporal and never inherits legacy AA',()=>{
 const a=interactiveInt0SwitchLane(interactiveInt0Intent('MAIN','ADAPTIVE'),'TEST');
 assert.equal(a.qa,156);assert.equal(a.aa,'TEMPORAL');assert.equal(a.testCandidate,'NONE');
 const b=interactiveInt0SwitchLane(interactiveInt0Intent('TEST','OFF'),'MAIN');
 assert.equal(b.qa,153);
});
test('INT0 provenance is requested-only and cannot forge an executed GPU frame',()=>{
 const q=interactiveInt0CaptureContext(interactiveInt0Intent('TEST','TEMPORAL'));
 assert.deepEqual({qa:q.qaRequested,lane:q.lane,truth:q.captureTruth},
  {qa:156,lane:'TEST',truth:'REQUESTED_NOT_FENCED'});
 assert.equal(q.antiFirefly,'ACCEPTED_BOTH_LANES_S20F52');
 assert.throws(()=>interactiveInt0CaptureContext({lane:'TEST',aa:'TEMPORAL',qa:153}),/STALE_QA/);
 assert.equal(Object.keys(q).some(k=>k==='gpuFrame' || k==='gpuFence'),false);
});
test('INT0 GPU source still routes both lanes through accepted Anti-Firefly and temporal; no moving-edge candidate',()=>{
 const b='engine/rw_kernel_gpu/backends/rt_beauty/';
 const fire=read(b+'rt_specular_firefly0a3_policy.h');
 const aa=read(b+'rt_aa0e3_lane_policy.h');
 const gpu=read(b+'rt1b_shared_device.h');
 assert.match(fire,/return interactive \? kTestAntiFireflyProbe : normalProbe/);
 assert.match(fire,/select_probe\(true,153u,0u\)==14u/);
 assert.match(fire,/select_probe\(true,156u,0u\)==14u/);
 assert.match(aa,/kEnableMovingEdgeExperiment=false/);
 assert.match(aa,/static_coverage_jitter\(153u,true\) && static_coverage_jitter\(156u,true\)/);
 assert.match(gpu,/if\(interactive && rw_rt_aa0e3::temporal_lane\(diagnosticView\)\)/);
 assert.match(gpu,/rt_taa_history_valid_=false;rt_taa_selected_=false/);
 assert.match(read('ui/lighting_panel.js'),/getRtInteractiveIntent:\(\)=>rtQuality.getInteractiveIntent\(\)/);
});
class FakeNode {
 constructor(tag){this.tag=tag;this.children=[];this.className='';this.dataset={};this.listeners={};
  this.hidden=false;this.inert=false;this.disabled=false;this.textContent='';this.attributes={};this.value='';
  this.classList={toggle(){},add(){},remove(){}};}
 append(...items){this.children.push(...items)}
 setAttribute(k,v){this.attributes[k]=String(v)}
 addEventListener(event,fn){(this.listeners[event]??=[]).push(fn)}
 replaceChildren(...items){this.children=items}
 click(){if(!this.disabled)for(const fn of this.listeners.click??[])fn()}
}
function walk(n,fn){if(fn(n))return n;for(const c of n.children){const found=walk(c,fn);if(found)return found}return null}
test('S20F112 live Interactive sends neutral request and engine-owned unavailable modes',()=>{
 const old=globalThis.document;globalThis.document={createElement:tag=>new FakeNode(tag)};
 try{
  const host=new FakeNode('div'),writes=[];
  const panel=createRtQualityPanel({host,storage:{getItem(){return null},setItem(...args){writes.push(args)}}});
  const group=name=>walk(host,n=>n.tag==='div'&&n.attributes['aria-label']===name);
  const button=(container,name)=>walk(container,n=>n.tag==='button'&&n.textContent===name);
  panel.setProfile('INTERACTIVE_RT');assert.equal(panel.getDebugView(),0);
  const recon=group('Interactive RT reconstruction'),aa=group('Interactive RT anti-aliasing');
  assert.ok(recon&&aa);
  for(const retired of ['ADAPTIVE · LEGACY','ADAPTIVE PRIMARY-RAY','TEST'])assert.equal(button(aa,retired),null);
  assert.equal(button(recon,'NVIDIA DLSS RR'),null);
  panel.setUnavailableReconstructions([{id:'NVIDIA_DLSS_RR',label:'NVIDIA DLSS RR',selectable:false,diagnostic:'IMPLEMENTATION_PENDING'}]);
  const rr=button(recon,'NVIDIA DLSS RR');assert.ok(rr&&rr.disabled);
  assert.deepEqual(panel.getInteractiveIntent(),{reconstruction:'NVIDIA_RELAX',aa:'TEMPORAL'});
  button(recon,'NVIDIA REBLUR').click();button(aa,'OFF').click();
  assert.deepEqual(panel.getInteractiveIntent(),{reconstruction:'NVIDIA_REBLUR',aa:'OFF'});
  button(aa,'NVIDIA DLAA').click();assert.equal(panel.getScale(),100);
  rr.click();assert.deepEqual(panel.getInteractiveIntent(),{reconstruction:'NVIDIA_REBLUR',aa:'DLAA'});
  button(recon,'NVIDIA RELAX').click();button(aa,'TEMPORAL AA').click();
  assert.deepEqual(panel.getInteractiveIntent(),{reconstruction:'NVIDIA_RELAX',aa:'TEMPORAL'});
  panel.setUnavailableReconstructions([{id:'NVIDIA_DLSS_RR',label:'NVIDIA DLSS RR',selectable:true,diagnostic:'READY_GPU_UNVERIFIED',aaLocked:true,nativeScale:true}]);
  assert.equal(rr.disabled,false);rr.click();
  assert.deepEqual(panel.getInteractiveIntent(),{reconstruction:'NVIDIA_DLSS_RR',aa:'OFF'});
  assert.equal(panel.getScale(),100);assert.equal(button(aa,'NVIDIA DLAA').disabled,true);
  button(aa,'NVIDIA DLAA').click();assert.equal(panel.getInteractiveIntent().aa,'OFF');
  panel.setUnavailableReconstructions([{id:'NVIDIA_DLSS_RR',label:'NVIDIA DLSS RR',selectable:false,diagnostic:'FAILED',aaLocked:true,nativeScale:true}]);
  assert.equal(rr.disabled,true);button(recon,'NVIDIA RELAX').click();button(aa,'TEMPORAL AA').click();
  assert.deepEqual(panel.getInteractiveIntent(),{reconstruction:'NVIDIA_RELAX',aa:'TEMPORAL'});
  assert.equal(writes.length,0);
  panel.setProfile('PROGRESSIVE_RT');assert.equal(panel.getInteractiveIntent(),null);
  panel.setProfile('INTERACTIVE_RT');assert.equal(panel.getDebugView(),0);
  panel.dispose();
 }finally{globalThis.document=old}
});
