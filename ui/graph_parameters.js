import {PRIMITIVE_DEFINITIONS} from './primitive_registry.generated.js';
import {authoredParameterValue,effectiveParameterValue,isParameterDriven,setAuthoredParameter,exposeOwnedParameter,parameterNode} from './owned_parameter.js';
import {toolbarIcon} from './toolbar_icons.js';
// Mirror of Graph Interface validation for browser-preview only; RW_KERNEL owns native state.
export const parameterUnit=(type)=>({length:'mm',angle:'deg',scalar:'',integer:'',boolean:'',vector3:'mm',color:''}[type]??'');
export function parameterType(descriptor){if(descriptor?.valueType)return descriptor.valueType;throw Error('GRAPH_PARAMETER_DESCRIPTOR_TYPE_MISSING:'+String(descriptor?.id));}
export function validateParameter(entry,value){let n=value;
 if(['length','angle','scalar','integer'].includes(entry.valueType)){
  if(typeof n!=='number'||!Number.isFinite(n))throw Error('GRAPH_PARAMETER_NUMBER_REQUIRED');
  if(entry.valueType==='integer'&&!Number.isInteger(n))throw Error('GRAPH_PARAMETER_INTEGER_REQUIRED');
  if(entry.min!=null&&n<entry.min||entry.max!=null&&n>entry.max)throw Error('GRAPH_PARAMETER_OUT_OF_RANGE');
 }else if(entry.valueType==='boolean'){if(typeof n!=='boolean')throw Error('GRAPH_PARAMETER_BOOLEAN_REQUIRED')}
 else if(['vector3','color'].includes(entry.valueType)){if(!Array.isArray(n)||n.length!==3||n.some(x=>typeof x!=='number'||!Number.isFinite(x)))throw Error('GRAPH_PARAMETER_VECTOR_INVALID')}
 else throw Error('GRAPH_PARAMETER_TYPE_UNKNOWN');return n;
}
export function exposeGraphParameter(graph,registry,{nodeId,parameterId}){
 const next=structuredClone(graph),node=next.nodes.find(x=>x.id===nodeId);
 if(!node)throw Error('GRAPH_NODE_NOT_FOUND');
 const owned=next.interfaceParameters?.find(p=>p.owner?.nodeId===nodeId&&p.owner?.parameterId===parameterId);
 if(owned)return exposeOwnedParameter(next,owned.uid);
 const op=registry.operations.find(o=>o.operationId===node.operationId&&o.available!==false);
 const field=op?.parameters.find(p=>p.id===parameterId);
 if(!field||field.kind!=='number'||!op.optionalInputs?.some(p=>p.id===parameterId))throw Error('PARAMETER_INPUT_PORT_NOT_AVAILABLE');
 next.interfaceParameters??=[];if(next.interfaceParameters.length>=128)throw Error('GRAPH_INTERFACE_LIMIT');
 if(next.connections?.some(c=>c.toNode===nodeId&&c.toPort===parameterId))throw Error('GRAPH_PARAMETER_INPUT_CONFLICT');
 let serial=Math.max(1,next.nextParameterId||1),uid;do{if(!Number.isSafeInteger(serial)||serial>1000000)throw Error('GRAPH_PARAMETER_UID_EXHAUSTED');uid='gp_'+String(serial++).padStart(4,'0')}while(next.interfaceParameters.some(p=>p.uid===uid));next.nextParameterId=serial;
 const type=parameterType(field),param={uid,label:field.label,valueType:type,unit:parameterUnit(type),defaultValue:node.parameters?.[parameterId]??field.defaultValue,min:field.min??null,max:field.max??null,animatable:true,visibility:'public',editable:true,directHandle:null,bindings:[]};
 validateParameter(param,param.defaultValue);next.interfaceParameters.push(param);
 return connectParameterNode(next,uid,nodeId,parameterId);
}
export function connectParameterNode(graph,uid,nodeId,fieldId){
 const next=structuredClone(graph),target=next.nodes.find(x=>x.id===nodeId);
 if(!target||!next.interfaceParameters?.some(p=>p.uid===uid))throw Error('GRAPH_PARAMETER_NOT_FOUND');
 let serial=1,id;do{id='parameter_'+String(serial++).padStart(4,'0')}while(next.nodes.some(n=>n.id===id));
 next.nodes.push({id,operationId:'rw.operation.input.parameter',parameters:{parameterUid:uid},position:[Math.max(0,target.position[0]-235),target.position[1]+30]});
 next.connections=next.connections.filter(c=>c.toNode!==nodeId||c.toPort!==fieldId);
 next.connections.push({fromNode:id,fromPort:'value',toNode:nodeId,toPort:fieldId});return next;
}
export function defineGraphParameter(graph,{label,valueType}){
 if(typeof label!=='string'||!label.trim()||label.length>64)throw Error('GRAPH_PARAMETER_LABEL_INVALID');
 const defaults={scalar:0,length:0,angle:0,integer:0,boolean:false,vector3:[0,0,0],color:[1,1,1]};
 if(!(valueType in defaults))throw Error('GRAPH_PARAMETER_TYPE_UNKNOWN');
 const next=structuredClone(graph);next.interfaceParameters??=[];
 if(next.interfaceParameters.length>=128)throw Error('GRAPH_INTERFACE_LIMIT');
 let serial=Math.max(1,next.nextParameterId||1),uid;
 do{if(!Number.isSafeInteger(serial)||serial>1000000)throw Error('GRAPH_PARAMETER_UID_EXHAUSTED');uid='gp_'+String(serial++).padStart(4,'0')}while(next.interfaceParameters.some(x=>x.uid===uid));next.nextParameterId=serial;
 next.interfaceParameters.push({uid,label,valueType,unit:parameterUnit(valueType),defaultValue:defaults[valueType],min:null,max:null,animatable:true,visibility:'public',editable:true,directHandle:null,bindings:[]});return next;
}
export function bindGraphParameter(graph,registry,values,{parameterUid,nodeId,parameterId}){
 const next=structuredClone(graph),param=next.interfaceParameters?.find(p=>p.uid===parameterUid);
 if(!param)throw Error('GRAPH_PARAMETER_NOT_FOUND');
 const node=next.nodes.find(n=>n.id===nodeId);if(!node)throw Error('GRAPH_NODE_NOT_FOUND');
 const field=registry.operations.find(o=>o.operationId===node.operationId)?.parameters.find(f=>f.id===parameterId);
 if(!field||field.kind!=='number')throw Error('NODE_PARAMETER_NOT_FOUND');
 if(parameterType(field)!==param.valueType)throw Error('GRAPH_PARAMETER_BINDING_TYPE_MISMATCH');
 if(next.interfaceParameters.some(p=>p.bindings.some(b=>b.nodeId===nodeId&&b.parameterId===parameterId)))throw Error('NODE_PARAMETER_ALREADY_EXPOSED');
 if(next.connections?.some(c=>c.toNode===nodeId&&c.toPort===parameterId))throw Error('GRAPH_PARAMETER_INPUT_CONFLICT');
 const value=values?.[parameterUid]??param.defaultValue;validateParameter(param,value);
 if(field.min!=null&&value<field.min||field.max!=null&&value>field.max){
   const literal=node.parameters?.[parameterId]??field.defaultValue;
   if(param.bindings.length===0&&!Object.hasOwn(values||{},parameterUid)&&Number.isFinite(literal)&&
      (field.min==null||literal>=field.min)&&(field.max==null||literal<=field.max)&&
      (param.valueType!=='integer'||Number.isInteger(literal)))param.defaultValue=literal;
   else throw Error('GRAPH_PARAMETER_TARGET_RANGE');
 }
 return connectParameterNode(next,parameterUid,nodeId,parameterId);
}
export function resolveGraphParameters(graph,values={}){
 const resolved=structuredClone(graph),ids=new Set(),targets=new Set();
 for(const p of graph.interfaceParameters||[]){ids.add(p.uid);
  if(p.owner&&Object.hasOwn(values,p.uid))throw Error('GRAPH_PARAMETER_OWNED_OVERRIDE_FORBIDDEN');
  const value=authoredParameterValue({construction:graph,graphParameterValues:values},p);validateParameter(p,value);
  for(const binding of p.bindings){const target=binding.nodeId+'|'+binding.parameterId;if(targets.has(target))throw Error('GRAPH_PARAMETER_BINDING_CONFLICT');targets.add(target);
   const n=resolved.nodes.find(x=>x.id===binding.nodeId);if(!n)throw Error('GRAPH_PARAMETER_TARGET_MISSING');n.parameters??={};n.parameters[binding.parameterId]=value;}
 }
 for(const uid of Object.keys(values))if(!ids.has(uid))throw Error('GRAPH_PARAMETER_OVERRIDE_ORPHAN');return resolved;
}
// Inspector grouping is UI-only. It never mutates the graph or the document.
// Persist collapse state for each scene object / owning construction node.
const collapsedOwners=new Set();
const ownerGroupKey=(objectId,nodeId)=>JSON.stringify([objectId,nodeId]);
export function ownerGroupCollapsed(objectId,nodeId){return collapsedOwners.has(ownerGroupKey(objectId,nodeId));}
export function setOwnerGroupCollapsed(objectId,nodeId,collapsed){
 const key=ownerGroupKey(objectId,nodeId);if(collapsed)collapsedOwners.add(key);else collapsedOwners.delete(key);
}
export function parameterOutlineGroups(object){
 if(!object?.construction)return {independent:[],advanced:[],owners:[]};
 const graph=object.construction,independent=[],advanced=[],byNode=new Map();
 for(const p of graph.interfaceParameters||[]){
  if(p.visibility==='internal')continue;
  if(!p.owner){(p.visibility==='advanced'?advanced:independent).push(p);continue;}
  if(!graph.nodes.some(n=>n.id===p.owner.nodeId))continue;
  if(!byNode.has(p.owner.nodeId))byNode.set(p.owner.nodeId,[]);
  byNode.get(p.owner.nodeId).push(p);
 }
 const owners=graph.nodes.filter(n=>byNode.has(n.id)).map(n=>({node:n,parameters:byNode.get(n.id)}));
 return {independent,advanced,owners};
}
const ownerAppearance=operationId=>({
 ...Object.fromEntries(PRIMITIVE_DEFINITIONS.map(d=>[d.operationId,{name:d.operationId.endsWith('.box')?'BOX':d.label,icon:(d.objectTypes.find(t=>t.typeId==='rw.geometry.'+d.operationId.split('.').at(-1))||d.objectTypes[0]).icon}])),
 'rw.operation.profile.2d':{name:'PROFILE 2D',icon:'view-2d'},
 'rw.operation.path.2d':{name:'PATH 2D',icon:'draw-path'}
}[operationId]||{name:operationId.split('.').at(-1).replace(/_/g,' ').toUpperCase(),icon:'view-3d'});
export function graphParameterInspector(o,escapeHtml){
 if(!o?.construction)return '';
 const groups=parameterOutlineGroups(o);
 if(!groups.independent.length&&!groups.advanced.length&&!groups.owners.length)return '';
 const render=arr=>arr.map(p=>{
  const driven=isParameterDriven(o.construction,p);
  const editable=p.editable!==false&&!driven;
  const local=authoredParameterValue(o,p);
  const value=driven?effectiveParameterValue(o,p):local;
  const number=['length','angle','scalar','integer'].includes(p.valueType);
  const control=p.valueType==='boolean'?`<input type="checkbox" data-graph-param="${escapeHtml(p.uid)}" ${value?'checked':''} ${editable?'':'disabled'}>`:
   number?`<input type="number" step="${p.valueType==='integer'?'1':'0.05'}" ${p.min==null?'':`min="${p.min}"`} ${p.max==null?'':`max="${p.max}"`} data-graph-param="${escapeHtml(p.uid)}" value="${Number(value)}" ${editable?'':'disabled'}>`:
   `<span class="rw-inspector-complex">${escapeHtml(JSON.stringify(value))}</span>`;
  const lock=driven?`<span class="rw-inspector-locked" title="External override · local ${escapeHtml(String(local))} ${escapeHtml(p.unit||'')}">${toolbarIcon('lock')}</span>`:'';
  return `<div class="rw-inspector-parameter${driven?' is-driven':''}"><label class="rw-inspector-param-label" ${number&&editable?`data-scrub-for="${escapeHtml(p.uid)}"`:''} title="${editable?'Drag to adjust':'External override · local value preserved'}">${escapeHtml(p.label)}</label><div class="rw-inspector-param-value">${lock}${control}<small>${escapeHtml(p.unit||'')}</small></div></div>`;
 }).join('');
 let result='<h3>PARAMETERS</h3><div class="rw-inspector-outline">';
 if(groups.independent.length||groups.advanced.length){
  result+=`<section class="rw-inspector-param-group rw-inspector-user-params"><div class="rw-inspector-group-head rw-inspector-group-static">${toolbarIcon('parameter')}<span>USER PARAMETERS</span><small>${groups.independent.length+groups.advanced.length}</small></div><div class="rw-inspector-group-rows">${render(groups.independent)}${groups.advanced.length?`<details class="rw-inspector-advanced"><summary>ADVANCED · ${groups.advanced.length}</summary>${render(groups.advanced)}</details>`:''}</div></section>`;
 }
 for(const {node,parameters} of groups.owners){
  const info=ownerAppearance(node.operationId),collapsed=ownerGroupCollapsed(o.id,node.id);
  result+=`<details class="rw-inspector-param-group" data-owner-group="${escapeHtml(node.id)}" ${collapsed?'':'open'}><summary class="rw-inspector-group-head" title="Toggle ${escapeHtml(info.name)} parameters"><span class="rw-inspector-fold">${toolbarIcon('chevron-right')}</span>${toolbarIcon(info.icon)}<span class="rw-inspector-owner-name">${escapeHtml(info.name)}</span><small class="rw-inspector-owner-id" title="Graph node ID">${escapeHtml(node.id)}</small><small>${parameters.length}</small></summary><div class="rw-inspector-group-rows">${render(parameters)}</div></details>`;
 }
 return result+'</div>';
}

// Configuration exists only in Construction (Parameter Node), never Geometry Inspector.
export function configureGraphParameter(graph,overrides,payload){
 const next=structuredClone(graph),p=next.interfaceParameters?.find(p=>p.uid===payload.parameterUid);
 if(!p)throw Error('GRAPH_PARAMETER_NOT_FOUND');
 if('label' in payload){if(typeof payload.label!=='string'||!payload.label.trim()||payload.label.length>64)throw Error('GRAPH_PARAMETER_LABEL_INVALID');p.label=payload.label;}
 if('valueType' in payload && payload.valueType!==p.valueType){
  const wired=next.connections.some(c=>next.nodes.some(n=>n.id===c.fromNode&&n.operationId==='rw.operation.input.parameter'&&n.parameters?.parameterUid===p.uid));
  if(wired||p.bindings?.length||Object.hasOwn(overrides||{},p.uid))throw Error('GRAPH_PARAMETER_TYPE_CONNECTED');
  const defaults={scalar:0,length:0,angle:0,integer:0,boolean:false,vector3:[0,0,0],color:[1,1,1]};
  if(!(payload.valueType in defaults))throw Error('GRAPH_PARAMETER_TYPE_UNKNOWN');p.valueType=payload.valueType;p.unit=parameterUnit(p.valueType);p.defaultValue=structuredClone(defaults[p.valueType]);p.min=null;p.max=null;
 }
 if('min' in payload)p.min=payload.min;
 if('max' in payload)p.max=payload.max;
 if(p.min!=null&&p.max!=null&&p.min>p.max)throw Error('GRAPH_PARAMETER_RANGE_INVALID');
 if('defaultValue' in payload)p.defaultValue=payload.defaultValue;
 if('visibility' in payload){if(!['public','advanced','internal'].includes(payload.visibility))throw Error('GRAPH_VISIBILITY_INVALID');p.visibility=payload.visibility;}
 if('editable' in payload){if(typeof payload.editable!=='boolean')throw Error('GRAPH_EDITABLE_INVALID');p.editable=payload.editable;}
 validateParameter(p,p.defaultValue);if(Object.hasOwn(overrides||{},p.uid))validateParameter(p,overrides[p.uid]);
 if(p.owner&&'defaultValue' in payload)setAuthoredParameter(next,overrides||{},p.uid,p.defaultValue);
 return next;
}
