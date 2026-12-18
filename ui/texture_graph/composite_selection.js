/** Typed dependency-cut authoring. Native publication remains the sole execution authority. */
import {newDraft,makeId,findNode,findOutput,portType,posOf,removeNodes,pruneDependencies,addComposite,connect,branchRecipe,linkCompatible,setConversionChannel,inheritsBoundary,canAuthorOperator,retiredArtistOperator} from './model.js';
import {CALL,nodeSignature,sameTile,FIELD_TYPES,declaredInputs,declaredExports,expectedCompositePorts,optionalFieldPort} from './composite_interface.js';
import {defaultSemantic,outputDefinition} from './outputs.js';
import {interfaceTouches} from './composite_ports.js';
import {smartRecipe,implicitUV,effectiveLocal,localUniform} from '../artist_semantics.js';
const copy=v=>JSON.parse(JSON.stringify(v));
const canonical=v=>JSON.stringify(v,(_,x)=>x&&typeof x==='object'&&!Array.isArray(x)?Object.fromEntries(Object.keys(x).sort().map(k=>[k,x[k]])):x);
const sourceKey=s=>JSON.stringify([s.node,s.port]);
function consumers(d,ids){
 const result=[];
 for(const n of d.recipe.nodes)if(!ids.has(n.id))for(const [port,source] of Object.entries(n.inputs))if(ids.has(source.node))result.push({target:n.id,port,source:copy(source)});
 for(const o of d.recipe.outputs)if(ids.has(o.source?.node))result.push({target:o.id,port:'source',source:copy(o.source)});
 return result;
}
function validName(name){if(typeof name!=='string'||!name.trim()||Array.from(name.trim()).length>160||/[\u0000-\u001f\u007f-\u009f]/.test(name))throw Error('Enter a Composite name (1–160 characters).');return name.trim();}
/** Export only boundary fields. Output nodes stay in the parent, including selected ones. */
export function extractCompositeSelection(d,reg,selection,name,{extended=false}={}){
 name=validName(name);
 const ids=new Set(selection.filter(id=>findNode(d,id)));
 if(!ids.size)throw Error('Select at least one operator.');
 if(interfaceTouches(d,ids))throw Error('Selection includes an existing public interface endpoint. Remove its declaration or publish the entire graph.');
 for(const id of selection){const o=findOutput(d,id);if(!ids.has(id)&&(!o||!ids.has(o.source?.node)))throw Error('Selected Output must be connected to a selected operator.');}
 const links=consumers(d,ids),exports=new Map(),incoming=[],fallback=new Set();
 // Prefer existing output semantics/encoding to generic exports (notably physical Height).
 const priority=l=>{const out=findOutput(d,l.target);return out?.semantic==='height'?2:out?1:0;};
 for(const l of [...links].sort((a,b)=>priority(b)-priority(a))){
  const key=sourceKey(l.source),type=portType(d,reg,l.source.node,l.source.port),out=findOutput(d,l.target),semantic=l.source.conversion?defaultSemantic(type):out?.semantic??defaultSemantic(type),def=outputDefinition(semantic);
  const raw=!def||def.type!==type;if(raw&&(!extended||!FIELD_TYPES.has(type)))throw Error('Unsupported Composite boundary type: '+(type??'unknown')+'. Expose a supported texture field first.');
  if(!exports.has(key)){
   if(exports.size>=16)throw Error('Composite output limit (16)');
   const base=raw?'field_'+l.source.port.slice(0,48):semantic;let id=base,index=2;while(findNode(d,id)||[...exports.values()].some(e=>e.id===id))id=base+'_'+index++;
   exports.set(key,raw?{id,type,source:{node:l.source.node,port:l.source.port}}:{id,semantic,encoding:l.source.conversion?def.encoding:out?.encoding??def.encoding,source:{node:l.source.node,port:l.source.port}});
  }
 }
 if(!exports.size)throw Error('Selection has no exported field. Connect a Texture Output or an external consumer first.');
 const needed=new Set(),active=new Set(),params=new Set();
 function visit(id,inFallback=false){
  if(active.has(id))throw Error('Composite selection contains a cycle.');
  if(inFallback&&ids.has(id))throw Error('Selection is not a closed dependency cut: a fallback depends on a selected node.');
  if(needed.has(id))return;
  if(!ids.has(id)){if(!extended)throw Error('Selection has external field inputs. Include all upstream operators.');fallback.add(id);inFallback=true;}
  const n=findNode(d,id),sig=nodeSignature(d,reg,n);if(!sig)throw Error('Unavailable operator: '+id);if(retiredArtistOperator(sig.id)||sig.artistRetired===true)throw Error("Retired Mask Shape: use Shape with Mask output");
  active.add(id);
  for(const p of sig.inputs){const v=n.inputs[p.id];if(!v&&(optionalFieldPort(n,p)||smartRecipe(d)&&(implicitUV(sig,p.id)||inheritsBoundary(d,p)||effectiveLocal(sig,p.id)!==undefined)))continue;if(!v)throw Error('Missing input: '+id+' / '+p.id);
   if(v.local?.param)params.add(v.local.param);if(v.node){if(!linkCompatible(d,reg,v,p.type))throw Error('Incompatible input: '+id+' / '+p.id);if(!inFallback&&!ids.has(v.node)&&extended){if(incoming.length>=16)throw Error('Composite field input limit (16)');incoming.push({id:'input_'+(incoming.length+1),type:p.type,target:{node:id,port:p.id},source:copy(v)});}visit(v.node,inFallback);}
   else if(v.param){const param=d.recipe.parameters.find(x=>x.id===v.param);if(!param||param.type!==(smartRecipe(d)?localUniform(p.type)??p.type:p.type))throw Error('Missing or incompatible parameter: '+v.param);params.add(v.param);}
   else if(v.dependency){if(!d.recipe.dependencies[v.dependency])throw Error('Missing dependency: '+v.dependency);}
   else if(!Object.hasOwn(v,'value'))throw Error('Invalid input: '+id+' / '+p.id);
  }
  active.delete(id);needed.add(id);
 }
 for(const e of exports.values())visit(e.source.node);
 if([...ids].some(id=>!needed.has(id)))throw Error('Selection contains operators unused by exported fields. Deselect them.');
 const draft=newDraft();draft.settings=copy(d.settings);draft.recipe.tile=copy(d.recipe.tile);draft.recipe.presentation.name=name;
 draft.recipe.nodes=copy(d.recipe.nodes.filter(n=>needed.has(n.id)));draft.recipe.parameters=copy(d.recipe.parameters.filter(p=>params.has(p.id)));draft.recipe.dependencies=copy(d.recipe.dependencies);pruneDependencies(draft);
 const x=Math.min(...[...ids].map(id=>posOf(d,id)[0])),y=Math.min(...[...ids].map(id=>posOf(d,id)[1]));
 // Keep authored positions intact; normalization could exceed native position bounds.
 for(const id of needed){draft.recipe.presentation.nodePositions[id]=copy(posOf(d,id));const label=d.recipe.presentation.nodeLabels[id];if(label!==undefined)draft.recipe.presentation.nodeLabels[id]=label;}
 draft.recipe.outputs=[...exports.values()].filter(o=>o.semantic);
 const raw=[...exports.values()].filter(o=>o.type);if(raw.length)draft.recipe.compositeExports=raw;
 if(incoming.length)draft.recipe.compositeInputs=incoming.map(({source,...p})=>p);
 // Standalone PROCEDURAL still needs a real texture output; use existing diagnostic preview adapter if necessary.
 if(!draft.recipe.outputs.length){const branch=branchRecipe(draft,reg,raw[0].source),used=new Set(draft.recipe.nodes.map(n=>n.id)),mapping=new Map();for(const n of branch.nodes.filter(n=>!needed.has(n.id))){let id=n.id;while(used.has(id))id+='x';used.add(id);mapping.set(n.id,id);}for(const n of branch.nodes.filter(n=>!needed.has(n.id))){n.id=mapping.get(n.id);for(const v of Object.values(n.inputs))if(v.node&&mapping.has(v.node))v.node=mapping.get(v.node);draft.recipe.nodes.push(n);draft.recipe.presentation.nodePositions[n.id]=[Math.min(10000000,x+420),Math.min(10000000,y+155*draft.recipe.nodes.length%620)];}const o=branch.outputs[0];if(mapping.has(o.source.node))o.source.node=mapping.get(o.source.node);o.id='diagnosticPreview';while(used.has(o.id)||raw.some(p=>p.id===o.id))o.id+='x';draft.recipe.outputs=[o];}
 if(draft.recipe.outputs.length+raw.length>16||draft.recipe.nodes.length>256)throw Error('Composite expanded authoring count limit');
 draft.recipe.outputs.forEach((o,i)=>draft.outputPositions[o.id]=[0,i*110]);
 const parentDeps=new Set(d.recipe.nodes.filter(n=>!ids.has(n.id)).flatMap(n=>Object.values(n.inputs).map(v=>v.dependency).filter(Boolean)));
 return {draft,ids:[...ids],incoming,exportIds:[...exports.values()].map(o=>o.id),fallbackCount:fallback.size,links:links.map(l=>({...l,output:exports.get(sourceKey(l.source)).id})),origin:[x,y],before:canonical(d),canReplace:parentDeps.size<64};
}
/** Port IDs are public interface names; remap every captured consumer together. */
export function nameCompositeExports(extraction,names){
 const r=extraction.draft.recipe,outputs=[...r.outputs,...declaredExports(r)].filter(o=>extraction.exportIds?.includes(o.id)??true),ids=new Set(r.nodes.map(n=>n.id));
 if(!Array.isArray(names)||names.length!==outputs.length||names.some(n=>typeof n!=="string"||!/^[A-Za-z][A-Za-z0-9_.-]{0,63}$/.test(n)||ids.has(n))||new Set(names).size!==names.length||names.some(n=>r.outputs.some(o=>!outputs.includes(o)&&o.id===n)))throw Error('Export names must be unique ASCII IDs (1–64 characters), not operator IDs.');
 const rename=new Map(outputs.map((o,i)=>[o.id,names[i]]));
 for(const o of outputs)o.id=rename.get(o.id);
 extraction.draft.outputPositions=Object.fromEntries(r.outputs.map((o,i)=>[o.id,[0,i*110]]));
 extraction.exportIds=names.slice();
 for(const l of extraction.links)l.output=rename.get(l.output);
 return extraction;
}
/** Verify the actual immutable source before graph mutation, not just a catalog row. */
export function verifySelectionPublication(extraction,record,sig){
 const expected=copy(extraction.draft.recipe);delete expected.presentation;
 if(record?.schema!=='rw.texture.recipeRevision/1'||record.name!==extraction.draft.recipe.presentation.name||canonical(record.recipe)!==canonical(expected)||sig?.recipeId!==expected.id||!sameTile(sig.tile,expected.tile)||canonical(sig.outputs)!==canonical(expectedCompositePorts(expected).outputs)||canonical(sig.inputs.map(({id,type})=>({id,type})))!==canonical(expectedCompositePorts(expected).inputs))throw Error('Published Composite source differs from selection. Parent graph unchanged.');
}
export function replaceCompositeSelection(d,reg,extraction,record,sig){
 if(canonical(d)!==extraction.before)throw Error('Parent graph changed. Reopen selection dialog.');
 if(!extraction.canReplace)throw Error('Parent dependency limit (64)');
 verifySelectionPublication(extraction,record,sig);
 removeNodes(d,extraction.ids);pruneDependencies(d);
 const id=addComposite(d,sig,extraction.origin),node=findNode(d,id);
 for(const p of extraction.draft.recipe.parameters)node.inputs['p.'+p.id]={param:p.id};
 for(const p of extraction.incoming??[]){connect(d,reg,p.source,id,'f.'+p.id);if(p.source.conversion?.channel)setConversionChannel(d,reg,id,'f.'+p.id,p.source.conversion.channel);}
 for(const link of extraction.links){connect(d,reg,{node:id,port:link.output},link.target,link.port);if(link.source.conversion?.channel)setConversionChannel(d,reg,link.target,link.port,link.source.conversion.channel);}
 return id;
}
/** Explicit unlink. No publication or catalog modification. Caller uses one session transaction. */
export function expandComposite(d,reg,id,record,sig){
 const node=findNode(d,id),old=nodeSignature(d,reg,node),r=record?.recipe;
 if(node?.op!==CALL||!old||old.revisionKey!==sig.revisionKey||record?.schema!=='rw.texture.recipeRevision/1'||record.name!==sig.name||r?.id!==sig.recipeId||!sameTile(d.recipe.tile,r.tile)||canonical(old.inputs)!==canonical(sig.inputs)||canonical(old.outputs)!==canonical(sig.outputs)||canonical(r.parameters)!==canonical(sig.inputs.filter(p=>p.id.startsWith('p.')).map(p=>({...p,id:p.id.slice(2)})))||canonical(expectedCompositePorts(r).outputs)!==canonical(sig.outputs)||canonical(expectedCompositePorts(r).inputs)!==canonical(sig.inputs.map(({id,type})=>({id,type}))))throw Error('Exact source no longer matches linked node.');
 if(interfaceTouches(d,new Set([id])))throw Error('This call is part of the parent public interface. Remove that declaration before Expand.');
 if(r.nodes.some(n=>!canAuthorOperator(d,n.op)))throw Error('Retired Mask Shape: use Shape with Mask output');
 if(d.recipe.nodes.length-1+r.nodes.length>256)throw Error('Expanded authoring node limit (256)');
 const links=consumers(d,new Set([id])),exports=[...r.outputs,...declaredExports(r)];
 // One explicit conversion can survive an inline boundary; two cannot be silently collapsed.
 for(const l of links){const out=exports.find(o=>o.id===l.source.port);if(!out)throw Error('Exact source output missing');if(out.source.conversion&&l.source.conversion)throw Error('Expand would compose two conversion policies. Keep the exact module reference.');}
 for(const p of declaredInputs(r)){const link=node.inputs['f.'+p.id];if(link&&!linkCompatible(d,reg,link,p.type))throw Error('Invalid external field binding');}
 const origin=posOf(d,id),bindings=new Map(r.parameters.map(p=>[p.id,copy(node.inputs['p.'+p.id]??{value:p.default})]));
 const ids=new Map(r.nodes.map(n=>[n.id,makeId('n_')]));
 const fieldBindings=new Map(declaredInputs(r).filter(p=>node.inputs['f.'+p.id]).map(p=>[sourceKey(p.target),copy(node.inputs['f.'+p.id])]));
 removeNodes(d,[id]);pruneDependencies(d);
 const deps=new Map();for(const [k,v] of Object.entries(r.dependencies)){
  let key=Object.keys(d.recipe.dependencies).find(j=>canonical(d.recipe.dependencies[j])===canonical(v));
  if(!key){key=makeId('dep_');d.recipe.dependencies[key]=copy(v);}deps.set(k,key);
 }
 const remap=s=>{if(!ids.has(s.node))throw Error('Invalid exact source link');return {...s,node:ids.get(s.node)};};
 for(const [i,n] of r.nodes.entries()){
  const next=copy(n);next.id=ids.get(n.id);
  for(const [p,v] of Object.entries(next.inputs)){
   if(fieldBindings.has(sourceKey({node:n.id,port:p}))){
    const {local:unused,...link}=fieldBindings.get(sourceKey({node:n.id,port:p}));
    // The fallback belongs to the child socket, not the public call socket.
    const retained=v.local;if(retained?.param&&!bindings.has(retained.param))throw Error('Invalid retained parameter');
    next.inputs[p]={...link,...(retained?{local:copy(retained.param?bindings.get(retained.param):retained)}:{})};
   }else if(v.node){next.inputs[p]=remap(v);if(v.local?.param){if(!bindings.has(v.local.param))throw Error('Invalid retained parameter');next.inputs[p].local=copy(bindings.get(v.local.param));}}
   else if(v.param){if(!bindings.has(v.param))throw Error('Invalid exact source parameter');next.inputs[p]=copy(bindings.get(v.param));}
   else if(v.dependency){if(!deps.has(v.dependency))throw Error('Invalid exact source dependency');next.inputs[p]={dependency:deps.get(v.dependency)};}
  }
  d.recipe.nodes.push(next);d.recipe.presentation.nodePositions[next.id]=[Math.max(-10000000,Math.min(10000000,origin[0]+i%5*210)),Math.max(-10000000,Math.min(10000000,origin[1]+Math.floor(i/5)*155))];
  if(!nodeSignature(d,reg,next))throw Error('Unavailable source operator: '+next.op);
 }
 for(const l of links){const out=exports.find(o=>o.id===l.source.port),policy=out.source.conversion??l.source.conversion;connect(d,reg,remap(out.source),l.target,l.port);const result=findOutput(d,l.target)?.source??findNode(d,l.target)?.inputs[l.port];if(result?.conversion?.policy!==policy?.policy)throw Error('Expand would change the conversion policy');if(policy?.channel)setConversionChannel(d,reg,l.target,l.port,policy.channel);}
 pruneDependencies(d);return [...ids.values()];
}
