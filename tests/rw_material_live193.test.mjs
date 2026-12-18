import {test} from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {createViewportDraftSender,createViewportDraftHost} from '../ui/material_viewport_draft.js';
import {createPreviewMaterialStore} from '../ui/preview_materials.js';
import {createNativeBeautyAppearance} from '../ui/native_beauty_bridge.js';
import {DEFAULT_LIGHTING} from '../ui/preview_lighting.js';
import {createMaterialWindowHost,MAT_EVENTS} from '../ui/material_window/host.js';
import {createRwGpuManagedViewportBridge} from '../ui/renderer/native_managed_viewport_bridge.js';
const store=()=>{const s=createPreviewMaterialStore(),m=s.createUser(s.resolve('builtin:steel-polished'));s.assign(['obj'],m.id);return {s,m};};
const tick=()=>new Promise(r=>setImmediate(r));
function timers(){let id=0;const map=new Map();return {map,setTimer:f=>{map.set(++id,f);return id},clearTimer:i=>map.delete(i),fire(){const [i,f]=map.entries().next().value;map.delete(i);f();}};}
test('S193 sender coalesces, clears immediately, late update is older than clear',async()=>{
 const t=timers(),sent=[],release=[];const sender=createViewportDraftSender({...t,send:p=>{sent.push(p);return p.kind==='update'?new Promise(r=>release.push(r)):Promise.resolve()},context:()=>({stamp:'s',windowEpoch:1})});
 for(let i=10;i<80;i++)sender.update('user:a',{roughness:i/100});assert.equal(t.map.size,1);t.fire();assert.equal(sent.length,1);assert.equal(sent[0].changes.roughness,.79);
 sender.update('user:a',{roughness:.8});sender.update('user:a',{roughness:.9});assert.equal(t.map.size,0);const mark=sender.clear();assert.equal(sent.at(-1).kind,'clear');assert(mark>sent[0].sequence);release[0]();await tick();assert.equal(t.map.size,0);assert.equal(sent.length,2);sender.update('user:a',{roughness:.95});const sealed=sender.seal();assert(sealed>mark);assert.equal(t.map.size,0);assert.equal(sent.length,2,'commit watermark seals without an intermediate CLEAR');sender.dispose();
});
test('S193 host validates epoch/stamp/ranges, rejects delayed updates, lease restores without store writes',()=>{
 const {s,m}=store(),t=timers();let revision=1,visible=true,events=0;const h=createViewportDraftHost({...t,store:s,stamp:()=>String(revision),windowEpoch:()=>2,visible:()=>visible,onChange:()=>events++});
 const before=s.exportProjectState(),rev=s.projectRevision();const p={kind:'update',id:m.id,stamp:'1',windowEpoch:2,sequence:1,changes:{roughness:.87}};
 assert(h.accept(p));assert.deepEqual(h.read(),{id:m.id,changes:{roughness:.87}});assert(!h.accept({...p,sequence:2,changes:{roughness:2}}));assert(!h.accept({...p,sequence:2,windowEpoch:1}));
 const a=createNativeBeautyAppearance({getLighting:()=>DEFAULT_LIGHTING},s,h.read());assert.equal(a.materials.find(x=>x.id===m.id).roughness,.87);assert.deepEqual(s.exportProjectState(),before);assert.equal(s.projectRevision(),rev);
 assert(h.accept({...p,kind:'clear',sequence:3}));assert(!h.accept({...p,sequence:2}));assert.equal(h.read(),null);
 assert(h.accept({...p,sequence:4}));h.barrier(5);assert(!h.accept({...p,sequence:5}));assert.equal(h.read(),null);
 assert(h.accept({...p,sequence:6}));h.barrier(5);assert(h.read());t.fire();assert.equal(h.read(),null);
 assert(h.accept({...p,sequence:7}));revision++;assert.equal(h.read(),null);assert(!h.accept({...p,sequence:8}));assert(events>=6);assert.deepEqual(s.exportProjectState(),before);
 visible=false;assert(!h.accept({...p,sequence:9,stamp:'2'}));
});
test('S193 detached real Host draft/commit/cancel isolation and stale intent barrier',async()=>{
 const {s,m}=store(),listeners=new Map(),sent=[];let draws=0,commits=0;
 const h=createMaterialWindowHost({store:s,getSelection:()=>['obj'],getSceneRevision:()=>1,getLighting:()=>DEFAULT_LIGHTING,events:{listen:async(n,f)=>{listeners.set(n,f);return()=>listeners.delete(n)},emitTo:async(_w,_n,p)=>sent.push(p)},invoke:async()=>{},onViewportDraft:()=>draws++,onChange:()=>commits++,onLibraryChange:()=>{},message:()=>{}});
 await h.open(m.id);const {stamp,windowEpoch}=sent.at(-1);const packet={id:m.id,stamp,windowEpoch,sequence:1,kind:'update',changes:{roughness:.88}};
 listeners.get(MAT_EVENTS.preview)({payload:packet});assert.equal(h.viewportDraft().changes.roughness,.88);assert.equal(commits,0);assert.equal(s.resolve(m.id).roughness,m.roughness);assert.equal(sent.length,1);
 await listeners.get(MAT_EVENTS.intent)({payload:{kind:'edit',id:m.id,stamp,windowEpoch,requestId:1,previewSequence:2,changes:{roughness:.9}}});assert.equal(h.viewportDraft(),null);assert.equal(commits,1);assert.equal(s.resolve(m.id).roughness,.9);
 listeners.get(MAT_EVENTS.preview)({payload:{...packet,sequence:3}});assert.equal(h.viewportDraft(),null);
 listeners.get(MAT_EVENTS.preview)({payload:{...packet,stamp:sent.at(-1).stamp,sequence:4}});assert(h.viewportDraft());listeners.get(MAT_EVENTS.hidden)();assert.equal(h.viewportDraft(),null);assert(draws>=4);await h.dispose();
});
test('S193 managed bridge sends transient marker and draft only in material-aware mode, restores committed input',async()=>{
 const {s,m}=store();const old=globalThis.document;globalThis.document={hidden:false,documentElement:{classList:{add(){},remove(){}}}};
 let draft=null;const inputs=[];const host={clientWidth:500,clientHeight:400,getBoundingClientRect:()=>({left:0,top:0,width:500,height:400})};
 const viewport={getView:()=>({yaw:.1,pitch:.4,zoom:2,pan:[0,0],projection:'ortho',width:500,height:400}),setExternalRendererActive(){},getNativeGizmoLines:()=>[]};
 const bridge=createRwGpuManagedViewportBridge({host,viewport,deviceScale:()=>1,getMaterialPreview:()=>draft,getAppearance:d=>createNativeBeautyAppearance({getLighting:()=>DEFAULT_LIGHTING},s,d),invoke:async(n,args)=>{
  if(n==='rw_gpu_managed_status')return{contract:'rw.gpu.managed-status/1',enabled:true,startupBeauty:true};
  if(n==='rw_gpu_managed_rt_status')return{contract:'rw.gpu.rt5-status/1',state:'UNSUPPORTED',selectable:false};
  if(n==='rw_gpu_managed_update'){inputs.push(args.input);return{contract:'rw.gpu.managed-update/1',instanceCount:1};}
  if(n==='rw_gpu_managed_stats')return{contract:'rw.gpu.managed-stats/1',acceptedFrames:1};if(n==='rw_gpu_managed_stop')return null;throw Error(n);
 }});
 try{await bridge.start();bridge.setMode('beauty');await tick();draft={id:m.id,changes:{roughness:.86}};bridge.schedule();await tick();assert.equal(inputs.at(-1).materialPreviewActive,true);assert.equal(inputs.at(-1).appearance.materials.find(x=>x.id===m.id).roughness,.86);
 draft=null;bridge.schedule();await tick();assert.equal(inputs.at(-1).materialPreviewActive,undefined);assert.equal(inputs.at(-1).appearance.materials.find(x=>x.id===m.id).roughness,m.roughness);
 draft={id:m.id,changes:{roughness:.86}};bridge.setMode('wire');await tick();assert.equal(inputs.at(-1).materialPreviewActive,undefined);assert.equal(inputs.at(-1).appearance,null);
 }finally{await bridge.stop();globalThis.document=old;}
});
test('S193 FINAL admission is fail-closed in managed Rust; successful restore required; native job remains pinned',()=>{
 const rd=p=>readFileSync(new URL('../'+p,import.meta.url),'utf8');const rust=rd('src-tauri/src/rw_gpu_managed_viewport.rs'),native=rd('engine/rw_kernel_gpu/runtime/dcomp/rw_gpu_dcomp_session.cpp');
 const latch=rust.indexOf('if input.material_preview_active{session.material_preview_pending=true;}'),prepare=rust.indexOf('assemble_authoritative_wire_scene(&app_worker'),commit=rust.indexOf('session.module.commit(session.id)?;'),clear=rust.indexOf('if !input.material_preview_active{session.material_preview_pending=false;}');assert(latch>0&&latch<prepare&&prepare<commit&&commit<clear);
 assert.match(rust,/let committed=\(\|\|[\s\S]*?let doc=document.lock\(\)[\s\S]*?doc.execution_geometry_revision\(\)!=geometry_revision[\s\S]*?session.module.commit\(session.id\)\?;[\s\S]*?drop\(doc\)/);assert.match(rust,/session.scene_key!=key\|\|restore_material/);assert.match(rust,/if session.material_preview_pending\{return Err\("FINAL_MATERIAL_PREVIEW_ACTIVE_OR_RESTORE_PENDING"/);assert.match(native,/FinalJob job;job.source=h->current;/);
 assert.match(rd('src-tauri/src/rw_gpu_editor_adapter.rs'),/serde\(default\)\] material_preview_active:bool/);
});
