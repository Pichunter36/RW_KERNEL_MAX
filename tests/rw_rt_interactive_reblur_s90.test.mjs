import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {fileURLToPath} from 'node:url';
import {dirname,resolve} from 'node:path';
import {INTERACTIVE_QA,resolveInteractiveRequest,interactiveCaptureContext} from '../ui/modules/rw-rt-quality/interactive_modes.js';
const root=resolve(dirname(fileURLToPath(import.meta.url)),'..');
const load=p=>readFileSync(resolve(root,p),'utf8');
const gpu='engine/rw_kernel_gpu/backends/rt_beauty/';
test('separate reconstruction x AA modes generate distinct exact QA mappings',()=>{
 assert.deepEqual(INTERACTIVE_QA.NVIDIA_RELAX,{OFF:154,ADAPTIVE:0,TEMPORAL:153,DLAA:169,PRIMARY:164,TEST:171});
 assert.deepEqual(INTERACTIVE_QA.NVIDIA_REBLUR,{OFF:166,ADAPTIVE:167,TEMPORAL:165,DLAA:170,PRIMARY:168,TEST:172});
 const requested=new Set();for(const reconstruction of ['NVIDIA_RELAX','NVIDIA_REBLUR']){
  for(const aa of ['OFF','ADAPTIVE','TEMPORAL','DLAA','PRIMARY','TEST']){
   const v=resolveInteractiveRequest(reconstruction,aa);
   assert.equal(v.reconstruction,reconstruction);assert.equal(v.aa,aa);
   assert(!requested.has(v.qa));requested.add(v.qa);
   const capture=interactiveCaptureContext(v);
   assert.equal(capture.captureTruth,'REQUESTED_NOT_FENCED');
   assert.equal(capture.qaRequested,v.qa);
  }
 }
});
test('unsupported or stale mode cannot masquerade as successful GPU frame',()=>{
 assert.throws(()=>resolveInteractiveRequest('DLSS_RR','TEMPORAL'),/RECONSTRUCTION_UNAVAILABLE/);
 assert.equal(resolveInteractiveRequest('NVIDIA_REBLUR','DLAA').qa,170);
 assert.throws(()=>interactiveCaptureContext({...resolveInteractiveRequest('NVIDIA_RELAX','TEMPORAL'),qa:165}),/STALE_REQUEST/);
 assert.equal(resolveInteractiveRequest().qa,153);
});
test('UI has two independent groups and no global test override',()=>{
 const ui=load('ui/modules/rw-rt-quality/panel.js');
 assert.match(ui,/interactiveReconstructionOptions/);
 assert.match(ui,/interactiveAaOptions/);
 assert.match(ui,/\['NVIDIA_REBLUR','NVIDIA REBLUR'\]/);
 assert.match(ui,/\['DLAA','NVIDIA DLAA'/);
 assert.doesNotMatch(ui,/\['PRIMARY','ADAPTIVE PRIMARY-RAY'/);
 assert.doesNotMatch(ui,/NVIDIA_DLSS_RR/);
 assert.doesNotMatch(ui,/\['TEST','TEST'|reconstructionTest=/);
 assert.doesNotMatch(ui,/interactiveLane|MAIN\s*\/\s*TEST|INTERACTIVE · EXPERIMENT/);
});
test('gpu selects REBLUR NRD and genuine HDR reconstruction, without reusing RELAX confidence',()=>{
 const policy=load(gpu+'rt_interactive_modes_policy.h');
 assert.match(policy,/kReblurTemporal=165u/);
 assert.match(load(gpu+'rw_rt_reconstruction_contract.h'),/rw_rt_modes::reblur\(view\)/);
 const native=load(gpu+'rt1b_shared_device.h');
 assert.match(native,/record_vendor_pack\(list\.Get\(\),rw_rt_int2::vendor_pack_qa\(diagnosticView\)\)/);
 assert.match(native,/frame\.reconstructionBackend=static_cast<uint32_t>\(rtBackend\)/);
 assert.match(native,/REBLUR does not accept the custom RELAX history-confidence inputs/);
 const compose=load(gpu+'rt3c2b_compose.hlsl');
 assert.match(compose,/DebugView>=165u && DebugView<=168u/);
 assert.match(compose,/REBLUR_BackEnd_UnpackRadianceAndNormHitDist/);
 assert.match(load(gpu+'rt_aa0e3_lane_policy.h'),/rw_rt_modes::reblur_temporal/);
 assert.match(load(gpu+'rt3c2b_nrd_bridge.cpp'),/kReblurId/);
});
test('transparent QA materials are explicit spec, not falsely renderable',()=>{
 const spec=JSON.parse(load('doc/test_assets/RT_TRANSPARENT_MATERIALS_0_1.json'));
 assert.equal(spec.status,'QA_SPEC_ONLY_NOT_RENDERABLE_IN_S20F90');
 assert(spec.cases.some(x=>x.id==='glass-clear'&&x.transmission===1));
 assert(spec.cases.some(x=>x.id==='glass-frosted'&&x.roughness>0.4));
});
