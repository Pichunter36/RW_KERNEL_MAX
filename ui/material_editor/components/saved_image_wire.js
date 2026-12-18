import {importedFormat,validHeightRange} from '../workspace_textures.js';
const validKey=v=>typeof v==='string'&&/^[0-9a-f]{64}$/.test(v);
export function parseSavedImage(raw,key,output=null){
 const b=raw instanceof ArrayBuffer?new Uint8Array(raw):raw instanceof Uint8Array?raw:null;
 const fail=()=>{throw Error('PT_SAVED_IMAGE_INVALID');};
 if(!b||b.length<38||b.length>80*1024*1024+32772||(key!==null&&!validKey(key)))fail();
 const n=new DataView(b.buffer,b.byteOffset,b.byteLength).getUint32(0,true);if(n<2||n>32768||4+n+33>b.length)fail();
 let r;try{r=JSON.parse(new TextDecoder('utf-8',{fatal:true}).decode(b.subarray(4,4+n)));}catch{fail();}
 if(r?.schema!=='rw.pt.savedImage/0.1'||!validKey(r.key)||(key!==null&&r.key!==key)||typeof r.recipeId!=='string'||![r.width,r.height].every(v=>Number.isInteger(v)&&v>=1&&v<=4096)||!Array.isArray(r.outputs)||!r.outputs.length||r.outputs.length>16||!Array.isArray(r.tileSizeMm)||r.tileSizeMm.length!==2||!r.tileSizeMm.every(v=>Number.isFinite(v)&&v>=.1&&v<=100000)||!validKey(r.identity?.generationSha256)||!Number.isSafeInteger(r.byteLength)||r.byteLength>240*1024*1024||r.byteLength<5||new Set(r.outputs.map(e=>e?.id)).size!==r.outputs.length||r.outputs.some(e=>typeof e?.id!=='string'||!validKey(e.sha256)||!validHeightRange(e))||(output!==null&&r.selected!==output))fail();
 const entry=r.outputs.find(e=>e.id===r.selected),png=b.subarray(4+n);if(!entry||entry.length!==png.length||png.length>80*1024*1024||![137,80,78,71,13,10,26,10].every((v,i)=>png[i]===v))fail();
 const d=new DataView(png.buffer,png.byteOffset,png.byteLength),imported=importedFormat(entry),fmt=imported?[imported[2],[null,0,4,2,6][imported[1]]]:{'srgb8.rgb':[8,2],'srgb8.rgba':[8,6],'data8.r':[8,0],'data16.r':[16,0],'data8.rgb':[8,2],'normal8.rgb':[8,2]}[entry.encoding];
 if(!fmt||d.getUint32(8)!==13||d.getUint32(12)!==0x49484452||d.getUint32(16)!==r.width||d.getUint32(20)!==r.height||png[24]!==fmt[0]||png[25]!==fmt[1])fail();
 return {receipt:r,png};
}
