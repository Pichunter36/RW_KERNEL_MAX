import {test} from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {createPreviewMaterialStore} from '../ui/preview_materials.js';
import {applyMaterialIntent,materialAuthorityStamp,createMaterialWindowHost,MAT_EVENTS,MATERIAL_WINDOW} from '../ui/material_window/host.js';
const builtin='builtin:steel-polished';
const context=(store,selection=['body'],rev=1)=>({selection,stamp:materialAuthorityStamp(store,rev,selection)});
const apply=(store,p,c=context(store))=>applyMaterialIntent(store,{id:builtin,stamp:c.stamp,...p},c);
test('detached edit forks immutable builtin atomically and persists through main store',()=>{
 const store=createPreviewMaterialStore(),original={...store.resolve(builtin)};
 const result=apply(store,{kind:'edit',changes:{roughness:.42}});
 assert(result.id.startsWith('user:'));assert.equal(store.resolve(result.id).roughness,.42);assert.deepEqual(store.resolve(builtin),original);
 apply(store,{kind:'assign',id:result.id,selection:['body']});
 const restored=createPreviewMaterialStore();restored.loadProjectState(store.exportProjectState());
 assert.equal(restored.materialFor('body').id,result.id);
 apply(store,{kind:'delete',id:result.id});assert.equal(store.resolve(result.id),null);assert.equal(store.getAssignments().size,0);
});
test('stale revision, stale selection, invalid values and deletion of builtin fail before mutation',()=>{
 const store=createPreviewMaterialStore(),before=store.exportProjectState(),old=context(store,['body']);
 assert.throws(()=>apply(store,{kind:'assign',stamp:old.stamp,selection:['body']},context(store,['other'])),/STALE/);
 assert.throws(()=>apply(store,{kind:'assign',selection:['other']}),/SELECTION_CHANGED/);
 for(const changes of [{roughness:NaN},{roughness:0},{color:'red'},{id:'evil'},{clearcoat:1,metallic:1},{name:''}])assert.throws(()=>apply(store,{kind:'edit',changes}));
 assert.throws(()=>apply(store,{kind:'delete'}),/IMMUTABLE/);assert.deepEqual(store.exportProjectState(),before);
 const first=apply(store,{kind:'duplicate'});assert(first.id.startsWith('user:'));
 assert.throws(()=>apply(store,{kind:'edit',stamp:old.stamp,changes:{metallic:.3}}),/STALE/);
});
test('detached intents enforce existing 128 custom material and 2048 binding budgets',()=>{
 const store=createPreviewMaterialStore();for(let i=0;i<128;i++)store.createUser({name:'m'+i});
 assert.throws(()=>apply(store,{kind:'duplicate'}),/LIBRARY_FULL/);
 const ids=Array.from({length:2049},(_,i)=>'object'+i);assert.throws(()=>apply(store,{kind:'assign',selection:ids},context(store,ids)),/ASSIGNMENT_LIMIT/);
 assert.equal(store.getAssignments().size,0);
});
test('host opens one fixed window, sends authoritative snapshots, acknowledges intents and rejects old window epochs',async()=>{
 const store=createPreviewMaterialStore(),listeners=new Map(),sent=[],invoked=[];let selected=['body'],changes=0,rev=1;
 const events={listen:async(n,fn)=>{listeners.set(n,fn);return ()=>listeners.delete(n)},emitTo:async(label,name,payload)=>{sent.push({label,name,payload})}};
 const host=createMaterialWindowHost({store,getSelection:()=>selected,getSceneRevision:()=>rev,getLighting:()=>({mode:'STUDIO'}),events,invoke:async n=>invoked.push(n),onChange:()=>changes++,onLibraryChange:()=>{},message:()=>{}});
 await host.open(builtin);let snap=sent.at(-1).payload;
 assert.equal(invoked[0],'rw_material_editor_open');assert.equal(sent.at(-1).label,MATERIAL_WINDOW);assert.equal(snap.focusId,builtin);assert.equal(snap.materials.length,44);
 const send=p=>listeners.get(MAT_EVENTS.intent)({payload:p});
 send({requestId:1,windowEpoch:snap.windowEpoch,stamp:snap.stamp,id:builtin,kind:'assign',selection:selected});
 assert.equal(store.assignedId('body'),builtin);assert.equal(changes,1);assert.equal(sent.at(-1).payload.reply.ok,true);
 snap=sent.at(-1).payload;selected=['other'];rev++;
 send({requestId:2,windowEpoch:snap.windowEpoch,stamp:snap.stamp,id:builtin,kind:'assign',selection:['body']});assert.equal(sent.at(-1).payload.reply.ok,false);assert.equal(changes,1);
 listeners.get(MAT_EVENTS.hidden)({payload:true});const count=sent.length;host.refresh();assert.equal(sent.length,count);
 await host.open();assert.notEqual(sent.at(-1).payload.windowEpoch,snap.windowEpoch);
 send({requestId:3,windowEpoch:snap.windowEpoch,stamp:snap.stamp,id:builtin,kind:'assign',selection:['body']});assert.equal(changes,1);
 await host.dispose();assert.equal(listeners.size,0);
});
test('native window registration and no duplicate native dock/store',()=>{
 const read=p=>readFileSync(new URL('../'+p,import.meta.url),'utf8');
 const main=read('src-tauri/src/main.rs'),window=read('src-tauri/src/material_window.rs'),app=read('ui/app.js'),child=read('ui/material_window/window.js');
 assert.match(main,/material_window::setup\(app\)/);assert.match(main,/material_window::handle_event\(window,event\)/);assert.match(main,/material_window::close_with_main\(window.app_handle\(\)\)/);
 assert.match(window,/\.visible\(false\)\.build\(\)/);assert.match(window,/api.prevent_close\(\)/);assert.match(window,/visible_on/);
 assert.match(app,/if\(invoke&&window\.__TAURI__\?\.event\)\{\s*materialPanel=createMaterialWindowHost/);assert.match(app,/else\{\s*\/\/ Browser-only development preview/);
 assert.doesNotMatch(child,/createPreviewMaterialStore|loadProjectState|scene_dispatch|localStorage/);
 assert.match(child,/stamp:state.stamp/);assert.match(read('ui/material_properties.js'),/input.addEventListener\('change'/);
 assert.deepEqual(JSON.parse(read('src-tauri/capabilities/material-editor.json')).windows,['material-editor']);
});
