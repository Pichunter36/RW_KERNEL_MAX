/** Shared Texture Viewer PBR surface; one native renderer, transient or saved source. */
import {createUniversal3DViewer} from './universal_3d_viewer.js';
import {DEFAULT_LIGHTING} from '../../preview_lighting.js';
import {workspaceSceneChannels} from '../workspace_textures.js';
import {el,segments,statusNote} from './property_controls.js';
const MATERIAL={id:'user:generator-preview',color:'#ffffff',metallic:0,roughness:.5,clearcoat:0,emissionStrength:1,emissionColor:'#ffffff'};
const ROLES={base_color:'Base Color',specular_roughness:'Roughness',base_metalness:'Metalness',coat_weight:'Coat',geometry_normal:'Normal',emission_color:'Emission'};
export function previewRoles(source){return source?.output?Object.keys(ROLES).map(slot=>({slot,lanes:workspaceSceneChannels(source,slot)})).filter(r=>r.lanes.length):[];}
export function createTexturePbrPreview(viewer,invoke,getLighting){
 const root=el('div','rw-texture-pbr-surface'),tools=el('div','rw-tv-pbr-tools'),status=statusNote('3D PBR · select a source'),interpretation=el('div','rw-tv-pbr-tools');
 let active=false,source=null,base=null,mapping='single',inFlight=null,renderer;
 const sourceLabel=()=>source?(source.label+(source.slot?' · '+(ROLES[source.slot]??source.slot)+' / '+(source.channels??'').toUpperCase():source.output?'':' · complete PBR set')):'';
 const universal=createUniversal3DViewer({initialShape:'slab',invoke:(command,args)=>{if(command!=='rw08_material_preview_frame'||!source)throw Error('PT_PREVIEW_SCOPE');const current=source;const job=Promise.resolve(current.editDraft?invoke('rw08_image_edit_pbr_frame',{...args,...current.editDraft,slot:current.slot,channels:current.channels}):current.requestJson?invoke('rw08_material_preview_procedural_frame',{...args,requestJson:current.requestJson,...(current.graphRecipeJson?{graphRecipeJson:current.graphRecipeJson}:{})}):invoke('rw08_texture_viewer_pbr_frame',{...args,bundleKey:current.bundleKey,output:current.output??null,slot:current.slot??null,channels:current.channels??null}));inFlight=job;return job.finally(()=>{if(inFlight===job)inFlight=null;});},getLighting:()=>getLighting?.()??DEFAULT_LIGHTING,getMapping:()=>mapping,onSuccess:(frame,timing)=>{status.textContent='3D PBR · '+sourceLabel()+(frame.sourceRepresentation?' · '+frame.sourceRepresentation:frame.textureProfile?' · '+frame.textureProfile:'');if(frame.performance)status.title=`Prepared ${frame.performance.preparedHit===true?'HIT':frame.performance.preparedHit===false?'MISS':'—'} · prepare ${frame.performance.prepareMs?.toFixed(1)??'—'} ms · native ${frame.performance.drawReadbackMs.toFixed(1)} ms · encode ${frame.performance.encodeMs.toFixed(1)} ms · end-to-end ${timing.totalMs.toFixed(1)} ms`;else status.title=''; },onError:e=>{renderer?.clearFrame();status.textContent='3D PBR · '+e;}});
 renderer=universal.renderer;root.append(universal.surface,status);tools.append(universal.shapes,interpretation);viewer.attachPbr(root,tools);
 const mappingTools=el('div','rw-tv-pbr-tools');
 const updateMapping=()=>{mappingTools.replaceChildren(segments(['SINGLE TILE','METRIC REPEAT'],mapping==='single'?'SINGLE TILE':'METRIC REPEAT',v=>{mapping=v==='SINGLE TILE'?'single':'repeat';updateMapping();renderer.mappingChanged();}));};
 updateMapping();tools.insertBefore(mappingTools,interpretation);
 function refresh(){renderer.setVisible(false);renderer.clearFrame();status.textContent=source?'3D PBR · preparing '+sourceLabel():'3D PBR · select a source';interpretation.replaceChildren();if(!source)return;
  const roles=base.editDraft?[{slot:base.slot,lanes:[base.channels]}]:previewRoles(base);
  if(base.output&&!roles.length){status.textContent='3D PBR · this output has no supported material semantic';return;}
  if(roles.length>1)interpretation.append(segments(roles.map(r=>ROLES[r.slot]),ROLES[source.slot],v=>{const role=roles.find(r=>ROLES[r.slot]===v);source={...source,slot:role.slot,channels:role.lanes[0]};refresh();}));
  const lanes=roles.find(r=>r.slot===source.slot)?.lanes??[];
  if(lanes.length>1)interpretation.append(segments(lanes.map(s=>s.toUpperCase()),source.channels.toUpperCase(),v=>{source={...source,channels:v.toLowerCase()};refresh();}));
  if(active){renderer.setVisible(true);renderer.setMaterial(MATERIAL);}
 }
 function setSource(value){if(JSON.stringify(base)===JSON.stringify(value))return;base=value;source=value?{...value}:null;if(source?.output){const roles=base.editDraft?[{slot:base.slot,lanes:[base.channels]}]:previewRoles(base),preferred=roles.find(r=>r.slot===base.slot)??roles.find(r=>r.slot==='base_color')??roles.find(r=>r.slot==='specular_roughness')??roles[0];if(preferred){source.slot=preferred.slot;source.channels=preferred.lanes.includes(base.channels)?base.channels:preferred.lanes[0];}}refresh();}
 return {invalidateSource(){setSource(null);},lightingChanged(){if(active&&source)renderer.mappingChanged();},async idle(){if(inFlight)await inFlight.catch(()=>{});},show(value){if(active===value)return;active=value;viewer.setPreviewMode(value);if(!value){renderer.setVisible(false);setSource(null);}else refresh();},update(json){if(active)setSource({requestJson:json,label:'unsaved generator'});},setSource,dispose(){universal.dispose();root.remove();tools.remove();}};
}
