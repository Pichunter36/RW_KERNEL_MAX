import {MAX_MATERIAL_CONNECTIONS} from './material_source_limits.js';
/** Project-local authoring drafts. Native import/save validates PNG bytes and
 * prepared inputs. These bindings are NOT sent to the legacy renderer. */
import {validWorkspaceSource,workspaceSourceMatchesDescriptor,workspaceSceneChannels} from './material_editor/workspace_textures.js';
export const MAX_TEXTURE_BYTES=256*1024,MAX_PROJECT_TEXTURE_BYTES=512*1024;
export const TEXTURE_INPUTS=Object.freeze([['base_color','Base Color'],['specular_roughness','Roughness'],['base_metalness','Metalness'],['geometry_normal','Normal (+Y)'],['coat_weight','Coat Weight'],['emission_color','Emission Color']]);
const fail=()=>{throw Error('PROJECT_TEXTURE_DRAFT_INVALID')};
const keys=(o,k)=>o&&typeof o==='object'&&!Array.isArray(o)&&Object.keys(o).length===k.length&&k.every(x=>Object.hasOwn(o,x));
const colorFor=(input,channels)=>['base_color','emission_color'].includes(input)&&channels==='rgb'?'srgb':input==='geometry_normal'&&channels==='rgb'?'data':['specular_roughness','base_metalness','coat_weight'].includes(input)&&/^[rgba]$/.test(channels)?'data':null;
const lengthOf=s=>typeof s==='string'&&s.length%4===0&&/^[A-Za-z0-9+/]+={0,2}$/.test(s)?s.length/4*3-(s.endsWith('==')?2:s.endsWith('=')?1:0):Infinity;
export const VALUE_TRANSFORM_INPUTS=Object.freeze(['base_color','base_metalness','specular_roughness','coat_weight','emission_color']);
export const identityValueTransform=()=>({factor:1,bias:0,invert:false});
const validTransform=(t,input)=>VALUE_TRANSFORM_INPUTS.includes(input)&&keys(t,['factor','bias','invert'])&&Number.isFinite(t.factor)&&Number.isFinite(t.bias)&&t.factor>=0&&t.bias>=0&&t.factor+t.bias<=1&&typeof t.invert==='boolean';
const isIdentity=t=>t.factor===1&&t.bias===0&&!t.invert;
export const identityUvTransform=()=>({rotationDeg:0,offsetU:0,offsetV:0});
const validUv=t=>keys(t,['rotationDeg','offsetU','offsetV'])&&Number.isFinite(t.rotationDeg)&&Math.abs(t.rotationDeg)<=180&&[t.offsetU,t.offsetV].every(v=>Number.isFinite(v)&&Math.abs(v)<=1);
const identityUv=t=>t.rotationDeg===0&&t.offsetU===0&&t.offsetV===0;
const uvOf=b=>b.uvTransform??identityUvTransform();
const addressOf=b=>b.addressMode??'repeat';
const validAddress=v=>['repeat','clamp','mirror'].includes(v);
const withAddress=(b,mode)=>{const {addressMode,...rest}=b;return mode==='repeat'?rest:{...rest,addressMode:mode};};
export const repeatVOf=b=>b.repeatVMm??b.repeatMm;
export const withRepeatAxes=(b,u,v)=>{if(![u,v].every(x=>Number.isFinite(x)&&x>=1&&x<=10000))fail();const {repeatVMm,...rest}=b;return {...rest,repeatMm:u,...(u===v?{}:{repeatVMm:v})};};
const uvKey=b=>{const t=uvOf(b);return JSON.stringify([b.repeatMm,repeatVOf(b),t.rotationDeg,t.offsetU,t.offsetV,addressOf(b)]);};
const withUv=(b,t)=>{const {uvTransform,...rest}=b;return identityUv(t)?rest:{...rest,uvTransform:{...t}};};
// Object key order can change during host JSON hydration. Compare exact values,
// including the source receipt, rather than serialization insertion order.
const sortedJson=v=>Array.isArray(v)?v.map(sortedJson):v&&typeof v==='object'?Object.fromEntries(Object.keys(v).sort().map(k=>[k,sortedJson(v[k])])):v;
export const sameTextureAsset=(a,b)=>JSON.stringify(sortedJson(a))===JSON.stringify(sortedJson(b));
// Presentation belongs to the logical scene record, not the exact source receipt.
export const texturePresentation=a=>Object.fromEntries(['displayName','folderId'].filter(k=>Object.hasOwn(a,k)).map(k=>[k,a[k]]));
export const sameTextureReceipt=(a,b)=>{const strip=({displayName,folderId,...exact})=>exact;return sameTextureAsset(strip(a),strip(b));};
export const validTextureName=v=>typeof v==='string'&&v.trim()===v&&v.length>0&&v.length<=160&&!/[\x00-\x1f\x7f]/.test(v);
export const validTextureFolder=v=>v===null||typeof v==='string'&&/^folder_[0-9a-f]{64}$/.test(v);
export const sceneSetKeys=d=>d.sceneSets??[];
export const sceneSetState=(d,keys)=>{const {sceneSets,...rest}=d;return keys.length?{...rest,sceneSets:keys}:rest;};
export function freshLogicalTextureAsset(d,receipt){
 const random=globalThis.crypto.getRandomValues(new Uint8Array(32));
 const id='texw_'+Array.from(random,b=>b.toString(16).padStart(2,'0')).join('')+'_'+receipt.descriptor.colorEncoding;
 if(d.assets.some(a=>a.id===id))fail();return {...receipt,id};
}
export function forkTextureForMaterial(d,assetId,materialId,validUsers){
 const source=d.assets.find(a=>a.id===assetId);
 if(!source?.workspaceSource||!validUsers.has(materialId)||!d.bindings.some(b=>b.assetId===assetId&&b.materialId===materialId))fail();
 const {libraryFollow,...exact}=source;const copy=freshLogicalTextureAsset(d,exact);
 return normalizeTextureDrafts({...d,assets:[...d.assets,copy],bindings:d.bindings.map(b=>b.assetId===assetId&&b.materialId===materialId?{...b,assetId:copy.id}:b)},validUsers);
}
export function resolveLogicalTextureAsset(d,receipt){
 const prior=d.assets.find(a=>sameTextureReceipt(a,{...receipt,id:a.id}));if(prior)return prior;
 if(!d.assets.some(a=>a.id===receipt.id))return receipt;
 return freshLogicalTextureAsset(d,receipt);
}
export function replaceTextureSource(d,assetId,receipt,validUsers){
 const old=d.assets.find(a=>a.id===assetId);
 if(!old?.workspaceSource||!receipt?.workspaceSource||old.descriptor.colorEncoding!==receipt.descriptor.colorEncoding)fail();
 return normalizeTextureDrafts({...d,assets:d.assets.map(a=>a.id===assetId?{...receipt,...texturePresentation(old),id:assetId}:a),bindings:d.bindings},validUsers);
}
export const emptyTextureDrafts=()=>({assets:[],bindings:[]});
export function normalizeTextureDrafts(d,validUsers,{requireReferenced=false,allowLinked=true,allowTransform=true,allowNormalStrength=true,allowUvTransform=true,allowAddressMode=true,allowRepeatAxes=true,allowWorkspaceSource=true}={}){
 const sets=Object.hasOwn(d??{},'sceneSets');
 if(!keys(d,['assets','bindings',...(sets?['sceneSets']:[])])||!Array.isArray(d.assets)||!Array.isArray(d.bindings)||d.assets.length>1024||d.assets.filter(a=>!a?.workspaceSource).length>16||d.bindings.length>MAX_MATERIAL_CONNECTIONS)fail();
 if(sets&&(!allowWorkspaceSource||!Array.isArray(d.sceneSets)||!d.sceneSets.length||d.sceneSets.length>1024||new Set(d.sceneSets).size!==d.sceneSets.length||d.sceneSets.some(k=>typeof k!=='string'||! /^[0-9a-f]{64}$/.test(k))))fail();
 const assets=new Map();let bytes=0,pixels=0;
 for(const a of d.assets){
  const workspace=Object.hasOwn(a??{},'workspaceSource');
  if(workspace&&(!allowWorkspaceSource||!validWorkspaceSource(a.workspaceSource)))fail();
  const follow=Object.hasOwn(a??{},'libraryFollow');
  if(follow&&(!workspace||typeof a.libraryFollow!=='string'||!/^library_[0-9a-f]{64}$/.test(a.libraryFollow)))fail();
  const named=Object.hasOwn(a??{},'displayName'),filed=Object.hasOwn(a??{},'folderId');
  if((named&&(!workspace||!validTextureName(a.displayName)))||(filed&&(!workspace||!validTextureFolder(a.folderId)||a.folderId===null)))fail();
  if(!keys(a,['id','imageSha256','descriptor',workspace?'workspaceSource':'dataBase64',...(follow?['libraryFollow']:[]),...(named?['displayName']:[]),...(filed?['folderId']:[])])||typeof a.imageSha256!=='string'||! /^[0-9a-f]{64}$/.test(a.imageSha256))fail();
  const t=a.descriptor,n=workspace?0:lengthOf(a.dataBase64),extent=workspace?4096:1024;
  if(!keys(t,['contract','kind','imageEntry','encoding','width','height','channels','bitDepth','colorEncoding','alphaSemantics','orientation'])||t.contract!=='rw.texture/1.0'||t.kind!=='image2d'||t.imageEntry!=='image.png'||t.encoding!=='png'||t.orientation!=='top-left'||!['srgb','data'].includes(t.colorEncoding)||!Number.isInteger(t.width)||!Number.isInteger(t.height)||t.width<1||t.height<1||t.width>extent||t.height>extent||![1,2,3,4].includes(t.channels)||![8,16].includes(t.bitDepth)||t.alphaSemantics!==([2,4].includes(t.channels)?'straight':'none')||(!workspace&&(n<33||n>MAX_TEXTURE_BYTES))||(workspace?(!workspaceSourceMatchesDescriptor(a.workspaceSource,t)||typeof a.id!=='string'||!new RegExp(`^texw_[0-9a-f]{64}_${t.colorEncoding}$`).test(a.id)):a.id!==`tex_${a.imageSha256}_${t.colorEncoding}`)||assets.has(a.id))fail();
  bytes+=n;pixels+=workspace?0:t.width*t.height;if(bytes>MAX_PROJECT_TEXTURE_BYTES||pixels>2*1024*1024)fail();assets.set(a.id,a);
 }
 const used=new Set(),slots=new Set(),sharedRepeats=new Map();
 for(const b of d.bindings){
  const linked=Object.hasOwn(b??{},'mappingSet'),transformed=Object.hasOwn(b??{},'valueTransform'),strength=Object.hasOwn(b??{},'normalStrength'),uv=Object.hasOwn(b??{},'uvTransform'),address=Object.hasOwn(b??{},'addressMode');
  const axes=Object.hasOwn(b??{},'repeatVMm');
  if(axes&&(!allowRepeatAxes||!Number.isFinite(b.repeatVMm)||b.repeatVMm<1||b.repeatVMm>10000||b.repeatVMm===b.repeatMm))fail();
  if(address&&(!allowAddressMode||!validAddress(b.addressMode)||b.addressMode==='repeat'))fail();
  if(uv&&(!allowUvTransform||!validUv(b.uvTransform)||identityUv(b.uvTransform)))fail();
  if(strength&&(!allowNormalStrength||b.input!=='geometry_normal'||!Number.isFinite(b.normalStrength)||b.normalStrength<0||b.normalStrength>=1))fail();
  if(transformed&&(!allowTransform||!validTransform(b.valueTransform,b.input)||isIdentity(b.valueTransform)))fail();
  if((linked&&(!allowLinked||b.mappingSet!=='shared'))||!keys(b,['materialId','input','assetId','channels','repeatMm',...(axes?['repeatVMm']:[]),...(linked?['mappingSet']:[]),...(transformed?['valueTransform']:[]),...(strength?['normalStrength']:[]),...(uv?['uvTransform']:[]),...(address?['addressMode']:[])])||!validUsers.has(b.materialId)||!assets.has(b.assetId)||colorFor(b.input,b.channels)!==assets.get(b.assetId).descriptor.colorEncoding||(assets.get(b.assetId).workspaceSource&&!workspaceSceneChannels(assets.get(b.assetId).workspaceSource,b.input).includes(b.channels))||!Number.isFinite(b.repeatMm)||b.repeatMm<1||b.repeatMm>10000||slots.has(b.materialId+':'+b.input))fail();
  if(linked){if(sharedRepeats.has(b.materialId)&&sharedRepeats.get(b.materialId)!==uvKey(b))fail();sharedRepeats.set(b.materialId,uvKey(b));}
  slots.add(b.materialId+':'+b.input);used.add(b.assetId);
 }
 if(requireReferenced&&used.size!==assets.size)fail();
 return JSON.parse(JSON.stringify(d));
}
export function replaceDraft(d,materialId,input,asset,channels,repeatMm,validUsers,repeatVMm){
 const old=d.bindings.find(b=>b.materialId===materialId&&b.input===input);
 const linked=old?.mappingSet==='shared';
 const repeatV=repeatVMm??(old&&Object.hasOwn(old,'repeatVMm')?old.repeatVMm:repeatMm);
 const bindings=d.bindings.filter(b=>!(b.materialId===materialId&&b.input===input)).map(b=>asset&&linked&&b.materialId===materialId&&b.mappingSet==='shared'?withRepeatAxes(b,repeatMm,repeatV):b);
 if(asset)bindings.push({materialId,input,assetId:asset.id,channels,repeatMm,...(repeatV===repeatMm?{}:{repeatVMm:repeatV}),...(linked?{mappingSet:'shared'}:{}),...(old?.valueTransform?{valueTransform:old.valueTransform}:{}),...(old&&Object.hasOwn(old,'normalStrength')?{normalStrength:old.normalStrength}:{}),...(old?.uvTransform?{uvTransform:old.uvTransform}:{}),...(old?.addressMode?{addressMode:old.addressMode}:{})});
 const assets=[...d.assets];
 if(asset){const prior=assets.find(a=>a.id===asset.id);if(!prior)assets.push(asset);else if(!sameTextureAsset(prior,asset))fail();}
 return normalizeTextureDrafts({...d,assets,bindings},validUsers);
}
// The repeat group is material-local. Joining uses the existing group's scale;
// leaving retains the last resolved scale. A single member is valid.
export function setMappingMembership(d,materialId,input,linked,validUsers){
 const target=d.bindings.find(b=>b.materialId===materialId&&b.input===input);
 if(!target||typeof linked!=='boolean')fail();
 const group=d.bindings.find(b=>b.materialId===materialId&&b.mappingSet==='shared');
 const bindings=d.bindings.map(b=>{
  if(b!==target)return b;
  const {mappingSet,...local}=b;
  return linked?withAddress(withUv(withRepeatAxes({...local,mappingSet:'shared'},(group??b).repeatMm,repeatVOf(group??b)),uvOf(group??b)),addressOf(group??b)):local;
 });
 return normalizeTextureDrafts({...d,assets:d.assets,bindings},validUsers);
}
export function setMappingRepeat(d,materialId,input,repeatMm,validUsers){return setMappingRepeatAxes(d,materialId,input,repeatMm,repeatMm,validUsers);}
export function setMappingRepeatAxes(d,materialId,input,repeatMm,repeatVMm,validUsers){
 const target=d.bindings.find(b=>b.materialId===materialId&&b.input===input);
 if(!target)fail();
 const bindings=d.bindings.map(b=>b===target||(target.mappingSet==='shared'&&b.materialId===materialId&&b.mappingSet==='shared')?withRepeatAxes(b,repeatMm,repeatVMm):b);
 return normalizeTextureDrafts({...d,assets:d.assets,bindings},validUsers);
}
// Apply rotation and translation atomically to the local binding or shared group.
export function setUvTransform(d,materialId,input,transform,validUsers){
 const target=d.bindings.find(b=>b.materialId===materialId&&b.input===input);
 if(!target||!validUv(transform))fail();
 const bindings=d.bindings.map(b=>b===target||(target.mappingSet==='shared'&&b.materialId===materialId&&b.mappingSet==='shared')?withUv(b,transform):b);
 return normalizeTextureDrafts({...d,assets:d.assets,bindings},validUsers);
}
export function setAddressMode(d,materialId,input,mode,validUsers){
 const target=d.bindings.find(b=>b.materialId===materialId&&b.input===input);
 if(!target||!validAddress(mode))fail();
 const bindings=d.bindings.map(b=>b===target||(target.mappingSet==='shared'&&b.materialId===materialId&&b.mappingSet==='shared')?withAddress(b,mode):b);
 return normalizeTextureDrafts({...d,assets:d.assets,bindings},validUsers);
}
export function setValueTransform(d,materialId,input,transform,validUsers){
 const target=d.bindings.find(b=>b.materialId===materialId&&b.input===input);
 if(!target||!validTransform(transform,input))fail();
 const bindings=d.bindings.map(b=>{if(b!==target)return b;const {valueTransform,...local}=b;return isIdentity(transform)?local:{...local,valueTransform:{...transform}};});
 return normalizeTextureDrafts({...d,assets:d.assets,bindings},validUsers);
}
// Strength is a normal-only binding parameter; identity is not persisted.
export function setNormalStrength(d,materialId,input,strength,validUsers){
 const target=d.bindings.find(b=>b.materialId===materialId&&b.input===input);
 if(!target||input!=='geometry_normal'||!Number.isFinite(strength)||strength<0||strength>1)fail();
 const bindings=d.bindings.map(b=>{if(b!==target)return b;const {normalStrength,...local}=b;return strength===1?local:{...local,normalStrength:strength};});
 return normalizeTextureDrafts({...d,assets:d.assets,bindings},validUsers);
}
export function pruneDrafts(d,validUsers){const bindings=d.bindings.filter(b=>validUsers.has(b.materialId));return normalizeTextureDrafts({...d,assets:d.assets,bindings},validUsers);}
/** One explicit binary import; original file bytes never enter a document or intent. */
export async function importTextureFile(file,invoke,input,channels,gpuProfile=null){
 const limit=80*1024*1024;if(!file||file.size<18||file.size>limit)throw Error('Image required · maximum 80 MiB');
 const name=String(file.name??'Imported image').trim();if(!name||[...name].length>160)throw Error('RW_TEXTURE_IMPORT_NAME');
 const header=new TextEncoder().encode(JSON.stringify({name,input,channels,...(gpuProfile?{gpuProfile}:{})}));if(header.length>4096)fail();
 const bytes=new Uint8Array(await file.arrayBuffer());if(bytes.length!==file.size||bytes.length>limit)fail();
 const frame=new Uint8Array(4+header.length+bytes.length);new DataView(frame.buffer).setUint32(0,header.length,true);frame.set(header,4);frame.set(bytes,4+header.length);
 const ref=await invoke('rw_material_texture_import',frame);if(!ref||Object.keys(ref).length!==2||!(/^[0-9a-f]{64}$/.test(ref.bundleKey))||ref.output!=='image')throw Error('RW_TEXTURE_IMPORT_RECEIPT');return ref;
}

/** Absolute path explicitly supplied by user; the Host never writes the external file. */
export async function importSelectedTexture(path,invoke,input,channels,embedded,expectedSha256){
 const value=String(path??'').trim();if(!value||value.length>32767)throw Error('RW_TX_LINK_ABSOLUTE_PATH_REQUIRED');
 if(typeof embedded!=='boolean'||!/^sha256:[0-9a-f]{64}$/.test(expectedSha256))throw Error('RW_TX_SOURCE_RECEIPT_REQUIRED');
 const ref=await invoke('rw_texture_import_selected',{path:value,input,channels,embedded,expectedSha256});
 if(!ref||Object.keys(ref).length!==2||!(/^[0-9a-f]{64}$/.test(ref.bundleKey))||ref.output!=='image')throw Error('RW_TEXTURE_IMPORT_RECEIPT');return ref;
}
