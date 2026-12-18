import {test} from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {createPreviewMaterialStore} from '../ui/preview_materials.js';
import {createPreviewLightingStore} from '../ui/preview_lighting.js';
import {exportProjectAppearance,normalizeProjectAppearance} from '../ui/project_appearance.js';
import {createNativeBeautyAppearance} from '../ui/native_beauty_bridge.js';
import {createMaterialWindowHost,MAT_EVENTS} from '../ui/material_window/host.js';
import {importTextureFile} from '../ui/material_texture_drafts.js';
// Actual 2x1 RGB PNG. JS tests cover storage/transport, not native PNG decode.
const dataBase64='iVBORw0KGgoAAAANSUhEUgAAAAIAAAABCAIAAAB7QOjdAAAAD0lEQVR4nGNocGD43/AfAAlDAz983xaNAAAAAElFTkSuQmCC';
const hash=createHash('sha256').update(Buffer.from(dataBase64,'base64')).digest('hex');
const asset=(colorEncoding='srgb')=>({id:`tex_${hash}_${colorEncoding}`,imageSha256:hash,dataBase64,descriptor:{contract:'rw.texture/1.0',kind:'image2d',imageEntry:'image.png',encoding:'png',width:2,height:1,channels:3,bitDepth:8,colorEncoding,alphaSemantics:'none',orientation:'top-left'}});
const importedRef={bundleKey:'a'.repeat(64),output:'image'};
const importedAsset=()=>({id:`texw_${createHash('sha256').update('rw.workspace.texture/1\0'+importedRef.bundleKey+'\0image').digest('hex')}_srgb`,imageSha256:hash,descriptor:asset().descriptor,workspaceSource:{...importedRef,semantic:'importColor',encoding:'png8.c3'}});
const importedReceipt=()=>({asset:importedAsset(),repeatSizeMm:[100,100]});
const newUser=store=>store.createUser(store.resolve('builtin:steel-polished'));
test('project draft import roundtrip, shared bytes and renderer isolation',()=>{
 const s=createPreviewMaterialStore(),l=createPreviewLightingStore(),m=newUser(s),objects=[{id:'one'}];s.assign(['one'],m.id);
 const oldNative=createNativeBeautyAppearance(l,s);
 s.attachTextureDraft(m.id,'base_color',asset(),'rgb',100);s.attachTextureDraft(m.id,'specular_roughness',asset('data'),'g',100);s.attachTextureDraft(m.id,'base_metalness',asset('data'),'b',100);
 assert.equal(s.textureDrafts().assets.length,2);assert.equal(s.textureDrafts().bindings.length,3);assert.deepEqual(createNativeBeautyAppearance(l,s),oldNative);
 const saved=exportProjectAppearance(s,l,objects);assert.equal(saved.contract,'rw.kernel.max.appearance/1.0');
 const restored=createPreviewMaterialStore(),rl=createPreviewLightingStore();const normalized=normalizeProjectAppearance(JSON.parse(JSON.stringify(saved)),['one']);restored.loadProjectState(normalized);rl.loadProjectState(normalized.lighting);assert.deepEqual(exportProjectAppearance(restored,rl,objects),saved);
 const copy=restored.createUser(restored.resolve(m.id));assert.equal(restored.textureDrafts().assets.length,2);assert.equal(restored.textureDrafts().bindings.length,6);
 restored.removeUser(m.id);assert.equal(restored.textureDrafts().bindings.length,3);restored.removeUser(copy.id);assert.equal(restored.textureDrafts().assets.length,2);assert.equal(restored.textureDrafts().bindings.length,0);assert.equal(exportProjectAppearance(restored,rl,objects).contract,'rw.kernel.max.appearance/1.0');
});
test('invalid texture drafts are transactional, old versions reject new fields',()=>{
 const s=createPreviewMaterialStore(),l=createPreviewLightingStore(),m=newUser(s);s.attachTextureDraft(m.id,'base_color',asset(),'rgb',100);const good=exportProjectAppearance(s,l,[]);
 assert.throws(()=>s.attachTextureDraft(m.id,'geometry_normal',asset(),'rgb',100));assert.throws(()=>s.attachTextureDraft(m.id,'base_color',asset(),'rgb',0));assert.throws(()=>s.attachTextureDraft('builtin:steel-polished','base_color',asset(),'rgb',100));
 assert.deepEqual(exportProjectAppearance(s,l,[]),good);
 for(const mutate of [a=>{a.textureDrafts.assets[0].descriptor.width=2048},a=>{a.textureDrafts.bindings[0].assetId='missing'},a=>{a.textureDrafts.bindings.push({...a.textureDrafts.bindings[0]})},a=>{a.contract='rw.kernel.max.appearance/0.5'},a=>{a.textureDrafts.assets[0].dataBase64='bad'}]){const bad=structuredClone(good);mutate(bad);assert.throws(()=>normalizeProjectAppearance(bad));}
 s.removeTextureDraft(m.id,'base_color');assert.equal(s.textureDrafts().assets.length,1);assert.equal(s.textureDrafts().bindings.length,0);s.deleteTextureAsset(asset().id);assert.deepEqual(s.textureDrafts(),{assets:[],bindings:[]});
});
test('native import awaited, stale authority rejects commit, failed import leaves state intact',async()=>{
 const s=createPreviewMaterialStore(),m=newUser(s),listeners=new Map(),sent=[];let resolveImport,revision=1;
 const events={listen:async(n,f)=>{listeners.set(n,f);return()=>listeners.delete(n)},emitTo:async(_l,_n,p)=>{sent.push(p)}};
 const host=createMaterialWindowHost({store:s,getSelection:()=>[],getSceneRevision:()=>revision,getLighting:()=>({}),events,invoke:async(n)=>n==='rw_material_texture_import_workspace'?new Promise(r=>{resolveImport=r}):null,onChange:()=>{},onLibraryChange:()=>{},message:()=>{}});
 await host.open(m.id);const send=()=>{const snap=sent.at(-1);return listeners.get(MAT_EVENTS.intent)({payload:{id:m.id,kind:'assignWorkspaceTexture',input:'base_color',channels:'rgb',repeatMm:100,reference:importedRef,stamp:snap.stamp,windowEpoch:snap.windowEpoch,requestId:1}})};
 let p=send();revision++;resolveImport(importedReceipt());await p;assert.equal(sent.at(-1).reply.ok,false);assert.equal(s.textureDrafts().bindings.length,0);
 p=send();resolveImport(importedReceipt());await p;assert.equal(sent.at(-1).reply.ok,true);assert.equal(s.textureDrafts().bindings.length,1);await host.dispose();
});
test('T1 binary file transport is bounded and original bytes travel unchanged to source import',async()=>{
 const bytes=Buffer.from(dataBase64,'base64');const file={name:'Текстура.png',size:bytes.length,arrayBuffer:async()=>Uint8Array.from(bytes).buffer};
 const invoke=async(cmd,frame)=>{assert.equal(cmd,'rw_material_texture_import');assert(frame instanceof Uint8Array);const n=new DataView(frame.buffer).getUint32(0,true);assert.deepEqual(JSON.parse(new TextDecoder().decode(frame.subarray(4,4+n))),{name:file.name,input:'base_color',channels:'rgb'});assert.deepEqual(Buffer.from(frame.subarray(4+n)),bytes);return importedRef;};
 assert.deepEqual(await importTextureFile(file,invoke,'base_color','rgb'),importedRef);await assert.rejects(importTextureFile({size:80*1024*1024+1,arrayBuffer:()=>{throw Error('not read')}},invoke,'base_color','rgb'),/80 MiB/);
 const read=p=>readFileSync(new URL('../'+p,import.meta.url),'utf8');assert.match(read('src-tauri/src/material_texture_import.rs'),/InvokeBody::Raw/);assert.match(read('src-tauri/src/procedural_texture_production.rs'),/pack_imported_png/);assert.doesNotMatch(read('src-tauri/src/material_workspace_compiled.rs'),/imported_source_provider/);assert.match(read('src-tauri/src/material_workspace_persistence.rs'),/RW_TEXTURE_SOURCE_ONLY_REQUIRED/);assert.match(read('src-tauri/src/main.rs'),/material_texture_import::rw_material_texture_import/);
});

test('MAT-1G standalone resources persist, V6 strict, deletion guarded and bulk repeat atomic',()=>{
 const s=createPreviewMaterialStore(),l=createPreviewLightingStore();s.importTextureAsset(asset());s.importTextureAsset(asset());assert.equal(s.textureDrafts().assets.length,1);const saved=exportProjectAppearance(s,l,[]);assert.equal(saved.contract,'rw.kernel.max.appearance/1.0');assert.throws(()=>normalizeProjectAppearance({...saved,contract:'rw.kernel.max.appearance/0.6'}));
 const restored=createPreviewMaterialStore();restored.loadProjectState(normalizeProjectAppearance(saved));assert.deepEqual(restored.textureDrafts(),saved.textureDrafts);const m=newUser(restored);restored.attachTextureDraft(m.id,'base_color',asset(),'rgb',100);restored.attachTextureDraft(m.id,'emission_color',asset(),'rgb',200);assert.throws(()=>restored.deleteTextureAsset(asset().id));assert.throws(()=>restored.setAllTextureRepeats(m.id,0));restored.setAllTextureRepeats(m.id,320);assert.deepEqual(restored.textureDrafts().bindings.map(b=>b.repeatMm),[320,320]);restored.removeUser(m.id);assert.equal(restored.textureDrafts().assets.length,1);restored.deleteTextureAsset(asset().id);assert.deepEqual(restored.textureDrafts(),{assets:[],bindings:[]});
});
test('T1 import without material assignment and reference-only assignment revalidate native source',async()=>{
 const s=createPreviewMaterialStore(),m=newUser(s),listeners=new Map(),sent=[],calls=[];const events={listen:async(n,f)=>{listeners.set(n,f);return()=>listeners.delete(n)},emitTo:async(_l,_n,p)=>{sent.push(p)}};
 const host=createMaterialWindowHost({store:s,getSelection:()=>[],getSceneRevision:()=>1,getLighting:()=>({}),events,invoke:async(n,args)=>{if(n==='rw_material_texture_import_workspace'){calls.push(args);return importedReceipt();}},onChange:()=>{},onLibraryChange:()=>{},message:()=>{}});await host.open();let rid=0;const send=async(kind,extra)=>{const snap=sent.at(-1);await listeners.get(MAT_EVENTS.intent)({payload:{id:m.id,kind,stamp:snap.stamp,windowEpoch:snap.windowEpoch,requestId:++rid,...extra}});return sent.at(-1).reply.ok;};
 const inputs={input:'base_color',channels:'rgb',repeatMm:100};assert.equal(await send('importTextureAsset',{...inputs,dataBase64}),false);assert.equal(await send('importTextureAsset',{...inputs,reference:importedRef}),true);assert.equal(s.textureDrafts().bindings.length,0);assert.equal(await send('assignTextureAsset',{...inputs,assetId:importedAsset().id}),true);assert.deepEqual(calls[1].reference,importedRef);assert.equal(await send('deleteTextureAsset',{assetId:importedAsset().id}),false);assert.equal(await send('removeTexture',{input:'base_color'}),true);assert.equal(await send('deleteTextureAsset',{assetId:importedAsset().id}),true);assert.equal(s.textureDrafts().assets.length,0);await host.dispose();
});

test('S155 linked Repeat: join inherits, edit atomic, replacement retains membership, unlink retains value',()=>{
 const s=createPreviewMaterialStore(),m=newUser(s),n=newUser(s),a=asset(),d=asset('data');
 s.attachTextureDraft(m.id,'base_color',a,'rgb',100);s.attachTextureDraft(m.id,'specular_roughness',d,'g',200);s.attachTextureDraft(m.id,'geometry_normal',d,'rgb',300);s.attachTextureDraft(n.id,'base_color',a,'rgb',400);
 const read=(id,input)=>s.textureDrafts().bindings.find(b=>b.materialId===id&&b.input===input);
 s.setTextureMappingMembership(m.id,'base_color',true);s.setTextureMappingMembership(m.id,'specular_roughness',true);
 assert.equal(read(m.id,'specular_roughness').repeatMm,100);const rev=s.projectRevision();s.setTextureRepeat(m.id,'specular_roughness',500);assert.equal(s.projectRevision(),rev+1);
 assert.equal(read(m.id,'base_color').repeatMm,500);assert.equal(read(m.id,'geometry_normal').repeatMm,300);assert.equal(read(n.id,'base_color').repeatMm,400);
 const before=s.textureDrafts(),beforeRev=s.projectRevision();assert.throws(()=>s.setTextureRepeat(m.id,'base_color',0));assert.throws(()=>s.setTextureMappingMembership(m.id,'base_color','true'));assert.throws(()=>s.setTextureRepeat(m.id,'coat_weight',50));assert.deepEqual(s.textureDrafts(),before);assert.equal(s.projectRevision(),beforeRev);
 s.attachTextureDraft(m.id,'specular_roughness',d,'b',500);assert.equal(read(m.id,'specular_roughness').mappingSet,'shared');assert.equal(read(m.id,'specular_roughness').channels,'b');
 s.setTextureMappingMembership(m.id,'specular_roughness',false);assert.equal(read(m.id,'specular_roughness').repeatMm,500);assert.equal(read(m.id,'specular_roughness').mappingSet,undefined);
 s.setTextureRepeat(m.id,'base_color',600);assert.equal(read(m.id,'specular_roughness').repeatMm,500);
 s.removeTextureDraft(m.id,'base_color');s.attachTextureDraft(m.id,'base_color',a,'rgb',100);assert.equal(read(m.id,'base_color').mappingSet,undefined);
});
test('S155 Appearance/0.8 roundtrip, duplicate isolation, downgrade rejection, strict group validation',()=>{
 const s=createPreviewMaterialStore(),l=createPreviewLightingStore(),m=newUser(s);s.attachTextureDraft(m.id,'base_color',asset(),'rgb',100);s.attachTextureDraft(m.id,'specular_roughness',asset('data'),'r',200);
 s.setTextureMappingMembership(m.id,'base_color',true);s.setTextureMappingMembership(m.id,'specular_roughness',true);
 const saved=exportProjectAppearance(s,l,[]);assert.equal(saved.contract,'rw.kernel.max.appearance/1.0');assert.deepEqual(normalizeProjectAppearance(JSON.parse(JSON.stringify(saved))),saved);
 for(const mutate of [a=>a.contract='rw.kernel.max.appearance/0.7',a=>a.contract='rw.kernel.max.appearance/0.6',a=>a.textureDrafts.bindings[0].repeatMm=200,a=>a.textureDrafts.bindings[0].mappingSet='invalid',a=>a.textureDrafts.bindings[0].mappingSet=null]){const bad=structuredClone(saved);mutate(bad);assert.throws(()=>normalizeProjectAppearance(bad));}
 const restored=createPreviewMaterialStore();restored.loadProjectState(normalizeProjectAppearance(saved));const copy=restored.createUser(restored.resolve(m.id));restored.setTextureRepeat(copy.id,'base_color',800);
 assert.deepEqual(restored.textureDrafts().bindings.filter(b=>b.materialId===m.id).map(b=>b.repeatMm),[100,100]);assert.deepEqual(restored.textureDrafts().bindings.filter(b=>b.materialId===copy.id).map(b=>b.repeatMm),[800,800]);
 for(const b of restored.textureDrafts().bindings)restored.setTextureMappingMembership(b.materialId,b.input,false);
 assert.equal(exportProjectAppearance(restored,l,[]).contract,'rw.kernel.max.appearance/1.0');
});
test('S155 viewport and preview projection strip authoring membership but execute resolved repeat across map slots',async()=>{
 const {nativeBaseColorInput,PROGRESSIVE_MAP_INPUTS}=await import('../ui/renderer/native_base_color_input.js');
 const s=createPreviewMaterialStore(),m=newUser(s);s.attachTextureDraft(m.id,'base_color',asset(),'rgb',100);s.attachTextureDraft(m.id,'specular_roughness',asset('data'),'g',200);s.attachTextureDraft(m.id,'coat_weight',asset('data'),'b',300);
 const render=inputs=>nativeBaseColorInput(s.textureDrafts(),{assignments:{preview:m.id}},inputs);
 const initial=render();s.setTextureMappingMembership(m.id,'base_color',true);assert.deepEqual(render(),initial);
 s.setTextureMappingMembership(m.id,'specular_roughness',true);s.setTextureMappingMembership(m.id,'coat_weight',true);s.setTextureRepeat(m.id,'coat_weight',250);
 assert.deepEqual(render().bindings.map(b=>b.repeatMm),[250,250,250]);const rt=render(PROGRESSIVE_MAP_INPUTS);assert.equal(rt.bindings.length,2);assert(rt.bindings.every(b=>b.repeatMm===250&&!Object.hasOwn(b,'mappingSet')));
});
test('S155 detached editor mapping intents respect authority stamp and commit once without decoding image again',async()=>{
 const s=createPreviewMaterialStore(),m=newUser(s),listeners=new Map(),sent=[];let updates=0,decodes=0;
 s.attachTextureDraft(m.id,'base_color',asset(),'rgb',100);s.attachTextureDraft(m.id,'specular_roughness',asset('data'),'r',200);
 const events={listen:async(n,f)=>{listeners.set(n,f);return()=>listeners.delete(n)},emitTo:async(_l,_n,p)=>{sent.push(p)}};
 const host=createMaterialWindowHost({store:s,getSelection:()=>[],getSceneRevision:()=>1,getLighting:()=>({}),events,invoke:async n=>{if(n==='rw_material_texture_import')decodes++;},onChange:()=>{updates++},onLibraryChange:()=>{},message:()=>{}});await host.open(m.id);let requestId=0;const stale=sent.at(-1).stamp;
 const send=async(kind,extra,stamp=sent.at(-1).stamp)=>{const snap=sent.at(-1);await listeners.get(MAT_EVENTS.intent)({payload:{id:m.id,kind,stamp,windowEpoch:snap.windowEpoch,requestId:++requestId,...extra}});return sent.at(-1).reply.ok;};
 assert.equal(await send('setTextureMappingMembership',{input:'base_color',linked:true}),true);assert.equal(await send('setTextureMappingMembership',{input:'specular_roughness',linked:true},stale),false);assert.equal(await send('setTextureMappingMembership',{input:'specular_roughness',linked:true}),true);assert.equal(await send('setTextureRepeat',{input:'base_color',repeatMm:123}),true);assert.equal(updates,3);assert.equal(decodes,0);assert.deepEqual(s.textureDrafts().bindings.map(b=>b.repeatMm),[123,123]);await host.dispose();
});

test('S156 value transform is binding-local, transactional, and versioned',()=>{
 const s=createPreviewMaterialStore(),l=createPreviewLightingStore(),m=newUser(s),a=asset('data');
 s.attachTextureDraft(m.id,'specular_roughness',a,'g',100);s.attachTextureDraft(m.id,'base_metalness',a,'b',200);s.attachTextureDraft(m.id,'geometry_normal',a,'rgb',300);
 s.setTextureMappingMembership(m.id,'specular_roughness',true);s.setTextureMappingMembership(m.id,'base_metalness',true);
 const t={factor:.5,bias:.25,invert:true};const before=s.projectRevision();s.setTextureValueTransform(m.id,'specular_roughness',t);assert.equal(s.projectRevision(),before+1);
 const binding=input=>s.textureDrafts().bindings.find(b=>b.materialId===m.id&&b.input===input);
 assert.deepEqual(binding('specular_roughness').valueTransform,t);assert.equal(binding('base_metalness').valueTransform,undefined);assert.deepEqual(s.textureDrafts().assets,[a]);
 const valid=s.textureDrafts(),rev=s.projectRevision();for(const bad of [{factor:1,bias:.1,invert:false},{factor:-.1,bias:0,invert:false},{factor:.5,bias:0,invert:'true'},{factor:.5,bias:0,invert:true,extra:1},null])assert.throws(()=>s.setTextureValueTransform(m.id,'specular_roughness',bad));
 assert.throws(()=>s.setTextureValueTransform(m.id,'geometry_normal',t));assert.deepEqual(s.textureDrafts(),valid);assert.equal(s.projectRevision(),rev);
 s.attachTextureDraft(m.id,'specular_roughness',a,'r',400);assert.deepEqual(binding('specular_roughness').valueTransform,t);assert.equal(binding('base_metalness').repeatMm,400);
 const saved=exportProjectAppearance(s,l,[]);assert.equal(saved.contract,'rw.kernel.max.appearance/1.0');assert.throws(()=>normalizeProjectAppearance({...saved,contract:'rw.kernel.max.appearance/0.8'}));
 const malformed=structuredClone(saved);malformed.textureDrafts.bindings.find(b=>b.valueTransform).valueTransform=null;assert.throws(()=>normalizeProjectAppearance(malformed));
 const restored=createPreviewMaterialStore();restored.loadProjectState(normalizeProjectAppearance(JSON.parse(JSON.stringify(saved))));assert.deepEqual(restored.textureDrafts(),s.textureDrafts());
 const copy=restored.createUser(restored.resolve(m.id));restored.setTextureValueTransform(copy.id,'specular_roughness',{factor:1,bias:0,invert:false});assert.deepEqual(restored.textureDrafts().bindings.find(b=>b.materialId===m.id&&b.input==='specular_roughness').valueTransform,t);
 s.setTextureValueTransform(m.id,'specular_roughness',{factor:1,bias:0,invert:false});assert.equal(binding('specular_roughness').valueTransform,undefined);assert.equal(exportProjectAppearance(s,l,[]).contract,'rw.kernel.max.appearance/1.0');
});

test('S156 resolved renderer packet retains value transform and immutable asset',async()=>{
 const {nativeBaseColorInput,BEAUTY_MAP_INPUTS,PROGRESSIVE_MAP_INPUTS}=await import('../ui/renderer/native_base_color_input.js');
 const s=createPreviewMaterialStore(),m=newUser(s),a=asset(),t={factor:.7,bias:.2,invert:false};
 s.attachTextureDraft(m.id,'base_color',a,'rgb',100);s.setTextureMappingMembership(m.id,'base_color',true);s.setTextureValueTransform(m.id,'base_color',t);
 for(const inputs of [BEAUTY_MAP_INPUTS,PROGRESSIVE_MAP_INPUTS]){const p=nativeBaseColorInput(s.textureDrafts(),{assignments:{one:m.id}},inputs);assert.deepEqual(p.assets,[a]);assert.deepEqual(p.bindings[0].valueTransform,t);assert.equal(p.bindings[0].mappingSet,undefined);}
 const listeners=new Map(),sent=[];let changes=0;
 const events={listen:async(n,f)=>{listeners.set(n,f);return()=>listeners.delete(n)},emitTo:async(_l,_n,p)=>sent.push(p)};
 const host=createMaterialWindowHost({store:s,getSelection:()=>[],getSceneRevision:()=>1,getLighting:()=>({}),events,invoke:async()=>{},onChange:()=>changes++,onLibraryChange:()=>{},message:()=>{}});await host.open();
 const snap=sent.at(-1);const send=async(stamp,requestId)=>{await listeners.get(MAT_EVENTS.intent)({payload:{id:m.id,kind:'setTextureValueTransform',input:'base_color',transform:{factor:.5,bias:.5,invert:true},stamp,windowEpoch:snap.windowEpoch,requestId}});return sent.at(-1).reply.ok;};
 assert.equal(await send(snap.stamp,1),true);assert.equal(await send(snap.stamp,2),false);assert.equal(changes,1);assert.deepEqual(s.textureDrafts().assets,[a]);await host.dispose();
});

test('S157 normal strength is binding-local, zero is explicit, identity is omitted and project version is strict',()=>{
 const s=createPreviewMaterialStore(),l=createPreviewLightingStore(),m=newUser(s),a=asset('data');
 s.attachTextureDraft(m.id,'geometry_normal',a,'rgb',100);s.attachTextureDraft(m.id,'base_metalness',a,'g',200);
 s.setTextureMappingMembership(m.id,'geometry_normal',true);s.setTextureMappingMembership(m.id,'base_metalness',true);
 const rev=s.projectRevision();s.setTextureNormalStrength(m.id,'geometry_normal',0);assert.equal(s.projectRevision(),rev+1);
 const binding=(id,input)=>s.textureDrafts().bindings.find(b=>b.materialId===id&&b.input===input);
 assert.equal(binding(m.id,'geometry_normal').normalStrength,0);assert.equal(binding(m.id,'base_metalness').normalStrength,undefined);
 const good=s.textureDrafts(),current=s.projectRevision();for(const bad of [-.01,1.01,NaN,Infinity,'0.5',null])assert.throws(()=>s.setTextureNormalStrength(m.id,'geometry_normal',bad));
 assert.throws(()=>s.setTextureNormalStrength(m.id,'base_metalness',.5));assert.deepEqual(s.textureDrafts(),good);assert.equal(s.projectRevision(),current);
 s.attachTextureDraft(m.id,'geometry_normal',a,'rgb',250);assert.equal(binding(m.id,'geometry_normal').normalStrength,0);assert.equal(binding(m.id,'base_metalness').repeatMm,250);
 const saved=exportProjectAppearance(s,l,[]);assert.equal(saved.contract,'rw.kernel.max.appearance/1.0');assert.throws(()=>normalizeProjectAppearance({...saved,contract:'rw.kernel.max.appearance/0.9'}));
 for(const bad of [1,null,-.1,1.01,'0']){const x=structuredClone(saved);x.textureDrafts.bindings.find(b=>b.input==='geometry_normal').normalStrength=bad;assert.throws(()=>normalizeProjectAppearance(x));}
 const restored=createPreviewMaterialStore();restored.loadProjectState(normalizeProjectAppearance(JSON.parse(JSON.stringify(saved))));assert.deepEqual(restored.textureDrafts(),s.textureDrafts());
 const copy=s.createUser(s.resolve(m.id));s.setTextureNormalStrength(copy.id,'geometry_normal',.25);assert.equal(binding(m.id,'geometry_normal').normalStrength,0);assert.equal(binding(copy.id,'geometry_normal').normalStrength,.25);
 s.removeUser(copy.id);s.setTextureNormalStrength(m.id,'geometry_normal',1);assert.equal(binding(m.id,'geometry_normal').normalStrength,undefined);assert.equal(exportProjectAppearance(s,l,[]).contract,'rw.kernel.max.appearance/1.0');assert.deepEqual(s.textureDrafts().assets,[a]);
});

test('S157 normal strength survives actual renderer projection and detached intent validation',async()=>{
 const {nativeBaseColorInput,BEAUTY_MAP_INPUTS,PROGRESSIVE_MAP_INPUTS}=await import('../ui/renderer/native_base_color_input.js');
 const s=createPreviewMaterialStore(),m=newUser(s),a=asset('data');s.attachTextureDraft(m.id,'geometry_normal',a,'rgb',100);s.setTextureMappingMembership(m.id,'geometry_normal',true);s.setTextureNormalStrength(m.id,'geometry_normal',.4);
 for(const inputs of [BEAUTY_MAP_INPUTS,PROGRESSIVE_MAP_INPUTS]){const p=nativeBaseColorInput(s.textureDrafts(),{assignments:{one:m.id}},inputs);assert.deepEqual(p.assets,[a]);assert.equal(p.bindings[0].normalStrength,.4);assert.equal(p.bindings[0].mappingSet,undefined);}
 const listeners=new Map(),sent=[];let changes=0;
 const events={listen:async(n,f)=>{listeners.set(n,f);return()=>listeners.delete(n)},emitTo:async(_l,_n,p)=>sent.push(p)};
 const host=createMaterialWindowHost({store:s,getSelection:()=>[],getSceneRevision:()=>1,getLighting:()=>({}),events,invoke:async()=>{},onChange:()=>changes++,onLibraryChange:()=>{},message:()=>{}});await host.open();
 const snap=sent.at(-1);const send=async(stamp,requestId)=>{await listeners.get(MAT_EVENTS.intent)({payload:{id:m.id,kind:'setTextureNormalStrength',input:'geometry_normal',strength:0,stamp,windowEpoch:snap.windowEpoch,requestId}});return sent.at(-1).reply.ok;};
 assert.equal(await send(snap.stamp,1),true);assert.equal(await send(snap.stamp,2),false);assert.equal(changes,1);assert.equal(s.textureDrafts().bindings[0].normalStrength,0);assert.deepEqual(s.textureDrafts().assets,[a]);await host.dispose();
});

test('S157 normal XY affine staging commutes with mip blending, preserves Z and gives flat at zero',()=>{
 // Independent arithmetic oracle; not an execution test of native Rust.
 const a=[.2,.8,.9,.1],b=[.7,.35,.6,.95],mix=(a,b,t)=>a.map((x,i)=>x+(b[i]-x)*t);
 const staged=(v,s)=>v.map((x,i)=>i<2?Math.fround(Math.fround(x*s)+Math.fround(.5*(1-s))):x);
 for(const strength of [0,.25,.5,.75,1])for(const t of [0,.2,.5,.8,1]){
  const sample=mix(a,b,t),actual=mix(staged(a,strength),staged(b,strength),t);
  for(let i=0;i<2;i++)assert(Math.abs((2*actual[i]-1)-strength*(2*sample[i]-1))<1e-6);
  assert.equal(actual[2],sample[2]);assert.equal(actual[3],sample[3]);if(strength===0)assert.deepEqual(actual.slice(0,2),[.5,.5]);
 }
});

test('S161 UV transform: full shared mapping, local isolation, replace and persistence',()=>{
 const s=createPreviewMaterialStore(),l=createPreviewLightingStore(),m=newUser(s),a=asset('data'),t={rotationDeg:37.5,offsetU:-.25,offsetV:.125};
 for(const [input,ch] of [['geometry_normal','rgb'],['specular_roughness','g'],['base_metalness','b']])s.attachTextureDraft(m.id,input,a,ch,100);
 const get=(input,id=m.id)=>s.textureDrafts().bindings.find(b=>b.input===input&&b.materialId===id);
 s.setTextureUvTransform(m.id,'geometry_normal',t);s.setTextureMappingMembership(m.id,'geometry_normal',true);s.setTextureMappingMembership(m.id,'specular_roughness',true);
 assert.deepEqual(get('specular_roughness').uvTransform,t);assert.equal(get('base_metalness').uvTransform,undefined);
 const next={rotationDeg:-90,offsetU:1,offsetV:-1},rev=s.projectRevision();s.setTextureUvTransform(m.id,'specular_roughness',next);assert.equal(s.projectRevision(),rev+1);assert.deepEqual(get('geometry_normal').uvTransform,next);
 s.setTextureRepeat(m.id,'geometry_normal',500);assert.deepEqual(get('specular_roughness').uvTransform,next);assert.equal(get('specular_roughness').repeatMm,500);
 s.setTextureMappingMembership(m.id,'specular_roughness',false);s.attachTextureDraft(m.id,'specular_roughness',a,'r',250);assert.deepEqual(get('specular_roughness').uvTransform,next);
 s.setTextureUvTransform(m.id,'geometry_normal',t);assert.deepEqual(get('specular_roughness').uvTransform,next);
 const saved=exportProjectAppearance(s,l,[]);assert.equal(saved.contract,'rw.kernel.max.appearance/1.0');assert.throws(()=>normalizeProjectAppearance({...saved,contract:'rw.kernel.max.appearance/0.10'}));
 const restored=createPreviewMaterialStore();restored.loadProjectState(normalizeProjectAppearance(saved));assert.deepEqual(restored.textureDrafts(),saved.textureDrafts);
 const copy=s.createUser(s.resolve(m.id));s.setTextureUvTransform(copy.id,'geometry_normal',next);assert.deepEqual(get('geometry_normal').uvTransform,t);assert.deepEqual(get('geometry_normal',copy.id).uvTransform,next);
 s.removeUser(copy.id);for(const input of ['geometry_normal','specular_roughness'])s.setTextureUvTransform(m.id,input,{rotationDeg:0,offsetU:0,offsetV:0});assert.equal(exportProjectAppearance(s,l,[]).contract,'rw.kernel.max.appearance/1.0');assert.deepEqual(s.textureDrafts().assets,[a]);
});
test('S161 rejects invalid and inconsistent shared UV state atomically',()=>{
 const s=createPreviewMaterialStore(),l=createPreviewLightingStore(),m=newUser(s),a=asset('data'),t={rotationDeg:45,offsetU:.2,offsetV:-.1};
 for(const input of ['base_metalness','specular_roughness']){s.attachTextureDraft(m.id,input,a,'r',100);s.setTextureMappingMembership(m.id,input,true);}
 s.setTextureUvTransform(m.id,'base_metalness',t);const before=s.textureDrafts(),rev=s.projectRevision();
 for(const bad of [null,{}, {...t,rotationDeg:181},{...t,offsetU:1.001},{...t,offsetV:NaN},{...t,rotationDeg:'45'},{...t,extra:0}])assert.throws(()=>s.setTextureUvTransform(m.id,'base_metalness',bad));
 assert.deepEqual(s.textureDrafts(),before);assert.equal(s.projectRevision(),rev);
 const saved=exportProjectAppearance(s,l,[]);for(const bad of [null,{rotationDeg:0,offsetU:0,offsetV:0},{...t,offsetV:.7}]){const x=structuredClone(saved);x.textureDrafts.bindings[1].uvTransform=bad;assert.throws(()=>normalizeProjectAppearance(x));}
});
test('S161 resolved packets and detached intent preserve authored UV; stale intents rejected',async()=>{
 const {nativeBaseColorInput,BEAUTY_MAP_INPUTS,PROGRESSIVE_MAP_INPUTS}=await import('../ui/renderer/native_base_color_input.js');
 const s=createPreviewMaterialStore(),m=newUser(s),a=asset(),t={rotationDeg:45,offsetU:.25,offsetV:-.5};s.attachTextureDraft(m.id,'base_color',a,'rgb',100);s.setTextureMappingMembership(m.id,'base_color',true);
 const listeners=new Map(),sent=[];let changes=0;const events={listen:async(n,f)=>{listeners.set(n,f);return()=>listeners.delete(n)},emitTo:async(_l,_n,p)=>sent.push(p)};
 const host=createMaterialWindowHost({store:s,getSelection:()=>[],getSceneRevision:()=>1,getLighting:()=>({}),events,invoke:async()=>{},onChange:()=>changes++,onLibraryChange:()=>{},message:()=>{}});await host.open();const snap=sent.at(-1);
 const send=async(requestId)=>{await listeners.get(MAT_EVENTS.intent)({payload:{id:m.id,kind:'setTextureUvTransform',input:'base_color',transform:t,stamp:snap.stamp,windowEpoch:snap.windowEpoch,requestId}});return sent.at(-1).reply.ok;};
 assert.equal(await send(1),true);assert.equal(await send(2),false);assert.equal(changes,1);
 for(const inputs of [BEAUTY_MAP_INPUTS,PROGRESSIVE_MAP_INPUTS]){const p=nativeBaseColorInput(s.textureDrafts(),{assignments:{one:m.id}},inputs);assert.deepEqual(p.assets,[a]);assert.deepEqual(p.bindings[0].uvTransform,t);assert.equal(p.bindings[0].mappingSet,undefined);}await host.dispose();
});

test('S163 Address Modes share atomically, preserve local, replace, duplicate and roundtrip',()=>{
 const s=createPreviewMaterialStore(),l=createPreviewLightingStore(),m=newUser(s),a=asset('data');
 for(const input of ['geometry_normal','specular_roughness','base_metalness'])s.attachTextureDraft(m.id,input,a,input==='geometry_normal'?'rgb':'r',100);
 const get=(input,id=m.id)=>s.textureDrafts().bindings.find(b=>b.materialId===id&&b.input===input);
 s.setTextureAddressMode(m.id,'geometry_normal','mirror');s.setTextureMappingMembership(m.id,'geometry_normal',true);s.setTextureMappingMembership(m.id,'specular_roughness',true);
 assert.equal(get('specular_roughness').addressMode,'mirror');assert.equal(get('base_metalness').addressMode,undefined);
 const rev=s.projectRevision();s.setTextureAddressMode(m.id,'specular_roughness','clamp');assert.equal(s.projectRevision(),rev+1);assert.equal(get('geometry_normal').addressMode,'clamp');
 s.setTextureUvTransform(m.id,'geometry_normal',{rotationDeg:30,offsetU:.25,offsetV:0});s.setTextureRepeat(m.id,'geometry_normal',250);assert.equal(get('specular_roughness').addressMode,'clamp');
 s.setTextureMappingMembership(m.id,'specular_roughness',false);s.attachTextureDraft(m.id,'specular_roughness',a,'g',125);assert.equal(get('specular_roughness').addressMode,'clamp');
 s.setTextureAddressMode(m.id,'geometry_normal','mirror');assert.equal(get('specular_roughness').addressMode,'clamp');
 const saved=exportProjectAppearance(s,l,[]);assert.equal(saved.contract,'rw.kernel.max.appearance/1.0');assert.throws(()=>normalizeProjectAppearance({...saved,contract:'rw.kernel.max.appearance/0.11'}));
 const restored=createPreviewMaterialStore();restored.loadProjectState(normalizeProjectAppearance(JSON.parse(JSON.stringify(saved))));assert.deepEqual(restored.textureDrafts(),saved.textureDrafts);
 const copy=s.createUser(s.resolve(m.id));s.setTextureAddressMode(copy.id,'geometry_normal','repeat');assert.equal(get('geometry_normal').addressMode,'mirror');assert.equal(get('geometry_normal',copy.id).addressMode,undefined);s.removeUser(copy.id);
 for(const input of ['geometry_normal','specular_roughness'])s.setTextureAddressMode(m.id,input,'repeat');assert.equal(exportProjectAppearance(s,l,[]).contract,'rw.kernel.max.appearance/1.0');assert.deepEqual(s.textureDrafts().assets,[a]);
});
test('S163 rejects unknown, explicit default and inconsistent shared Address Modes atomically',()=>{
 const s=createPreviewMaterialStore(),l=createPreviewLightingStore(),m=newUser(s),a=asset('data');
 for(const input of ['base_metalness','specular_roughness']){s.attachTextureDraft(m.id,input,a,'r',100);s.setTextureMappingMembership(m.id,input,true);}
 s.setTextureAddressMode(m.id,'base_metalness','mirror');const before=s.textureDrafts(),rev=s.projectRevision();
 for(const bad of [null,undefined,{},0,'MIRROR','border'])assert.throws(()=>s.setTextureAddressMode(m.id,'base_metalness',bad));
 assert.deepEqual(s.textureDrafts(),before);assert.equal(s.projectRevision(),rev);
 const saved=exportProjectAppearance(s,l,[]);for(const bad of [null,'repeat','clamp','border',3]){const x=structuredClone(saved);x.textureDrafts.bindings[1].addressMode=bad;assert.throws(()=>normalizeProjectAppearance(x));}
});
test('S163 Address Mode detached intent uses authority guard and resolved native bindings',async()=>{
 const {nativeBaseColorInput,BEAUTY_MAP_INPUTS,PROGRESSIVE_MAP_INPUTS}=await import('../ui/renderer/native_base_color_input.js');
 const s=createPreviewMaterialStore(),m=newUser(s),a=asset();s.attachTextureDraft(m.id,'base_color',a,'rgb',100);s.setTextureMappingMembership(m.id,'base_color',true);
 const listeners=new Map(),sent=[];let changes=0;const events={listen:async(n,f)=>{listeners.set(n,f);return()=>listeners.delete(n)},emitTo:async(_l,_n,p)=>sent.push(p)};
 const host=createMaterialWindowHost({store:s,getSelection:()=>[],getSceneRevision:()=>1,getLighting:()=>({}),events,invoke:async()=>{},onChange:()=>changes++,onLibraryChange:()=>{},message:()=>{}});await host.open();const snap=sent.at(-1);
 const send=async(requestId,mode,state=snap)=>{await listeners.get(MAT_EVENTS.intent)({payload:{id:m.id,kind:'setTextureAddressMode',input:'base_color',mode,stamp:state.stamp,windowEpoch:state.windowEpoch,requestId}});return sent.at(-1).reply.ok;};
 assert.equal(await send(1,'clamp'),true);assert.equal(await send(2,'mirror'),false);assert.equal(changes,1);
 for(const inputs of [BEAUTY_MAP_INPUTS,PROGRESSIVE_MAP_INPUTS]){const p=nativeBaseColorInput(s.textureDrafts(),{assignments:{one:m.id}},inputs);assert.deepEqual(p.assets,[a]);assert.equal(p.bindings[0].addressMode,'clamp');assert.equal(p.bindings[0].mappingSet,undefined);}
 assert.equal(await send(3,'repeat',sent.at(-1)),true);assert.equal(s.textureDrafts().bindings[0].addressMode,undefined);await host.dispose();
});

test('S173 Appearance/0.13 carries independent emission even with all prior texture features',()=>{
 const s=createPreviewMaterialStore(),l=createPreviewLightingStore(),m=newUser(s);
 s.attachTextureDraft(m.id,'base_color',asset(),'rgb',100);s.setTextureAddressMode(m.id,'base_color','mirror');
 s.editUser(m.id,{emissionColor:'#000000',emissionStrength:0});
 const saved=exportProjectAppearance(s,l,[]);assert.equal(saved.contract,'rw.kernel.max.appearance/1.0');
 assert.equal(saved.userMaterials[0].emissionColor,'#000000');assert.equal(saved.textureDrafts.bindings[0].addressMode,'mirror');
 const fresh=createPreviewMaterialStore();fresh.loadProjectState(normalizeProjectAppearance(saved));assert.deepEqual(exportProjectAppearance(fresh,l,[]),saved);
 fresh.editUser(m.id,{emissionColor:null});assert.equal(exportProjectAppearance(fresh,l,[]).contract,'rw.kernel.max.appearance/1.0');
});

test('S177 Emission RGB map shares color resource, local affine, shared UV, survives save/duplicate/detach',async()=>{
 const s=createPreviewMaterialStore(),l=createPreviewLightingStore(),m=newUser(s),a=asset();
 s.editUser(m.id,{emissionColor:'#000000',emissionStrength:4});
 s.attachTextureDraft(m.id,'base_color',a,'rgb',100);s.attachTextureDraft(m.id,'emission_color',a,'rgb',250);
 s.setTextureMappingMembership(m.id,'base_color',true);s.setTextureMappingMembership(m.id,'emission_color',true);
 const t={factor:.5,bias:.25,invert:true},uv={rotationDeg:90,offsetU:.25,offsetV:-.5};
 s.setTextureValueTransform(m.id,'emission_color',t);s.setTextureUvTransform(m.id,'emission_color',uv);s.setTextureAddressMode(m.id,'emission_color','mirror');s.setTextureRepeat(m.id,'emission_color',320);
 const get=(input,store=s,id=m.id)=>store.textureDrafts().bindings.find(b=>b.materialId===id&&b.input===input);
 assert.equal(s.textureDrafts().assets.length,1);assert.deepEqual(get('emission_color').valueTransform,t);assert.equal(get('base_color').valueTransform,undefined);
 for(const input of ['base_color','emission_color']){assert.deepEqual(get(input).uvTransform,uv);assert.equal(get(input).addressMode,'mirror');assert.equal(get(input).repeatMm,320);}
 const saved=exportProjectAppearance(s,l,[]),fresh=createPreviewMaterialStore();fresh.loadProjectState(normalizeProjectAppearance(JSON.parse(JSON.stringify(saved))));assert.deepEqual(fresh.textureDrafts(),s.textureDrafts());
 const copy=fresh.createUser(fresh.resolve(m.id));assert.deepEqual(get('emission_color',fresh,copy.id).valueTransform,t);assert.equal(fresh.resolve(copy.id).emissionColor,'#000000');
 const {nativeBaseColorInput}=await import('../ui/renderer/native_base_color_input.js');const packet=nativeBaseColorInput(fresh.textureDrafts(),{assignments:{a:m.id}});assert.equal(packet.assets.length,1);assert.equal(packet.bindings.length,2);assert.deepEqual(packet.bindings.find(b=>b.input==='emission_color').valueTransform,t);
 fresh.removeTextureDraft(m.id,'emission_color');assert.equal(get('emission_color',fresh),undefined);assert.equal(fresh.resolve(m.id).emissionStrength,4);assert.equal(fresh.resolve(m.id).emissionColor,'#000000');assert.equal(fresh.textureDrafts().assets.length,1);
});
