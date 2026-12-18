import {test} from 'node:test';
import assert from 'node:assert/strict';
import {nativeTextureTransport,nativeBaseColorInput} from '../ui/renderer/native_base_color_input.js';
const src={bundleKey:'a'.repeat(64),output:'baseColor',semantic:'baseColor',encoding:'srgb8.rgb'};
const workspace={id:'w',imageSha256:'b'.repeat(64),descriptor:{width:16,height:16},workspaceSource:src};
const legacy={id:'l',imageSha256:'c'.repeat(64),descriptor:{width:16,height:16},dataBase64:'imported'};
const b=(id,materialId)=>({assetId:id,materialId,input:'base_color',channels:'rgb',repeatMm:100});
test('TA.2e source-only scene transport for multiple owners and shared image',()=>{
 const d={assets:[workspace],bindings:[b('w','user:a'),b('w','user:b')]};const before=JSON.stringify(d);
 const packet=nativeTextureTransport(nativeBaseColorInput(d,{assignments:{a:'user:a',b:'user:b'}}));
 assert(!packet.baseColorTextures);assert.equal(packet.workspaceTextures.bindings.length,2);assert.equal(packet.workspaceTextures.assets.length,1);
 assert(!JSON.stringify(packet).includes('no-copy'));assert.deepEqual(packet.workspaceTextures.assets[0].workspaceSource,src);assert.equal(JSON.stringify(d),before);
});
test('T1 imported and generated sources use the same packet',()=>{
 const imported={...workspace,id:'imported',workspaceSource:{bundleKey:'c'.repeat(64),output:'image',semantic:'importColor',encoding:'png8.c3'}};
 for(const assets of [[imported],[workspace,imported]]){const d={assets,bindings:assets.map(a=>b(a.id,'user:'+a.id))};assert.deepEqual(nativeTextureTransport(d).workspaceTextures,d);assert(!JSON.stringify(d).includes('dataBase64'));}
 assert.throws(()=>nativeTextureTransport({assets:[legacy],bindings:[]}),/SOURCE_ONLY_REQUIRED/);
 assert.deepEqual(nativeTextureTransport(null),{});
});
test('TA.2e renderer filters unassigned maps before selecting source-only route',()=>{
 const d={assets:[workspace,legacy],bindings:[b('w','user:a'),b('l','user:b')]};const filtered=nativeBaseColorInput(d,{assignments:{a:'user:a'}});
 assert(nativeTextureTransport(filtered).workspaceTextures);assert.equal(nativeTextureTransport(filtered).baseColorTextures,undefined);
});

test('TA.2g workspace snapshot with embedded bytes is refused rather than projected',()=>{
 assert.throws(()=>nativeTextureTransport({assets:[{...workspace,dataBase64:'bad'}],bindings:[]}),/PT_WORKSPACE_SOURCE_DUAL/);
});
