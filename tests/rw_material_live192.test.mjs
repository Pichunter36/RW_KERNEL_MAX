import {test} from 'node:test';
import assert from 'node:assert/strict';
import {createOpticalGesture,createOpticalHistory} from '../ui/material_live_edit.js';
import {createPreviewMaterialStore} from '../ui/preview_materials.js';
import {createMaterialWindowHost,MAT_EVENTS} from '../ui/material_window/host.js';
const user=s=>s.createUser(s.resolve('builtin:steel-polished'));
test('S192 transient gesture emits latest drafts without committed changes; single release',()=>{
 const s=createPreviewMaterialStore(),m=user(s),before=s.exportProjectState(),rev=s.projectRevision();let drafts=[],commits=0,cancels=0;
 const g=createOpticalGesture({preview:d=>drafts.push(d),commit:d=>{commits++;s.editUser(m.id,d)},cancel:()=>cancels++});
 g.begin('roughness',m.roughness,()=>s.projectRevision()===rev);
 for(let i=10;i<90;i++)g.update('roughness',i/100);
 assert.equal(drafts.length,80);assert.deepEqual(s.exportProjectState(),before);assert.equal(s.projectRevision(),rev);
 assert(g.finish('roughness',.89));assert.equal(commits,1);assert.equal(s.resolve(m.id).roughness,.89);assert(!g.finish('roughness',.8));assert.equal(cancels,0);
});
test('S192 cancellation, unchanged release and stale guard never commit',()=>{
 let commits=0,cancels=0,valid=true;const g=createOpticalGesture({preview:()=>{},commit:()=>commits++,cancel:()=>cancels++});
 g.begin('metallic',.4,()=>valid);g.update('metallic',.8);g.cancel();assert(!g.finish('metallic',.8));
 g.begin('metallic',.4,()=>valid);g.finish('metallic',.4);
 g.begin('metallic',.4,()=>valid);valid=false;assert(!g.update('metallic',.9));assert(!g.finish('metallic',.9));
 assert.equal(cancels,3);assert.equal(commits,0);
});
test('S192 history is per-property, bounded and revision checked, no resource copies',()=>{
 const s=createPreviewMaterialStore(),m=user(s),h=createOpticalHistory(s,{limit:2});
 const edit=(key,v)=>{h.reconcile();const old=s.resolve(m.id)[key]??null;s.editUser(m.id,{[key]:v});h.record(m.id,key,old);};
 edit('color','#abcdef');edit('roughness',.8);edit('emissionColor','#ffaa00');
 assert.deepEqual(h.status(),{undo:true,redo:false});h.step('undo');assert.equal(s.resolve(m.id).emissionColor,undefined);
 h.step('undo');assert.equal(s.resolve(m.id).roughness,m.roughness);assert.equal(s.resolve(m.id).color,'#abcdef');assert(!h.status().undo);
 h.step('redo');assert.equal(s.resolve(m.id).roughness,.8);edit('metallic',.2);assert(!h.status().redo);
 s.assign(['obj'],m.id);assert.deepEqual(h.status(),{undo:false,redo:false});assert.throws(()=>h.step('undo'),/EMPTY/);
});
test('S192 actual detached host optical commit undo redo, stale stamp, builtin fork undoable since S204',async()=>{
 const s=createPreviewMaterialStore(),m=user(s),listeners=new Map(),sent=[];let changes=0;
 const host=createMaterialWindowHost({store:s,getSelection:()=>[],getSceneRevision:()=>1,getLighting:()=>({}),events:{listen:async(n,f)=>{listeners.set(n,f);return()=>listeners.delete(n)},emitTo:async(_w,_n,p)=>sent.push(p)},invoke:async()=>{},onChange:()=>changes++,onLibraryChange:()=>{},message:()=>{}});
 await host.open(m.id);let requestId=0;const send=async(kind,extra={})=>{const snap=sent.at(-1);await listeners.get(MAT_EVENTS.intent)({payload:{kind,id:m.id,stamp:snap.stamp,windowEpoch:snap.windowEpoch,requestId:++requestId,...extra}});return sent.at(-1);};
 const initial=sent.at(-1).stamp;assert((await send('edit',{changes:{roughness:.83}})).history.undo);assert.equal(changes,1);
 assert(!(await send('undoOptical',{stamp:initial})).reply.ok);assert.equal(changes,1);
 assert((await send('undoOptical')).history.redo);assert.equal(s.resolve(m.id).roughness,m.roughness);
 assert((await send('redoOptical')).reply.ok);assert.equal(s.resolve(m.id).roughness,.83);
 const fork=await send('edit',{id:'builtin:steel-polished',changes:{roughness:.9}});assert(fork.reply.id.startsWith('user:'));assert(fork.history.undo);assert.equal(changes,4);
 assert((await send('undoOptical')).reply.ok);assert.equal(s.resolve(fork.reply.id),null);
 await host.dispose();
});

test('S192 actual preview renderer coalesces updates and rejects old gesture after cancel',async()=>{
 const {createMaterialPreviewRenderer}=await import('../ui/material_preview_renderer.js');
 const {DEFAULT_LIGHTING}=await import('../ui/preview_lighting.js');
 const m=user(createPreviewMaterialStore()),pending=[],paint=[];
 const old=globalThis.ImageData;globalThis.ImageData=class{constructor(rgba,w,h){this.rgba=rgba;this.width=w;this.height=h}};
 const renderer=createMaterialPreviewRenderer({clientWidth:768,clientHeight:768,width:0,height:0,getContext:()=>({putImageData:data=>paint.push(data.rgba[0])}),addEventListener:()=>{}},{getLighting:()=>DEFAULT_LIGHTING,invoke:(_,{input})=>new Promise(resolve=>pending.push({input,resolve}))});
 const tick=()=>new Promise(r=>setImmediate(r));
 const finish=(index,value)=>{const {input,resolve}=pending[index];resolve({contract:'rw.material-preview/0.1',width:input.width,height:input.height,rgbaBase64:Buffer.alloc(input.width*input.height*4,value).toString('base64')});};
 try{
 renderer.setMaterial({...m,roughness:.5},{interactive:true});assert.equal(pending[0].input.width,384);
 renderer.setMaterial({...m,roughness:.6},{interactive:true});renderer.setMaterial({...m,roughness:.7},{interactive:true});assert.equal(pending.length,1);
 finish(0,1);await tick();assert.deepEqual(paint,[1]);assert.equal(pending.length,2);assert.equal(pending[1].input.roughness,.7);
 renderer.setMaterial(m);finish(1,2);await tick();assert.deepEqual(paint,[1]);assert.equal(pending[2].input.width,768);assert.equal(pending[2].input.roughness,m.roughness);
 finish(2,3);await tick();assert.deepEqual(paint,[1,3]);
 }finally{renderer.dispose();globalThis.ImageData=old;}
});
