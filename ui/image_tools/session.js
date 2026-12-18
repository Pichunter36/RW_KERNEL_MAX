import {workspaceSceneChannels,workspaceSourceMatchesDescriptor} from '../material_editor/workspace_textures.js';
import {imageEditParameters} from './parameters.js';
export const MAX_IMAGE_OPERATIONS=32;
const copy=v=>JSON.parse(JSON.stringify(v));
export const sameSource=(a,b)=>!!a&&!!b&&a.id===b.id&&a.workspaceSource?.bundleKey===b.workspaceSource?.bundleKey&&a.workspaceSource?.output===b.workspaceSource?.output;
export const isImportedImage=a=>a?.workspaceSource?.output==='image'&&['importColor','importData'].includes(a.workspaceSource.semantic);
export const canEditImage=a=>!!a?.workspaceSource&&workspaceSourceMatchesDescriptor(a.workspaceSource,a.descriptor)&&['geometry_normal','base_color','emission_color','specular_roughness','base_metalness','coat_weight'].some(input=>workspaceSceneChannels(a.workspaceSource,input).length);
export function sourceInterpretation(a,uses=[],compiled=[]){
 const o=a.workspaceSource,rows=[...uses,...compiled.filter(v=>v.output===o.output)],normal=rows.find(b=>b.input==='geometry_normal'&&workspaceSceneChannels(o,b.input).includes(b.channels));
 const first=normal??rows.find(b=>workspaceSceneChannels(o,b.input).includes(b.channels));
 const input=first?.input??(o.semantic==='normalTS'?'geometry_normal':['base_color','emission_color','specular_roughness','base_metalness','coat_weight'].find(k=>workspaceSceneChannels(o,k).length));
 const channels=first?.channels??workspaceSceneChannels(o,input)[0];if(!input||!channels)throw Error('Unsupported source interpretation');return {input,channels};
}
export function canReplaceImage(session,detached=false){return !!session&&!detached&&isImportedImage(session.target);}
export function reopenImageSession(target,info){
 const recipe=info?.editRecipe,parent=info?.editParent;if(!canEditImage(parent)||!recipe||parent.workspaceSource.bundleKey!==recipe.parentKey||parent.workspaceSource.output!==recipe.parentOutput||parent.descriptor.channels!==target.descriptor.channels||parent.descriptor.bitDepth!==target.descriptor.bitDepth||parent.descriptor.colorEncoding!==target.descriptor.colorEncoding||typeof recipe.input!=='string'||typeof recipe.channels!=='string')throw Error('Saved edit parent unavailable or incompatible');
 const operations=recipe.schema==='rw.texture.imageEdit/2'?recipe.operations:recipe.schema==='rw.texture.imageEdit/1'?[recipe.operation]:null;
 if(!Array.isArray(operations)||!operations.length)throw Error('Invalid saved edit stack');const base={...parent,id:target.id,displayName:target.displayName,folderId:target.folderId};const s=createImageSession(base,recipe.input,recipe.channels,{target,operations});const d=s.dimensions();if(d.width!==target.descriptor.width||d.height!==target.descriptor.height)throw Error('Saved edit stack dimensions mismatch');return s;
}
export function operationDimensions(base,operations){
 let {width,height}=base;
 if(operations.length>MAX_IMAGE_OPERATIONS)throw Error('Maximum 32 operations per edit session');
 for(const row of operations){const op=row.operation??row;if(row.enabled===false)continue;
  const p=imageEditParameters(op.kind,op);
  if(p.kind==='crop'){if(p.x+p.width>width||p.y+p.height>height)throw Error('Crop exceeds current image dimensions');width=p.width;height=p.height;}
  if(p.kind==='seamBlend'&&p.radius>Math.floor(Math.min(width,height)/2))throw Error('Edge band exceeds half the smallest dimension');
  if(p.kind==='resize'||p.kind==='canvasSize'){width=p.width;height=p.height;}
  if(p.kind==='rotate90'||(p.kind==='rotate'&&p.degrees!==180))[width,height]=[height,width];
 }
 return {width,height};
}
export function defaultsFor(kind,{width,height}){
 if(kind==='rotateAngle')return {kind,angle:0,method:'filtered'};if(kind==='curves')return {kind,y0:0,y1:.25,y2:.5,y3:.75,y4:1};if(kind==='exposure')return {kind,ev:0};if(kind==='saturation')return {kind,amount:1};if(kind==='morphology')return {kind,radius:1,dilate:true};if(kind==='seamBlend')return {kind,radius:Math.max(1,Math.min(16,Math.floor(Math.min(width,height)/2)))};if(kind==='crop')return {kind,x:0,y:0,width,height};if(kind==='resize')return {kind,width,height,method:'filtered'};if(kind==='rotate')return {kind,degrees:90};if(kind==='canvasSize')return {kind,width,height,anchor:4};if(kind==='offset')return {kind,x:Math.floor(width/2),y:Math.floor(height/2)};if(kind==='brightnessContrast')return {kind,brightness:0,contrast:1};if(kind==='threshold')return {kind,threshold:.5};if(kind==='sharpen')return {kind,amount:1};if(kind==='levels')return {kind,black:0,white:1};if(kind==='gamma')return {kind,gamma:1};if(kind==='normalStrength')return {kind,strength:1};return {kind};
}
export function createImageSession(source,input,channels,{target=source,operations=[]}={}){
 let rows=operations.map(operation=>({enabled:true,operation:imageEditParameters(operation.kind,operation)})),undo=[],redo=[],draft=null;
 operationDimensions(source.descriptor,rows);const reopened=!sameSource(source,target);
 const dimensions=()=>operationDimensions(source.descriptor,rows);
 function commit(next){operationDimensions(source.descriptor,next);undo.push(copy(rows));if(undo.length>64)undo.shift();rows=copy(next);redo=[];draft=null;}
 function candidate(operation){const next=copy(rows);if(draft?.index!=null)next[draft.index]={...next[draft.index],operation};else next.push({enabled:true,operation});operationDimensions(source.descriptor,next);return next;}
 return {source,target,reopened,input,channels,get rows(){return copy(rows);},get draft(){return draft?copy(draft):null;},get dirty(){return reopened||!!draft||rows.length>0;},get canUndo(){return !draft&&undo.length>0;},get canRedo(){return !draft&&redo.length>0;},dimensions,
  inputDimensions(){return operationDimensions(source.descriptor,draft?.index!=null?rows.slice(0,draft.index):rows);},
  begin(kind){if(draft)throw Error('Apply or cancel the current tool first');draft={index:null,operation:defaultsFor(kind,dimensions())};},
  edit(index){if(draft)throw Error('Apply or cancel the current tool first');if(!rows[index])throw Error('Unknown operation');draft={index,operation:copy(rows[index].operation)};},
  set(operation){if(!draft||operation.kind!==draft.operation.kind)throw Error('No matching active tool');draft.operation=copy(operation);},
  switchRotation(kind){if(!draft||!['rotate','rotateAngle'].includes(draft.operation.kind)||!['rotate','rotateAngle'].includes(kind))throw Error('No active rotation');draft.operation=defaultsFor(kind,this.inputDimensions());},
  reset(){if(draft)draft.operation=defaultsFor(draft.operation.kind,this.inputDimensions());},cancel(){draft=null;},
  apply(){if(!draft)return;const op=imageEditParameters(draft.operation.kind,draft.operation);commit(candidate(op));},
  toggle(index){if(draft||!rows[index])return;const next=copy(rows);next[index].enabled=!next[index].enabled;commit(next);},
  remove(index){if(draft||!rows[index])return;const next=copy(rows);next.splice(index,1);commit(next);},
  move(index,delta){if(draft||!rows[index]||!rows[index+delta])return;const next=copy(rows);[next[index],next[index+delta]]=[next[index+delta],next[index]];commit(next);},
  step(direction){if(draft)return false;const from=direction==='undo'?undo:redo,to=direction==='undo'?redo:undo;if(!from.length)return false;to.push(copy(rows));rows=from.pop();return true;},
  operations({includeDraft=false,prefix=false}={}){let next=rows;if(draft&&prefix)next=draft.index!=null?rows.slice(0,draft.index):rows;else if(includeDraft&&draft)next=candidate(imageEditParameters(draft.operation.kind,draft.operation));return next.filter(r=>r.enabled).map(r=>copy(r.operation));}
 };
}
