/** Canonical Recipe thumbnails. Exact published and saved-draft identities; no arbitrary client paths. */
import {isPublishedRecipe} from '../../texture_graph/revisions.js';
export const thumbnailKey=r=>`${r.draftHash?`${r.id}:draft:${r.draftHash}`:isPublishedRecipe(r)?r.id:`${r.id}:${r.thumbnailIdentity??r.revision}`}${r.thumbnailSeed?`:seed=${r.thumbnailSeed}`:''}`;
export function thumbnailDimensions(r){const [x,y]=r.tile.defaultSizeMm;return x>=y?[128,Math.max(1,Math.round(128*y/x))]:[Math.max(1,Math.round(128*x/y)),128];}
export function admitThumbnail(raw,r){
 const bytes=raw instanceof ArrayBuffer?new Uint8Array(raw):raw instanceof Uint8Array?raw:null;
 if(!bytes||bytes.length<34||bytes.length>128*1024+1||bytes[0]>2)throw Error('PT_THUMBNAIL_INVALID');
 const png=bytes.subarray(1),[w,h]=thumbnailDimensions(r),d=new DataView(png.buffer,png.byteOffset,png.byteLength);
 if(![137,80,78,71,13,10,26,10].every((v,i)=>png[i]===v)||d.getUint32(8)!==13||d.getUint32(12)!==0x49484452||d.getUint32(16)!==w||d.getUint32(20)!==h)throw Error('PT_THUMBNAIL_INVALID');
 return {png,status:['disk hit','generated','not persisted'][bytes[0]]};
}
let serial=0;
/** One in-flight IPC. Queue is reconstructed from currently visible/batch rows,
 * and no stale receipt may install a URL after its exact key is removed. */
export function createRecipeThumbnailCache({invoke,guard,busy,changed,makeUrl=png=>URL.createObjectURL(new Blob([png],{type:'image/png'})),revoke=url=>URL.revokeObjectURL(url),delay=100,restoreOnly=false,eagerRestore=false}){
 const entries=new Map(),wanted=new Map(),forced=new Set(),retained=new Set(),stats={hits:0,generated:0,uncached:0,errors:0,misses:0,lastMs:0};
 let catalog=new Map(),visible=[],restoreRows=[],active=false,epoch=0,flight=null,timer=null,batch=false,batchKeys=null,disposed=false;
 const prefix=`pt-thumb-${Date.now()}-${++serial}-`;let sequence=0,busyPolls=0;const retries=new Map();let retryDelay=restoreOnly?Math.min(delay,10):delay;const normalDelay=()=>restoreOnly&&!batch&&!forced.size?(eagerRestore?0:Math.min(delay,10)):delay;
 function release(k){const e=entries.get(k);if(e?.url)revoke(e.url);entries.delete(k);retained.delete(k);}
 function cancel(){if(flight&&!flight.cancelled){flight.cancelled=true;void invoke('rw_pt_cancel',{jobId:flight.jobId}).catch(()=>{});}}
 function schedule(ms=retryDelay){if(disposed||!active||timer!==null||flight||!wanted.size)return;timer=setTimeout(()=>{timer=null;void pump();},ms);}
 function rebuild(){wanted.clear();for(const k of forced){const r=catalog.get(k);if(r)wanted.set(k,r);}for(const r of [...visible,...restoreRows,...(batch?[...catalog.values()].filter(r=>!batchKeys||batchKeys.has(thumbnailKey(r))):[])]){const k=thumbnailKey(r);if(catalog.has(k)&&(!entries.has(k)||(batch&&(!batchKeys||batchKeys.has(k))&&entries.get(k)?.status==='missing')))wanted.set(k,r);}if(batch&&!wanted.size){batch=false;batchKeys=null;}schedule();}
 async function pump(){if(!active||disposed||flight||!wanted.size)return;if(busy()){if(++busyPolls<=20)schedule(350);return;}busyPolls=0;const [key,r]=wanted.entries().next().value,force=forced.has(key),capture=guard(),token=epoch,jobId=prefix+(++sequence),start=Date.now();const building=batch&&(!batchKeys||batchKeys.has(key));const cacheOnly=restoreOnly&&!force&&(!building||(eagerRestore&&entries.get(key)?.status!=='missing'&&entries.get(key)?.status!=='not persisted'));const task={key,jobId,cancelled:false};flight=task;changed();
  try{const raw=await invoke('rw_pt_recipe_thumbnail',{id:r.id,jobId,force,...(cacheOnly?{cacheOnly:true}:{}),...(r.thumbnailSeed?{seed:r.thumbnailSeed}:{}),...(r.draftHash?{draftHash:r.draftHash}:{})});if(!active||disposed||task.cancelled||token!==epoch||!capture()||!catalog.has(key))return;const wire=raw instanceof ArrayBuffer?new Uint8Array(raw):raw;if(cacheOnly&&wire instanceof Uint8Array&&wire.length===1&&wire[0]===3){release(key);entries.set(key,{status:'missing'});stats.misses++;stats.lastMs=Date.now()-start;retryDelay=cacheOnly&&eagerRestore?0:normalDelay();return;}const value=admitThumbnail(raw,r);if(cacheOnly&&value.status!=='disk hit')throw Error('PT_CACHE_RESTORE_PROTOCOL');release(key);entries.set(key,{url:makeUrl(value.png),status:value.status});forced.delete(key);retries.delete(key);stats[value.status==='disk hit'?'hits':value.status==='generated'?'generated':'uncached']++;stats.lastMs=Date.now()-start;retryDelay=cacheOnly&&eagerRestore?0:normalDelay();}
  catch(e){if(!active||disposed||task.cancelled||token!==epoch||!capture()||!catalog.has(key))return;const message=String(e);if(/PT_BUSY|PT_CANCELLED/.test(message)&&(retries.get(key)??0)<5){retries.set(key,(retries.get(key)??0)+1);retryDelay=350;}else{if(!entries.get(key)?.url)entries.set(key,{status:'Preview failed',error:message});else entries.set(key,{...entries.get(key),error:message});forced.delete(key);stats.errors++;}}
  finally{if(flight===task)flight=null;rebuild();changed();}
 }
 return {
  activate(){busyPolls=0;retries.clear();if(!active){for(const k of Object.keys(stats))stats[k]=0;retained.clear();for(const [k,e] of entries)if(e.url)retained.add(k);}active=true;retryDelay=normalDelay();rebuild();},
  refresh(rows,retryErrors=true){busyPolls=0;if(retryErrors)retries.clear();const next=new Map(rows.map(r=>[thumbnailKey(r),r]));catalog=next;for(const k of entries.keys())if(!next.has(k)||(retryErrors&&(entries.get(k)?.error||entries.get(k)?.status==='missing')))release(k);for(const k of forced)if(!next.has(k))forced.delete(k);if(flight&&!next.has(flight.key))cancel();visible=visible.filter(r=>next.has(thumbnailKey(r)));restoreRows=restoreRows.filter(r=>next.has(thumbnailKey(r)));rebuild();},
  restore(rows){if(!eagerRestore)return;restoreRows=rows.filter(r=>catalog.has(thumbnailKey(r)));rebuild();},
  visible(rows){if(rows.map(thumbnailKey).join()!==visible.map(thumbnailKey).join())busyPolls=0;visible=rows;rebuild();if(flight&&!wanted.has(flight.key))cancel();},
  populate(rows=null){busyPolls=0;retries.clear();batch=true;batchKeys=rows?new Set(rows.map(thumbnailKey)):null;for(const [k,e] of entries)if((!batchKeys||batchKeys.has(k))&&['missing','not persisted','Preview failed'].includes(e.status)){if(eagerRestore&&['missing','not persisted'].includes(e.status)){release(k);entries.set(k,{status:'missing'});}else release(k);}rebuild();},
  regenerate(r){busyPolls=0;const k=thumbnailKey(r);retries.delete(k);if(!catalog.has(k))return;forced.add(k);if(flight?.key===k&&!flight.cancelled)cancel();rebuild();},
  foreground(){cancel();},
  wake(){busyPolls=0;schedule(0);},
  get(r){const k=thumbnailKey(r),entry=entries.get(k);return entry?.status==='missing'?{status:'Not on disk · Build missing previews'}:entry??{status:flight?.key===k?'Checking cache / preview…':'Preview not cached'};},
  summary(rows=null){const keys=rows?new Set(rows.map(thumbnailKey)):null,list=[...entries].filter(([k])=>!keys||keys.has(k)),values=list.map(([,e])=>e),memory=list.filter(([k,e])=>retained.has(k)&&e.url).length;return {...stats,...(keys?{hits:list.filter(([k,e])=>!retained.has(k)&&e.status==='disk hit').length,generated:list.filter(([k,e])=>!retained.has(k)&&e.status==='generated').length,errors:values.filter(e=>e.error).length}:{}),memory,unsaved:values.filter(e=>e.status==='not persisted').length,missing:values.filter(e=>e.status==='missing').length,ready:values.filter(e=>e.url).length,total:keys?keys.size:catalog.size,pending:[...wanted.keys()].filter(k=>!keys||keys.has(k)).length,running:!!flight,batch,checked:list.length,restorePending:restoreRows.filter(r=>(!keys||keys.has(thumbnailKey(r)))&&!entries.has(thumbnailKey(r))).length};},
  deactivate({retainBundled=false}={}){active=false;++epoch;busyPolls=0;retries.clear();cancel();if(timer!==null)clearTimeout(timer);timer=null;visible=[];restoreRows=[];wanted.clear();forced.clear();batch=false;batchKeys=null;for(const k of entries.keys()){const r=catalog.get(k);if(!retainBundled||!r||r.draftHash||isPublishedRecipe(r)||!entries.get(k)?.url)release(k);}},
  dispose(){this.deactivate();disposed=true;catalog.clear();}
 };
}

/** A successful explicit authoring Save can build its one published card.
 * Ordinary browsing also uses read-through demand. Failure is non-authoritative. */
export async function ensureSavedGeneratorThumbnail(invoke,row,seed=0,{retryDelay=150,attempts=3}={}){
 if(!isPublishedRecipe(row)||row.id.slice(7)!==row.revisionKey||!Number.isInteger(seed)||seed<0||seed>4294967295)throw Error('PT_SAVED_THUMBNAIL_IDENTITY');
 for(let n=0;n<attempts;n++){
  const jobId=`pt-thumb-save-${Date.now()}-${++serial}`;
  try{const raw=await invoke('rw_pt_recipe_thumbnail',{id:row.id,jobId,force:false,cacheOnly:false,seed});return admitThumbnail(raw,row).status;}
  catch(e){if(n+1===attempts||!/PT_BUSY|PT_CANCELLED/.test(String(e)))throw e;await new Promise(resolve=>setTimeout(resolve,retryDelay));}
 }
 throw Error('PT_THUMBNAIL_UNAVAILABLE');
}

/** One queue for the two mutually exclusive editor surfaces. A lease owns its
 * catalog and display URLs; changing surface invalidates the old epoch and
 * waits for the outstanding native receipt before starting the next job. */
export function createRecipeThumbnailCoordinator(invoke,options={}){
 let owner=null,closed=false;
 const cache=createRecipeThumbnailCache({...options,invoke,restoreOnly:false,eagerRestore:false,
  guard:()=>{const lease=owner,capture=lease?.guard();return ()=>!closed&&owner===lease&&!!capture?.();},
  busy:()=>!owner||owner.busy(),changed:()=>owner?.changed()});
 function attach(callbacks){const lease={...callbacks};let disposed=false;const current=()=>!closed&&!disposed&&owner===lease;
  const deactivate=()=>{if(owner!==lease)return;owner=null;cache.deactivate();cache.refresh([],false);};
  return {activate(){if(closed||disposed)return;if(owner!==lease){if(owner){owner=null;cache.deactivate();cache.refresh([],false);}owner=lease;cache.activate();}},deactivate,dispose(){deactivate();disposed=true;},
   refresh(rows,retry){if(current())cache.refresh(rows,retry);},restore(rows){if(current())cache.restore(rows);},visible(rows){if(current())cache.visible(rows);},populate(rows){if(current())cache.populate(rows);},regenerate(row){if(current())cache.regenerate(row);},foreground(){if(current())cache.foreground();},wake(){if(current())cache.wake?.();},get(row){return current()?cache.get(row):{status:'Preview not requested'};},summary(rows){return current()?cache.summary(rows):{ready:0,total:rows?.length??0,memory:0,hits:0,generated:0,missing:0,errors:0,unsaved:0,running:false,batch:false,checked:0};}};
 }
 return {attach,dispose(){closed=true;owner=null;cache.dispose();}};
}
