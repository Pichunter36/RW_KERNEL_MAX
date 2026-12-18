/** Shared catalog projection and pinned image read contract. No material state. */
const validImageScope=r=>r.libraryUid===undefined||typeof r.libraryUid==='string'&&/^lib_[a-zA-Z0-9_-]{1,124}$/.test(r.libraryUid);
export const imageKey=r=>JSON.stringify([r.libraryUid??null,r.uid,r.revision]);
export const imageReference=r=>r.libraryUid===undefined?{scope:'SELF',resourceUid:r.uid,acceptedRevision:r.revision}:{scope:'LIBRARY',libraryUid:r.libraryUid,resourceUid:r.uid,acceptedRevision:r.revision};
export const imageOpenArgs=(r,jobId)=>({jobId,uid:r.uid,contentHash:r.contentHash,...(r.libraryUid===undefined?{}:{libraryUid:r.libraryUid})});
// Conservative semantic match; DATA16 is viewable but not admitted as a supported legacy binding.
const semantics={base_color:['baseColor','color','colorAlpha'],emission_color:['emissionColor','color','colorAlpha'],base_metalness:['metalness','data','packedData'],specular_roughness:['roughness','data','packedData'],coat_weight:['coat','data','packedData'],geometry_normal:['normalTS']};
export function compatiblePublishedImage(row,input){return (semantics[input]??[]).includes(row.catalog.semantic)&&row.catalog.encoding!=='data16.r';}
// Catalog is advisory; native exact materialization verifies all bytes and typed metadata.
export function parseImageRows(rows){
 if(!Array.isArray(rows)||rows.length>10000)throw Error('PT_IMAGE_LIST_INVALID');
 const seen=new Set();for(const r of rows){const c=r?.catalog,source=c?.source;if(!r||!/^res_ptimg_[0-9a-f]{64}$/.test(r.uid)||seen.has(imageKey(r))||!validImageScope(r)||r.revision!==1||typeof r.name!=='string'||!r.name.trim()||!/^sha256:[0-9a-f]{64}$/.test(r.contentHash)||c?.schema!=='rw.pt.imageResource/0.1'||source?.scope!=='SELF'||!/^res_pt_[0-9a-f]{64}$/.test(source.resourceUid)||!Number.isInteger(source.acceptedRevision)||source.acceptedRevision<1||source.acceptedRevision>0xffffffff||!/^sha256:[0-9a-f]{64}$/.test(c.sourceContentHash)||!/^sha256:[0-9a-f]{64}$/.test(c.pngSha256)||!c.output||typeof c.output!=='string'||!imageType(c)||![c.width,c.height].every(v=>Number.isInteger(v)&&v>=1&&v<=4096)||!Array.isArray(c.tileSizeMm)||c.tileSizeMm.length!==2||!c.tileSizeMm.every(v=>Number.isFinite(v)&&v>=.1&&v<=100000))throw Error('PT_IMAGE_LIST_INVALID');seen.add(imageKey(r));}return rows;
}
export function imageType(c){
 const s=c?.semantic,e=c?.encoding;if((['baseColor','emissionColor','color'].includes(s)&&e==='srgb8.rgb')||(s==='colorAlpha'&&e==='srgb8.rgba'))return 'COLOR';
 if(s==='normalTS'&&e==='normal8.rgb')return 'NORMAL';
 if((['roughness','metalness','coat','mask','ao','height','data'].includes(s)&&['data8.r','data16.r'].includes(e))||(s==='packedData'&&e==='data8.rgb'))return 'DATA';return null;
}
export function parsePublishedImage(raw,expected){
 const b=raw instanceof ArrayBuffer?new Uint8Array(raw):raw instanceof Uint8Array?raw:null;const fail=()=>{throw Error('PT_IMAGE_VIEW_INVALID');};
 if(!b||b.length<38||b.length>80*1024*1024+32772)fail();const n=new DataView(b.buffer,b.byteOffset,b.byteLength).getUint32(0,true);if(n<2||n>32768||4+n+33>b.length)fail();
 let h;try{h=JSON.parse(new TextDecoder('utf-8',{fatal:true}).decode(b.subarray(4,4+n)));}catch{fail();}
 if(h?.schema!=='rw.pt.imageView/0.1')fail();const row=parseImageRows([h.resource])[0],c=row.catalog;
 if(imageKey(row)!==imageKey(expected)||row.revision!==expected.revision||row.contentHash!==expected.contentHash)fail();
 const png=b.subarray(4+n),d=new DataView(png.buffer,png.byteOffset,png.byteLength),fmt={'srgb8.rgb':[8,2],'srgb8.rgba':[8,6],'data8.r':[8,0],'data16.r':[16,0],'data8.rgb':[8,2],'normal8.rgb':[8,2]}[c.encoding];
 if(png.length>80*1024*1024||![137,80,78,71,13,10,26,10].every((v,i)=>png[i]===v)||d.getUint32(8)!==13||d.getUint32(12)!==0x49484452||d.getUint32(16)!==c.width||d.getUint32(20)!==c.height||png[24]!==fmt[0]||png[25]!==fmt[1])fail();return {row,png};
}

/** PT.3C.1: byte-free candidate. Native prepares an exact revision, not a catalog image. */
export function revisionBindingCandidate(row,input,channels){
 const r=parseImageRows([row])[0],c=r.catalog;
 const allowed=c.encoding==='data8.rgb'?['r','g','b']:c.encoding==='data8.r'?['r']:['rgb'];
 if(!compatiblePublishedImage(r,input)||!allowed.includes(channels))throw Error('PT_BINDING_INPUT_MISMATCH');
 return {contract:'rw.material.textureReference/0.1',reference:imageReference(r),contentHash:r.contentHash,pngSha256:c.pngSha256,input,semantic:c.semantic,encoding:c.encoding,channels,width:c.width,height:c.height,repeatSizeMm:[...c.tileSizeMm]};
}
const stableValue=v=>Array.isArray(v)?v.map(stableValue):v&&typeof v==='object'?Object.fromEntries(Object.keys(v).sort().map(k=>[k,stableValue(v[k])])):v;
export function validateBindingCheck(receipt,binding){
 if(!binding||![binding.width,binding.height].every(v=>Number.isInteger(v)&&v>=1&&v<=4096))throw Error('PT_BINDING_RECEIPT_INVALID');
 let w=binding.width,h=binding.height,mips=0,bytes=0;
 for(;;){mips++;bytes+=w*h*16;if(w===1&&h===1)break;w=Math.max(1,Math.floor(w/2));h=Math.max(1,Math.floor(h/2));}
 if(receipt?.schema!=='rw.pt.materialInputCheck/0.1'||typeof receipt.fingerprint!=='string'||!/^[0-9a-f]{64}$/.test(receipt.fingerprint)||JSON.stringify(stableValue(receipt.binding))!==JSON.stringify(stableValue(binding))||receipt.mipCount!==mips||receipt.retainedMipBytes!==bytes)throw Error('PT_BINDING_RECEIPT_INVALID');
 return receipt;
}

// TX.5B.2b: strict transient preview scope; no persistent assignment or resize.
export function publishedPreviewAllowed(binding,profile){
 return !!binding&&binding.input==='base_color'&&['baseColor','color'].includes(binding.semantic)&&binding.encoding==='srgb8.rgb'&&binding.channels==='rgb'&&['HIGH','BALANCED'].includes(profile)&&[binding.width,binding.height].every(v=>Number.isInteger(v)&&v>=1&&v<=2048&&(profile!=='BALANCED'||v%4===0))&&Array.isArray(binding.repeatSizeMm)&&binding.repeatSizeMm.length===2&&binding.repeatSizeMm.every(v=>Number.isFinite(v)&&v>=1&&v<=10000);
}
