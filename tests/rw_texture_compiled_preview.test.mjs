import {test} from 'node:test';
import assert from 'node:assert/strict';
import {nativePreviewRequest,createNativeMaterialPreviewService} from '../ui/native_material_preview_service.js';
const material={color:'#ffffff',metallic:0,roughness:.5,clearcoat:0};
const lighting={mode:'STUDIO',exposure:1,ambient:.4,environment:0,key:2,fill:.5,rim:.5};
const source={bundleKey:'a'.repeat(64),output:'baseColor',semantic:'baseColor',encoding:'srgb8.rgb'};
const asset={id:'texw_fixture',imageSha256:'b'.repeat(64),descriptor:{width:16,height:16},workspaceSource:source};
const bindings=[{materialId:'user:a',input:'base_color',assetId:asset.id,channels:'rgb',repeatMm:100,repeatVMm:50}];
const textures={assets:[asset],bindings};
test('TA.2d all workspace preview uses exact source-only IPC, no mutation',()=>{
 const before=JSON.stringify(textures),req=nativePreviewRequest({material,lighting,textures});
 assert.equal(req.textures,undefined);assert.deepEqual(req.workspaceTextures,{assets:[{id:asset.id,imageSha256:asset.imageSha256,descriptor:asset.descriptor,workspaceSource:source}],bindings});
 assert(!JSON.stringify(req).includes('must-not-cross-ipc'));assert.equal(JSON.stringify(textures),before);
});
test('T1 imported and generated sources use source-only transport',()=>{
 const imported={...asset,id:'texw_imported',workspaceSource:{bundleKey:'c'.repeat(64),output:'image',semantic:'importColor',encoding:'png8.c3'}};
 for(const assets of [[imported],[asset,imported]]){const req=nativePreviewRequest({material,lighting,textures:{assets,bindings}});assert.deepEqual(req.workspaceTextures.assets,assets);assert(!JSON.stringify(req).includes('dataBase64'));}
 assert.throws(()=>nativePreviewRequest({material,lighting,textures:{assets:[{id:'old',dataBase64:'old'}],bindings}}),/SOURCE_ONLY_REQUIRED/);
});
test('TA.2d ordinary and thumbnail IPC use same source-only transport; failure never retries legacy',async()=>{
 const calls=[];const service=createNativeMaterialPreviewService(async(cmd,payload)=>{calls.push([cmd,payload]);throw Error('RW_TX_MATERIAL_PREVIEW_EXPORT_MISSING');});
 await assert.rejects(service.renderRaw({material,lighting,textures}),/EXPORT_MISSING/);
 await assert.rejects(service.render({material,lighting,textures,requestClass:'thumbnail'}),/EXPORT_MISSING/);
 assert.equal(calls.length,2);for(const [cmd,{input}] of calls){assert.equal(cmd,'rw08_material_preview_frame');assert(input.workspaceTextures);assert.equal(input.textures,undefined);}
});
