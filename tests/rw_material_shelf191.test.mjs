import {test} from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {createPreviewMaterialStore} from '../ui/preview_materials.js';
import {DEFAULT_LIGHTING} from '../ui/preview_lighting.js';
import {materialThumbnailJob,createMaterialThumbnailCache} from '../ui/material_thumbnail_cache.js';
import {createMaterialWindowHost,MAT_EVENTS} from '../ui/material_window/host.js';
const tick=()=>new Promise(r=>setImmediate(r));
const store=()=>createPreviewMaterialStore();
const user=s=>s.createUser(s.resolve('builtin:steel-polished'));
const job=(s,id,light=DEFAULT_LIGHTING,shape='sphere')=>materialThumbnailJob(s.resolve(id),s.textureDrafts(),light,shape);
const png='iVBORw0KGgoAAAANSUhEUgAAAAIAAAABCAIAAAB7QOjdAAAAD0lEQVR4nGNocGD43/AfAAlDAz983xaNAAAAAElFTkSuQmCC';
const hash=createHash('sha256').update(Buffer.from(png,'base64')).digest('hex');
const asset={id:`tex_${hash}_data`,imageSha256:hash,dataBase64:png,descriptor:{contract:'rw.texture/1.0',kind:'image2d',imageEntry:'image.png',encoding:'png',width:2,height:1,channels:3,bitDepth:8,colorEncoding:'data',alphaSemantics:'none',orientation:'top-left'}};
test('S191 optical key isolates scalar changes, ignores labels/assignment and unrelated materials',()=>{
 const s=store(),a=user(s),b=user(s),a0=job(s,a.id),b0=job(s,b.id);
 s.editUser(a.id,{roughness:.8});assert.notEqual(job(s,a.id).key,a0.key);assert.equal(job(s,b.id).key,b0.key);
 const changed=job(s,a.id).key;s.editUser(a.id,{name:'Renamed'});s.assign(['obj'],a.id);
 assert.equal(job(s,a.id).key,changed);assert.notEqual(job(s,a.id,{...DEFAULT_LIGHTING,exposure:2}).key,changed);
 assert.notEqual(job(s,a.id,DEFAULT_LIGHTING,'box').key,changed);
 assert.equal(job(s,a.id,{...DEFAULT_LIGHTING,ao:.9}).key,changed); // not a native preview input
});
test('S191 texture content, channel, transform, normal strength, removal and roundtrip',()=>{
 const s=store(),a=user(s),b=user(s),b0=job(s,b.id).key;let last=job(s,a.id).key;
 const changed=()=>{const j=job(s,a.id);assert.notEqual(j.key,last);assert(!j.key.includes(png));last=j.key;assert.equal(job(s,b.id).key,b0);};
 s.attachTextureDraft(a.id,'geometry_normal',asset,'rgb',100);changed();
 s.setTextureNormalStrength(a.id,'geometry_normal',.5);changed();
 s.setTextureUvTransform(a.id,'geometry_normal',{rotationDeg:45,offsetU:.2,offsetV:0});changed();
 s.setTextureAddressMode(a.id,'geometry_normal','mirror');changed();
 s.setTextureRepeat(a.id,'geometry_normal',250);changed();
 s.attachTextureDraft(a.id,'specular_roughness',asset,'r',100);changed();
 s.attachTextureDraft(a.id,'specular_roughness',asset,'g',100);changed();
 const loaded=store();loaded.loadProjectState(s.exportProjectState());assert.equal(job(loaded,a.id).key,last);
 s.removeTextureDraft(a.id,'geometry_normal');changed();
 s.removeTextureDraft(a.id,'specular_roughness');changed();
});
test('S191 stale in-flight frame discarded; unrelated cached image retained; delete and reopen',async()=>{
 const s=store(),a=user(s),b=user(s),pending=[],paint=[];
 const c=createMaterialThumbnailCache({render:j=>new Promise(resolve=>pending.push({j,resolve})),onChange:id=>paint.push(id)});
 const refresh=(visible=[a.id,b.id])=>c.update(s.list().map(m=>job(s,m.id)),visible);
 refresh();assert.equal(pending.length,1);assert.equal(pending[0].j.id,a.id);
 s.editUser(a.id,{color:'#abcdef'});refresh();assert.equal(pending.length,1);pending[0].resolve('obsolete');await tick();
 assert.equal(c.image(a.id),null);assert.deepEqual(paint,[]);assert.equal(pending[1].j.material.color,'#abcdef');
 pending[1].resolve('new');await tick();assert.equal(c.image(a.id),'new');pending[2].resolve('other');await tick();
 s.editUser(a.id,{roughness:.99});refresh();assert.equal(c.image(a.id),null);assert.equal(c.image(b.id),'other');
 const exported=s.exportProjectState();s.removeUser(a.id);refresh([b.id]);pending[3].resolve('deleted');await tick();assert.equal(c.image(a.id),null);
 s.loadProjectState(exported);refresh([]);assert.equal(pending.length,4);refresh();assert.equal(pending.length,5);c.dispose();pending[4].resolve('disposed');await tick();assert.equal(c.image(a.id),null);
});
test('S191 failure is bounded, explicit retry, hidden work stops',async()=>{
 let calls=0,errors=0;const c=createMaterialThumbnailCache({render:async()=>{calls++;throw Error('GPU unavailable')},onError:()=>errors++});
 const a={id:'a',key:'1'};c.update([a],['a']);await tick();assert.equal(c.status('a'),'failed');assert.equal(errors,1);
 c.update([a],['a']);await tick();assert.equal(calls,1);c.suspend();c.retry();await tick();assert.equal(calls,1);
 c.update([a],['a']);await tick();assert.equal(calls,2);c.dispose();
});
test('S191 detached scalar mutation reaches main sync and updated material snapshot',async()=>{
 const s=store(),a=user(s),listeners=new Map(),sent=[];let synced=0,old=job(s,a.id).key;
 const host=createMaterialWindowHost({store:s,getSelection:()=>[],getSceneRevision:()=>1,getLighting:()=>DEFAULT_LIGHTING,
  events:{listen:async(n,f)=>{listeners.set(n,f);return()=>listeners.delete(n)},emitTo:async(_w,_n,p)=>sent.push(p)},invoke:async()=>{},
  onChange:()=>{synced++;assert.notEqual(job(s,a.id).key,old)},onLibraryChange:()=>{},message:()=>{}});
 await host.open(a.id);const snap=sent.at(-1);await listeners.get(MAT_EVENTS.intent)({payload:{kind:'edit',id:a.id,changes:{roughness:.91},stamp:snap.stamp,windowEpoch:snap.windowEpoch,requestId:1}});
 assert.equal(synced,1);assert.equal(sent.at(-1).reply.ok,true);assert.equal(sent.at(-1).materials.find(m=>m.id===a.id).roughness,.91);await host.dispose();
});
test('S191 both real UI surfaces use cache and shelf sync is on every committed appearance update',()=>{
 const read=p=>readFileSync(new URL('../'+p,import.meta.url),'utf8');
 assert.match(read('ui/app.js'),/function syncPreviewAppearance\(\)\{libraryBrowser\?\.refreshMaterials\(\)/);
 for(const p of ['ui/shelves_dock.js','ui/material_editor/services/material_swatches.js']){const code=read(p);assert.match(code,/createMaterialThumbnailCache\(/);assert.match(code,/thumbnailRenderer.snapshot\(job.material,job\)/);}
 const facade=read('ui/material_editor/parameters_workspace.js'),browser=read('ui/material_editor/components/material_browser.js'),preview=read('ui/material_editor/components/material_preview.js');
 assert.match(read('ui/material_editor/editor_services.js'),/else call\('refreshSwatches'\)/);assert.match(facade,/redraw,refreshSwatches,setBusy/);assert.match(facade,/createMaterialBrowser\(/);assert.match(facade,/createMaterialPreview\(/);assert.match(facade,/createMaterialSwatches\(/);
 assert.doesNotMatch(browser,/createMaterialPreviewRenderer|createMaterialThumbnailCache|store\.(?:editUser|assign|removeUser|createUser)/);assert.doesNotMatch(facade,/function drawList|function drawCategories|createMaterialThumbnailCache|createMaterialPreviewRenderer/);
 assert.match(preview,/projectTextureDraft\(getDrafts\(\),m.id,changes\)/);
 assert.match(facade,/getVisibleIds:\(\)=>isActive\(\)&&!projectLibraryOpen\(root\)\?browser.visibleIds\(\):\[\]/);assert.match(facade,/swatches.suspend\(\)/);
 assert.match(read('ui/shelves_dock.js'),/previewEnabled&&thumbnailRenderer.available\?ids:\[\]/);
});
