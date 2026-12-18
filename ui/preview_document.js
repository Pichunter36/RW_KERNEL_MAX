/**
 * Browser-only disposable Document preview.
 * Native/Tauri commands continue to use the single Rust Document authority.
 * This module has no persistence, no Undo authority and no filesystem access.
 * Catalogs are requested per command to respect dynamic provider changes.
 */
import {PRIMITIVE_OPERATION_BY_TYPE,PRIMITIVE_OBJECT_TYPES} from './primitive_registry.generated.js';
import {setAuthoredParameter,parameterNode} from './owned_parameter.js';
import {exposeGraphParameter,defineGraphParameter,bindGraphParameter,validateParameter,resolveGraphParameters,configureGraphParameter} from './graph_parameters.js';
import {defaultGeometryGraph,defaultPrimitiveGraph,defaultParametricPipeGraph,defaultDoorHandleGraph,applyPreviewCommand,previewEvaluatedDimensions} from './construction_model.js';
import {PIPE_PROFILE} from './profile_geometry.js';

export function createPreviewDocumentDispatcher({getScene,getTypeCatalog,getOperationCatalog,invoke}){
 if(typeof getScene!=='function'||typeof getTypeCatalog!=='function'||typeof getOperationCatalog!=='function')throw Error('PREVIEW_DOCUMENT_CONTEXT_REQUIRED');
const primitiveOpForType=typeId=>PRIMITIVE_OPERATION_BY_TYPE[typeId];
const graphForQuickCreate=(descriptor,kind)=>{
 const typeCatalog=getTypeCatalog();
 const op=primitiveOpForType(descriptor.typeId);
 if(op){const graph=defaultPrimitiveGraph(op);
  const preset=PRIMITIVE_OBJECT_TYPES.find(t=>t.typeId===descriptor.typeId);
  const node=graph.nodes.find(n=>n.id==='primitive');
  for(const [id,value] of Object.entries(preset?.overrides||{})){
   node.parameters[id]=value;
   const owner=graph.interfaceParameters.find(p=>p.owner?.nodeId==='primitive'&&p.owner?.parameterId===id);
   if(owner)owner.defaultValue=value;
  }
  return graph;
 }
 return kind==='revolve'?defaultParametricPipeGraph():kind==='sweep2d'?defaultDoorHandleGraph():defaultGeometryGraph();
};
const localScene=()=>JSON.parse(JSON.stringify(getScene()));
const nativeOrFallback=async(cmd)=>{if(invoke)return await invoke('editor_dispatch',{command:cmd});if(cmd.id.startsWith('history.'))throw Error('UNDO_REQUIRES_NATIVE_DOCUMENT');const s=localScene();const typeCatalog=getTypeCatalog(),operationCatalog=getOperationCatalog();let target=s.objects.find(o=>o.id===cmd.target);if(cmd.id==='document.new'){s.objects=[];s.objectNodes=[];s.selected=null;s.selectedIds=[];}
else if(cmd.id==='selection.set'){s.selectedIds=[...new Set(cmd.payload.ids)].filter(id=>s.objects.some(o=>o.id===id));s.selected=s.selectedIds.at(-1)||null;return s;}
else if(cmd.id.startsWith('object.uv_authored_'))throw Error('RW_UV182_REQUIRES_NATIVE_DOCUMENT');
else if(cmd.id==='object.uv_mikk_generate')throw Error('RW_MIKK190_REQUIRES_NATIVE_DOCUMENT');
else if(cmd.id.startsWith('object.uv_qa_'))throw Error('RW_UV181_QA_REQUIRES_NATIVE_DOCUMENT');
else if(cmd.id==='graph.direct_primitive_form')throw Error('DIRECT_FORM_REQUIRES_NATIVE_DOCUMENT');
else if(cmd.id==='object.transform_batch'){for(const item of cmd.payload.items){const o=s.objects.find(v=>v.id===item.id);if(o)Object.assign(o,{position:item.position,rotation:item.rotation,scale:item.scale});}}
else if(cmd.id==='object.duplicate_batch'){const newIds=[];for(const id of cmd.payload.ids){const obj=s.objects.find(v=>v.id===id);if(!obj)continue;const index=Math.max(0,...s.objects.map(o=>Number(o.id.slice(4))||0))+1;const nid='obj_'+String(index).padStart(4,'0');s.objects.push({...structuredClone(obj),id:nid,name:obj.name+' Copy'});newIds.push(nid);}s.selectedIds=newIds;s.selected=newIds.at(-1)||null;}
else if(cmd.id==='object.create'){
 const descriptor=typeCatalog.find(t=>t.typeId===cmd.payload?.typeId);if(!descriptor)throw Error('PROVIDER_NOT_AVAILABLE');
 const index=Math.max(0,...s.objects.map(o=>Number((o.id||'').slice(4))||0))+1,id='obj_'+String(index).padStart(4,'0');
 const kind=descriptor.previewKind||'unavailable',dimensions=descriptor.previewDimensions||null;
 const content=dimensions?{assetId:'asset_'+index,dimensions:[...dimensions],...(kind==='revolve'?{profile:structuredClone(PIPE_PROFILE),segments:48}:{})}:{};
 s.objects.push({id,name:descriptor.label,kind,typeId:descriptor.typeId,providerId:descriptor.providerId,
  providerAvailable:true,providerStatus:'available',capabilities:descriptor.capabilities,payload:content,parent:null,visible:true,
  position:[0,0,0],rotation:[0,0,0],scale:[1,1,1],pivot:[0,0,0],dimensions,
  construction:dimensions?graphForQuickCreate(descriptor,kind):null,graphParameterValues:{},displayColor:[.58,.60,.63],geometryAsset:dimensions?'asset_'+index:null});
 if(dimensions)s.objectNodes.push({id:id+':source',name:'Parametric Source',kind:'source',parent:null,enabled:true},{id:id+':output',name:'Output Mesh',kind:'output',parent:id+':source',enabled:true});
 s.selected=id;s.selectedIds=[id];
}
else if(cmd.id==='graph.expose_parameter'){
 if(!target?.construction)throw Error('CONSTRUCTION_NOT_SUPPORTED');target.construction=exposeGraphParameter(target.construction,operationCatalog,cmd.payload);
}
else if(cmd.id==='graph.define_parameter'){
 if(!target?.construction)throw Error('CONSTRUCTION_NOT_SUPPORTED');
 target.construction=defineGraphParameter(target.construction,cmd.payload);
}
else if(cmd.id==='graph.set_presentation'){
 const p=target?.construction?.interfaceParameters?.find(p=>p.uid===cmd.payload.parameterUid);if(!p)throw Error('GRAPH_PARAMETER_NOT_FOUND');
 if(!['public','advanced','internal'].includes(cmd.payload.visibility)||typeof cmd.payload.editable!=='boolean')throw Error('GRAPH_VISIBILITY_INVALID');
 p.visibility=cmd.payload.visibility;p.editable=cmd.payload.editable;
}
else if(cmd.id==='graph.rename_parameter'){
 const p=target?.construction?.interfaceParameters?.find(p=>p.uid===cmd.payload.parameterUid);
 if(!p)throw Error('GRAPH_PARAMETER_NOT_FOUND');const label=cmd.payload.label;
 if(typeof label!=='string'||!label.trim()||label.length>64)throw Error('GRAPH_PARAMETER_LABEL_INVALID');p.label=label;
}
else if(cmd.id==='graph.bind_parameter'){
 if(!target?.construction)throw Error('CONSTRUCTION_NOT_SUPPORTED');
 target.construction=bindGraphParameter(target.construction,operationCatalog,target.graphParameterValues,cmd.payload);
 target.dimensions=previewEvaluatedDimensions({...target,construction:resolveGraphParameters(target.construction,target.graphParameterValues)});
 target.geometryAsset='asset_gp_'+target.id+'_'+(s.revision+1);target.payload.assetId=target.geometryAsset;
}
else if(cmd.id==='graph.set_parameter'){
 const entry=target?.construction?.interfaceParameters?.find(p=>p.uid===cmd.payload.parameterUid);if(!entry)throw Error('GRAPH_PARAMETER_NOT_FOUND');
 if(entry.editable===false)throw Error('PARAMETER_NOT_EDITABLE');validateParameter(entry,cmd.payload.value);target.graphParameterValues??={};setAuthoredParameter(target.construction,target.graphParameterValues,entry.uid,cmd.payload.value);
 target.dimensions=previewEvaluatedDimensions({...target,construction:resolveGraphParameters(target.construction,target.graphParameterValues)});
 target.geometryAsset='asset_gp_'+target.id+'_'+(s.revision+1);target.payload.assetId=target.geometryAsset;
}
else if(cmd.id==='graph.remove_parameter'){
 if(!target?.construction?.interfaceParameters?.some(p=>p.uid===cmd.payload.parameterUid))throw Error('GRAPH_PARAMETER_NOT_FOUND');
 const owned=target.construction.interfaceParameters.find(p=>p.uid===cmd.payload.parameterUid&&p.owner);
 if(owned){const visual=parameterNode(target.construction,owned.uid);if(visual)visual.hiddenInGraph=true;else throw Error('GRAPH_PARAMETER_NODE_NOT_EXPOSED');}
 else {target.construction.interfaceParameters=target.construction.interfaceParameters.filter(p=>p.uid!==cmd.payload.parameterUid);delete target.graphParameterValues?.[cmd.payload.parameterUid];}
 if(!owned){
 const lost=target.construction.nodes.filter(n=>n.operationId==='rw.operation.input.parameter'&&n.parameters.parameterUid===cmd.payload.parameterUid).map(n=>n.id);
 target.construction.nodes=target.construction.nodes.filter(n=>!lost.includes(n.id));
 target.construction.connections=target.construction.connections.filter(c=>!lost.includes(c.fromNode)&&!lost.includes(c.toNode));
 }
 target.dimensions=previewEvaluatedDimensions({...target,construction:resolveGraphParameters(target.construction,target.graphParameterValues)});
 target.geometryAsset='asset_gp_'+target.id+'_'+(s.revision+1);target.payload.assetId=target.geometryAsset;
}
else if(cmd.id==='graph.configure_parameter'){if(!target?.construction)throw Error('CONSTRUCTION_NOT_SUPPORTED');target.construction=configureGraphParameter(target.construction,target.graphParameterValues||{},cmd.payload);target.dimensions=previewEvaluatedDimensions(target);target.geometryAsset='asset_gp_'+target.id+'_'+(s.revision+1);target.payload.assetId=target.geometryAsset;}
else if(cmd.id.startsWith('construction.')){
 if(!target?.construction)throw Error('CONSTRUCTION_NOT_SUPPORTED');
 if(cmd.id==='construction.set_parameter'&&(target.construction.interfaceParameters||[]).some(p=>p.bindings.some(b=>b.nodeId===cmd.payload.nodeId&&b.parameterId===cmd.payload.parameter)))throw Error('PARAMETER_EXPOSED_USE_INSPECTOR');
 target.construction=applyPreviewCommand(target.construction,cmd.id,cmd.payload||{},operationCatalog);
 if(['construction.remove_node','construction.remove_nodes','construction.reset'].includes(cmd.id)){
  for(const param of target.construction.interfaceParameters||[]){param.bindings=param.bindings.filter(b=>{
   const node=target.construction.nodes.find(n=>n.id===b.nodeId);if(!node)return false;
   const op=operationCatalog.operations.find(x=>x.operationId===node.operationId);
   return !op||op.parameters.some(field=>field.id===b.parameterId);
  })}
  target.construction.interfaceParameters=(target.construction.interfaceParameters||[]).filter(p=>!p.owner||target.construction.nodes.some(n=>n.id===p.owner.nodeId));
  const valid=new Set((target.construction.interfaceParameters||[]).map(p=>p.uid));
  for(const uid of Object.keys(target.graphParameterValues||{}))if(!valid.has(uid))delete target.graphParameterValues[uid];
 }
 
 target.dimensions=previewEvaluatedDimensions(target);
 target.kind=target.dimensions?(typeCatalog.find(t=>t.typeId===target.typeId)?.previewKind||'box'):'unavailable';
 s.objectNodes=s.objectNodes.filter(n=>!n.id.startsWith(target.id+':'));
 for(const node of target.construction.nodes){const descriptor=operationCatalog.operations.find(op=>op.operationId===node.operationId);
  s.objectNodes.push({id:target.id+':'+node.id,name:descriptor?.label||node.operationId,kind:'operation',parent:null,enabled:descriptor?.available!==false});}
}
else if(cmd.id==='object.select'){if(!target)throw Error('OBJECT_NOT_FOUND');s.selected=target.id;}
else if(cmd.id==='object.delete'){if(!target)throw Error('OBJECT_NOT_FOUND');s.objects=s.objects.filter(o=>o.id!==target.id);s.objectNodes=s.objectNodes.filter(n=>!n.id.startsWith(target.id+':'));s.selected=s.objects[0]?.id||null;}
else if(cmd.id==='object.duplicate'){if(!target)throw Error('OBJECT_NOT_FOUND');const index=Math.max(0,...s.objects.map(o=>Number((o.id||'').slice(4))||0))+1;const id='obj_'+String(index).padStart(4,'0');s.objects.push({...target,id,name:target.name+' Copy',position:[target.position[0]+15,...target.position.slice(1)]});s.objectNodes.push({id:id+':source',name:'Parametric Source',kind:'source',parent:null,enabled:true},{id:id+':output',name:'Output Mesh',kind:'output',parent:id+':source',enabled:true});s.selected=id;}
else if(cmd.id==='object.rename'){if(!target)throw Error('OBJECT_NOT_FOUND');target.name=cmd.payload.name;}
else if(cmd.id==='object.set_display_color'){if(!target)throw Error('OBJECT_NOT_FOUND');const c=cmd.payload?.color;if(!Array.isArray(c)||c.length!==3||c.some(v=>!Number.isFinite(v)||v<0||v>1))throw Error('INVALID_COLOR');target.displayColor=[...c];}
else if(cmd.id==='object.set_position'){if(!target)throw Error('OBJECT_NOT_FOUND');target.position=cmd.payload.position;}
else if(cmd.id==='object.set_rotation'){if(!target)throw Error('OBJECT_NOT_FOUND');target.rotation=cmd.payload.rotation;}
else if(cmd.id==='object.set_scale'){if(!target)throw Error('OBJECT_NOT_FOUND');target.scale=cmd.payload.scale;}
else if(cmd.id==='object.set_parent'){if(!target)throw Error('OBJECT_NOT_FOUND');let p=cmd.payload?.parent;if(p===target.id)throw Error('PARENT_CYCLE');let seen=new Set([target.id]);while(p){if(seen.has(p))throw Error('PARENT_CYCLE');seen.add(p);const candidate=s.objects.find(o=>o.id===p);if(!candidate)throw Error('PARENT_NOT_FOUND');p=candidate.parent;}target.parent=cmd.payload.parent||null;}
else if(cmd.id==='object.set_pivot'){if(!target)throw Error('OBJECT_NOT_FOUND');target.pivot=cmd.payload.pivot;}
else if(cmd.id==='object.set_transform'){if(!target)throw Error('OBJECT_NOT_FOUND');target.position=cmd.payload.position;target.rotation=cmd.payload.rotation;target.scale=cmd.payload.scale;}
else if(cmd.id==='object.toggle_visibility'){if(!target)throw Error('OBJECT_NOT_FOUND');target.visible=!target.visible;}
if(cmd.id!=='object.select'&&cmd.id!=='selection.set')s.revision++;return s;};

return nativeOrFallback;
}
