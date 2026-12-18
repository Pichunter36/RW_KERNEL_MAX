import {editMaterialDefinition,normalizePreviewMaterial} from "../../preview_materials.js";
/** Foreground Material Preview view. Owns shape, transient presentation and
 * native renderer lifecycle. No material commit, history or Host authority.
 */
import {isTextureDraft,projectTextureDraft} from '../../material_texture_live.js';
import {createUniversal3DViewer} from './universal_3d_viewer.js';
import {nativeForegroundMaterialInput,nativeBaseColorInput} from '../../renderer/native_base_color_input.js';
import {materialThumbnailJob} from '../../material_thumbnail_cache.js';

export function createMaterialPreview(section,{invoke,getLighting,getDrafts,getContextRevision=()=>null,onInteraction,onShapeChange,message}){
 section.innerHTML='<header><strong>REALTIME PREVIEW</strong><span>NATIVE GPU · STUDIO IBL</span></header>';
 const error=document.createElement('div');error.className='rw-material-preview-error hidden';error.setAttribute('role','alert');
 let lastPreviewKey='',lastContextRevision=null,transientTextures=null,transientGenerator=null,transientSurface=null,published=null;
 const label=section.querySelector('header span');
 const getTextures=m=>published?.id===m.id?nativeBaseColorInput(getDrafts(),{assignments:{preview:m.id}}):nativeForegroundMaterialInput(transientGenerator?.id===m.id?{...getDrafts(),generatorSources:transientGenerator.sources}:transientTextures?.id===m.id?{...getDrafts(),...transientTextures.drafts,...(getDrafts()?.generatorSources?{generatorSources:getDrafts().generatorSources}:{})}:getDrafts(),m,transientSurface?.id===m.id?transientSurface:null);
 const viewer=createUniversal3DViewer({initialShape:'sphere',onShapeChange,invoke,getLighting,getTextures,getPublished:m=>published?.id===m.id?published.value:null,onInteraction,
  onSuccess:(frame,timing)=>{const p=frame.performance;label.title=p?`Prepared ${p.preparedHit===true?'HIT':p.preparedHit===false?'MISS':'—'} · prepare ${p.prepareMs?.toFixed(1)??'—'} ms · native ${p.drawReadbackMs.toFixed(1)} ms · encode ${p.encodeMs.toFixed(1)} ms · end-to-end ${timing.totalMs.toFixed(1)} ms`: '';error.classList.add('hidden');error.textContent='';const r=frame.compiledTexture;viewer.shapes.classList.toggle('hidden',frame.sourceRepresentation==='GAS_ASSIGNED_GEOMETRY');label.textContent=frame.sourceRepresentation==='GAS_ASSIGNED_GEOMETRY'?'NATIVE GPU · ASSIGNED GEOMETRY · GAS':frame.sourceRepresentation==='RAW107_OPTICAL'?'NATIVE DXR · RAW107 OPTICAL · 16 SPP':r?`PREVIEW ONLY · ${r.profile} · CAS ${r.cacheStatus} · ${r.mipCount} MIPS`:'NATIVE GPU · STUDIO IBL'+(frame.textureProfile?' · '+frame.textureProfile:'');},
  onError:why=>{viewer.shapes.classList.remove('hidden');renderer.clearFrame();error.classList.remove('hidden');error.textContent=String(why).includes('MAT_PREVIEW_REQUIRES_ASSIGNED_SCENE_GEOMETRY')?'PREVIEW REQUIRES ASSIGNED GEOMETRY · Assign this material to visible geometry with the required attributes.':'PREVIEW UNAVAILABLE · '+why;}});
 const {renderer}=viewer;viewer.surface.append(error);section.querySelector('header').append(viewer.shapes);section.append(viewer.surface);
 function sync(m){transientTextures=null;transientGenerator=null;transientSurface=null;if(!m)return;if(published&&published.id!==m.id){published=null;lastPreviewKey='';renderer.clearFrame();label.textContent='NATIVE GPU · STUDIO IBL';}
  const drafts=getDrafts();
  // An exact Module can hide GeometryAttribute demand from JS. Conservatively
  // invalidate graph previews on authority changes, never infer GAS from node names.
  const job=materialThumbnailJob(m,drafts,getLighting(),viewer.getShape());
  const contextRevision=job.textures?.compositionPreview?getContextRevision():null;
  const key=JSON.stringify([m.id,job.key,contextRevision]);
  if(lastPreviewKey===key)return;
  if(contextRevision!==lastContextRevision)renderer.clearFrame();
  lastContextRevision=contextRevision;lastPreviewKey=key;renderer.setMaterial(m);
 }
 return {sync,clear(){lastPreviewKey='';lastContextRevision=null;renderer.setVisible(false);renderer.clearFrame();error.classList.add('hidden');},previewGenerator(m,sources){if(!m)return;transientTextures=null;transientSurface=null;transientGenerator={id:m.id,sources};lastPreviewKey='';onInteraction();renderer.setMaterial(m,{interactive:true});},cancelGeneratorDraft(m){if(!transientGenerator)return;transientGenerator=null;lastPreviewKey='';sync(m);},setPublished(m,value){
  if(!m)return false;
  if(value&&(m.opticalProfile||nativeBaseColorInput(getDrafts(),{assignments:{preview:m.id}}))){message('TEXTURE PREVIEW · choose a material without assigned maps',true);return false;}
  if(!value&&!published)return true;
  published=value?{id:m.id,value}:null;lastPreviewKey='';renderer.clearFrame();error.classList.add('hidden');label.textContent=value?'PREVIEW ONLY · LOADING':'NATIVE GPU · STUDIO IBL';onInteraction();renderer.setMaterial(m);return true;
 },getShape:viewer.getShape,setVisible:value=>renderer.setVisible(value),invalidate(){lastPreviewKey='';},render:()=>renderer.render(),
  draft(m,changes){onInteraction();
   if(isTextureDraft(changes)){transientSurface=null;try{transientTextures={id:m.id,drafts:projectTextureDraft(getDrafts(),m.id,changes)};}catch(e){message(String(e),true);return false;}renderer.setMaterial(m,{interactive:true});}
   else{transientTextures=null;transientSurface={id:m.id,changes};renderer.setMaterial(normalizePreviewMaterial(editMaterialDefinition(m,changes)),{interactive:true});}return true;
  },
  optimistic(m,changes){transientSurface={id:m.id,changes};renderer.setMaterial(normalizePreviewMaterial(editMaterialDefinition(m,changes)));lastPreviewKey='';},
  dispose(){viewer.dispose();}
 };
}
