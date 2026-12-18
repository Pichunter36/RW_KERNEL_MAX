import {test} from 'node:test';
import assert from 'node:assert/strict';
import {publishedPreviewAllowed} from '../ui/material_editor/image_resources.js';
import {createMaterialPreviewRenderer} from '../ui/material_preview_renderer.js';
import {createNativeMaterialPreviewService} from '../ui/native_material_preview_service.js';
const binding={input:'base_color',semantic:'baseColor',encoding:'srgb8.rgb',channels:'rgb',width:64,height:32,repeatSizeMm:[100,50],reference:{scope:'SELF',resourceUid:'res_ptimg_'+'a'.repeat(64),acceptedRevision:1}};
const input={material:{color:'#ffffff',metallic:0,roughness:.7,clearcoat:0},lighting:{mode:'STUDIO',exposure:1,ambient:.4,environment:0,key:2,fill:1,rim:1},width:32,height:32};
const reference={bundleKey:'c'.repeat(64),output:'baseColor'};
const receipt={profile:'HIGH',cacheStatus:'HIT',compileKey:'a'.repeat(64),payloadSha256:'b'.repeat(64),payloadBytes:128,mipCount:7,elapsedMs:1};
const frame={contract:'rw.material-preview/0.1',width:32,height:32,rgbaBase64:Buffer.alloc(32*32*4).toString('base64')};
test('TX.5B.2b candidate profile and semantic admission',()=>{
 assert(publishedPreviewAllowed(binding,'HIGH'));assert(publishedPreviewAllowed(binding,'BALANCED'));
 assert(publishedPreviewAllowed({...binding,width:7},'HIGH'));assert(!publishedPreviewAllowed({...binding,width:7},'BALANCED'));
 for(const b of [{width:4096},{width:0},{repeatSizeMm:[.5,50]},{semantic:'colorAlpha',encoding:'srgb8.rgba'},{input:'emission_color'},{channels:'r'}])assert(!publishedPreviewAllowed({...binding,...b},'HIGH'));
 assert(!publishedPreviewAllowed(binding,'DIRECTXTEX'));
});
test('TA.1 workspace explicit invoke, typed receipt, legacy isolation',async()=>{
 const calls=[];const s=createNativeMaterialPreviewService(async(name,args)=>{calls.push([name,args]);return name.endsWith('workspace_frame')?{...frame,compiledTexture:receipt}:frame;});
 const value=await s.renderRaw({...input,publishedBaseColor:{reference,profile:'RUNTIME'}});assert.equal(value.compiledTexture.cacheStatus,'HIT');
 assert.equal(calls[0][0],'rw08_material_preview_workspace_frame');assert.equal(calls[0][1].reference,reference);assert.equal(calls[0][1].profile,undefined);assert(!('publishedBaseColor' in calls[0][1].input));
 assert.equal((await s.renderRaw(input)).compiledTexture,undefined);assert.equal(calls[1][0],'rw08_material_preview_frame');
 for(const extra of [{textures:{bindings:[],assets:[]}},{requestClass:'thumbnail'}])await assert.rejects(s.renderRaw({...input,...extra,publishedBaseColor:{reference,profile:'RUNTIME'}}),/SCOPE/);
 await assert.rejects(s.render({...input,publishedBaseColor:{reference,profile:'RUNTIME'}}),/SCOPE/);await assert.rejects(s.renderRaw({...input,publishedBaseColor:{binding,profile:'RUNTIME'}}),/SCOPE/);assert.equal(calls.length,2);
});
test('TA.1 workspace errors and invalid receipts do not fallback',async()=>{
 for(const r of [undefined,{...receipt,profile:'COMPACT'},{...receipt,cacheStatus:'MISS'},{...receipt,payloadBytes:0},{...receipt,compileKey:'invalid'}]){
  const calls=[];const s=createNativeMaterialPreviewService(async(name)=>{calls.push(name);return {...frame,compiledTexture:r};});
  await assert.rejects(s.renderRaw({...input,publishedBaseColor:{reference,profile:'RUNTIME'}}),/RECEIPT_INVALID/);assert.deepEqual(calls,['rw08_material_preview_workspace_frame']);
 }
 const calls=[];const s=createNativeMaterialPreviewService(async name=>{calls.push(name);throw Error('PILOT_DENIED');});await assert.rejects(s.renderRaw({...input,publishedBaseColor:{reference,profile:'RUNTIME'}}),/PILOT_DENIED/);assert.deepEqual(calls,['rw08_material_preview_workspace_frame']);
});

test('TA.1 workspace foreground candidate clear discards delayed typed frame',async()=>{
 const calls=[],painted=[],errors=[],old=globalThis.ImageData;globalThis.ImageData=class{};
 let selected={reference,profile:'RUNTIME'};const canvas={clientWidth:32,clientHeight:32,width:32,height:32,getContext:()=>({putImageData(){},clearRect(){}}),addEventListener(){}};
 const r=createMaterialPreviewRenderer(canvas,{getLighting:()=>input.lighting,getPublished:()=>selected,onSuccess:f=>painted.push(f.compiledTexture?.profile??'legacy'),onError:e=>errors.push(e),invoke:(name,args)=>new Promise(resolve=>calls.push({name,args,resolve}))});
 const tick=()=>new Promise(resolve=>setImmediate(resolve));
 try{r.setMaterial(input.material);assert.equal(calls[0].name,'rw08_material_preview_workspace_frame');selected=null;r.clearFrame();r.setMaterial(input.material);calls[0].resolve({...frame,compiledTexture:receipt});await tick();assert.deepEqual(painted,[]);assert.equal(calls[1].name,'rw08_material_preview_frame');calls[1].resolve(frame);await tick();assert.deepEqual(painted,['legacy']);assert.deepEqual(errors,[]);}finally{r.dispose();globalThis.ImageData=old;}
});

import {parseWorkspaceCatalog,matchesInput,canPreview,workspaceReference,validWorkspaceReference} from '../ui/material_editor/workspace_textures.js';
test('TA.1 workspace catalog identity, output admission, page errors',()=>{
 const o={id:'baseColor',semantic:'baseColor',encoding:'srgb8.rgb',sha256:'a'.repeat(64)},r={key:'c'.repeat(64),name:'Checker A',recipeId:'checker',width:64,height:32,tileSizeMm:[100,50],outputs:[o]};const p={rows:[r],errors:[],offset:0,total:1,next:null};
 assert.equal(parseWorkspaceCatalog(p,0),p);assert(matchesInput(o,'base_color'));assert(!matchesInput(o,'geometry_normal'));assert(canPreview(r,o));assert(canPreview({...r,width:4096},o));assert(!canPreview({...r,width:4097},o));assert.deepEqual(workspaceReference(r,o),reference);assert(validWorkspaceReference(reference));assert(!validWorkspaceReference({...reference,resourceUid:'res_x'}));assert(!validWorkspaceReference({...reference,bundleKey:'../escape'}));
 for(const row of [{...r,key:'../escape'},{...r,name:''},{...r,width:0},{...r,outputs:[o,o]}])assert.throws(()=>parseWorkspaceCatalog({...p,rows:[row]},0));assert.throws(()=>parseWorkspaceCatalog({...p,next:12},0));assert.throws(()=>parseWorkspaceCatalog({...p,errors:[{key:r.key,error:'IO'}]},0));assert.equal(parseWorkspaceCatalog({rows:[],errors:[{key:r.key,error:'IO'}],offset:0,total:1,next:null},0).errors.length,1);
});
