import {canonicalCarrier,emptySurface,surfacePropertyAvailability,surfacePropertyOff} from '../../material_definition.js';
import {PROPERTY_ICONS} from '../components/property_controls.js';
import {materialConnection} from '../../artist_semantics.js';
/** Artist graph adapter. Canvas geometry is shared with Construction; no recipe
 * document, synthetic authoring operators, shader evaluation or project authority here.
 * Disposable preview graphs may use explicit ordinary operators. */
import {materialModuleInterface,materialPorts,rawPort,parseRawPort,generatorProjectionPorts,fieldKindForOutput,operationPorts,createOperation,materialAuthoring,emptyComposition,materialPcsOperatorPorts,materialControlPorts,materialControlAuthoring,materialControlMetadata,materialPcsQuantity,normalizeComposition,generatorControlSlots,isMaterialPcs} from '../../material_composition.js';
import {materialNode,MATERIAL_NODE_REGISTRY} from './material_node_registry.js';
import {MAP_INPUTS} from '../property_registry.js';
import {workspaceSceneChannels,generatorSceneChannels} from '../workspace_textures.js';
import {wireKey} from '../../graph_ui/layout.js';
import {graphUsages,suggestGeneratorLinks} from './scene_material_graph.js';
import {emptyGeneratorSources} from '../../scene_generator_sources.js';
export const inputLabel=id=>({base_color:'Base Color',base_metalness:'Metalness',specular_roughness:'Roughness',coat_weight:'Coat',geometry_normal:'Normal',emission_color:'Emission Color'})[id]??id;
export const MATERIAL_PORT_ORDER=['base_color','base_metalness','specular_roughness','coat_weight','geometry_normal','emission_color'];
const SEMANTIC_INPUT={baseColor:'base_color',color:'base_color',colorAlpha:'base_color',metalness:'base_metalness',roughness:'specular_roughness',coat:'coat_weight',normalTS:'geometry_normal',emissionColor:'emission_color'};
const rank=id=>{const i=MATERIAL_PORT_ORDER.indexOf(id);return i<0?MATERIAL_PORT_ORDER.length:i;};
const outputLabel=o=>({baseColor:'Base Color',color:'Color',colorAlpha:'Color + Alpha',normalTS:'Normal',roughness:'Roughness',metalness:'Metalness',coat:'Coat',emissionColor:'Emission Color',data:'Data',packedData:'Packed Data'})[o.semantic]??o.id;
// Request and readback use the same exact context, including authored PCS.
export const generatorInterfaceKey=(instance,project=null)=>JSON.stringify([instance,project]);
export function generatorInterface(receipt,instance){const a=receipt?.definition,b=instance.definition,o=receipt?.interface?.outputs;
 if(receipt?.schema!=='rw.uss.interface/1'||a?.id!==b.id||a?.kind!==b.kind||a?.revision!==b.revision||receipt.interface?.recipeId!==b.id||!Array.isArray(o)||o.length>16||new Set(o.map(p=>p.id)).size!==o.length||o.some(p=>typeof p.id!=='string'||typeof p.semantic!=='string'||typeof p.encoding!=='string'))throw Error('Surface interface unavailable');return o;
}
export function graphChannels(node,port,input){if(!node?.editable)return [];
 if(node.type==='texture')return port==='image'&&node.asset?.workspaceSource?workspaceSceneChannels(node.asset.workspaceSource,input):[];
 if(node.type==='generator'){const o=node.outputs?.find(p=>p.id===port);return o?generatorSceneChannels(o,input):[];}return [];
}
// One visible port per actual Generator output. Raw typed references are an
// internal endpoint encoding, not a second output for the artist.
function displaySourcePort(node,port){
 if(node?.type!=='generator')return port;
 const raw=parseRawPort(port);if(!raw||raw.projection)return port;
 const o=node.outputs?.find(o=>o.id===raw.id);
 return o&&fieldKindForOutput(o)===raw.type&&raw.id!=='bundle'?raw.id:port;
}
// Shared presentation-side dispatch for hover and the committed intent. The
// existing Host independently validates source identity, mapping and execution.
export function graphConnectionIntent(from,sourcePort,to,inputPort,fromType,toType){
 if(!from||!to||from.key===to.key||!to.editable||!fromType||fromType==='unavailable'||!toType)return null;
 if(from.type==='generator'&&sourcePort==='bundle'&&fromType==='B.material')return toType==='B.material'?{kind:'composition',output:'bundle',conversion:null}:null;
 if(from.type==='generator'||from.type==='texture'){
  // Use the current direct physical-slot route when it actually supports the
  // output. Preserve exact channels and existing normal/packed-map semantics.
  const channels=to.type==='material'&&!to.opticalKind&&!inputPort.startsWith('property:')?graphChannels(from,sourcePort,inputPort):[];
  if(channels.length)return {kind:'binding',output:sourcePort,channels};
  if(from.type!=='generator')return null;
  const endpoint=parseRawPort(sourcePort);
  const o=from.outputs?.find(o=>o.id===(endpoint?.id??sourcePort));
  if(endpoint?.projection){const p=generatorProjectionPorts(o).find(p=>p.id===sourcePort);if(!p||fromType!==p.type)return null;const conversion=materialConnection(p.type,toType,'generator');return conversion===undefined?null:{kind:'composition',output:sourcePort,conversion};}
  const kind=fieldKindForOutput(o);
  if(!kind||fromType!==kind)return null;
  const conversion=materialConnection(kind,toType,'generator');
  return conversion===undefined?null:{kind:'composition',output:rawPort(o.id,kind),conversion};
 }
 if(!['operator','material','module'].includes(from.type))return null;
 const conversion=materialConnection(fromType,toType,from.type);
 return conversion===undefined?null:{kind:'composition',output:sourcePort,conversion};
}
export function graphView(graph,full,{assets,interfaces,positions,presentation=null,interfaceParameters=new Map(),surfaceReceipts=new Map(),swatches=()=>null,sourceThumb=()=>null}){
 const nodes=graph.nodes.map(n=>({...n,...(n.type==='operator'?{name:materialNode(n.operation.operator)?.name??n.operation.operator}:n.type==='control'?{name:n.op==='control.alias@1'?'Parameter Alias':materialNode(n.op)?.name??n.op}:{}),portMode:presentation?.portModes?.find(r=>r.key===n.key)??{input:'bundle',output:'bundle'},surfaceReceipt:n.type==='material'?surfaceReceipts.get(n.id):undefined,asset:n.type==='texture'?assets.find(a=>a.id===n.id):undefined,outputs:n.type==='generator'?interfaces.get(n.id)??[]:[],parameters:n.type==='generator'?interfaceParameters.get(n.id)??[]:[],count:n.type==='material'?new Set(n.uses).size:graphUsages(full,n.key).length,thumb:n.type==='material'?swatches(n.id):sourceThumb(n)}));
 const byKey=new Map(nodes.map(n=>[n.key,n]));
 // Routes are projected for drawing only. The original stored endpoints are
 // retained in edges and used by disconnect / setRoute commands.
 const graphRoutes=(presentation?.routes??[]).map(r=>({...r,sourcePort:displaySourcePort(byKey.get(r.source),r.sourcePort)}));
 return {nodes,edges:graph.edges,positions,graphRoutes,graphAnnotations:presentation?.annotations??[]};
}
// Exact native graph receipt supplies Bundle membership; a Bundle wire alone
// must not expose every property. Never remove an accepted endpoint or mutate
// the authoring graph merely because its socket is dormant or masked.
const standardSplitPorts=new Set(['base_color','base_metalness','specular_roughness','geometry_normal']);
export function materialSocketState(row,port,edges,dir){
 const surface=row.surface,receipt=row.surfaceReceipt,connected=edges.some(e=>dir==='in'?e.to===row.key&&e.input===port:e.from===row.key&&e.output===port);
 if(port==='bundle'||!surface)return {active:true,masked:false,connected};
 const semantic=port.startsWith('property:')?port.slice(9):port;
 const direct=edges.some(e=>e.to===row.key&&e.input===port);
 const graph=receipt?.graphSources??{},aux=receipt?.auxiliaryExecution??[];
 if(port==='geometry_normal')return {active:true,masked:false,connected}; // NormalTS, not world direction
 if(port==='emission_color'){
  const mode=surface.groupModes?.Emission??'AUTO',linked=direct||aux.some(a=>a.semantic==='rw.internal.legacyEmissionRadiance/1'&&['DIRECT','BUNDLE'].includes(a.provenance));
  return {active:mode!=='OFF'&&(mode==='ON'||linked),masked:mode==='OFF',connected,explicitOn:mode==='ON'};
 }
 const linked=direct||Object.hasOwn(graph,semantic),state=surfacePropertyAvailability(surface,semantic,linked);
 return {active:standardSplitPorts.has(port)||state.active,masked:surfacePropertyOff(surface,semantic),connected,explicitOn:surface.groupModes?.['property:'+semantic]==='ON'||semantic==='coat_weight'&&surface.groupModes?.Coat==='ON'};
}
export function graphIndex(d){const nodes=new Map(),edges=new Map(),incident=new Map(),parents=new Map(),children=new Map();
 for(const row of d.nodes){if(row.type==='operator'||row.type==='control'||row.type==='module'){const {inputs:ins,outputs:outs}=row.type==='module'?{...row.interface,outputs:[...row.interface.outputs,...(row.interface.uniformOutputs??[]).map(p=>({...p,pcsType:p.type}))],inputs:[...row.interface.inputs,...(row.interface.parameters??[]).map(p=>({id:'parameter:'+p.id,label:row.interface.parameterLabels?.[p.id]??p.id,type:p.type,pcsType:p.type,quantity:p.quantity}))]}:row.type==='control'?materialControlPorts(row):materialPcsOperatorPorts(row.operation,row.pcsSlots),id=row.key;nodes.set(id,{node:{...row,id},ins,outs,inRows:new Map(ins.map((p,i)=>[p.id,i])),outRows:new Map(outs.map((p,i)=>[p.id,i]))});incident.set(id,new Set());parents.set(id,new Set());children.set(id,new Set());continue;}const modes=row.portMode??{input:'bundle',output:'bundle'},material=row.type==='material'?materialPorts(row.editable):null;if(material&&row.opticalKind){material.inputs=material.inputs.filter(p=>['base_color','base_metalness','specular_roughness',...(row.canonicalSurface?['bundle']:[])].includes(p.id)||row.canonicalSurface&&p.id.startsWith('property:'));material.outputs=row.canonicalSurface?material.outputs.filter(p=>p.id==='bundle'):[];}const visible=(p,dir)=>{const s=materialSocketState(row,p.id,d.edges,dir);return s.connected||(!s.masked&&s.active&&(s.explicitOn||((dir==='in'?modes.input:modes.output)==='bundle'?p.id==='bundle':p.id!=='bundle')));};const mark=(p,dir)=>({...p,...(materialSocketState(row,p.id,d.edges,dir).masked?{masked:true}:{})});const ins=material?material.inputs.filter(p=>row.opticalKind&&!p.id.startsWith('property:')||visible(p,'in')).map(p=>mark(p,'in')):row.type==='generator'?(row.parameters??[]).map(p=>({id:'parameter:'+p.id,label:p.label??p.id,type:p.type,pcsType:p.type,quantity:p.quantity})):[];
 for(const e of d.edges.filter(e=>e.pcs&&e.to===row.key))if(!ins.some(p=>p.id===e.input))ins.push({id:e.input,label:e.input.slice(10),type:'unavailable'});
 const outs=material?material.outputs.filter(p=>visible(p,'out')).map(p=>mark(p,'out')):row.type==='texture'?[{id:'image',label:'Image',type:'image'}]:row.type==='generator'?[{id:'bundle',label:'Bundle',type:'B.material'},...row.outputs.filter(o=>fieldKindForOutput(o)||MAP_INPUTS.some(p=>graphChannels(row,o.id,p.id).length)).map(o=>({id:o.id==='bundle'&&fieldKindForOutput(o)?rawPort(o.id,fieldKindForOutput(o)):o.id,label:row.outputs.filter(x=>outputLabel(x)===outputLabel(o)).length>1?outputLabel(o)+' · '+o.id:outputLabel(o),type:fieldKindForOutput(o)??o.semantic,semantic:o.semantic})),...row.outputs.flatMap(o=>generatorProjectionPorts(o).map(p=>({...p,label:outputLabel(o)+' · '+o.id+' / '+(p.component==='a'?'Alpha':p.component.toUpperCase())})))]:[];
 // Existing accepted wires remain visible while the exact interface is loading/unavailable.
 for(const e of d.edges.filter(e=>e.from===row.key)){const port=displaySourcePort(row,e.output);if(!outs.some(o=>o.id===port)){const raw=parseRawPort(port);outs.push({id:port,label:raw?.projection?raw.id+' / '+raw.projection.toUpperCase():raw?.id??port,type:'unavailable'});}}
 // Stable semantic order, including accepted ports while their interface is loading.
 const targetRank=p=>{if(p.id==='bundle')return -1;const semantic=p.semantic??p.type,linked=d.edges.filter(e=>e.from===row.key&&displaySourcePort(row,e.output)===p.id),mapped=SEMANTIC_INPUT[semantic];if(linked.length&&(!mapped||['color','colorAlpha'].includes(semantic)))return Math.min(...linked.map(e=>rank(e.input)));return mapped?rank(mapped):MATERIAL_PORT_ORDER.length;};
 if(!material)outs.sort((a,b)=>targetRank(a)-targetRank(b)||a.id.localeCompare(b.id));
 const id=row.key;nodes.set(id,{node:{...row,id},ins,outs,inRows:new Map(ins.map((p,i)=>[p.id,i])),outRows:new Map(outs.map((p,i)=>[p.id,i]))});incident.set(id,new Set());parents.set(id,new Set());children.set(id,new Set());}
 for(const e of d.edges){if(!nodes.has(e.from)||!nodes.has(e.to))continue;const key=wireKey(e.to,e.input);edges.set(key,{key,source:{node:e.from,port:displaySourcePort(nodes.get(e.from).node,e.output),...(e.conversion?{conversion:e.conversion}:{})},target:e.to,port:e.input});incident.get(e.from).add(key);incident.get(e.to).add(key);parents.get(e.to).add(e.from);children.get(e.from).add(e.to);}
 return {nodes,edges,incident,parents,children};
}
// Use the same intent for highlighting and both directions of port-origin search.
// This is an interface offer, not execution admission. Host checks the whole candidate.
function wouldCycle(idx,from,to){const visited=new Set(),pending=[to];while(pending.length){const id=pending.pop();if(id===from)return true;if(visited.has(id))continue;visited.add(id);for(const n of idx.children.get(id)??[])pending.push(n);}return false;}
function linkIntent(a,source,b,target){
 if(!a||!b?.editable||!source||!target||source.masked||target.masked)return null;
 if(source.pcsType&&source.pcsType===target.pcsType&&source.quantity===target.quantity)return {kind:'pcs',output:source.id,conversion:null};
 if(a.type==='control'||b.type==='control'||source.type.startsWith('U.')||target.type.startsWith('U.')||target.sourceActive)return null;
 return graphConnectionIntent(a,source.id,b,target.id,source.type,target.type);
}
export function materialGraphLinkIntent(d,source,target,port,idx=graphIndex(d)){
 const a=idx.nodes.get(source.node),b=idx.nodes.get(target);
 if(!a||!b||wouldCycle(idx,source.node,target))return null;
 return linkIntent(a.node,a.outs.find(p=>p.id===source.port),b.node,b.ins.find(p=>p.id===port));
}
export function materialWireOffers(d,origin,query=''){
 const idx=graphIndex(d),existing=idx.nodes.get(origin?.node),reverse=origin?.direction==='in';
 if(!existing||reverse&&!existing.node.editable)return [];
 const endpoint=(reverse?existing.ins:existing.outs).find(p=>p.id===origin.port);
 if(!endpoint||endpoint.type==='unavailable')return [];
 const terms=query.trim().toLowerCase().split(/\s+/).filter(Boolean),offers=[];
 for(const row of MATERIAL_NODE_REGISTRY){
  if(row.availability!=='active'||!['compositionInsert','controlInsert'].includes(row.action))continue;
  const control=row.action==='controlInsert',base=control?{operator:row.id}:createOperation(row.id),descriptor=materialAuthoring(row.id);
  const variants=row.id==='value.parameter@1'?Object.entries(descriptor.parameters.default.variants).map(([type,v])=>({operation:{...base,default:{type,value:structuredClone(v.default)}},variant:v.label})):row.id==='mapping.sample@1'?descriptor.parameters.fieldType.values.map(fieldType=>({operation:{...base,fieldType},variant:fieldType})): [{operation:base,variant:''}];
  for(const {operation,variant} of variants){
   const ports=control?materialControlPorts(row.id):materialPcsOperatorPorts(operation,Object.entries(materialControlMetadata(operation)).filter(([,m])=>materialPcsQuantity(m)).map(([portId])=>({target:{portId}}))),virtual={type:control?'control':'operator',key:'@offer',editable:true,operation};
   for(const port of reverse?ports.outputs:ports.inputs){
    const intent=reverse?linkIntent(virtual,port,existing.node,endpoint):linkIntent(existing.node,endpoint,virtual,port);
    if(!['composition','pcs'].includes(intent?.kind))continue;
    if(!terms.every(t=>[row.name,row.id,row.category,row.description,...row.aliases,variant,port.label,port.type].join(' ').toLowerCase().includes(t)))continue;
    offers.push({row,operation,variant,port,kind:intent.kind,conversion:intent.conversion??null,origin:{node:origin.node,port:reverse?origin.port:intent.output},direction:reverse?'in':'out'});
   }
  }
 }
 return offers;
}
export const materialCanvasAdapter={glyph:id=>PROPERTY_ICONS[id]??PROPERTY_ICONS.graph,label:'Material Graph. Drag output or input to connect; middle drag to pan; wheel to zoom.',index:graphIndex,position:(d,id)=>d.positions.get(id),presentation:n=>n.type==='module'?{label:n.name,icon:'graph',detail:'MODULE · '+n.call.revision.slice(0,8)}:n.type==='operator'||n.type==='control'?{label:n.name,icon:n.op??n.operation.operator,detail:null}:({label:n.name,icon:{material:'slot',generator:'procedural',texture:'view2d'}[n.type],detail:n.type==='material'?(n.opticalKind?'RW_PBR · '+n.opticalKind+' · Uniform':n.editable?'':'SYSTEM · Read-only'):(n.count+' consumers'),...(n.type==='material'&&!n.opticalKind?{portMode:n.portMode,editable:n.editable}:{})}),targets(d,source,idx=graphIndex(d)){const targets=new Set();for(const [key,m] of idx.nodes)for(const p of m.ins)if(materialGraphLinkIntent(d,source,key,p.id,idx))targets.add(wireKey(key,p.id));return targets;},sources(d,target,idx=graphIndex(d)){const sources=new Set();for(const [key,m] of idx.nodes)for(const p of m.outs)if(materialGraphLinkIntent(d,{node:key,port:p.id},target.node,target.port,idx))sources.add(wireKey(key,p.id));return sources;},canConnect(d,source,target,port){return !!materialGraphLinkIntent(d,source,target,port);}};
export function ensureGraphPositions(nodes,positions){const next=new Map(positions);let y=0,z=0;for(const n of nodes){if(!next.has(n.key)){let x=n.type==='material'?350:20;let cursor=n.type==='material'?z:y;while([...next.values()].some(p=>Math.abs(p[0]-x)<165&&Math.abs(p[1]-cursor)<260))cursor+=280;next.set(n.key,[x,cursor]);if(n.type==='material')z=cursor+280;else y=cursor+280;}}return next;}

/** Standalone surface preview is a disposable one-owner projection. It is never
 * added to Scene Appearance, authoring history or the material browser. */
export const generatorPreviewId=id=>'user:mg-preview-'+id.slice(3);
// Disposable preview snapshots use the ordinary native composition reader. They
// are never sent to the scene commit/history path. Keep the whole exact PCS
// dependency context when a generator is driven by another control or parameter.
function previewProject(project,material){
 if(!isMaterialPcs(project?.materialComposition)||!Array.isArray(project.userMaterials)||project.userMaterials.length>=128||project.userMaterials.some(m=>m.id===material.id))return null;
 const next=structuredClone(project);next.userMaterials.push(material);next.assignments=[];delete next.graphPresentation;delete next.materialCatalog;return next;
}
function compositionPreviewDrafts(project){return {...project.textureDrafts,assets:project.textureDrafts?.assets??[],bindings:project.textureDrafts?.bindings??[],generatorSources:project.generatorSources,materialComposition:project.materialComposition,compositionProject:project};}
export function generatorPreviewProjection(instance,outputs,project=null){
 if(!instance||!outputs?.length)return null;
 const id=generatorPreviewId(instance.id),material=canonicalCarrier({id,name:instance.name,category:'Preview',surface:emptySurface()});
 let next;
 if(project){next=previewProject(project,material);if(!next)return null;const source=next.generatorSources?.instances?.find(i=>i.id===instance.id);if(!source||JSON.stringify(source)!==JSON.stringify(instance))return null;}
 else{next={userMaterials:[material],assignments:[],generatorSources:{...emptyGeneratorSources(),instances:[structuredClone(instance)]},textureDrafts:{assets:[],bindings:[]},materialComposition:emptyComposition()};}
 next.materialComposition.edges.push({from:{node:'generator/'+instance.id,port:'bundle'},to:{node:'material/'+id,port:'bundle'}});
 normalizeComposition(next.materialComposition,next);
 return {material,drafts:compositionPreviewDrafts(next)};
}
// Bundle is a physical material result, not a scalar/field visualization. Only
// actual declared Bundle outputs are offered; partial or incomplete bundles
// remain subject to the same native six-slot execution admission as assignment.
export function materialBundlePreviewProjection(project,nodeId,port){
 const op=project?.materialComposition?.nodes?.find(n=>n.id===nodeId);
 const call=project?.materialComposition?.moduleCalls?.find(n=>n.id===nodeId);
 if(!(op?operationPorts(op.operation):call?materialModuleInterface(project.materialComposition,call):{outputs:[]}).outputs.some(p=>p.id===port&&p.type==='B.material'))return null;
 const id='user:mg-bundle-preview',material=canonicalCarrier({id,name:'Material output',category:'Preview',surface:emptySurface()});
 const next=previewProject(project,material);if(!next)return null;
 next.materialComposition.edges.push({from:{node:(call?'module/':'operator/')+nodeId,port},to:{node:'material/'+id,port:'bundle'}});
 normalizeComposition(next.materialComposition,next);
 return {material,drafts:compositionPreviewDrafts(next)};
}

// Selected sampled values can be inspected on a disposable neutral surface.
// This is explicitly a 3D material-context view, NOT a raw 2D field bake.
// Mask coverage is projected through the ordinary native Color Mix kernel;
// no JS sampling, color math, or implicit mask-to-scalar conversion.
export function materialOutputPreviewProjection(project,nodeId,port,mode='3D',resolvedValues=null){
 const op=project?.materialComposition?.nodes?.find(n=>n.id===nodeId);
 const call=project?.materialComposition?.moduleCalls?.find(n=>n.id===nodeId);
 const output=(op?operationPorts(op.operation):call?materialModuleInterface(project.materialComposition,call):{outputs:[]}).outputs.find(p=>p.id===port);
 if(!output)return null;
 if(output.type==='B.material'&&mode==='2D'&&op?.operation.operator==='bundle.physicalRange@1'){
  const {semantic}=op.operation,kind=semantic==='emission_color'?'V.color3':'V.scalar',slot=kind==='V.color3'?'base_color':'specular_roughness';
  const endpoint=key=>{if(!resolvedValues)return [...op.operation[key]];const v=resolvedValues[key];if(kind==='V.color3'&&Array.isArray(v)&&v.length===3&&v.every(Number.isFinite))return [...v];if(kind==='V.scalar'&&Number.isFinite(v))return [v,0,0];throw Error('MAT_PHYSICAL_RANGE_READBACK_REQUIRED');};const start=endpoint('start'),end=endpoint('end');
  const edge=project.materialComposition.edges.find(e=>e.to.node==='operator/'+nodeId&&e.to.port==='value');if(!edge)return null;
  const material={id:'user:mg-value-preview',name:'Physical Range reference',color:'#ffffff',metallic:0,roughness:.5,clearcoat:0,emissionStrength:0,emissionColor:'#ffffff'};
  const next=previewProject(project,material);if(!next)return null;
  next.materialComposition.edges.push({...structuredClone(edge),to:{node:'material/'+material.id,port:slot}});normalizeComposition(next.materialComposition,next);
  return {material,drafts:compositionPreviewDrafts(next),kind,authoredRangeNode:nodeId,authoredPhysicalRange:{semantic,start:[...start],end:[...end]},context:'Authored physical range · CPU reference only'};
 }
 if(output.type==='B.material')return mode==='3D'?materialBundlePreviewProjection(project,nodeId,port):null;
 if(!['2D','3D'].includes(mode))return null;
 const type=output.type,slot=type==='V.color3'||type==='V.mask'?'base_color':type==='V.scalar'?'specular_roughness':mode==='2D'&&type==='V.normalTS'?'geometry_normal':null;
 if(!slot)return null; // Non-neutral normals still require native frame proof.
 const id='user:mg-value-preview',material={id,name:'Output · '+output.label,color:'#ffffff',metallic:0,roughness:.5,clearcoat:0,emissionStrength:0,emissionColor:'#ffffff'};
 const next=previewProject(project,material);if(!next)return null;
 const graph=next.materialComposition;
 let from={node:(call?'module/':'operator/')+nodeId,port};
 if(type==='V.mask'){
  const proxy='mg_preview_mask';
  if([...graph.nodes,...graph.controls.nodes,...graph.controls.parameters,...(graph.moduleCalls??[])].some(n=>n.id===proxy))return null;
  graph.nodes.push({id:proxy,operation:createOperation('color.mix@1'),locals:{a:{type:'V.color3',value:[0,0,0]},b:{type:'V.color3',value:[1,1,1]}}});
  graph.edges.push({from,to:{node:'operator/'+proxy,port:'mask'}});from={node:'operator/'+proxy,port:'color'};
 }
 graph.edges.push({from,to:{node:'material/'+id,port:slot}});
 normalizeComposition(graph,next);
 if(mode==='2D')return {material,drafts:compositionPreviewDrafts(next),kind:type,context:'CPU reference · metric plane · base-level bilinear · no lighting'};
 return {material,drafts:compositionPreviewDrafts(next),context:type==='V.mask'?'Mask → linear RGB · 3D surface':type==='V.scalar'?'Scalar → Roughness · 3D surface':'Linear RGB → Base Color · 3D surface'};
}

/** Keep accepted node positions stable while the Host acknowledges a layout gesture. */
export function pendingGraphMove(nodes,positions,presentation,moved){
 const result=new Map(moved),stored=new Set(presentation.positions.map(p=>p.key));
 for(const n of nodes)if(!stored.has(n.key)&&!result.has(n.key))result.set(n.key,[...positions.get(n.key)]);
 return result;
}
export function overlayGraphMove(positions,nodes,pending){
 const result=new Map(positions),keys=new Set(nodes.map(n=>n.key));
 if(pending)for(const [key,p] of pending)if(keys.has(key))result.set(key,p);
 return result;
}
