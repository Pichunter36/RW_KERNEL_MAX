/** Read-only source census. Native execution and per-operator math proofs are separate. */
import {readFileSync,writeFileSync} from 'node:fs';
import {resolve,dirname,join} from 'node:path';
import {fileURLToPath} from 'node:url';
import {MATERIAL_NODE_REGISTRY,materialNode} from '../ui/material_editor/services/material_node_registry.js';
import {PCS_CONTROL_AUTHORING} from '../ui/artist_semantic_rules.generated.js';
const root=resolve(dirname(fileURLToPath(import.meta.url)),'..');
const read=p=>readFileSync(join(root,p),'utf8');
const json=p=>JSON.parse(read(p));
const fail=(condition,msg)=>{if(!condition)throw Error('PCS_CENSUS: '+msg);};
const unique=(rows,key)=>{const a=rows.map(key);fail(new Set(a).size===a.length,'duplicate identity');return new Set(a);};
export function census(){
 const native=json('engine/rw_texture_engine/resources/RW_PROCEDURAL_TEXTURE_NODE_REGISTRY_0_2.json').operators;
 const meta=json('engine/rw_texture_engine/resources/RW_ARTIST_PORT_METADATA_1.json').operators;
 const review=json('doc/registers/OPERATOR_REVIEW.json');
 const registry=read('engine/rw_texture_engine/src/registry.rs');
 const nativeIds=new Set([...registry.matchAll(/"([^"\n]+@[0-9]+)"\s*=>\s*Self::\w+/g)].map(m=>m[1]));
 const adapter=read('engine/rw_texture_engine/src/pcs/generator_adapter.rs');
 const typed=[...adapter.matchAll(/\("([^"\n]+)","([^"\n]+)",Storage::(\w+),QuantityKind::(\w+),(None|Some\("[^"]+"\))\)/g)].map(m=>({op:m[1],port:m[2],storage:m[3],quantity:m[4],unit:m[5]==='None'?null:m[5].slice(6,-2)}));
 unique(typed,r=>r.op+'\0'+r.port);const typedMap=new Map(typed.map(r=>[r.op+'\0'+r.port,r]));
 const ids=unique(native,x=>x.id), baseline=unique(review.generator,x=>x.id);fail(ids.size===baseline.size&&[...ids].every(x=>baseline.has(x)),'historical Generator ID coverage');
 const shapePolicy=read('engine/rw_texture_engine/src/authoring.rs').match(/const SHAPES:&\[&str\]=&\[([^\]]+)\]/)?.[1];
 const dualShapes=new Set([...String(shapePolicy).matchAll(/"([^"]+)"/g)].map(m=>m[1]));
 const reviewMap=new Map(review.generator.map(x=>[x.id,x]));const ports=new Set();
 const generator=native.map(op=>{
  const dynamic=op.id==='recipe.call@1',retired=op.id.startsWith('maskShape.');
  const replacement=retired?'shape2.'+op.id.slice('maskShape.'.length):null;
  if(retired){const r=native.find(n=>n.id===replacement);fail(!!r&&dualShapes.has(replacement)&&r.outputs.some(p=>p.id==='shape'&&p.type==='S.shape2'),'retired replacement '+op.id);}
  fail(dynamic||nativeIds.has(op.id),'native implementation missing '+op.id);
  unique(op.inputs,p=>p.id);unique(op.outputs,p=>p.id);
  const inputs=op.inputs.map(p=>{
   const k=op.id+'\0'+p.id;ports.add(k);const m=meta[op.id]?.[p.id],t=typedMap.get(k);
   fail(dynamic||m?.metadataVersion===1,'metadata missing '+k);
   if(t)fail(m.inputRole==='uniform'&&(m.unit??null)===t.unit,'typed metadata mismatch '+k);
   const route=dynamic?'PINNED_RECIPE_INTERFACE':retired?'REPLACED_AUTHORING':t?'TYPED_PCS':p.type==='U.enum'?'LOCAL_ENUM':p.type==='U.ramp'?'LOCAL_RAMP':p.type==='U.imageRef'?'RESOURCE_INGRESS_FENCED':p.type.startsWith('U.')?'UNREVIEWED_UNIFORM':'SPATIAL_EDGE';
   fail(route!=='UNREVIEWED_UNIFORM','unclassified Uniform '+k);
   return {...p,route,metadata:m??null,descriptor:t??null};
  });
  return {id:op.id,executionClass:op.executionClass,route:dynamic?'DYNAMIC_PINNED':retired?'REPLACED_AUTHORING':inputs.some(p=>p.route==='RESOURCE_INGRESS_FENCED')?'RESOURCE_INGRESS_FENCED':'STATIC_SOURCE_CANDIDATE',replacement:replacement?{id:replacement,output:'mask',kind:'authoring demand-only projection'}:null,reviewDirection:reviewMap.get(op.id).authoringProposal?.disposition??null,inputs,outputs:op.outputs};
 });
 fail(typed.every(r=>ports.has(r.op+'\0'+r.port)),'orphan typed descriptor');
 fail(Object.keys(meta).every(id=>ids.has(id)&&Object.keys(meta[id]).every(p=>ports.has(id+'\0'+p))),'orphan metadata');
 const material=MATERIAL_NODE_REGISTRY.map(r=>({id:r.id,availability:r.availability,nativeRef:r.nativeRef,action:r.action,inputs:r.inputs,outputs:r.outputs,parameters:r.parameters}));
 const materialIds=unique(material,r=>r.id);fail(review.material.every(r=>materialIds.has(r.id)),'historical Material ID coverage');
 const controls=Object.entries(PCS_CONTROL_AUTHORING).map(([id,d])=>({id,...d,materialAvailability:materialNode(id)?.availability??null}));
 fail(controls.every(r=>r.materialAvailability!==null),'missing Material control projection');
 const staticPorts=generator.filter(r=>r.route!=='DYNAMIC_PINNED').flatMap(r=>r.inputs);
 const count=(arr,key)=>Object.fromEntries([...new Set(arr.map(key))].sort().map(k=>[k,arr.filter(r=>key(r)===k).length]));
 return {schema:'rw.pcs.graphSourceCensus/1',scope:'Source census only; native insertion, math, ordinary lifecycle and target qualification pending.',historical:{generator:178,staticActive:172,inputs:512,uniformInputs:325,material:55},counts:{generator:generator.length,static:generator.length-1,staticInputs:staticPorts.length,staticUniformInputs:staticPorts.filter(p=>p.type.startsWith('U.')).length,typedDescriptors:typed.length,generatorRoutes:count(generator,r=>r.route),staticInputRoutes:count(staticPorts,p=>p.route),material:material.length,materialAvailability:count(material,r=>r.availability),sharedControls:controls.length},generator,material,controls};
}
if(process.argv[1]&&resolve(process.argv[1])===fileURLToPath(import.meta.url)){
 const result=census(),path=join(root,'doc/references/PCS_GRAPH_SOURCE_CENSUS.json'),out=JSON.stringify(result,null,2)+'\n';
 if(process.argv.includes('--write'))writeFileSync(path,out);else fail(readFileSync(path,'utf8')===out,'snapshot drift; review actual change before --write');
 console.log('[PASS] PCS graph source census: '+JSON.stringify(result.counts));
}
