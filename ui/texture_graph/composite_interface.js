import {AUTHORING_SCHEMA} from '../artist_semantics.js';
/** Exact revision declarations for linked graph authoring.
 * The exact native revision receipt is the authority; the client checks consistency. */
import {outputDefinition} from './outputs.js';
import {controlOperatorLabel} from './pcs_editor.js';
const canonical=v=>JSON.stringify(v,(_,x)=>x&&typeof x==='object'&&!Array.isArray(x)?Object.fromEntries(Object.keys(x).sort().map(k=>[k,x[k]])):x);
const fail=()=>{throw Error('RW_TG_COMPOSITE_INTERFACE_INVALID');};
export const FIELD_TYPES=new Set(['F.float','F.vec2','F.vec3','F.color3','F.color4','F.normalTS','F.mask','F.sdf2','F.height','F.id','S.shape2','S.instances2']);
const validId=s=>typeof s==='string'&&/^[A-Za-z][A-Za-z0-9_.-]{0,63}$/.test(s);
const linkOk=x=>x&&validId(x.node)&&typeof x.port==='string'&&/^[A-Za-z][A-Za-z0-9_.-]{0,65}$/.test(x.port)&&Object.keys(x).length===2;
export const declaredInputs=r=>r.compositeInputs??[];
export const declaredExports=r=>r.compositeExports??[];
export const declaredUniformExports=r=>r.compositeUniformExports??[];
const uniformTypes=new Set(['U.float','U.int','U.bool','U.vec2','U.vec3','U.ivec2','U.color3','U.color4']);
const uniformSourceOk=x=>x&&['edge','input'].includes(x.kind)&&validId(x.nodeId)&&(validId(x.portId)||(typeof x.portId==='string'&&x.portId.startsWith('p.')&&validId(x.portId.slice(2))))&&Object.keys(x).length===3;
export function uniformExportMetadata(row){return Object.fromEntries(Object.entries(row).filter(([k])=>k!=='id'&&k!=='source'));}
const publicParameters=r=>(r.schema==='rw.texture.recipe/0.4'||r.recipeSchema==='rw.texture.recipe/0.4')?r.parameters.filter(p=>p.visibility==='public'):r.parameters;
export function expectedCompositePorts(r){
 const inputs=declaredInputs(r),exports=declaredExports(r),uniform=declaredUniformExports(r);
 if(!Array.isArray(inputs)||!Array.isArray(exports)||inputs.length>16||!Array.isArray(uniform)||r.outputs.length+exports.length+uniform.length>16||uniform.some(p=>!validId(p.id)||!uniformTypes.has(p.type)||typeof p.quantity!=='string'||!uniformSourceOk(p.source)||Object.keys(p).some(k=>!['id','source','type','quantity','unit','default','min','max'].includes(k)))||inputs.some(p=>!validId(p.id)||!FIELD_TYPES.has(p.type)||!linkOk(p.target))||exports.some(p=>!validId(p.id)||!FIELD_TYPES.has(p.type)||!linkOk(p.source)))fail();
 const ins=[{id:'recipe',type:'U.recipeRef'},...publicParameters(r).map(p=>({id:'p.'+p.id,type:p.type})),...inputs.map(p=>({id:'f.'+p.id,type:p.type}))];
 const outs=[...r.outputs.map(o=>({id:o.id,type:outputDefinition(o.semantic)?.type})),...exports.map(p=>({id:p.id,type:p.type})),...uniform.map(p=>({id:p.id,type:p.type}))];
 if(new Set(ins.map(p=>p.id)).size!==ins.length||new Set(outs.map(p=>p.id)).size!==outs.length||new Set(inputs.map(p=>canonical(p.target))).size!==inputs.length||outs.some(p=>!p.type))fail();
 return {inputs:ins,outputs:outs};
}
export const optionalFieldPort=(node,p)=>node.op===CALL&&p.id.startsWith('f.')&&FIELD_TYPES.has(p.type);
export function admitCompositeInterface(receipt){
 const d=receipt?.compositeInterface,r=receipt?.record?.recipe;
 if(d===undefined)return null;
 if(!d||!r||receipt.schema!=='rw.generator.recipeSourceReceipt/1'||!['rw.texture.recipeRevision/1','rw.texture.systemModule/1'].includes(receipt.record.schema)||!/^([a-f0-9]{64})$/.test(receipt.revisionKey)||!['rw.texture.recipe/0.2',AUTHORING_SCHEMA,'rw.texture.recipe/0.4'].includes(r.schema)||r.domain!=='texture2d'||!(receipt.record.schema==='rw.texture.systemModule/1'?validSystemPolicy(receipt.record.contextPolicy,r.tile)&&r.id==='sys_'+receipt.record.moduleId&&r.outputs?.length===0:/^graph_[a-fA-F0-9]{32}$/.test(r.id))||!Array.isArray(r.parameters)||!Array.isArray(r.outputs)||!r.dependencies||d.revisionKey!==receipt.revisionKey||d.name!==receipt.record.name||!Array.isArray(d.inputs)||!Array.isArray(d.outputs)||!Array.isArray(d.parameters)||canonical(d.parameters)!==canonical(publicParameters(r)))fail();
 const {inputs:expectedInputs,outputs:expectedOutputs}=expectedCompositePorts(r);
 if(expectedOutputs.some(o=>!o.type)||canonical(d.inputs)!==canonical(expectedInputs)||canonical(d.outputs)!==canonical(expectedOutputs))fail();
 return JSON.parse(JSON.stringify(d));
}

// Static registry remains unchanged; a call is resolved per dependency, never by op alone.
export const hasLinkedComposite=recipe=>recipe?.nodes?.some(n=>n.op==='recipe.call@1')===true;

export const CALL='recipe.call@1';
const prefix='workspace_recipe_revision_',systemPrefix='system_recipe_revision_';
export const isSystemCall=(recipe,node)=>recipe.dependencies?.[node.inputs?.recipe?.dependency]?.ref?.resourceUid?.startsWith(systemPrefix)===true;
export const validSystemPolicy=(policy,tile)=>['metricAbsoluteClamp','metricPeriodic','domainRelative','fixedDomain'].includes(policy)&&['clamp','wrap'].includes(tile?.boundary)&&Array.isArray(tile.defaultSizeMm)&&tile.defaultSizeMm.length===2&&tile.defaultSizeMm.every(v=>Number.isFinite(v)&&v>=.1&&v<=100000)&&(policy!=='metricAbsoluteClamp'||tile.boundary==='clamp');
export const compositeContextCompatible=(tile,sig)=>{
 if(!sig?.system)return sameTile(tile,sig?.tile);
 if(!validSystemPolicy(sig.contextPolicy,sig.tile)||!validSystemPolicy('metricPeriodic',tile))return false;
 switch(sig.contextPolicy){case 'metricAbsoluteClamp':return tile.boundary==='clamp';case 'metricPeriodic':return true;case 'domainRelative':return tile.boundary===sig.tile.boundary;case 'fixedDomain':return sameTile(tile,sig.tile);default:return false;}
};
export function revisionKeyFor(recipe,node){
 const dep=recipe.dependencies?.[node.inputs?.recipe?.dependency],ref=dep?.ref,expectedPrefix=isSystemCall(recipe,node)?systemPrefix:prefix;
 if(dep?.kind!=='RECIPE'||ref?.scope!=='SELF'||ref.acceptedRevision!==1||dep.imageOperations?.length||typeof ref.resourceUid!=='string'||!ref.resourceUid.startsWith(expectedPrefix)||!/^([a-f0-9]{64})$/.test(ref.resourceUid.slice(expectedPrefix.length)))throw Error('Invalid exact Recipe pin');
 return ref.resourceUid.slice(expectedPrefix.length);
}
export function compositeSignature(receipt){
 const d=admitCompositeInterface(receipt);if(!d)throw Error('Composite interface unavailable');
 const r=receipt.record.recipe;
 return {id:CALL,...(receipt.record.schema==='rw.texture.systemModule/1'?{system:true,contextPolicy:receipt.record.contextPolicy}:{}),recipeSchema:r.schema,revisionKey:d.revisionKey,name:d.name,tile:JSON.parse(JSON.stringify(r.tile)),recipeId:r.id,semantics:(receipt.record.schema==='rw.texture.systemModule/1'?`System module · ${receipt.record.contextPolicy} · `:'Exact saved revision · ')+d.revisionKey.slice(0,12),inputs:d.inputs.map(p=>p.id==='recipe'?p:{...d.parameters.find(x=>'p.'+x.id===p.id),...p}),outputs:d.outputs.map(p=>{const u=declaredUniformExports(r).find(x=>x.id===p.id);return u?{...p,...uniformExportMetadata(u)}:p;})};
}
export function nodeSignature(d,registry,node){
 if(!node)return undefined;
 if(d.recipe.schema==='rw.texture.recipe/0.4'&&node.op.startsWith('control.')&&d.pcsEditorView){
  const inputs=d.pcsEditorView.controls.filter(p=>p.nodeId===node.id).map(p=>({...p,id:p.portId}));
  const outputs=d.pcsEditorView.outputs.filter(p=>p.nodeId===node.id).map(p=>({...p,id:p.portId,label:'Value'}));
  for(const p of d.pcsEditorView.fieldOutputs??[])if(p.nodeId===node.id)outputs.push({...p,id:p.portId,label:'Field'});
  return {id:node.op,name:controlOperatorLabel(node.op),inputs,outputs};
 }
 if(node.op!==CALL){const sig=registry.get(node.op);return sig&&d.recipe.schema!==AUTHORING_SCHEMA&&d.recipe.schema!=='rw.texture.recipe/0.4'&&registry.policy?.dualShapes?.includes(node.op)?{...sig,outputs:sig.outputs.filter(p=>p.id!=='mask')}:sig;}
 try{const sig=registry.composites?.get(revisionKeyFor(d.recipe,node));if(!sig||!!sig.system!==isSystemCall(d.recipe,node))return undefined;
  if(d.recipe.schema==='rw.texture.recipe/0.4'&&d.pcsEditorView)return {...sig,outputs:sig.outputs.map(p=>{const row=d.pcsEditorView.outputs.find(r=>r.nodeId===node.id&&r.portId===p.id);return row?{...p,...row,id:p.id}:p;})};
  return sig;
 }catch{return undefined;}
}
export const sameTile=(a,b)=>canonical(a)===canonical(b);
// Resolve only direct call interfaces; native Host independently resolves and verifies full closure.
export async function resolveGraphInterfaces(recipe,invoke){
 const calls=recipe.nodes.filter(n=>n.op===CALL),keys=[...new Set(calls.map(n=>(isSystemCall(recipe,n)?'system_':'custom_')+revisionKeyFor(recipe,n)))];
 if(keys.length>64)throw Error('Recipe dependency limit (64)');
 const result=new Map();for(const id of keys){const key=id.slice(7),receipt=await invoke('rw_generator_recipe_source',{id});if(receipt?.revisionKey!==key)throw Error('Exact Recipe revision mismatch');const sig=compositeSignature(receipt);if((recipe.schema==='rw.texture.recipe/0.4')!==(sig.recipeSchema==='rw.texture.recipe/0.4')||!!sig.system!==id.startsWith('system_')||!compositeContextCompatible(recipe.tile,sig)||result.has(key))throw Error('Recipe provider, Tile or Boundary differs');result.set(key,sig);}
 return result;
}
