/** Shared CPU preview / explicit production receipt validation. No workspace state. */
import {validHeightRange} from '../workspace_textures.js';
export function previewDimensions(tile,max=512){return dimensionsFor(tile,max,[64,128,256,512,1024]);}
export function productionDimensions(tile,max=2048){return dimensionsFor(tile,max,[64,128,256,512,1024,2048,4096]);}
function dimensionsFor(tile,max,allowed){
 const [x,y]=tile;if(![x,y].every(v=>Number.isFinite(v)&&v>=.1&&v<=100000)||!allowed.includes(max))throw Error('PT_RANGE: tile dimensions');
 return x>=y?[max,Math.max(1,Math.round(max*y/x))]:[Math.max(1,Math.round(max*x/y)),max];
}
export function validatePreviewPng(raw,width,height){
 const bytes=raw instanceof ArrayBuffer?new Uint8Array(raw):raw instanceof Uint8Array?raw:null;
 if(!bytes||bytes.length<33||bytes.length>5*1024*1024||![137,80,78,71,13,10,26,10].every((v,i)=>bytes[i]===v))throw Error('PT_PREVIEW_INVALID');
 const header=new DataView(bytes.buffer,bytes.byteOffset,bytes.byteLength);
 if(header.getUint32(8)!==13||header.getUint32(12)!==0x49484452||header.getUint32(16)!==width||header.getUint32(20)!==height)throw Error('PT_PREVIEW_INVALID');
 return bytes;
}
// Private binary draft wire. Validate the complete receipt and every map before display.
export function validateDraftSet(raw,recipe,width,height){
 const bytes=raw instanceof ArrayBuffer?new Uint8Array(raw):raw instanceof Uint8Array?raw:null;
 const fail=()=>{throw Error('PT_DRAFT_SET_INVALID');};
 if(!bytes||bytes.length<5||bytes.length>32*1024*1024)fail();
 const n=new DataView(bytes.buffer,bytes.byteOffset,bytes.byteLength).getUint32(0,true);
 if(n<2||n>32768||4+n>=bytes.length)fail();
 let receipt;try{receipt=JSON.parse(new TextDecoder('utf-8',{fatal:true}).decode(bytes.subarray(4,4+n)));}catch{fail();}
 const hash=s=>typeof s==='string'&&/^[0-9a-f]{64}$/.test(s);
 if(receipt?.schema!=='rw.pt.draftTransport/1'||receipt.recipeId!==recipe.id||receipt.width!==width||receipt.height!==height||receipt.profile!=='rw.pt.cpu.preview/1'||receipt.identity?.scheme!=='rw.pt.semantic.local/1'||!hash(receipt.identity.recipeSha256)||!hash(receipt.identity.generationSha256)||!Array.isArray(receipt.outputs)||receipt.outputs.length!==recipe.outputs.length||receipt.outputs.length>16)fail();
 const maps=new Map(),base=4+n;let offset=0;
 for(const entry of receipt.outputs){
  const expected=recipe.outputs.find(o=>o.id===entry?.id);
  if(!expected||!validHeightRange(entry)||maps.has(entry.id)||entry.semantic!==expected.semantic||entry.encoding!==expected.encoding||!hash(entry.sha256)||entry.offset!==offset||!Number.isSafeInteger(entry.length)||entry.length<33||entry.length>5*1024*1024||base+offset+entry.length>bytes.length)fail();
  const channels={'srgb8.rgb':3,'srgb8.rgba':4,'data8.r':1,'data16.r':1,'data8.rgb':3,'normal8.rgb':3}[entry.encoding];
  if(!channels||!Array.isArray(entry.channels)||entry.channels.length!==channels||entry.channels.some(c=>!Number.isFinite(c?.min)||!Number.isFinite(c?.max)||c.min>c.max||c.min<0||c.max>1||c.clipped!==0))fail();
  const png=validatePreviewPng(bytes.subarray(base+offset,base+offset+entry.length),width,height);
  const format={'srgb8.rgb':[8,2],'srgb8.rgba':[8,6],'data8.r':[8,0],'data16.r':[16,0],'data8.rgb':[8,2],'normal8.rgb':[8,2]}[entry.encoding];
  if(png[24]!==format[0]||png[25]!==format[1])fail();
  maps.set(entry.id,{entry,png});offset+=entry.length;
 }
 if(base+offset!==bytes.length)fail();
 return {receipt,maps};
}
export function validateProductionReceipt(r,recipe,width,height,stageId){
 const hex=s=>typeof s==='string'&&/^[0-9a-f]{64}$/.test(s);
 if(r?.schema!=='rw.pt.productionReceipt/0.1'||r.stageId!==stageId||r.recipeId!==recipe.id||r.width!==width||r.height!==height||r.count!==recipe.outputs.length||!hex(r.generationSha256)||typeof r.contentHash!=='string'||!r.contentHash.startsWith('sha256:')||!hex(r.contentHash.slice(7))||r.path!==`textures/production/${r.contentHash.slice(7)}.rwptset`||!Number.isSafeInteger(r.byteLength)||r.byteLength<5||r.byteLength>240*1024*1024)throw Error('PT_PRODUCTION_RECEIPT_INVALID');
 return r;
}

// Graph preview admits reported clipping for diagnostic display; production rules stay strict.
const hex=s=>typeof s==='string'&&/^[a-f0-9]{64}$/.test(s);
export function readGraphPreviewFrame(raw,recipe,w,h){const b=raw instanceof ArrayBuffer?new Uint8Array(raw):raw instanceof Uint8Array?raw:null;if(!b||b.length<5||b.length>32*1024*1024)throw Error('Invalid graph preview');const size=new DataView(b.buffer,b.byteOffset,b.byteLength).getUint32(0,true);if(size<2||size>32768||4+size>=b.length)throw Error('Invalid graph preview receipt');const r=JSON.parse(new TextDecoder('utf-8',{fatal:true}).decode(b.subarray(4,4+size))),e=r.outputs?.[0],o=recipe.outputs[0];if(r.schema!=='rw.pt.draftTransport/1'||r.recipeId!==recipe.id||r.profile!=='rw.pt.cpu.preview/1'||r.width!==w||r.height!==h||!Array.isArray(r.outputs)||r.outputs.length!==1||!hex(r.identity?.generationSha256)||!e||!o||e.id!==o.id||e.encoding!==o.encoding||e.semantic!==o.semantic||!hex(e.sha256)||e.offset!==0||e.length!==b.length-4-size||!Array.isArray(e.channels)||e.channels.some(c=>!Number.isFinite(c.min)||!Number.isFinite(c.max)||c.min>c.max||!Number.isSafeInteger(c.clipped)||c.clipped<0))throw Error('Invalid graph preview receipt');const png=validatePreviewPng(b.subarray(4+size),w,h);const fmt={'srgb8.rgb':[8,2,3],'srgb8.rgba':[8,6,4],'data8.r':[8,0,1],'data16.r':[16,0,1],'data8.rgb':[8,2,3],'normal8.rgb':[8,2,3]}[e.encoding];if(!fmt||!validHeightRange(e)||png[24]!==fmt[0]||png[25]!==fmt[1]||e.channels.length!==fmt[2])throw Error('Invalid graph preview format');return {png,entry:e,distanceQuality:r.distanceQuality??{}};}
