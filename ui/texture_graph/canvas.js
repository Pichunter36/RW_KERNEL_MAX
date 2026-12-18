import {pcsDraft,pcsControl,pcsMissingSpatial,pcsWireCompatible,pcsWireDestination} from './pcs_editor.js';
import {wireKey,upstreamSet} from '../graph_ui/layout.js';
/** Generator-specific projection into the common graph canvas. */
import {createGraphCanvas as createSharedCanvas,portModeToggleSpec} from '../graph_ui/canvas.js';
import {smartRecipe,implicitUV,effectiveLocal,isField,compatibleTypes} from '../artist_semantics.js';
import {nodeSignature,optionalFieldPort} from './composite_interface.js';
import {artistOperatorLabel,labelOf,canConnect,canConnectType,outputPortType,isAutoOutput,semanticOptions} from './model.js';
import {outputLabel,outputDefinition} from './outputs.js';
import {PROPERTY_ICONS,linearRGBHex} from '../material_editor/components/property_controls.js';
import {displayValue,quantityUnit} from './pcs_property_presentation.js';
import {operatorIcon} from './operator_presentation.js';
import {indexGraph,validRoute,compatibleTargets} from './graph_layout.js';
export {portModeToggleSpec};
export function uniformNodePreview(d,n){
 const p=d.pcsEditorView?.outputs.find(p=>p.nodeId===n.id&&p.portId==='out');
 if(!p)return undefined;
 const value=p.effective,unit=quantityUnit(p.quantity),text=displayValue(value)+(unit?' '+unit:'');
 if(p.type==='U.color3'&&Array.isArray(value)&&value.length===3&&value.every(Number.isFinite))return {text,swatch:linearRGBHex(value)};
 return {text};
}
export function generatorCanvasAdapter(registry){
 const spatialCompatible=(a,b)=>isField(a)&&isField(b)&&compatibleTypes(registry().policy,a,b);
 const targets=(d,source,index)=>{
  if(!pcsDraft(d))return compatibleTargets(index,source,t=>!!semanticOptions[t],(a,b)=>canConnectType(d,registry(),a,b));
  const src=index.nodes.get(source.node)?.outs.find(p=>p.id===source.port),allowed=new Set();if(!src)return allowed;
  const upstream=upstreamSet(index,source.node);
  for(const [id,n] of index.nodes){if(upstream.has(id))continue;for(const p of n.ins){const dst=pcsWireDestination(d,{node:id,port:p.id},n.sig);if(pcsWireCompatible(src,dst,spatialCompatible))allowed.add(wireKey(id,p.id));}}
  return allowed;
 };
 return {
 glyph:id=>PROPERTY_ICONS[id]??PROPERTY_ICONS.graph,
 label:'Generator Graph canvas. Drag ports to connect, wheel zoom, right or middle drag to pan.',
 index:d=>indexGraph(d,n=>{
  if(!pcsDraft(d))return nodeSignature(d,registry(),n);
  const sig=nodeSignature(d,registry(),n),inputs=d.pcsEditorView.controls.filter(p=>p.nodeId===n.id).map(p=>({...p,id:p.portId})),outputs=d.pcsEditorView.outputs.filter(p=>p.nodeId===n.id).map(p=>({...p,id:p.portId}));
  return sig?{...sig,inputs:sig.inputs.map(p=>{const c=pcsControl(d,n.id,p.id);return c?{...p,...c}:p;})}:{id:n.op,name:labelOf(n.op),inputs,outputs};
 },o=>outputPortType(d,o)),
 position:(d,id)=>d.recipe.presentation.nodePositions[id]??d.outputPositions[id],validRoute,
 presentation(n,d,sig){const isOutput=!n.op;if(pcsDraft(d))return {isOutput,missing:isOutput?!n.source:pcsMissingSpatial(d).some(p=>p.nodeId===n.id),label:isOutput?'Output · '+outputLabel(n.semantic):d.recipe.presentation.nodeLabels?.[n.id]??sig?.name??labelOf(n.op),icon:isOutput?'external':operatorIcon(n.op),valuePreview:isOutput?undefined:uniformNodePreview(d,n)};return {isOutput,missing:isOutput?!n.source:!sig||sig.inputs.some(p=>!n.inputs[p.id]&&!Object.hasOwn(p,'default')&&!optionalFieldPort(n,p)&&!(smartRecipe(d)&&(implicitUV(sig,p.id)||effectiveLocal(sig,p.id)!==undefined))),label:isOutput?'Output · '+(isAutoOutput(d,n)?'Auto':outputLabel(n.semantic)):d.recipe.presentation.nodeLabels?.[n.id]??sig?.name??(sig?artistOperatorLabel(sig):labelOf(n.op)),icon:isOutput?'external':operatorIcon(n.op)};},
 targets,
 sources:(d,to,index)=>{
  const item=index.nodes.get(to.node),p=item?.ins.find(p=>p.id===to.port),allowed=new Set();if(!p)return allowed;
  const dst=pcsDraft(d)?pcsWireDestination(d,to,item.sig):p,downstream=upstreamSet({parents:index.children},to.node);
  for(const [id,n] of index.nodes){if(downstream.has(id))continue;for(const src of n.outs){const ok=pcsDraft(d)?pcsWireCompatible(src,dst,spatialCompatible):p.type==='any'?!!semanticOptions[src.type]:canConnectType(d,registry(),src.type,p.type);if(ok)allowed.add(wireKey(id,src.id));}}
  return allowed;
 },
 canConnect:(d,source,target,port)=>pcsDraft(d)?targets(d,source,indexGraph(d,n=>nodeSignature(d,registry(),n),o=>outputPortType(d,o))).has(wireKey(target,port)):canConnect(d,registry(),source,target,port)
};}
export function createGraphCanvas(host,options){return createSharedCanvas(host,{...options,reverseLinks:true,adapter:options.adapter??generatorCanvasAdapter(options.registry)});}
