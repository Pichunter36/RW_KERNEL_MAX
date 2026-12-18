import {smartRecipe,validConversion} from '../artist_semantics.js';
/** Explicit generator interface authoring, no implicit rasterization. */
import {FIELD_TYPES,declaredInputs,declaredExports,nodeSignature} from './composite_interface.js';
const validId=s=>typeof s==='string'&&/^[A-Za-z][A-Za-z0-9_.-]{0,63}$/.test(s);
const find=(d,id)=>d.recipe.nodes.find(n=>n.id===id);
const outputType=(d,reg,link)=>nodeSignature(d,reg,find(d,link?.node))?.outputs.find(p=>p.id===link?.port)?.type;
export function exposeFieldInput(d,reg,node,port,id){
 const n=find(d,node),p=nodeSignature(d,reg,n)?.inputs.find(p=>p.id===port),source=n?.inputs[port],existing=declaredInputs(d.recipe);
 if(!FIELD_TYPES.has(p?.type)||!validConversion(smartRecipe(d)?reg.policy:null,outputType(d,reg,source),p.type,source?.conversion))throw Error('Connect a compatible fallback field first.');
 if(!validId(id)||existing.length>=16||existing.some(p=>p.id===id||p.target.node===node&&p.target.port===port))throw Error('Invalid or duplicate field input ID/target (16 maximum).');
 (d.recipe.compositeInputs??=[]).push({id,type:p.type,target:{node,port}});
}
export function exposeFieldExport(d,reg,node,port,id){
 const type=outputType(d,reg,{node,port}),existing=declaredExports(d.recipe);
 if(!FIELD_TYPES.has(type))throw Error('Unsupported semantic export.');
 if(!validId(id)||existing.length+d.recipe.outputs.length>=16||[...existing,...d.recipe.outputs,...d.recipe.nodes].some(p=>p.id===id))throw Error('Invalid or duplicate export ID (16 combined outputs maximum).');
 (d.recipe.compositeExports??=[]).push({id,type,source:{node,port}});
}
export function removeInterfacePort(d,kind,id){
 const key=kind==='input'?'compositeInputs':'compositeExports';if(!d.recipe[key])return;
 d.recipe[key]=d.recipe[key].filter(p=>p.id!==id);if(!d.recipe[key].length)delete d.recipe[key];
}
/** Explicit graph deletion/disconnect removes invalid declaration; Undo restores it. */
export function pruneInterfacePorts(d){
 for(const p of declaredInputs(d.recipe))if(!find(d,p.target.node)?.inputs[p.target.port]?.node)removeInterfacePort(d,'input',p.id);
 for(const p of declaredExports(d.recipe))if(!find(d,p.source.node))removeInterfacePort(d,'export',p.id);
}
export function interfaceTouches(d,ids){return declaredInputs(d.recipe).some(p=>ids.has(p.target.node))||declaredExports(d.recipe).some(p=>ids.has(p.source.node));}
