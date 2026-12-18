import {test} from 'node:test';
import assert from 'node:assert/strict';
import {workspaceDisplayImage,workspaceSourceBlob} from '../ui/material_editor/components/workspace_source_image.js';
const key='a'.repeat(64),hash='b'.repeat(64),png=new Uint8Array(33);png.set([137,80,78,71,13,10,26,10,0,0,0,13,73,72,68,82]);const v=new DataView(png.buffer);v.setUint32(16,4096);v.setUint32(20,2048);png[24]=8;png[25]=2;
const source={bundleKey:key,output:'baseColor',semantic:'baseColor',encoding:'srgb8.rgb'};
const asset={id:'fixture',imageSha256:hash,workspaceSource:source,descriptor:{width:4096,height:2048,colorEncoding:'srgb',channels:3,bitDepth:8}};
const receipt={schema:'rw.pt.savedImage/0.1',key,recipeId:'checker',width:4096,height:2048,tileSizeMm:[200,100],identity:{generationSha256:hash},outputs:[{id:'baseColor',length:33,sha256:hash,encoding:'srgb8.rgb',semantic:'baseColor'}],selected:'baseColor',byteLength:1024};
function pack(r=receipt){const h=new TextEncoder().encode(JSON.stringify(r)),b=new Uint8Array(4+h.length+png.length);new DataView(b.buffer).setUint32(0,h.length,true);b.set(h,4);b.set(png,4+h.length);return b;}
test('source display receipt admits 4K metadata, exact source and no embedded image',()=>{
 assert.deepEqual(workspaceDisplayImage(pack(),asset),png);for(const patch of [{imageSha256:key},{descriptor:{...asset.descriptor,width:2048}},{dataBase64:'copy'},{workspaceSource:{...source,output:'other'}}])assert.throws(()=>workspaceDisplayImage(pack(),{...asset,...patch}));
 assert.throws(()=>workspaceDisplayImage(pack({...receipt,outputs:[{...receipt.outputs[0],semantic:'color'}]}),asset));
});
test('transient image reads are serialized and stale work never reaches IPC',async()=>{
 let active=0,peak=0,calls=0;const invoke=async(n,a)=>{assert.equal(n,'rw_pt_production_open');assert.equal(a.key,key);assert.equal(a.output,source.output);calls++;active++;peak=Math.max(peak,active);await new Promise(r=>setImmediate(r));active--;return pack();};
 const a=workspaceSourceBlob(asset,invoke),b=workspaceSourceBlob(asset,invoke),c=workspaceSourceBlob(asset,invoke,()=>false);await assert.rejects(c,/STALE/);assert.equal((await a).size,33);assert.equal((await b).size,33);assert.equal(calls,2);assert.equal(peak,1);
 await assert.rejects(workspaceSourceBlob(asset,async()=>{throw Error('missing')}),/missing/);assert.equal((await workspaceSourceBlob(asset,invoke)).size,33);
});

test('thumbnail starts after card mount and reads exact small source without bitmap resize',async()=>{
 const {img}=await import('../ui/material_editor/components/property_controls.js');
 const prior=globalThis.document;let calls=0;
 globalThis.document={createElement:()=>({isConnected:false,alt:'',src:''})};
 try{
  const small=png.slice();const view=new DataView(small.buffer);view.setUint32(16,128);view.setUint32(20,128);
  const tinyAsset={...asset,descriptor:{...asset.descriptor,width:128,height:128}};
  const h=new TextEncoder().encode(JSON.stringify({...receipt,width:128,height:128})),frame=new Uint8Array(4+h.length+small.length);new DataView(frame.buffer).setUint32(0,h.length,true);frame.set(h,4);frame.set(small,4+h.length);
  const invoke=async()=>{calls++;return frame;};
  const image=img(tinyAsset,invoke);assert.equal(calls,0);image.isConnected=true;
  await new Promise(resolve=>setImmediate(resolve));assert.equal(calls,1);assert.match(image.src,/^blob:/);image.onload();assert.equal(image.alt,'Source texture');
  img(tinyAsset,invoke);await new Promise(resolve=>setImmediate(resolve));assert.equal(calls,1);
 }finally{if(prior===undefined)delete globalThis.document;else globalThis.document=prior;}
});
test('selected PNG is a bounded temporary receipt with explicit cancel and original path/digest',async()=>{
 const {parsePickedImage}=await import('../ui/material_editor/components/texture_import_dialog.js');
 function selected(header,pixels=png){const h=new TextEncoder().encode(JSON.stringify(header)),frame=new Uint8Array(4+h.length+pixels.length);new DataView(frame.buffer).setUint32(0,h.length,true);frame.set(h,4);frame.set(pixels,4+h.length);return frame;}
 const header={path:'D:\\Textures\\metal.png',sha256:'sha256:'+hash,byteLength:png.length,previewLength:png.length,format:'PNG'};
 assert.equal(parsePickedImage(new Uint8Array()),null);
 const result=parsePickedImage(selected(header));assert.equal(result.name,'metal.png');assert.equal(result.width,4096);assert.equal(result.height,2048);assert.equal(result.sha256,header.sha256);assert.deepEqual(result.png,png);
 assert.throws(()=>parsePickedImage(selected({...header,byteLength:1})));const tga=parsePickedImage(selected({...header,path:'D:\\Textures\\metal.tga',format:'TGA',byteLength:128}));assert.equal(tga.format,'TGA');assert.equal(tga.sha256,header.sha256);assert.throws(()=>parsePickedImage(selected({...header,sha256:'bad'})));
 const huge=png.slice();new DataView(huge.buffer).setUint32(16,4097);assert.throws(()=>parsePickedImage(selected(header,huge)));
});
