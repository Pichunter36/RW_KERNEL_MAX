/** S191: derived UI-only, content-keyed native swatches. One job in flight per
 * consumer; only the latest accepted content may publish an image. */
import {isPreviewDeferred} from './native_material_preview_service.js';
import {nativeBaseColorInput} from './renderer/native_base_color_input.js';
const canonical=value=>Array.isArray(value)?value.map(canonical):value&&typeof value==='object'?Object.fromEntries(Object.keys(value).sort().map(k=>[k,canonical(value[k])])):value;
const key=value=>JSON.stringify(canonical(value));
export function thumbnailLighting(l={}){
 return {mode:l.mode,exposure:l.exposure,ambient:l.ambient,environment:l.environment,environmentRotationDeg:l.environmentRotationDeg??0,environmentAssetId:l.environmentAssetId??'',key:l.key,fill:l.fill,rim:l.rim};
}
export function materialThumbnailJob(material,drafts,lighting,shape='sphere'){
 const m=structuredClone(material),textures=nativeBaseColorInput(drafts,{assignments:{preview:m.id}}),light=thumbnailLighting(lighting??{});
 // Logical ID is stable across source revisions; include the exact receipt.
 // Never serialize encoded texture payload into a cache key.
 const bindings=(textures?.bindings??[]).slice().sort((a,b)=>a.input.localeCompare(b.input));
 const assets=(textures?.assets??[]).map(({id,imageSha256,descriptor,workspaceSource})=>({id,imageSha256,descriptor,workspaceSource})).sort((a,b)=>a.id.localeCompare(b.id));
 const fingerprint=key([m.color,m.metallic,m.roughness,m.clearcoat,m.emissionStrength??0,m.emissionColor??null,m.surface??null,m.opticalProfile??null,bindings,assets,light,shape,...(textures?.generatorSources?[textures.generatorSources]:[]),...(textures?.compositionPreview?[textures.compositionPreview]:[])]);
 return {id:m.id,key:fingerprint,material:m,textures,lighting:light,shape};
}
export function createMaterialThumbnailCache({render,onChange=()=>{},onError=()=>{},delay=()=>0,now=Date.now,setTimer=setTimeout,clearTimer=clearTimeout}={}){
 let entries=new Map(),visible=new Set(),running=false,disposed=false,timer=null,retryAt=0;
 const cancelTimer=()=>{if(timer!==null){clearTimer(timer);timer=null;}};
 const next=()=>[...visible].map(id=>entries.get(id)).find(e=>e&&e.state==='pending');
 function schedule(){
  if(disposed||running||timer!==null||!next())return;
  const ms=Math.max(0,Number(delay())||0,retryAt-now());
  if(ms>0){timer=setTimer(()=>{timer=null;schedule();},ms);return;}
  void drain();
 }
 async function drain(){
  const e=next();if(!e||disposed||running)return;
  running=true;e.state='running';
  try{
   const image=await render(e.job);
   if(!image)throw Error('NATIVE_MATERIAL_THUMBNAIL_EMPTY');
   if(!disposed&&entries.get(e.job.id)===e){e.image=image;e.state='ready';if(visible.has(e.job.id))onChange(e.job.id);}
  }catch(error){if(!disposed){
   if(isPreviewDeferred(error)){retryAt=now()+500;if(entries.get(e.job.id)===e)e.state='pending';}
   else if(entries.get(e.job.id)===e){e.state='failed';onError(error,e.job.id);if(visible.has(e.job.id))onChange(e.job.id);}
  }}
  finally{running=false;schedule();}
 }
 return {
  update(jobs,visibleIds=[]){
   if(disposed)return;
   const replacement=new Map();for(const job of jobs){const old=entries.get(job.id);replacement.set(job.id,old?.job.key===job.key?old:{job,state:'pending',image:null});}
   entries=replacement;visible=new Set(visibleIds);cancelTimer();schedule();
  },
  suspend(){visible.clear();cancelTimer();},
  image(id){const e=entries.get(id);return e?.state==='ready'?e.image:null;},
  status(id){return entries.get(id)?.state??'missing';},
  retry(){for(const e of entries.values())if(e.state==='failed')e.state='pending';schedule();},
  dispose(){disposed=true;cancelTimer();entries.clear();visible.clear();}
 };
}
