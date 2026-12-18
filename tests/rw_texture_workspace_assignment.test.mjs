import {test} from 'node:test';
import assert from 'node:assert/strict';
import {createHash} from 'node:crypto';
import {createPreviewMaterialStore} from '../ui/preview_materials.js';
import {createPreviewLightingStore} from '../ui/preview_lighting.js';
import {exportProjectAppearance,normalizeProjectAppearance} from '../ui/project_appearance.js';
import {createMaterialWindowHost,MAT_EVENTS} from '../ui/material_window/host.js';
import {sceneAssignmentIssue,workspaceSceneChannels,validWorkspaceSource} from '../ui/material_editor/workspace_textures.js';
const png='iVBORw0KGgoAAAANSUhEUgAAAAIAAAABCAIAAAB7QOjdAAAAD0lEQVR4nGNocGD43/AfAAlDAz983xaNAAAAAElFTkSuQmCC';
const hash=createHash('sha256').update(Buffer.from(png,'base64')).digest('hex');
const reference={bundleKey:'b'.repeat(64),output:'baseColor'},ref2={bundleKey:'c'.repeat(64),output:'baseColor'};
const source=r=>({...r,semantic:'baseColor',encoding:'srgb8.rgb'});
const id=r=>`texw_${createHash('sha256').update('rw.workspace.texture/1\0'+r.bundleKey+'\0'+r.output).digest('hex')}_srgb`;
const asset={workspaceSource:source(reference),id:id(reference),imageSha256:hash,descriptor:{contract:'rw.texture/1.0',kind:'image2d',imageEntry:'image.png',encoding:'png',width:2,height:1,channels:3,bitDepth:8,colorEncoding:'srgb',alphaSemantics:'none',orientation:'top-left'}};
const png2='iVBORw0KGgoAAAANSUhEUgAAAAIAAAABCAIAAAB7QOjdAAAAD0lEQVR4nGP4z8DA8J8BAAf/Af8Bf4mnAAAAAElFTkSuQmCC',hash2=createHash('sha256').update(Buffer.from(png2,'base64')).digest('hex'),asset2={...asset,workspaceSource:source(ref2),id:id(ref2),imageSha256:hash2};
const args={input:'base_color',channels:'rgb',reference};
async function setup(resolveImport=({existingRepeat})=>({asset,repeatSizeMm:existingRepeat??[100,50]}),resolveSet=()=>null,resolveSync=({drafts})=>drafts){
 const s=createPreviewMaterialStore(),m=s.createUser(s.resolve('builtin:steel-polished')),l=createPreviewLightingStore(),listeners=new Map(),sent=[],calls=[];let id=0,scene=1;
 const h=createMaterialWindowHost({store:s,getSelection:()=>['body'],getSceneRevision:()=>scene,getLighting:()=>l.getLighting(),events:{listen:async(n,f)=>{listeners.set(n,f);return()=>listeners.delete(n)},emitTo:async(_w,_n,p)=>sent.push(p)},invoke:async(n,a)=>{calls.push([n,a]);if(n==='rw_material_texture_import_workspace')return resolveImport(a);if(n==='rw_material_texture_import_set')return resolveSet(a);if(n==='rw_material_texture_sync_library')return resolveSync(a);},onChange:()=>{},onLibraryChange:()=>{},message:()=>{}});
 await h.open(m.id);
 const send=async(kind,extra={})=>{const p=sent.at(-1);await listeners.get(MAT_EVENTS.intent)({payload:{kind,id:m.id,stamp:p.stamp,windowEpoch:p.windowEpoch,requestId:++id,...extra}});return sent.at(-1).reply;};
 const ok=async(...a)=>{const r=await send(...a);assert(r.ok,r.error);};
 return {s,m,l,h,send,ok,calls,sent,changeScene(){scene++;h.refresh();}};
}
test('TA.2a exact workspace intent uses main authority and existing single history transaction',async()=>{
 const c=await setup();try{const before=c.s.exportProjectState();await c.ok('assignWorkspaceTexture',args);const after=c.s.exportProjectState();
 assert.deepEqual(c.calls.at(-1),['rw_material_texture_import_workspace',{reference,input:'base_color',channels:'rgb',existingRepeat:null}]);
 assert.deepEqual(after.textureDrafts.bindings,[{materialId:c.m.id,input:'base_color',assetId:asset.id,channels:'rgb',repeatMm:100,repeatVMm:50}]);assert.deepEqual(after.textureDrafts.assets,[asset]);
 await c.ok('undoOptical');assert.deepEqual(c.s.exportProjectState(),before);await c.ok('redoOptical');assert.deepEqual(c.s.exportProjectState(),after);
 const persisted=exportProjectAppearance(c.s,c.l,[{id:'body'}]),reopened=createPreviewMaterialStore();reopened.loadProjectState(normalizeProjectAppearance(JSON.parse(JSON.stringify(persisted)),['body']));assert.deepEqual(reopened.textureDrafts(),after.textureDrafts);assert.equal(persisted.contract,'rw.kernel.max.appearance/1.0');
 }finally{await c.h.dispose();}
});
test('TA.2a replace preserves independent axes, shared mapping, transform and existing asset identity',async()=>{
 const c=await setup(({reference,existingRepeat})=>({asset:reference.bundleKey===ref2.bundleKey?asset2:asset,repeatSizeMm:existingRepeat??[100,50]}));try{await c.ok('assignWorkspaceTexture',args);await c.ok('setTextureRepeatAxes',{input:'base_color',repeatMm:45,repeatVMm:90});await c.ok('setTextureMappingMembership',{input:'base_color',linked:true});await c.ok('setTextureUvTransform',{input:'base_color',transform:{rotationDeg:15,offsetU:.2,offsetV:-.3}});await c.ok('setTextureAddressMode',{input:'base_color',mode:'mirror'});await c.ok('setTextureValueTransform',{input:'base_color',transform:{factor:.7,bias:.1,invert:false}});
 const before=c.s.exportProjectState();await c.ok('assignWorkspaceTexture',args);assert.deepEqual(c.s.exportProjectState(),before);assert.deepEqual(c.calls.at(-1)[1].existingRepeat,[45,90]);
 await c.ok('assignWorkspaceTexture',{...args,reference:ref2});const replaced=c.s.exportProjectState();assert.equal(replaced.textureDrafts.assets.length,2);assert.deepEqual(replaced.textureDrafts.bindings,[{...before.textureDrafts.bindings[0],assetId:asset2.id}]);await c.ok('undoOptical');assert.deepEqual(c.s.exportProjectState(),before);await c.ok('redoOptical');assert.deepEqual(c.s.exportProjectState(),replaced);
 await c.ok('removeTexture',{input:'base_color'});assert.equal(c.s.textureDrafts().bindings.length,0);assert.equal(c.s.textureDrafts().assets.length,2);await c.ok('undoOptical');assert.deepEqual(c.s.exportProjectState(),replaced);
 }finally{await c.h.dispose();}
});
test('TA.2a invalid ref, injected PNG, native failure, invalid receipt do not mutate history or fallback',async()=>{
 let fail=0;const c=await setup(()=>{if(fail===0)throw Error('PT_BUNDLE_INVALID');if(fail===1)return {asset,repeatSizeMm:[0,50]};return {repeatSizeMm:[100,50]};});try{const before=c.s.exportProjectState();
 for(const a of [{...args,reference:{...reference,bundleKey:'../escape'}},{...args,dataBase64:png},{...args,assetId:asset.id}])assert.equal((await c.send('assignWorkspaceTexture',a)).ok,false);
 assert.equal(c.calls.length,1);assert.equal((await c.send('assignWorkspaceTexture',args)).ok,false);fail=1;assert.equal((await c.send('assignWorkspaceTexture',args)).ok,false);fail=2;assert.equal((await c.send('assignWorkspaceTexture',args)).ok,false);assert.deepEqual(c.s.exportProjectState(),before);assert(!c.sent.at(-1).history.undo);assert.deepEqual(c.calls.map(([n])=>n),['rw_material_editor_open','rw_material_texture_import_workspace','rw_material_texture_import_workspace','rw_material_texture_import_workspace']);
 }finally{await c.h.dispose();}
});
test('TA.2a stale workspace import result rejected after scene revision change',async()=>{
 let finish;const c=await setup(()=>new Promise(r=>{finish=r}));try{const before=c.s.exportProjectState();const pending=c.send('assignWorkspaceTexture',args);assert(finish);c.changeScene();finish({asset,repeatSizeMm:[100,50]});assert.equal((await pending).ok,false);assert.deepEqual(c.s.exportProjectState(),before);assert(!c.sent.at(-1).history.undo);}finally{await c.h.dispose();}
});
test('TA.2a picker compatibility is explicit and bounded, not a resampling fallback',()=>{
 const row={width:512,height:512,tileSizeMm:[100,80]},o={semantic:'baseColor',encoding:'srgb8.rgb',length:1200};assert.equal(sceneAssignmentIssue(row,o,'base_color'),'');assert.deepEqual(workspaceSceneChannels(o,'base_color'),['rgb']);assert.equal(sceneAssignmentIssue({...row,width:4096,height:4096},o,'base_color'),'');assert.equal(sceneAssignmentIssue(row,{...o,length:80*1024*1024},'base_color'),'');assert(sceneAssignmentIssue({...row,width:4097},o,'base_color'));assert(sceneAssignmentIssue(row,{...o,length:80*1024*1024+1},'base_color'));assert(sceneAssignmentIssue({...row,tileSizeMm:[.5,50]},o,'base_color'));assert.equal(sceneAssignmentIssue({...row,tileSizeMm:[.5,50]},o,'base_color',true),'');assert(sceneAssignmentIssue(row,o,'geometry_normal'));
 assert.deepEqual(workspaceSceneChannels({semantic:'roughness',encoding:'data8.r'},'specular_roughness'),['r']);assert.deepEqual(workspaceSceneChannels({semantic:'roughness',encoding:'data16.r'},'specular_roughness'),[]);assert.deepEqual(workspaceSceneChannels({semantic:'packedData',encoding:'data8.rgb'},'specular_roughness'),['r','g','b']);
});

// A second reference with identical pixels must keep independent source identity.
test('TA.2b exact workspace origins survive identical pixels and history',async()=>{
 const another={...asset,workspaceSource:source(ref2),id:id(ref2)};
 const c=await setup(({reference,existingRepeat})=>({asset:reference.bundleKey===ref2.bundleKey?another:asset,repeatSizeMm:existingRepeat??[100,50]}));
 try{await c.ok('assignWorkspaceTexture',args);await c.ok('assignWorkspaceTexture',{...args,reference:ref2});
 const d=c.s.textureDrafts();assert.equal(d.assets.length,2);assert.equal(d.assets[0].imageSha256,d.assets[1].imageSha256);assert.notEqual(d.assets[0].id,d.assets[1].id);assert.equal(d.bindings[0].assetId,another.id);
 await c.ok('undoOptical');assert.equal(c.s.textureDrafts().bindings[0].assetId,asset.id);await c.ok('redoOptical');assert.equal(c.s.textureDrafts().bindings[0].assetId,another.id);
 }finally{await c.h.dispose();}
});
test('TA.2b SCENE reassign re-resolves workspace, preserves mapping and accepts reordered JSON keys',async()=>{
 const reordered=Object.fromEntries(Object.entries(asset).reverse());let count=0;
 const c=await setup(({existingRepeat})=>({asset:++count===1?asset:reordered,repeatSizeMm:existingRepeat??[100,50]}));
 try{await c.ok('assignWorkspaceTexture',args);await c.ok('setTextureRepeatAxes',{input:'base_color',repeatMm:45,repeatVMm:90});
 await c.ok('assignTextureAsset',{assetId:asset.id,input:'base_color',channels:'rgb',repeatMm:100});assert.deepEqual(c.calls.at(-1),['rw_material_texture_import_workspace',{reference,input:'base_color',channels:'rgb',existingRepeat:[45,90]}]);assert.equal(c.s.textureDrafts().bindings[0].repeatVMm,90);
 }finally{await c.h.dispose();}
});
test('TA.2b invalid source receipt, version and cross-slot semantic fail closed',async()=>{
 const c=await setup(()=>({asset:{...asset,workspaceSource:source(ref2)},repeatSizeMm:[100,50]}));
 try{assert.equal((await c.send('assignWorkspaceTexture',args)).ok,false);assert.equal(c.s.textureDrafts().assets.length,0);}finally{await c.h.dispose();}
 const s=createPreviewMaterialStore(),m=s.createUser(s.resolve('builtin:steel-polished')),l=createPreviewLightingStore();s.attachTextureDraft(m.id,'base_color',asset,'rgb',100,50);
 const appearance=exportProjectAppearance(s,l,[]);assert.throws(()=>normalizeProjectAppearance({...appearance,contract:'rw.kernel.max.appearance/0.14'},[]));
 const invalid=structuredClone(appearance);invalid.textureDrafts.assets[0].dataBase64=png;assert.throws(()=>normalizeProjectAppearance(invalid,[])); // no dual source representation
 const cross=structuredClone(appearance);cross.textureDrafts.bindings[0].input='emission_color';assert.throws(()=>normalizeProjectAppearance(cross,[]));
 assert(!validWorkspaceSource({...source(reference),encoding:'data8.r'}));assert(!validWorkspaceSource({...source(reference),output:'../escape'}));
});

// One end-to-end Host transaction: two outputs, invalid later output, undo/redo.
test('T2 Apply Texture Set commits all supported outputs once or leaves the project unchanged',async()=>{
 const rr={bundleKey:reference.bundleKey,output:'roughness'};const scalar={...asset,id:id(rr).replace(/_srgb$/,'_data'),workspaceSource:{...rr,semantic:'roughness',encoding:'data8.r'},descriptor:{...asset.descriptor,channels:1,colorEncoding:'data'}};
 let invalid=true;const c=await setup(undefined,({key,existingRepeats})=>({bundleKey:key,skipped:['height','mask'],maps:[{input:'base_color',channels:'rgb',asset,repeatSizeMm:existingRepeats.base_color??[100,50]},{input:'specular_roughness',channels:'r',asset:invalid?{...scalar,descriptor:{...scalar.descriptor,channels:3}}:scalar,repeatSizeMm:[100,50]}]}));
 try{const before=c.s.exportProjectState();assert.equal((await c.send('applyTextureSet',{bundleKey:reference.bundleKey})).ok,false);assert.deepEqual(c.s.exportProjectState(),before);assert(!c.sent.at(-1).history.undo);
 invalid=false;await c.ok('applyTextureSet',{bundleKey:reference.bundleKey});const after=c.s.exportProjectState();assert.equal(after.textureDrafts.bindings.length,2);assert.equal(c.s.textureDrafts().assets.length,2);await c.ok('undoOptical');assert.deepEqual(c.s.exportProjectState(),before);assert(!c.sent.at(-1).history.undo);await c.ok('redoOptical');assert.deepEqual(c.s.exportProjectState(),after);
 }finally{await c.h.dispose();}
});

test('T3.1 replace source retains scene identity and mapping across materials, stages every variant and supports Undo/Redo',async()=>{
 const imported=(a)=>({...a,workspaceSource:{...a.workspaceSource,semantic:'importColor',encoding:'png8.c3'}});
 const a=imported(asset),b=imported(asset2);let rejectEmission=false;
 const c=await setup(({reference,input,existingRepeat})=>{if(rejectEmission&&input==='emission_color')throw Error('compile failed');return {asset:reference.bundleKey===ref2.bundleKey?b:a,repeatSizeMm:existingRepeat??[100,50]};});
 try{await c.ok('assignWorkspaceTexture',args);const other=c.s.createUser(c.m);c.s.attachTextureDraft(other.id,'emission_color',a,'rgb',20,30);
  const before=c.s.exportProjectState();const replace={assetId:a.id,reference:ref2,input:'base_color',channels:'rgb'};
  rejectEmission=true;assert.equal((await c.send('replaceTextureSource',replace)).ok,false);assert.deepEqual(c.s.exportProjectState(),before);
  rejectEmission=false;await c.ok('replaceTextureSource',replace);const after=c.s.exportProjectState();assert.deepEqual(after.textureDrafts.bindings,before.textureDrafts.bindings);assert.deepEqual(after.textureDrafts.assets,[{...b,id:a.id}]);
  await c.ok('undoOptical');assert.deepEqual(c.s.exportProjectState(),before);await c.ok('redoOptical');assert.deepEqual(c.s.exportProjectState(),after);
  await c.ok('assignTextureAsset',{assetId:a.id,input:'base_color',channels:'rgb'});assert.deepEqual(c.s.textureDrafts().assets,after.textureDrafts.assets);assert.deepEqual(c.s.textureDrafts().bindings.find(x=>x.materialId===c.m.id),after.textureDrafts.bindings.find(x=>x.materialId===c.m.id));
  // Reimporting the former source must not silently reuse the replaced logical ID.
  await c.ok('importTextureAsset',args);const next=c.s.textureDrafts();assert.equal(next.assets.length,2);assert.notEqual(next.assets[1].id,a.id);assert.equal(next.assets[1].workspaceSource.bundleKey,reference.bundleKey);
  const disk=exportProjectAppearance(c.s,c.l,[]),reopened=createPreviewMaterialStore();reopened.loadProjectState(normalizeProjectAppearance(disk,[]));assert.deepEqual(reopened.textureDrafts(),next);
 }finally{await c.h.dispose();}
});

test('T3.1 Make Local Copy is an independent logical ID with shared exact data, mapping and atomic History',async()=>{
 const c=await setup(({reference,existingRepeat})=>({asset:reference.bundleKey===ref2.bundleKey?asset2:asset,repeatSizeMm:existingRepeat??[100,50]}));
 try{await c.ok('assignWorkspaceTexture',args);await c.ok('setTextureRepeatAxes',{input:'base_color',repeatMm:45,repeatVMm:90});
 const other=c.s.createUser(c.m),before=c.s.exportProjectState();c.h.refresh();await c.ok('forkTextureForMaterial',{assetId:asset.id});const after=c.s.exportProjectState();
 const fork=after.textureDrafts.assets.find(a=>a.id!==asset.id);assert(fork);assert.deepEqual({...fork,id:asset.id},asset);
 assert.deepEqual(after.textureDrafts.bindings.find(b=>b.materialId===c.m.id),{...before.textureDrafts.bindings.find(b=>b.materialId===c.m.id),assetId:fork.id});assert.equal(after.textureDrafts.bindings.find(b=>b.materialId===other.id).assetId,asset.id);
 await c.ok('undoOptical');assert.deepEqual(c.s.exportProjectState(),before);await c.ok('redoOptical');assert.deepEqual(c.s.exportProjectState(),after);
 await c.ok('replaceTextureSource',{assetId:fork.id,reference:ref2,input:'base_color',channels:'rgb'});assert.deepEqual(c.s.textureDrafts().assets.find(a=>a.id===asset.id),asset);assert.deepEqual(c.s.textureDrafts().assets.find(a=>a.id===fork.id),{...asset2,id:fork.id});
 const reopened=createPreviewMaterialStore();reopened.loadProjectState(normalizeProjectAppearance(exportProjectAppearance(c.s,c.l,[]),[]));assert.deepEqual(reopened.textureDrafts(),c.s.textureDrafts());
 }finally{await c.h.dispose();}
});


test('T3.1 FOLLOW persists, updates all bindings atomically, local copy detaches, renderer receives exact receipts',async()=>{
 const libraryId='library_'+'d'.repeat(64);let newer=false,failed=false;
 const c=await setup(undefined,undefined,({drafts})=>{if(failed)throw Error('compile failed');return {...drafts,assets:drafts.assets.map(a=>a.libraryFollow&&newer?{...asset2,id:a.id,libraryFollow:a.libraryFollow}:a)};});
 try{await c.ok('assignWorkspaceTexture',{...args,libraryId});const d=c.s.textureDrafts();assert.equal(d.assets[0].libraryFollow,libraryId);
 const other=c.s.createUser(c.m);c.h.refresh();const before=c.s.exportProjectState();newer=true;failed=true;assert.equal((await c.send('syncLibraryFollowers')).ok,false);assert.deepEqual(c.s.exportProjectState(),before);
 failed=false;await c.ok('syncLibraryFollowers');const after=c.s.exportProjectState();assert.equal(after.textureDrafts.assets[0].id,asset.id);assert.equal(after.textureDrafts.assets[0].workspaceSource.bundleKey,ref2.bundleKey);assert.deepEqual(after.textureDrafts.bindings,before.textureDrafts.bindings);
 await c.ok('undoOptical');assert.deepEqual(c.s.exportProjectState(),before);await c.ok('redoOptical');assert.deepEqual(c.s.exportProjectState(),after);
 const disk=exportProjectAppearance(c.s,c.l,[]),reopened=createPreviewMaterialStore();reopened.loadProjectState(normalizeProjectAppearance(disk,[]));assert.deepEqual(reopened.textureDrafts(),after.textureDrafts);
 const {nativeTextureTransport}=await import('../ui/renderer/native_base_color_input.js');assert.equal(nativeTextureTransport(reopened.textureDrafts()).workspaceTextures.assets[0].libraryFollow,undefined);
 await c.ok('forkTextureForMaterial',{assetId:asset.id});const fork=c.s.textureDrafts().assets.find(a=>a.id!==asset.id);assert(fork&&!fork.libraryFollow);assert.equal(c.s.textureDrafts().bindings.find(b=>b.materialId===other.id).assetId,asset.id);
 await c.ok('setLibraryFollow',{assetId:asset.id,libraryId:null});assert(!c.s.textureDrafts().assets.some(a=>a.libraryFollow));
 }finally{await c.h.dispose();}
});
test('T3.1 invalid following response cannot rewrite non-following assets or mapping',async()=>{
 const libraryId='library_'+'d'.repeat(64);const c=await setup(undefined,undefined,({drafts})=>({...drafts,bindings:drafts.bindings.map(b=>({...b,repeatMm:999}))}));
 try{await c.ok('assignWorkspaceTexture',args);const before=c.s.exportProjectState();assert.equal((await c.send('setLibraryFollow',{assetId:asset.id,libraryId})).ok,false);assert.deepEqual(c.s.exportProjectState(),before);
 // Rejected policy does not leave main import lock stuck.
 assert.equal((await c.send('setLibraryFollow',{assetId:asset.id,libraryId:'invalid'})).ok,false);await c.ok('setLibraryFollow',{assetId:asset.id,libraryId:null});
 }finally{await c.h.dispose();}
});

test('RC262 Delete is one logical transaction, keeps source for Undo, persists absence',async()=>{
 const c=await setup();try{await c.ok('assignWorkspaceTexture',args);const before=c.s.exportProjectState();const n=c.calls.length;
 assert.equal((await c.send('deleteLogicalTexture',{assetId:asset.id,scope:'SCENE'})).ok,false);assert.deepEqual(c.s.exportProjectState(),before);
 await c.ok('deleteLogicalTexture',{assetId:asset.id,scope:'SCENE',removeBindings:true});assert.equal(c.s.textureDrafts().assets.length,0);assert.equal(c.s.textureDrafts().bindings.length,0);assert.equal(c.calls.length,n);
 const empty=createPreviewMaterialStore();empty.loadProjectState(normalizeProjectAppearance(exportProjectAppearance(c.s,c.l,[]),[]));assert.equal(empty.textureDrafts().assets.length,0);
 await c.ok('undoOptical');assert.deepEqual(c.s.exportProjectState(),before);await c.ok('redoOptical');assert.equal(c.s.textureDrafts().assets.length,0);
 }finally{await c.h.dispose();}
});
test('RC262 MATERIAL delete unassigns only the selected material; rename/folder survive source replacement',async()=>{
 const c=await setup(({reference,existingRepeat})=>({asset:reference.bundleKey===ref2.bundleKey?asset2:asset,repeatSizeMm:existingRepeat??[100,50]}));try{await c.ok('assignWorkspaceTexture',args);const other=c.s.createUser(c.m);c.h.refresh();
 await c.ok('editTexturePresentation',{assetId:asset.id,changes:{displayName:'Steel'} });const folderId='folder_'+'a'.repeat(64);await c.ok('editTexturePresentation',{assetId:asset.id,changes:{folderId}});
 await c.ok('replaceTextureSource',{assetId:asset.id,reference:ref2,input:'base_color',channels:'rgb'});const a=c.s.textureDrafts().assets[0];assert.equal(a.displayName,'Steel');assert.equal(a.folderId,folderId);assert.equal(a.id,asset.id);
 const {nativeTextureTransport}=await import('../ui/renderer/native_base_color_input.js');const gpu=nativeTextureTransport(c.s.textureDrafts()).workspaceTextures.assets[0];assert.equal(gpu.displayName,undefined);assert.equal(gpu.folderId,undefined);
 await c.ok('deleteLogicalTexture',{assetId:asset.id,scope:'MATERIAL'});assert.equal(c.s.textureDrafts().assets.length,1);assert.deepEqual(c.s.textureDrafts().bindings.map(b=>b.materialId),[other.id]);
 const r=createPreviewMaterialStore();r.loadProjectState(normalizeProjectAppearance(exportProjectAppearance(c.s,c.l,[]),[]));assert.deepEqual(r.textureDrafts(),c.s.textureDrafts());
 }finally{await c.h.dispose();}
});
test('RC262 explicitly saved set membership roundtrips without map assignments and supports Undo',async()=>{
 const c=await setup();try{await c.ok('addSceneTextureSet',{bundleKey:reference.bundleKey});assert.deepEqual(c.s.textureDrafts().sceneSets,[reference.bundleKey]);const r=createPreviewMaterialStore();r.loadProjectState(normalizeProjectAppearance(exportProjectAppearance(c.s,c.l,[]),[]));assert.deepEqual(r.textureDrafts(),c.s.textureDrafts());
 await c.ok('deleteSceneTextureSet',{bundleKey:reference.bundleKey});assert.equal(c.s.textureDrafts().sceneSets,undefined);await c.ok('undoOptical');assert.deepEqual(c.s.textureDrafts().sceneSets,[reference.bundleKey]);await c.ok('redoOptical');assert.equal(c.s.textureDrafts().sceneSets,undefined);
 }finally{await c.h.dispose();}
});
