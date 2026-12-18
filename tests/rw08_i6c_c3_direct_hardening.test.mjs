import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {createNativeDirectFormTransactionC3} from '../ui/interaction/native_direct_form_transaction_c3.js';
const read=p=>readFileSync(new URL('../'+p,import.meta.url),'utf8');
const req=(id='obj_a',rev=4,uid='parameter_w')=>({objectId:id,baseRevision:rev,parameterUid:uid});

test('C3: duplicate start and unrelated cancel cannot steal current FORM gesture',()=>{
 const gate=createNativeDirectFormTransactionC3();
 const s=gate.start(req());assert.equal(s.phase,'DRAG');
 assert.equal(gate.start(req('obj_b')),null);
 assert.equal(gate.cancelDrag('obj_b'),false);
 assert.ok(gate.owns(s));assert.equal(gate.current.objectId,'obj_a');
 assert.equal(gate.cancelDrag('obj_a'),true);
 assert.equal(gate.current,null);
});

test('C3: pending commit blocks a second gesture and is immune to late cancel',()=>{
 const gate=createNativeDirectFormTransactionC3();const first=gate.start(req());
 assert.equal(gate.beginCommit(first),true);
 assert.equal(gate.current.phase,'COMMIT');
 assert.equal(gate.cancelDrag('obj_a'),false);
 assert.equal(gate.start(req('obj_b')),null);
 assert.equal(gate.beginCommit(first),false,'one commit/gesture');
 assert.equal(gate.finishCommit(first),true);
 const second=gate.start(req('obj_b'));assert.ok(second&&second.serial>first.serial);
 assert.equal(gate.finishCommit(first),false,'stale async completion must never clear another gesture');
 assert.ok(gate.owns(second));
});

test('C3: fail-closed start values and session identity',()=>{
 const gate=createNativeDirectFormTransactionC3();
 for(const v of [{...req(),baseRevision:-1},{...req(),baseRevision:NaN},
   {...req(),objectId:''},{...req(),parameterUid:''}])assert.equal(gate.start(v),null);
 const a=gate.start(req());assert.ok(a);
 assert.equal(gate.owns({serial:a.serial+1}),false);
 assert.equal(gate.finishCommit(a),false,'a DRAG may not be released as a completed commit');
 assert.equal(gate.cancelDrag(a.objectId),true);
});

test('C3: asynchronous operation identity remains locked until acknowledged',async()=>{
 const gate=createNativeDirectFormTransactionC3();const a=gate.start(req());
 let resolve;const pending=new Promise(r=>resolve=r);
 const commit=(async()=>{assert.ok(gate.beginCommit(a));await pending;return gate.finishCommit(a);})();
 await Promise.resolve();
 assert.equal(gate.start(req('obj_b')),null);
 resolve();assert.equal(await commit,true);
 assert.ok(gate.start(req('obj_b')));
});

test('C3: main editor holds pending session through await and fences preview clear',()=>{
 const app=read('ui/app.js');
 assert.match(app,/createNativeDirectFormTransactionC3\(/);
 assert.match(app,/directFormTransaction\.beginCommit\(session\)/);
 assert.match(app,/directFormTransaction\.finishCommit\(session\)/);
 const block=app.split('onNativeDirectFormCommit:')[1]?.split('onDirectStart:')[0]||'';
 assert.match(block,/await dispatch\('graph\.direct_primitive_form'/);
 assert.match(block,/if\(directFormTransaction\.finishCommit\(session\)\)/);
 assert.doesNotMatch(block,/directFormSession=null/);
 assert.match(block,/DIRECT_C2_COMMIT_PARITY_MISMATCH/);
});

test('C3: camera changes cancel Direct ray/plane capture; rejected previews abort',()=>{
 const v=read('ui/viewport3d.js');
 for(const reason of ['camera-wheel','camera-resize','camera-view','camera-projection',
   'camera-frame-object','camera-frame-scene','direct-solver-invalid','direct-plane-invalid',
   'direct-preview-rejected','direct-target-missing'])
  assert.ok(v.includes(`cancelOngoingInteraction('${reason}')`),`missing ${reason} fail-closed path`);
 assert.match(v,/if\(drag\?\.directC2\)cancelOngoingInteraction\('camera-wheel'\)/);
 assert.match(v,/if\(changed&&drag\?\.directC2\)cancelOngoingInteraction\('camera-resize'\)/);
 assert.match(v,/if\(onNativeDirectFormPreview\([^;]+\)!==true\)\{cancelOngoingInteraction\('direct-preview-rejected'\);return;\}/);
});

test('C3: no GPU implementation, no new document authority, no render ABI bump',()=>{
 const code=read('ui/interaction/native_direct_form_transaction_c3.js');
 assert.doesNotMatch(code,/\bTHREE\b|\bWebGL\b|\bD3D12\b|\bDocumentState\b|\bdispatch\(/);
 const c2=read('ui/interaction/direct_gestures_c2.js');
 assert.match(c2,/planDirectPrimitiveFormC0/);
 assert.match(read('src-tauri/src/rw_gpu_editor_adapter.rs'),/guard\.preview_parameter_input/);
});
