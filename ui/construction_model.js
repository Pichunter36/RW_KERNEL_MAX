import {PRIMITIVE_DEFINITION_BY_OPERATION,PRIMITIVE_PREVIEW_OPERATIONS} from './primitive_registry.generated.js';
import {addOwnedPrimitiveParameters,authoredParameterValue,effectiveParameterValue} from './owned_parameter.js';
import {pasteGraphSelection,removeGraphSelection} from "./construction_editing.js";
import {PIPE_PROFILE,profileBounds} from "./profile_geometry.js";
import {defaultProfile2D,validateDefinition} from "./profile2d_model.js";
import {resolveProfile2D} from "./profile2d_model.js";
import {defaultPath2D,validatePath2D,evaluatePath2D} from './path2d_model.js';
// Browser-preview adapter only. Native RW_KERNEL::operation_graph is authoritative.
// Pure functions keep construction interactions testable without Tauri or WebGL.
export const OP_SOURCE='rw.operation.object.geometry';
export const OP_SCALE='rw.operation.geometry.dimension_scale';
export const OP_OUTPUT='rw.operation.output.geometry';
export const BODY_SET_TYPE='rw.data.geometry.body_set';
export const OP_MAKE_BODY='rw.operation.body.make';
export const OP_TRANSFORM_BODY='rw.operation.body.transform';
export const BODY_TYPE='rw.data.geometry.body';
export const dynamicPortsFor=(graph,nodeId)=>(graph.dynamicPorts||[]).filter(p=>p.nodeId===nodeId);
const resolveTarget=(graph,node,portId,catalog)=>{
 const descriptor=findOp(catalog,node.operationId);
 const staticPort=[...(descriptor?.inputs||[]),...(descriptor?.optionalInputs||[])].find(p=>p.id===portId);
 if(staticPort)return [staticPort.typeId];
 const port=dynamicPortsFor(graph,node.id).find(p=>p.portUid===portId);
 return descriptor?.dynamicInputs?.find(g=>g.groupKey===port?.groupKey)?.acceptedTypes;
};

export const OP_PROFILE2D='rw.operation.profile.2d';
export const OP_PATH2D='rw.operation.path.2d';
export const PATH2D_TYPE='rw.data.path.2d';
export const OP_PROFILE2D_TO_RZ='rw.operation.profile.convert.rz';
export const PROFILE2D_TYPE='rw.data.profile.2d';
export const OP_REVOLVE='rw.operation.geometry.revolve';
export const OP_EXTRUDE='rw.operation.geometry.extrude';
export const OP_SWEEP2D='rw.operation.geometry.sweep';
export const OP_PARAMETER='rw.operation.input.parameter';
export const OP_PRIMITIVE_PLANE='rw.operation.primitive.plane';
export const OP_PRIMITIVE_BOX='rw.operation.primitive.box';
export const OP_PRIMITIVE_CYLINDER='rw.operation.primitive.cylinder';
export const OP_PRIMITIVE_SPHERE='rw.operation.primitive.sphere';
export const OP_PRIMITIVE_ELLIPSOID='rw.operation.primitive.ellipsoid';
export const OP_PRIMITIVE_FRUSTUM='rw.operation.primitive.frustum';
export const OP_PRIMITIVE_TORUS='rw.operation.primitive.torus';
export const OP_PRIMITIVE_HEMISPHERE='rw.operation.primitive.hemisphere';
export const OP_PRIMITIVE_SPHERICAL_CAP='rw.operation.primitive.spherical_cap';
export const OP_PRIMITIVE_CAPSULE='rw.operation.primitive.capsule';
export const OP_PRIMITIVE_PRISM_N='rw.operation.primitive.prism_n';
export const OP_PRIMITIVE_FRUSTUM_N='rw.operation.primitive.frustum_n';
export const OP_PRIMITIVE_WEDGE='rw.operation.primitive.wedge';
export const OP_PRIMITIVE_TETRAHEDRON='rw.operation.primitive.tetrahedron';
export const OP_PRIMITIVE_OCTAHEDRON='rw.operation.primitive.octahedron';
export const OP_PRIMITIVE_DODECAHEDRON='rw.operation.primitive.dodecahedron';
export const OP_PRIMITIVE_ICOSAHEDRON='rw.operation.primitive.icosahedron';
export const OP_PRIMITIVE_ICOSPHERE='rw.operation.primitive.icosphere';
export const POLYGON_SIZE_MODES=['circumradius','inradius','acrossFlats','edge'];
export function polygonRadiusFor(sides,size,mode){
 if(!Number.isInteger(sides)||sides<3||sides>64||!Number.isFinite(size)||size<0||!POLYGON_SIZE_MODES.includes(mode))throw Error('POLYGON_SIZE_INVALID');
 if(mode==='acrossFlats'&&sides%2)throw Error('POLYGON_ACROSS_FLATS_REQUIRES_EVEN_N');
 const a=Math.PI/sides;
 return mode==='circumradius'?size:mode==='inradius'?size/Math.cos(a):mode==='acrossFlats'?size/(2*Math.cos(a)):size/(2*Math.sin(a));
}
export function polygonBoundsFor(sides,radius,rotationDeg){
 if(!Number.isInteger(sides)||sides<3||sides>64||!Number.isFinite(radius)||!Number.isFinite(rotationDeg)||Math.abs(rotationDeg)>36000)throw Error('POLYGON_BOUNDS_INVALID');
 const points=Array.from({length:sides},(_,i)=>{const a=(rotationDeg*Math.PI/180)+2*Math.PI*i/sides;return [radius*Math.cos(a),radius*Math.sin(a)]});
 return [Math.max(...points.map(p=>p[0]))-Math.min(...points.map(p=>p[0])),Math.max(...points.map(p=>p[1]))-Math.min(...points.map(p=>p[1]))];
}

export const PRIMITIVE_PROVIDER='rw.provider.operations.primitives';
export const PARAM_VALUE_TYPE='rw.data.parameter.typed';
export const PROFILE_TYPE='rw.data.profile.polyline_rz';
const dataType='rw.data.geometry.source';
export const PREVIEW_OPERATIONS={
  revision:1,
  providers:[{providerId:'rw.provider.operations.parameter',enabled:true},{providerId:PRIMITIVE_PROVIDER,enabled:true},{providerId:'rw.provider.operations.geometry',enabled:true},{providerId:'rw.provider.operations.profile',enabled:true},{providerId:'rw.provider.operations.body',enabled:true},{providerId:'rw.provider.operations.output',enabled:true}],
  operations:[
    {operationId:OP_SOURCE,providerId:'rw.provider.operations.geometry',label:'Object Geometry',category:'Source',inputs:[],outputs:[{id:'geometry',typeId:dataType}],parameters:[],available:true},
    ...PRIMITIVE_PREVIEW_OPERATIONS.map(op=>structuredClone(op)),
    {operationId:OP_SCALE,providerId:'rw.provider.operations.geometry',label:'Dimension Scale',category:'Modifier',inputs:[{id:'geometry',typeId:dataType}],outputs:[{id:'geometry',typeId:dataType}],parameters:[{id:'factor',label:'Factor',kind:'number',defaultValue:1,min:.001,max:1000,valueType:'scalar'}],available:true},
    {operationId:OP_OUTPUT,providerId:'rw.provider.operations.output',label:'Geometry Output',category:'Outputs',inputs:[],outputs:[{id:'bodies',typeId:BODY_SET_TYPE}],parameters:[],dynamicInputs:[{groupKey:'bodies',label:'Bodies',acceptedTypes:[dataType,BODY_TYPE,BODY_SET_TYPE],minCount:1,maxCount:63}],available:true},
    {operationId:OP_MAKE_BODY,providerId:'rw.provider.operations.body',label:'Make Body',category:'Assembly',inputs:[{id:'geometry',typeId:dataType}],outputs:[{id:'body',typeId:BODY_TYPE}],parameters:[],available:true},
    {operationId:OP_TRANSFORM_BODY,providerId:'rw.provider.operations.body',label:'Transform Body',category:'Operations',inputs:[{id:'body',typeId:BODY_TYPE}],outputs:[{id:'body',typeId:BODY_TYPE}],parameters:['x','y','z'].map(id=>({id,label:id.toUpperCase()+' · mm',kind:'number',defaultValue:0,min:-1e8,max:1e8,valueType:'length'})),available:true},
    {operationId:OP_PROFILE2D,providerId:'rw.provider.operations.profile',label:'Profile 2D',category:'Source',inputs:[],outputs:[{id:'profile2d',typeId:PROFILE2D_TYPE}],parameters:[{id:'profile2d',label:'Authoring Profile',kind:'profile2d',defaultValue:defaultProfile2D()}],dynamicInputs:[{groupKey:'values',label:'Parameter Inputs',acceptedTypes:[PARAM_VALUE_TYPE],minCount:0,maxCount:63}],available:true},
    {operationId:OP_PATH2D,providerId:'rw.provider.operations.profile',label:'Path 2D',category:'Source',inputs:[],outputs:[{id:'path2d',typeId:PATH2D_TYPE}],parameters:[{id:'path2d',label:'Authoring Path',kind:'path2d',defaultValue:defaultPath2D()}],dynamicInputs:[{groupKey:'values',label:'Parameter Inputs',acceptedTypes:[PARAM_VALUE_TYPE],minCount:0,maxCount:63}],available:true},
    {operationId:OP_PROFILE2D_TO_RZ,providerId:'rw.provider.operations.profile',label:'Profile Plane → R/Z',category:'Generator',menuPath:['Profile'],inputs:[{id:'profile2d',typeId:PROFILE2D_TYPE}],outputs:[{id:'profile',typeId:PROFILE_TYPE}],parameters:[],available:true},
    {operationId:OP_PARAMETER,providerId:'rw.provider.operations.parameter',label:'Parameter',category:'Input',menuPath:['Parameters'],inputs:[],outputs:[{id:'value',typeId:PARAM_VALUE_TYPE}],parameters:[{id:'parameterUid',label:'Graph Parameter',kind:'parameter_ref',defaultValue:''}],available:true},
    {operationId:OP_SWEEP2D,providerId:'rw.provider.operations.profile',label:'Sweep 2D · Round',category:'Generator',menuPath:['Profile'],inputs:[{id:'profile2d',typeId:PROFILE2D_TYPE},{id:'path2d',typeId:PATH2D_TYPE}],outputs:[{id:'geometry',typeId:dataType}],parameters:[{id:'segments',label:'Radial Segments',kind:'number',defaultValue:32,min:8,max:128,valueType:'integer'}],available:true},
    {operationId:OP_EXTRUDE,providerId:'rw.provider.operations.profile',label:'Extrude',category:'Generator',menuPath:['Profile'],inputs:[{id:'profile2d',typeId:PROFILE2D_TYPE}],outputs:[{id:'geometry',typeId:dataType}],parameters:[{id:'depth',label:'Depth · mm',kind:'number',defaultValue:12,min:.001,max:1e8,valueType:'length'}],available:true},
    {operationId:OP_REVOLVE,providerId:'rw.provider.operations.profile',label:'Revolve 360°',category:'Generator',inputs:[{id:'profile',typeId:PROFILE_TYPE}],outputs:[{id:'geometry',typeId:dataType}],parameters:[{id:'segments',label:'Radial Segments',kind:'number',defaultValue:48,min:3,max:512,valueType:'integer'}],available:true}
  ]
};
// Preview manifests are normalized by the same rule as native Node Module registry:
// numeric descriptor fields expose optional typed-value ports, without per-node UI code.
for(const op of PREVIEW_OPERATIONS.operations){op.optionalInputs??=[];for(const p of op.parameters){if(p.kind==='number'&&!op.inputs.concat(op.optionalInputs).some(x=>x.id===p.id))op.optionalInputs.push({id:p.id,typeId:PARAM_VALUE_TYPE});}}
function defineLocalParameter(graph,label,valueType){graph.interfaceParameters??=[];let n=Math.max(1,graph.nextParameterId||1),uid;do{if(!Number.isSafeInteger(n)||n>1000000)throw Error('GRAPH_PARAMETER_UID_EXHAUSTED');uid='gp_'+String(n++).padStart(4,'0')}while(graph.interfaceParameters.some(p=>p.uid===uid));graph.nextParameterId=n;graph.interfaceParameters.push({uid,label,valueType,unit:'',defaultValue:0,min:null,max:null,animatable:true,visibility:'public',editable:true,directHandle:null,bindings:[]});return {graph,uid}}
export function defaultParametricPipeGraph(){
 const graph=defaultRevolveGraph();const profile=graph.nodes.find(n=>n.id==='profile');
 profile.parameters={profile2d:defaultPipeExpressionProfile2D()};profile.position=[315,75];
 graph.nodes.find(n=>n.id==='adapter').position=[545,75];
 graph.nodes.find(n=>n.id==='revolve').position=[765,75];graph.nodes.find(n=>n.id==='output').position=[985,75];
 graph.interfaceParameters=[
  ['gp_outer','OD',24,2,10000,0],['gp_inner','ID',16,.1,9999,1],['gp_length','Length',60,.1,100000,2]
 ].map(([uid,label,v,min,max,axis])=>({uid,label,valueType:'length',unit:'mm',defaultValue:v,min,max,animatable:true,visibility:'public',editable:true,directHandle:{axis,sign:1,extentFactor:1,dimensionAxes:axis===0?[0,1]:axis===2?[2]:[]},bindings:[]}));
 graph.dynamicPorts.push(...[['port_0002','OD'],['port_0003','ID'],['port_0004','Length']].map(([portUid,label])=>({nodeId:'profile',groupKey:'values',portUid,label})));
 graph.nextDynamicPortId=5;
 for(const [i,[uid,port]] of [['gp_outer','port_0002'],['gp_inner','port_0003'],['gp_length','port_0004']].entries()){
  const id='param_'+(i+1);graph.nodes.push({id,operationId:OP_PARAMETER,parameters:{parameterUid:uid},position:[42,50+i*94]});
  graph.connections.push({fromNode:id,fromPort:'value',toNode:'profile',toPort:port});
 }graph.nextParameterId=1;return graph;
}
// H1 is a preset composed solely of existing typed graph operations. No handle mesher.
// Three authored Path2D points describe one half of the handle; symmetry derives the rest.
export function defaultDoorHandleGraph(){
 const port=(n)=>'port_'+String(n).padStart(4,'0');
 const halfWidth={op:'div',args:[{input:port(2)},{const:2}]};
 const minusHalfWidth={op:'neg',args:[halfWidth]};
 const path={contract:'RW_KERNEL_PATH2D_1.0',pathUid:'handle_path_0001',units:'mm',coordinateFrame:'LOCAL_UV',closed:false,
   mirror:{ruleUid:'mirror_handle_0001',axis:'U',coordinate:0,enabled:true},
   points:[
    {pointUid:'handle_foot_left',u:minusHalfWidth,v:0,treatment:{kind:'sharp'}},
    {pointUid:'handle_bend_left',u:minusHalfWidth,v:{input:port(3)},treatment:{kind:'fillet',radiusMm:{input:port(4)}}},
    {pointUid:'handle_seam',u:0,v:{input:port(3)},treatment:{kind:'sharp'}}
   ]};
 const section={contract:'RW_KERNEL_PROFILE2D_2.0',profileUid:'handle_section_0001',units:'mm',coordinateFrame:'LOCAL_UV',elements:[
   {elementUid:'handle_section_add',operation:'ADD',loopUid:'handle_section_loop',points:[],shape:{shapeUid:'handle_section_circle',kind:'circle',centerU:0,centerV:0,radius:{op:'div',args:[{input:port(5)},{const:2}]}}}
 ]};
 const specs=[['gp_handle_w','Width',120,40,10000],['gp_handle_h','Height',45,20,10000],['gp_handle_r','Bend Radius',12,8,1000],['gp_handle_d','Diameter',14,3,1000]];
 return {nextDynamicPortId:6,nextParameterId:1,outputNode:'output',
  interfaceParameters:specs.map(([uid,label,defaultValue,min,max],i)=>({uid,label,valueType:'length',unit:'mm',defaultValue,min,max,animatable:true,visibility:'public',editable:true,directHandle:i===0?{axis:0,sign:1,extentFactor:1,dimensionAxes:[0]}:i===1?{axis:2,sign:1,extentFactor:1,dimensionAxes:[2]}:null,bindings:[]})),
  dynamicPorts:[{nodeId:'output',groupKey:'bodies',portUid:port(1),label:'Body 1'},
    ...[[2,'handle_path','Width'],[3,'handle_path','Height'],[4,'handle_path','Bend Radius'],[5,'handle_section','Diameter']].map(([n,nodeId,label])=>({nodeId,groupKey:'values',portUid:port(n),label}))],
  nodes:[
   ...specs.map(([uid],i)=>({id:'param_'+(i+1),operationId:OP_PARAMETER,parameters:{parameterUid:uid},position:[30,42+i*90]})),
   {id:'handle_path',operationId:OP_PATH2D,parameters:{path2d:path},position:[315,64]},
   {id:'handle_section',operationId:OP_PROFILE2D,parameters:{profile2d:section},position:[315,260]},
   {id:'handle_sweep',operationId:OP_SWEEP2D,parameters:{segments:32},position:[610,140]},
   {id:'output',operationId:OP_OUTPUT,parameters:{},position:[890,140]}
  ],connections:[
    ...[[1,'handle_path',2],[2,'handle_path',3],[3,'handle_path',4],[4,'handle_section',5]].map(([i,toNode,n])=>({fromNode:'param_'+i,fromPort:'value',toNode,toPort:port(n)})),
    {fromNode:'handle_path',fromPort:'path2d',toNode:'handle_sweep',toPort:'path2d'},
    {fromNode:'handle_section',fromPort:'profile2d',toNode:'handle_sweep',toPort:'profile2d'},
    {fromNode:'handle_sweep',fromPort:'geometry',toNode:'output',toPort:port(1)}
  ]};
}
// A regular semantic Profile2D with Boolean Region2D; no dedicated panel generator.
export function defaultPanelProfile2D(){
 return {contract:'RW_KERNEL_PROFILE2D_2.0',profileUid:'panel_profile_0001',units:'mm',coordinateFrame:'LOCAL_UV',elements:[
  {elementUid:'panel_add_0001',operation:'ADD',loopUid:'panel_rectangle_0001',points:[],shape:{shapeUid:'panel_shape_rectangle_0001',kind:'rectangle',centerU:0,centerV:0,width:{input:'port_0002'},height:{input:'port_0003'}}},
  {elementUid:'panel_subtract_0001',operation:'SUBTRACT',loopUid:'panel_hole_0001',points:[],shape:{shapeUid:'panel_shape_circle_0001',kind:'circle',centerU:24,centerV:0,radius:{op:'div',args:[{input:'port_0004'},{const:2}]}}}
 ]};
}
export function defaultPanelExtrudeGraph(){
 const graph={nextDynamicPortId:5,nextParameterId:1,outputNode:'output',dynamicPorts:[primary(),
  ...[['port_0002','Width'],['port_0003','Height'],['port_0004','Hole Diameter']].map(([portUid,label])=>({nodeId:'profile',groupKey:'values',portUid,label}))],
  interfaceParameters:[['gp_width','Width',120],['gp_height','Height',80],['gp_hole','Hole Diameter',28]].map(([uid,label,defaultValue])=>({uid,label,valueType:'length',unit:'mm',defaultValue,min:label==='Hole Diameter'?.1:1,max:1e8,animatable:true,visibility:'public',editable:true,directHandle:uid==='gp_width'?{axis:0,sign:1,extentFactor:1,dimensionAxes:[0]}:uid==='gp_height'?{axis:2,sign:1,extentFactor:1,dimensionAxes:[2]}:null,bindings:[]})),
  nodes:[{id:'profile',operationId:OP_PROFILE2D,parameters:{profile2d:defaultPanelProfile2D()},position:[285,75]},
   {id:'extrude',operationId:OP_EXTRUDE,parameters:{depth:12},position:[540,75]},
   {id:'output',operationId:OP_OUTPUT,parameters:{},position:[770,75]},
   ...[['gp_width',40],['gp_height',140],['gp_hole',240]].map(([uid,y],i)=>({id:'param_'+(i+1),operationId:OP_PARAMETER,parameters:{parameterUid:uid},position:[30,y]}))],
  connections:[{fromNode:'profile',fromPort:'profile2d',toNode:'extrude',toPort:'profile2d'},
   {fromNode:'extrude',fromPort:'geometry',toNode:'output',toPort:'port_0001'},
   ...[2,3,4].map((n,i)=>({fromNode:'param_'+(i+1),fromPort:'value',toNode:'profile',toPort:'port_000'+n}))]};
 return graph;
}
export function defaultPipeExpressionProfile2D(){
 const p=defaultProfile2D(),half=(port,positive=true)=>{
  const ast={op:'div',args:[{input:port},{const:2}]};return positive?ast:{op:'neg',args:[ast]};
 };
 for(const [i,pt] of p.elements[0].points.entries()){
  pt.u=half(i<2?'port_0002':'port_0003');pt.v=half('port_0004',i===1||i===2);
 }return p;
}
const primary=()=>({nodeId:'output',groupKey:'bodies',portUid:'port_0001',label:'Body 1'});
export function defaultGeometryGraph(){return {nextDynamicPortId:2,dynamicPorts:[primary()],nodes:[
  {id:'source',operationId:OP_SOURCE,parameters:{},position:[36,48]},
  {id:'output',operationId:OP_OUTPUT,parameters:{},position:[420,48]}
 ],connections:[{fromNode:'source',fromPort:'geometry',toNode:'output',toPort:'port_0001'}],outputNode:'output'};}
// Quick Create is a graph recipe, never a separate procedural mesh algorithm.
// The same primitive operation is available with unbound local inputs in Construction ADD.
export function defaultPrimitiveGraph(operationId){
 const definition=PRIMITIVE_DEFINITION_BY_OPERATION[operationId];
 const fields=definition?.fields.map(f=>[f.id,f.initial]);
 if(!fields)throw Error('PRIMITIVE_OPERATION_UNSUPPORTED');
 const graph={nextDynamicPortId:2,nextParameterId:1,outputNode:'output',dynamicPorts:[primary()],interfaceParameters:[],nodes:[
  {id:'primitive',operationId,parameters:{...Object.fromEntries(fields),...Object.fromEntries((definition.extraParameters||[]).map(p=>[p.id,p.defaultValue]))},position:[200,80]},
  {id:'output',operationId:OP_OUTPUT,parameters:{},position:[520,80]}
 ],connections:[{fromNode:'primitive',fromPort:'geometry',toNode:'output',toPort:'port_0001'}]};
 return addOwnedPrimitiveParameters(graph,'primitive');
}
export function defaultRevolveGraph(){return {nextDynamicPortId:2,dynamicPorts:[primary()],nodes:[
  {id:'profile',operationId:OP_PROFILE2D,parameters:{profile2d:defaultProfile2D()},position:[30,48]},
  {id:'adapter',operationId:OP_PROFILE2D_TO_RZ,parameters:{},position:[255,48]},
  {id:'revolve',operationId:OP_REVOLVE,parameters:{segments:48},position:[485,48]},
  {id:'output',operationId:OP_OUTPUT,parameters:{},position:[720,48]}
 ],connections:[{fromNode:'profile',fromPort:'profile2d',toNode:'adapter',toPort:'profile2d'},
  {fromNode:'adapter',fromPort:'profile',toNode:'revolve',toPort:'profile'},
  {fromNode:'revolve',fromPort:'geometry',toNode:'output',toPort:'port_0001'}],outputNode:'output'};}
const findOp=(catalog,id)=>catalog.operations.find(op=>op.operationId===id&&op.available!==false);
export function validateGraph(graph,catalog=PREVIEW_OPERATIONS){
 const ids=new Set();for(const n of graph.nodes){if(ids.has(n.id))throw Error('DUPLICATE_GRAPH_NODE');ids.add(n.id);}
 const incoming=new Set();
 for(const c of graph.connections){
  const a=graph.nodes.find(n=>n.id===c.fromNode),b=graph.nodes.find(n=>n.id===c.toNode);
  if(!a||!b)throw Error('GRAPH_NODE_MISSING');
  const from=findOp(catalog,a.operationId)?.outputs.find(p=>p.id===c.fromPort);
  const accepted=resolveTarget(graph,b,c.toPort,catalog);
  if(!from||!accepted)throw Error('OPERATION_MISSING_OR_PORT_INVALID');
  if(!accepted.includes(from.typeId))throw Error('GRAPH_PORT_TYPE_MISMATCH');
  const key=c.toNode+':'+c.toPort;if(incoming.has(key))throw Error('DUPLICATE_GRAPH_INPUT');incoming.add(key);
 }
 const visited=new Set(),inProgress=new Set();
 function visit(id){if(inProgress.has(id))throw Error('GRAPH_CYCLE');if(visited.has(id))return;inProgress.add(id);for(const c of graph.connections.filter(c=>c.toNode===id))visit(c.fromNode);inProgress.delete(id);visited.add(id);}
 for(const node of graph.nodes)visit(node.id);
 // Typed public references may form a semantic owner cycle even when wire DAG is acyclic.
 for(const p of graph.interfaceParameters||[])if(p.owner)effectiveParameterValue({construction:graph,graphParameterValues:{}},p);
 return true;
}
export function applyPreviewCommand(graph,id,payload,catalog=PREVIEW_OPERATIONS){
 const next=structuredClone(graph),getNode=nodeId=>next.nodes.find(n=>n.id===nodeId);
 if(id==='construction.remove_nodes')return removeGraphSelection(next,payload.nodeIds);
 if(id==='construction.paste_nodes'){
  const pasted=pasteGraphSelection(next,payload.clipboard,payload.position);
  for(const newId of pasted.selected)addOwnedPrimitiveParameters(pasted.graph,newId);
  validateGraph(pasted.graph,catalog);return pasted.graph;
 }
 if(id==='construction.reset')return graph.nodes.some(n=>n.operationId===OP_SWEEP2D)?defaultDoorHandleGraph():graph.nodes.some(n=>n.operationId===OP_PROFILE2D)?(graph.interfaceParameters?.length?defaultParametricPipeGraph():defaultRevolveGraph()):defaultGeometryGraph();
 if(id==='construction.add_node'){
  const op=findOp(catalog,payload.operationId);if(!op)throw Error('OPERATION_MISSING');if(op.operationId===OP_OUTPUT)throw Error('RESERVED_GRAPH_OPERATION');
  let num=1;while(getNode('node_'+String(num).padStart(4,'0')))num++;
  const nodeId='node_'+String(num).padStart(4,'0');
  let params=Object.fromEntries(op.parameters.map(p=>[p.id,structuredClone(p.defaultValue)]));
  if(op.operationId===OP_PARAMETER){const defined=defineLocalParameter(next,'Parameter','scalar');Object.assign(next,defined.graph);params.parameterUid=defined.uid;}
  next.nodes.push({id:nodeId,operationId:op.operationId,parameters:params,position:payload.position||[220,48]});
  addOwnedPrimitiveParameters(next,nodeId);
  if(op.inputs.length===1&&op.outputs.length===1&&op.inputs[0].typeId===op.outputs[0].typeId){
   const old=next.connections.find(c=>c.toNode===next.outputNode&&dynamicPortsFor(next,next.outputNode).some(p=>p.portUid===c.toPort));
   if(old&&findOp(catalog,getNode(old.fromNode)?.operationId)?.outputs.find(p=>p.id===old.fromPort)?.typeId===op.inputs[0].typeId){next.connections=next.connections.filter(c=>c!==old);next.connections.push({fromNode:old.fromNode,fromPort:old.fromPort,toNode:nodeId,toPort:op.inputs[0].id},{fromNode:nodeId,fromPort:op.outputs[0].id,toNode:next.outputNode,toPort:old.toPort});}
  }
 }else if(id==='construction.remove_node'){
  if(payload.nodeId===next.outputNode)throw Error('RESERVED_GRAPH_NODE');
  if(!getNode(payload.nodeId))throw Error('GRAPH_NODE_NOT_FOUND');
  const removed=getNode(payload.nodeId),isOwnedRef=removed.operationId===OP_PARAMETER&&next.interfaceParameters?.some(p=>p.uid===removed.parameters?.parameterUid&&p.owner);
  const incoming=next.connections.find(c=>c.toNode===payload.nodeId),outgoing=next.connections.filter(c=>c.fromNode===payload.nodeId);
  const result=removeGraphSelection(next,[payload.nodeId]);
  if(!isOwnedRef&&incoming)for(const c of outgoing)result.connections.push({fromNode:incoming.fromNode,fromPort:incoming.fromPort,toNode:c.toNode,toPort:c.toPort});
  validateGraph(result,catalog);return result;
 }else if(id==='construction.connect'){
  const reference=getNode(payload.fromNode);
  if(reference?.operationId===OP_PARAMETER&&next.interfaceParameters?.some(p=>p.uid===reference.parameters?.parameterUid&&p.owner?.nodeId===payload.toNode&&p.owner?.parameterId===payload.toPort))throw Error('GRAPH_OWNED_REFERENCE_SELF_INPUT');
  if(next.interfaceParameters?.some(p=>p.bindings?.some(b=>b.nodeId===payload.toNode&&b.parameterId===payload.toPort)))throw Error('GRAPH_PARAMETER_INPUT_CONFLICT');
  next.connections=next.connections.filter(c=>c.toNode!==payload.toNode||c.toPort!==payload.toPort);
  next.connections.push(payload);
 }else if(id==='construction.disconnect'){
  next.connections=next.connections.filter(c=>c.toNode!==payload.toNode||c.toPort!==payload.toPort);
 }else if(id==='construction.add_port'){
  const node=getNode(payload.nodeId),op=findOp(catalog,node?.operationId);
  const group=op?.dynamicInputs?.find(g=>g.groupKey===payload.groupKey);if(!group)throw Error('GRAPH_DYNAMIC_GROUP_MISSING');
  next.dynamicPorts??=[];const count=dynamicPortsFor(next,node.id).filter(p=>p.groupKey===group.groupKey).length;
  if(count>=group.maxCount)throw Error('GRAPH_DYNAMIC_PORT_LIMIT');
  let serial=Math.max(2,next.nextDynamicPortId||2);while(serial<=1000000&&next.dynamicPorts.some(p=>p.nodeId===node.id&&p.portUid==='port_'+String(serial).padStart(4,'0')))serial++;if(serial>1000000)throw Error('GRAPH_PORT_ID_EXHAUSTED');next.nextDynamicPortId=serial+1;
  next.dynamicPorts.push({nodeId:node.id,groupKey:group.groupKey,portUid:'port_'+String(serial).padStart(4,'0'),label:'Body '+(count+1)});
 }else if(id==='construction.remove_port'){
  const port=dynamicPortsFor(next,payload.nodeId).find(p=>p.portUid===payload.portUid),node=getNode(payload.nodeId);
  const group=findOp(catalog,node?.operationId)?.dynamicInputs?.find(g=>g.groupKey===port?.groupKey);
  if(!group)throw Error('GRAPH_DYNAMIC_PORT_MISSING');
  if(dynamicPortsFor(next,node.id).filter(p=>p.groupKey===group.groupKey).length<=group.minCount)throw Error('GRAPH_DYNAMIC_PORT_REQUIRED');
  next.dynamicPorts=next.dynamicPorts.filter(p=>p!==port);
  next.connections=next.connections.filter(c=>c.toNode!==node.id||c.toPort!==port.portUid);
 }else if(id==='construction.set_parameter'){
  const node=getNode(payload.nodeId),op=findOp(catalog,node?.operationId),spec=op?.parameters.find(p=>p.id===payload.parameter);
  if(!spec)throw Error('UNKNOWN_PARAMETER');const v=payload.value;
  if(spec.kind==='number'&&(!Number.isFinite(v)||v<spec.min||v>spec.max|| (['segments','sides','subdivisions'].includes(spec.id)&&!Number.isInteger(v))))throw Error('PARAMETER_OUT_OF_RANGE');
  if(spec.kind==='size_mode'&&!POLYGON_SIZE_MODES.includes(v))throw Error('POLYGON_SIZE_MODE_UNKNOWN');
  if(spec.kind==='profile2d')validateDefinition(v);
  if(spec.kind==='path2d')validatePath2D(v);
  if(spec.kind==='parameter_ref'&&typeof v!=='string')throw Error('GRAPH_PARAMETER_UID_INVALID');
  if(spec.kind==='parameter_ref'&&v&&!next.interfaceParameters?.some(p=>p.uid===v))throw Error('GRAPH_PARAMETER_NOT_FOUND');
  node.parameters[payload.parameter]=v;
  const owned=next.interfaceParameters?.find(p=>p.owner?.nodeId===node.id&&p.owner?.parameterId===payload.parameter);
  if(owned)owned.defaultValue=v;
 }else if(id==='construction.move_nodes'){
  const seen=new Set();for(const item of payload.items){if(seen.has(item.nodeId))throw Error('DUPLICATE_GRAPH_NODE');seen.add(item.nodeId);const node=getNode(item.nodeId);if(!node)throw Error('GRAPH_NODE_NOT_FOUND');node.position=item.position;}
 }else if(id==='construction.move_node'){
  const node=getNode(payload.nodeId);if(!node)throw Error('GRAPH_NODE_NOT_FOUND');node.position=payload.position;
 }else{throw Error('UNSUPPORTED_CONSTRUCTION_COMMAND');}
 validateGraph(next,catalog);return next;
}
export function previewProfilePoints(object){
 const graph=object?.construction;if(!graph)return null;
 const node=graph.nodes.find(n=>n.operationId===OP_PROFILE2D);if(!node)return null;
 const inputs={};
 for(const port of (graph.dynamicPorts||[]).filter(p=>p.nodeId===node.id)){
  const wire=graph.connections.find(c=>c.toNode===node.id&&c.toPort===port.portUid);if(!wire)continue;
  const source=graph.nodes.find(n=>n.id===wire.fromNode);
  if(source?.operationId!==OP_PARAMETER)throw Error('PROFILE2D_INPUT_SOURCE_UNSUPPORTED');
  const def=(graph.interfaceParameters||[]).find(p=>p.uid===source.parameters?.parameterUid);
  if(!def)throw Error('GRAPH_PARAMETER_REFERENCE_MISSING');
  const value=object.graphParameterValues?.[def.uid]??def.defaultValue;
  if(!Number.isFinite(Number(value)))throw Error('GRAPH_PARAMETER_NUMBER_REQUIRED');
  inputs[port.portUid]={type:def.valueType,value:Number(value)};
 }
 const resolved=resolveProfile2D(node.parameters.profile2d,inputs);
 if(resolved.regions.length!==1)throw Error('REVOLVE_PROFILE_MULTIREGION_UNSUPPORTED');
 if(resolved.holes.length)throw Error('REVOLVE_PROFILE_HOLES_UNSUPPORTED');
 if(resolved.outerLoop.points.some(p=>p.treatment?.kind!=='corner'))throw Error('PROFILE2D_TREATMENT_EVALUATION_NOT_READY');
 return resolved.outerLoop.points.map(p=>[p.u,p.v]);
}
export function previewEvaluatedDimensions(object){
 const graph=object?.construction,source=object?.payload?.dimensions;
 const primitive=graph?.nodes?.find(node=>Boolean(PRIMITIVE_DEFINITION_BY_OPERATION[node.operationId]));
 if(primitive){
  const value=field=>{
   const wire=graph.connections?.find(c=>c.toNode===primitive.id&&c.toPort===field);
   const upstream=graph.nodes.find(n=>n.id===wire?.fromNode);
   const parameter=graph.interfaceParameters?.find(p=>p.uid===upstream?.parameters?.parameterUid);
   const exposed=graph.interfaceParameters?.find(p=>p.bindings?.some(b=>b.nodeId===primitive.id&&b.parameterId===field));
   return Number(parameter?effectiveParameterValue(object,parameter):
     exposed?effectiveParameterValue(object,exposed):primitive.parameters[field]);
  };
  try{
   let dims;
   if(primitive.operationId===OP_PRIMITIVE_PLANE){
     if(!Number.isInteger(value('segmentsU'))||!Number.isInteger(value('segmentsV'))||value('segmentsU')<1||value('segmentsU')>256||value('segmentsV')<1||value('segmentsV')>256)return null;
     dims=[value('sizeU'),value('sizeV'),0.001];
   }
   else if(primitive.operationId===OP_PRIMITIVE_BOX)dims=[value('width'),value('depth'),value('height')];
   else if(primitive.operationId===OP_PRIMITIVE_CYLINDER){
     const n=value('segments');if(!Number.isInteger(n)||n<3||n>256)return null;
     dims=[value('radius')*2,value('radius')*2,value('height')];}
   else if(primitive.operationId===OP_PRIMITIVE_SPHERE)dims=Array(3).fill(value('radius')*2);
   else if(primitive.operationId===OP_PRIMITIVE_ELLIPSOID)dims=[value('radiusX')*2,value('radiusY')*2,value('radiusZ')*2];
   else if(primitive.operationId===OP_PRIMITIVE_FRUSTUM){const b=value('baseRadius'),t=value('topRadius');
     const n=value('segments');if(!Number.isInteger(n)||n<3||n>256||t<0)return null;const diameter=Math.max(b,t)*2;dims=[diameter,diameter,value('height')];}
   else if(primitive.operationId===OP_PRIMITIVE_TORUS){const r=value('majorRadius'),tube=value('tubeRadius');
     if(r<=tube)return null;dims=[2*(r+tube),2*(r+tube),2*tube];}
   else if(primitive.operationId===OP_PRIMITIVE_HEMISPHERE){const r=value('radius');dims=[2*r,2*r,r];}
   else if(primitive.operationId===OP_PRIMITIVE_SPHERICAL_CAP){const r=value('radius'),h=value('capHeight');
     if(h>2*r)return null;const width=h>=r?2*r:2*Math.sqrt(h*(2*r-h));dims=[width,width,h];}
   else if(primitive.operationId===OP_PRIMITIVE_CAPSULE){const r=value('radius'),length=value('totalLength');
     if(length<2*r)return null;dims=[2*r,2*r,length];}
   else if(primitive.operationId===OP_PRIMITIVE_PRISM_N||primitive.operationId===OP_PRIMITIVE_FRUSTUM_N){
     const n=value('sides'),mode=primitive.parameters.sizeMode||'circumradius',h=value('height');
     const b=primitive.operationId===OP_PRIMITIVE_PRISM_N?value('size'):value('bottomSize');
     const t=primitive.operationId===OP_PRIMITIVE_PRISM_N?b:value('topSize');
     if(!Number.isInteger(n)||n<3||n>64||b<=0||t<0||h<=0)return null;
     const r=Math.max(polygonRadiusFor(n,b,mode),polygonRadiusFor(n,t,mode));
     dims=[...polygonBoundsFor(n,r,value('rotationDeg')),h];
   }
   else if(primitive.operationId===OP_PRIMITIVE_WEDGE)dims=[value('width'),value('depth'),value('height')];
   else if(primitive.operationId===OP_PRIMITIVE_ICOSPHERE){
     const r=value('radius'),level=value('subdivisions');
     if(r<=0||!Number.isInteger(level)||level<0||level>5)return null;
     const phi=(1+Math.sqrt(5))/2;
     const d=level===0?2*r*phi/Math.sqrt(1+phi*phi):2*r;
     dims=[d,d,d];
   }
   else if([OP_PRIMITIVE_TETRAHEDRON,OP_PRIMITIVE_OCTAHEDRON,OP_PRIMITIVE_DODECAHEDRON,OP_PRIMITIVE_ICOSAHEDRON].includes(primitive.operationId)){
    const r=value('radius'),phi=(1+Math.sqrt(5))/2;
    const diameter=primitive.operationId===OP_PRIMITIVE_TETRAHEDRON?2*r/Math.sqrt(3)
     :primitive.operationId===OP_PRIMITIVE_OCTAHEDRON?2*r
     :primitive.operationId===OP_PRIMITIVE_DODECAHEDRON?2*r*phi/Math.sqrt(3)
     :2*r*phi/Math.sqrt(1+phi*phi);
    dims=[diameter,diameter,diameter];
   }
   return dims.every(n=>Number.isFinite(n)&&n>=0.001&&n<=1e8)?dims:null;
  }catch{return null}
 }

 if(graph?.nodes.some(n=>n.operationId===OP_SWEEP2D)){
  try{
   const pathNode=graph.nodes.find(n=>n.operationId===OP_PATH2D);
   const profileNode=graph.nodes.find(n=>n.operationId===OP_PROFILE2D);
   if(!pathNode||!profileNode)return null;
   const bindingsFor=node=>Object.fromEntries((graph.dynamicPorts||[]).filter(p=>p.nodeId===node.id).flatMap(p=>{
     const wire=graph.connections.find(c=>c.toNode===node.id&&c.toPort===p.portUid);
     const src=graph.nodes.find(n=>n.id===wire?.fromNode);
     const parameter=graph.interfaceParameters?.find(q=>q.uid===src?.parameters?.parameterUid);
     if(!parameter)return [];
     return [[p.portUid,{type:parameter.valueType,value:Number(object.graphParameterValues?.[parameter.uid]??parameter.defaultValue)}]];
   }));
   const path=evaluatePath2D(pathNode.parameters.path2d,bindingsFor(pathNode));
   if(path.closed||path.points.length<2)return null;
   const section=resolveProfile2D(profileNode.parameters.profile2d,bindingsFor(profileNode));
   if(section.regions.length!==1||section.regions[0].holes?.length)return null;
   const points=section.regions[0].outerLoop.points;
   const radius=Math.hypot(points[0].u,points[0].v);
   if(!Number.isFinite(radius)||radius<=0)return null;
   const us=path.points.map(p=>p.u),vs=path.points.map(p=>p.v);
   // Native S1 LOCAL_UV maps U→X and V→Z; Y is the round-section binormal.
   return [Math.max(...us)-Math.min(...us)+radius*2,radius*2,Math.max(...vs)-Math.min(...vs)+radius*2];
  }catch{return null}
 }

 if(graph?.nodes.some(n=>n.operationId===OP_EXTRUDE)){
  try {
   const node=graph.nodes.find(n=>n.operationId===OP_PROFILE2D);
   const inputs={};for(const port of (graph.dynamicPorts||[]).filter(p=>p.nodeId===node.id)){
    const wire=graph.connections.find(c=>c.toNode===node.id&&c.toPort===port.portUid);if(!wire)continue;
    const sourceNode=graph.nodes.find(n=>n.id===wire.fromNode);
    const param=(graph.interfaceParameters||[]).find(p=>p.uid===sourceNode?.parameters?.parameterUid);
    if(param)inputs[port.portUid]={type:param.valueType,value:Number(object.graphParameterValues?.[param.uid]??param.defaultValue)};
   }
   const resolved=resolveProfile2D(node.parameters.profile2d,inputs);
   const pts=resolved.regions.flatMap(r=>r.outerLoop.points);
   if(!pts.length)return null;
   const us=pts.map(p=>p.u),vs=pts.map(p=>p.v),extrude=graph.nodes.find(n=>n.operationId===OP_EXTRUDE);
   return [Math.max(...us)-Math.min(...us),Math.max(...vs)-Math.min(...vs),Number(extrude.parameters.depth)];
  }catch{return null}
 }
 if(graph?.nodes.some(n=>n.operationId===OP_PROFILE2D)){
  try{const points=previewProfilePoints(object);return points?profileBounds(points):null}catch{return null}
 }
 if(!graph||!Array.isArray(source))return source;
 const evaluated=new Map();
 function visit(id){if(evaluated.has(id))return evaluated.get(id);const n=graph.nodes.find(n=>n.id===id);if(!n)return null;
  let dims=n.operationId===OP_SOURCE?[...source]:null;
  if(n.operationId!==OP_SOURCE){const edge=graph.connections.find(c=>c.toNode===id&&(c.toPort==='geometry'||dynamicPortsFor(graph,id).some(p=>p.portUid===c.toPort)));dims=edge?visit(edge.fromNode):null;}
  if(dims&&n.operationId===OP_SCALE)dims=dims.map(v=>v*n.parameters.factor);
  evaluated.set(id,dims);return dims;
 }
 try{validateGraph(graph);return visit(graph.outputNode);}catch{return null;}
}
