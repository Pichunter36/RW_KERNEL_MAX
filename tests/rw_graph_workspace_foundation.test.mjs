import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {createRecipeThumbnailCoordinator,thumbnailDimensions,thumbnailKey} from '../ui/material_editor/components/recipe_thumbnail_cache.js';
import {generatorLibraryRows} from '../ui/material_editor/components/recipe_browser.js';
import {bindPaletteActivation} from '../ui/graph_ui/palette_gestures.js';
import {newDraft,artistOperatorLabel} from '../ui/texture_graph/model.js';
import {resolveGeneratorSource} from '../ui/material_editor/services/generator_source_navigation.js';
const read=p=>readFileSync(new URL('../'+p,import.meta.url),'utf8');
const wait=async f=>{for(let i=0;i<400&&!f();i++)await new Promise(r=>setTimeout(r,5));assert.ok(f());};
const row={id:'lesson_e01',thumbnailIdentity:'a'.repeat(64),tile:{defaultSizeMm:[100,50]}};
function raw(r,status){const b=new Uint8Array(34);b[0]=status;b.set([137,80,78,71,13,10,26,10],1);const d=new DataView(b.buffer),[w,h]=thumbnailDimensions(r);d.setUint32(9,13);d.setUint32(13,0x49484452);d.setUint32(17,w);d.setUint32(21,h);return b;}
const callbacks={guard:()=>()=>true,busy:()=>false,changed:()=>{}};
test('I-A cold visible demand generates, warm surface restores disk automatically',async()=>{let disk=false,calls=[];const c=createRecipeThumbnailCoordinator(async(cmd,q)=>{if(cmd==='rw_pt_cancel')return;calls.push(q);const b=raw(row,disk?0:1);disk=true;return b;},{delay:1,makeUrl:()=> 'blob:test',revoke:()=>{}});const a=c.attach(callbacks),b=c.attach(callbacks);try{a.activate();a.refresh([row]);a.visible([row]);await wait(()=>a.get(row).status==='generated');b.activate();b.refresh([row]);b.visible([row]);await wait(()=>b.get(row).status==='disk hit');assert.equal(calls.length,2);assert.ok(calls.every(q=>!q.cacheOnly&&!q.force));assert.equal(a.get(row).url,undefined);}finally{c.dispose();}});
test('I-A stale lease cannot install old thumbnail or overlap native request',async()=>{let release,requests=0;const c=createRecipeThumbnailCoordinator(async(cmd,q)=>{if(cmd==='rw_pt_cancel')return;if(++requests===1)return new Promise(r=>release=r);return raw(row,2);},{delay:1,makeUrl:()=> 'blob:current',revoke:()=>{}});const a=c.attach(callbacks),b=c.attach(callbacks);try{a.activate();a.refresh([row]);a.visible([row]);await wait(()=>!!release);b.activate();b.refresh([row]);b.visible([row]);await new Promise(r=>setTimeout(r,20));assert.equal(requests,1);release(raw(row,1));await wait(()=>b.get(row).status==='not persisted');assert.equal(a.get(row).url,undefined);assert.equal(requests,2);}finally{c.dispose();}});
test('I-A saved draft key and native demand include exact digest and seed',async()=>{const d=newDraft('graph_'+'a'.repeat(32));d.settings.seed=17;const doc={id:d.recipe.id,name:'Panel',draft:d,role:'GENERATOR',documentHash:'sha256:'+'b'.repeat(64)};const r=generatorLibraryRows([], [doc],'MY GENERATORS',null)[0].thumbnailRow;assert.equal(r.draftHash,doc.documentHash);assert.notEqual(thumbnailKey(r),thumbnailKey({...r,draftHash:'sha256:'+'c'.repeat(64)}));let calls=[];const c=createRecipeThumbnailCoordinator(async(cmd,q)=>{if(cmd==='rw_pt_cancel')return;calls.push(q);return raw(r,1);},{delay:1,makeUrl:()=> 'blob:draft',revoke:()=>{}});try{const a=c.attach(callbacks);a.activate();a.refresh([r]);a.visible([r]);await wait(()=>a.get(r).status==='generated');assert.equal(calls[0].draftHash,doc.documentHash);assert.equal(calls[0].seed,17);}finally{c.dispose();}assert.equal(generatorLibraryRows([], [{...doc,archived:true}],'ARCHIVE',null)[0].thumbnailRow,null);});
test('I-A click selects; double-click or Enter creates once',()=>{const row=new EventTarget();let selected=0,activated=0;bindPaletteActivation(row,{select:()=>selected++,activate:()=>activated++});row.dispatchEvent(new Event('click'));assert.equal(activated,0);row.dispatchEvent(new Event('dblclick'));assert.equal(activated,1);const enter=new Event('keydown');Object.defineProperty(enter,'key',{value:'Enter'});row.dispatchEvent(enter);assert.equal(activated,2);assert.equal(selected,1);});
test('I-A exact source resolution fails closed for missing or invalid revision',async()=>{await assert.rejects(()=>resolveGeneratorSource(async()=>[],{kind:'project',id:'graph_x',revision:'a'.repeat(64)}));await assert.rejects(()=>resolveGeneratorSource(async()=>({}),{kind:'system',id:'lesson_e01',revision:'invalid'}));});
test('I-A shared canvas has no graph-domain imports; Field label is not Uniform',()=>{for(const p of ['canvas.js','layout.js','dom.js','palette_gestures.js'])assert.doesNotMatch(read('ui/graph_ui/'+p),/from ['"][^'"]*(texture_graph|material_editor)\//);assert.match(read('ui/material_editor/graph_workspace.js'),/graph_ui\/canvas\.js/);assert.equal(artistOperatorLabel({id:'field.constant.float@1',artistFamily:{id:'constant',label:'Constant',variant:'Value'}}),'Constant Field · Value');});


test('Generator bidirectional wire gesture only searches on meaningful empty canvas drops',async()=>{
 const {wireDropIntent}=await import('../ui/graph_ui/canvas.js');
 const to={node:'target',port:'radius',direction:'in'},from={node:'source',port:'out',direction:'out'};
 const expected={kind:'connect',source:{node:'source',port:'out'},target:'target',port:'radius'};
 assert.deepEqual(wireDropIntent(to,from,false,true),expected);assert.deepEqual(wireDropIntent(from,to,false,true),expected);
 assert.deepEqual(wireDropIntent(to,null,true,true),{kind:'search',origin:to});
 assert.equal(wireDropIntent(to,null,true,false),null);assert.equal(wireDropIntent(to,null,false,true),null);
 assert.equal(wireDropIntent(to,{...from,direction:'in'},false,true),null);assert.equal(wireDropIntent(to,{...from,node:'target'},false,true),null);
 assert.equal(wireDropIntent(from,to,false,false),null);
});
