/** Transient display of exact workspace receipts. No document image bytes, cache or renderer. */
import {parseSavedImage} from './saved_image_wire.js';
import {validWorkspaceSource,workspaceSourceMatchesDescriptor} from '../workspace_textures.js';
let sequence=0,tail=Promise.resolve();
const fail=()=>{throw Error('PT_WORKSPACE_DISPLAY_RECEIPT_INVALID');};
export function workspaceDisplayImage(raw,asset){
 const s=asset?.workspaceSource,t=asset?.descriptor;
 if(!validWorkspaceSource(s)||!workspaceSourceMatchesDescriptor(s,t)||Object.hasOwn(asset,'dataBase64'))fail();
 const result=parseSavedImage(raw,s.bundleKey,s.output),r=result.receipt,e=r.outputs.find(e=>e.id===s.output);
 if(r.width!==t.width||r.height!==t.height||e.sha256!==asset.imageSha256||e.semantic!==s.semantic||e.encoding!==s.encoding)fail();
 return result.png;
}
// Queue reads within the editor. Each result is checked against the selected
// receipt; a stale queued card never starts a read. No fallback to a different source.
export function readWorkspacePng(invoke,args,valid=()=>true){
 const task=tail.then(async()=>{
  if(!valid())throw Error('PT_DISPLAY_STALE');
  if(typeof invoke!=='function')throw Error('PT_WORKSPACE_DISPLAY_UNAVAILABLE');
  for(let attempt=0;;attempt++){
   if(!valid())throw Error('PT_DISPLAY_STALE');
   try{const raw=await invoke('rw_pt_production_open',args);if(!valid())throw Error('PT_DISPLAY_STALE');return raw;}
   catch(e){if(!String(e).includes('PT_BUSY')||attempt>=19)throw e;await new Promise(r=>setTimeout(r,100));}
  }
 });
 tail=task.catch(()=>{});return task;
}
export async function workspaceSourceBlob(asset,invoke,valid=()=>true,thumbnail=false){
 if(!valid())throw Error('PT_DISPLAY_STALE');
 const s=asset.workspaceSource,jobId='pt-display-'+Date.now()+'-'+(++sequence);
 const raw=await readWorkspacePng(invoke,{jobId,key:s.bundleKey,output:s.output},valid);
 const png=workspaceDisplayImage(raw,asset),blob=new Blob([png],{type:'image/png'});
 if(!thumbnail||Math.max(asset.descriptor.width,asset.descriptor.height)<=128)return blob;
 const scale=Math.min(1,128/Math.max(asset.descriptor.width,asset.descriptor.height));
 const width=Math.max(1,Math.round(asset.descriptor.width*scale)),height=Math.max(1,Math.round(asset.descriptor.height*scale));
 const bm=await createImageBitmap(blob,{resizeWidth:width,resizeHeight:height,resizeQuality:'high'});
 try{if(!valid())throw Error('PT_DISPLAY_STALE');const c=document.createElement('canvas');c.width=width;c.height=height;c.getContext('2d').drawImage(bm,0,0,width,height);const result=await new Promise(resolve=>c.toBlob(resolve,'image/png'));if(!result)throw Error('PT_DISPLAY_THUMBNAIL_FAILED');return result;}finally{bm.close();}
}
