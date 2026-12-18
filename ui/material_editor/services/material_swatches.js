/** Editor swatch service. Reuses the native preview transport and existing
 * content-keyed cache; separate square canvas, no browser DOM dependency.
 */
import {createMaterialPreviewRenderer} from '../../material_preview_renderer.js';
import {materialThumbnailJob,thumbnailLighting,createMaterialThumbnailCache} from '../../material_thumbnail_cache.js';
export function createMaterialSwatches({invoke,getLighting,getDrafts,getDraftsForMaterial=null,listMaterials,getShape,getVisibleIds,onChange,message}){
 let thumbnailPauseUntil=0,lastLighting='';
 const lightingKey=()=>JSON.stringify(thumbnailLighting(getLighting()??{}));
 const thumbnailCanvas=document.createElement('canvas');thumbnailCanvas.width=128;thumbnailCanvas.height=128;
 // All texture/shape/light data arrives in the immutable thumbnail job.
 const thumbnailRenderer=createMaterialPreviewRenderer(thumbnailCanvas,{invoke,getLighting,fixedSize:{width:128,height:128}});
 const thumbnailCache=createMaterialThumbnailCache({render:job=>thumbnailRenderer.snapshot(job.material,job),
  onChange,onError:error=>message('NATIVE MATERIAL THUMBNAIL · '+String(error),true),
  delay:()=>Math.max(0,thumbnailPauseUntil-Date.now())});
 function refresh(){
  const drafts=getDrafts(),light=getLighting(),shape=getShape();lastLighting=lightingKey();
  const jobs=listMaterials().map(m=>materialThumbnailJob(m,getDraftsForMaterial?getDraftsForMaterial(m,drafts):drafts,light,shape)).filter(j=>!j.textures?.compositionPreview);
  const visible=thumbnailRenderer.available?getVisibleIds():[];
  thumbnailCache.update(jobs,visible);for(const id of visible)onChange(id);
 }
 return {refresh,suspend:()=>thumbnailCache.suspend(),image:id=>thumbnailCache.image(id),pause(){thumbnailPauseUntil=Date.now()+240;},
  lightingChanged:()=>lightingKey()!==lastLighting,retry:()=>thumbnailCache.retry(),
  dispose(){thumbnailCache.dispose();thumbnailRenderer.dispose();}
 };
}
