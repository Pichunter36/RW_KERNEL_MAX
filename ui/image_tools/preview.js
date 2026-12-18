import {operationDimensions} from './session.js';
let sequence=0;
export const exactReference=asset=>({bundleKey:asset.workspaceSource.bundleKey,output:asset.workspaceSource.output});
export const editArgs=(session,operations)=>({key:session.source.workspaceSource.bundleKey,output:session.source.workspaceSource.output,input:session.input,channels:session.channels,operations});
export function previewExtent(base,operations,maxSide=null){
 const d=operationDimensions(base,operations),longest=Math.max(d.width,d.height);
 if(maxSide!==null&&(!Number.isInteger(maxSide)||maxSide<1||maxSide>1024))throw Error('Invalid preview extent');
 if(maxSide===null||longest<=maxSide)return d;
 return {width:Math.max(1,Math.floor(d.width*maxSide/longest)),height:Math.max(1,Math.floor(d.height*maxSide/longest))};
}
export function parseEditPreview(raw,session,operations,maxSide=null){
 const png=raw instanceof ArrayBuffer?new Uint8Array(raw):raw instanceof Uint8Array?raw:null;
 if(!png||png.length<33||png.length>80*1024*1024||![137,80,78,71,13,10,26,10].every((v,i)=>png[i]===v))throw Error('Invalid image edit preview');
 const dv=new DataView(png.buffer,png.byteOffset,png.byteLength),width=dv.getUint32(16),height=dv.getUint32(20),expected=previewExtent(session.source.descriptor,operations,maxSide),ct=[0,0,4,2,6][session.source.descriptor.channels];
 if(dv.getUint32(8)!==13||dv.getUint32(12)!==0x49484452||width!==expected.width||height!==expected.height||png[24]!==session.source.descriptor.bitDepth||png[25]!==ct)throw Error('Invalid preview image layout');
 return {png,width,height,maxSide};
}
export async function digestPng(png){if(!globalThis.crypto?.subtle)return null;return 'sha256:'+Array.from(new Uint8Array(await crypto.subtle.digest('SHA-256',png)),x=>x.toString(16).padStart(2,'0')).join('');}
/** Latest-only serial preview queue; stale jobs cannot replace the active frame. */
export function createImagePreview(invoke,{onFrame,onStatus,onError}){
 let epoch=0,timer=null,pending=null,active=null,disposed=false;
 function invalidate(){++epoch;clearTimeout(timer);timer=null;pending=null;if(active)void invoke('rw_pt_cancel',{jobId:active.jobId}).catch(()=>{});}
 async function pump(){if(disposed||active||!pending)return;const p=pending;pending=null;
  const jobId='image-edit-'+Date.now()+'-'+(++sequence),current=()=>!disposed&&p.epoch===epoch;
  const promise=(async()=>{try{onStatus('Updating preview…');let raw;
    for(let i=0;;i++){if(!current())return;try{raw=await invoke('rw_texture_preview_image_edit',{...editArgs(p.session,p.operations),jobId,maxSide:p.maxSide});break;}catch(e){if(!current())return;if(!String(e).includes('PT_BUSY')||i>=40)throw e;await new Promise(r=>setTimeout(r,100));}}
    if(!current())return;const frame=parseEditPreview(raw,p.session,p.operations,p.maxSide),hash=p.maxSide===null?await digestPng(frame.png):null;if(current())onFrame(p.session,p.operations,{...frame,hash});
   }catch(e){if(current())onError(e);}})();
  active={jobId,promise};await promise;active=null;if(pending&&!timer)void pump();
 }
 return {request(session,operations,delay=160,maxSide=null){invalidate();pending={epoch,session,operations,maxSide};timer=setTimeout(()=>{timer=null;void pump();},delay);},invalidate,async idle(){invalidate();if(active)await active.promise;},dispose(){disposed=true;invalidate();}};
}
