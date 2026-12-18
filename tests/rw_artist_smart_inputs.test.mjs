import test from 'node:test';
import assert from 'node:assert/strict';
import {newDraft,addNode,addOutput,connect,disconnect,branchRecipe,createSession,exposeParameter,setConversionChannel,copySelection,pasteSelection} from '../ui/texture_graph/model.js';
import {createOperation,emptyComposition,buildCompositionCandidate,normalizeComposition,compositionAssignmentCandidate} from '../ui/material_composition.js';
import {materialConnection} from '../ui/artist_semantics.js';
const p=(id,type)=>({id,type});
const node=(id,inputs,outputs,defaults={},uv=false)=>({id,inputs,outputs,smartInputs:{defaults,uv}});
function registry(){const ops=[node('pattern.stripe@2',[p('uv','F.vec2'),p('count','U.int'),p('duty','U.float'),p('axis','U.enum')],[p('mask','F.mask')],{},true),node('math.multiply@1',[p('a','F.float'),p('b','F.float')],[p('out','F.float')],{a:1,b:1}),node('field.constant.color3@1',[p('value','U.color3')],[p('out','F.color3')])];const reg=new Map(ops.map(o=>[o.id,o]));reg.policy={rules:[{from:'F.mask',to:'F.float',policy:'maskValue@1',channels:[]},{from:'F.color3',to:'F.float',policy:'colorValue@1',channels:['y','r','g','b']},{from:'F.float',to:'F.mask',policy:'valueMask@1',channels:[]}]};return reg;}
test('Smart Generator: implicit UV, retained local, conversion and exact branch survive undo/redo',()=>{const reg=registry(),s=createSession(newDraft());s.edit(d=>{addNode(d,reg.get('pattern.stripe@2'),[0,0],'stripe');addNode(d,reg.get('math.multiply@1'),[1,0],'mul');d.recipe.nodes[1].inputs.a={value:.5};addOutput(d,[2,0],'mask','mask');connect(d,reg,{node:'stripe',port:'mask'},'mul','a');connect(d,reg,{node:'mul',port:'out'},'mask','source');});assert.deepEqual(s.doc.recipe.nodes[1].inputs.a,{node:'stripe',port:'mask',conversion:{policy:'maskValue@1'},local:{value:.5}});const r=branchRecipe(s.doc,reg,s.doc.recipe.outputs[0].source,s.doc.recipe.outputs[0]);assert.equal(r.nodes.length,2);assert.equal(r.nodes[0].inputs.uv,undefined);assert.equal(r.outputs[0].source.conversion.policy,'valueMask@1');s.edit(d=>disconnect(d,'mul','a'));assert.deepEqual(s.doc.recipe.nodes[1].inputs.a,{value:.5});s.undo();assert.equal(s.doc.recipe.nodes[1].inputs.a.local.value,.5);s.redo();assert.equal(s.doc.recipe.nodes[1].inputs.a.value,.5);});
test('Smart Generator: inactive exposed parameter and selected channel preserved by copy',()=>{const reg=registry(),d=newDraft();addNode(d,reg.get('field.constant.color3@1'),[0,0],'color');addNode(d,reg.get('math.multiply@1'),[1,0],'mul');exposeParameter(d,reg,'mul','a','gain');connect(d,reg,{node:'color',port:'out'},'mul','a');setConversionChannel(d,reg,'mul','a','g');const clip=copySelection(d,['color','mul']);const [,id]=pasteSelection(d,clip,[5,5],true),copy=d.recipe.nodes.find(n=>n.id===id);assert.equal(copy.inputs.a.conversion.channel,'g');assert.notEqual(copy.inputs.a.local.param,'gain');const retained=copy.inputs.a.local.param;disconnect(d,id,'a');assert.equal(copy.inputs.a.param,retained);});
const project=()=>({userMaterials:[{id:'user:result'}],assignments:[],materialComposition:emptyComposition(),generatorSources:{instances:[{id:'gi_'+'a'.repeat(32)}],connections:[]}});
const change=(p,action)=>buildCompositionCandidate(p,action,{allocateId:()=> 'blend'}).project;
const edge=(from,port,to,input,conversion)=>({kind:'connect',edge:{from:{node:from,port},to:{node:to,port:input},...(conversion?{conversion}:{})},replace:true});
test('Material Blend local mask remains after direct sampled Generator link and detach',()=>{let p=change(project(),{kind:'insert',operation:createOperation('material.blend@1'),position:[0,0]});const b='operator/blend',g='generator/gi_'+'a'.repeat(32);p=change(p,{kind:'setLocal',node:'blend',port:'mask',value:.25});p=change(p,edge('material/builtin:default-neutral','bundle',b,'base'));p=change(p,edge('material/builtin:steel-satin','bundle',b,'top'));p=change(p,edge(b,'material','material/user:result','bundle'));p=compositionAssignmentCandidate(p,['box'],'user:result');const e=edge(g,'raw:F.mask:mask',b,'mask',materialConnection('F.mask','V.mask','generator'));p=change(p,e);assert.equal(p.materialComposition.nodes[0].locals.mask.value,.25);assert.equal(p.materialComposition.edges.at(-1).conversion.policy,'fieldSample@1');p=change(p,{kind:'disconnect',edge:e.edge});assert.equal(p.materialComposition.nodes[0].locals.mask.value,.25);assert.doesNotThrow(()=>normalizeComposition(p.materialComposition,p));});
test('Material: reject forged conversion, unsupported dynamic cross-kind, and out-of-range retained mask',()=>{const p=change(project(),{kind:'insert',operation:createOperation('material.blend@1'),position:[0,0]}),g='generator/gi_'+'a'.repeat(32),b='operator/blend';assert.equal(materialConnection('F.color3','V.mask','generator'),undefined);assert.throws(()=>change(p,edge(g,'raw:F.color3:color',b,'mask',{policy:'fieldSample@1'})),/MAT_GRAPH_TYPE/);assert.throws(()=>change(p,{kind:'setLocal',node:'blend',port:'mask',value:1.5}),/MAT_GRAPH_LOCAL/);assert.throws(()=>change(p,edge(g,'raw:F.mask:mask',b,'mask',{policy:'maskValue@1'})),/MAT_GRAPH_TYPE/);});

test('shared native rule projection is exact; six uniform Material conversions and no forged channel',async()=>{
 const {execFileSync}=await import('node:child_process');const {validMaterialConnection}=await import('../ui/artist_semantics.js');
 execFileSync(process.execPath,[(await import('node:url')).fileURLToPath(new URL('../scripts/generate_artist_semantics.mjs',import.meta.url))]);
 for(const a of ['V.scalar','V.mask','V.color3'])for(const b of ['V.scalar','V.mask','V.color3']){
  const c=materialConnection(a,b);if(a===b){assert.equal(c,null);assert.ok(validMaterialConnection(a,b,null,undefined));}else{assert.ok(c);assert.ok(validMaterialConnection(a,b,null,c));assert.ok(!validMaterialConnection(a,b,null,{...c,extra:true}));if(a==='V.color3'){assert.ok(validMaterialConnection(a,b,null,{...c,channel:'g'}));assert.ok(!validMaterialConnection(a,b,null,{...c,channel:'a'}));}}
 }
 assert.equal(materialConnection('F.color3','V.mask','generator'),undefined);
});
test('Material Combine local channels survive conversion and disconnect; removed channels do not retain locals',()=>{
 let p=change(project(),{kind:'insert',operation:{operator:'material.combine@1',channels:['baseColor','roughness']},position:[0,0]});
 p=buildCompositionCandidate(p,{kind:'insert',operation:{operator:'value.color@1',value:[.2,.4,.8]},position:[0,0]},{allocateId:()=> 'color'}).project;
 p=change(p,{kind:'setLocal',node:'blend',port:'roughness',value:.3});
 const e=edge('operator/color','value','operator/blend','roughness',materialConnection('V.color3','V.scalar'));
 p=change(p,e);p=change(p,{kind:'setConversionChannel',edge:{from:e.edge.from,to:e.edge.to},channel:'g'});assert.equal(p.materialComposition.edges.at(-1).conversion.channel,'g');
 p=change(p,{kind:'disconnect',edge:e.edge});assert.equal(p.materialComposition.nodes[0].locals.roughness.value,.3);
 p=change(p,{kind:'setOperation',node:'blend',operation:{operator:'material.combine@1',channels:['baseColor','metalness']}});assert.equal(p.materialComposition.nodes[0].locals.roughness,undefined);assert.equal(p.materialComposition.nodes[0].locals.metalness.value,0);
});
test('new E01–E11 authoring fixtures have exact inventory signatures and direct graph references',async()=>{
 const {readFileSync}=await import('node:fs');const load=p=>JSON.parse(readFileSync(new URL(p,import.meta.url),'utf8'));
 const inv=new Map(load('../doc/registers/OPERATOR_REVIEW.json').generator.map(o=>[o.id,o]));const lessons=load('../doc/registers/LESSON_PROGRAM.json').lessons;
 for(let i=1;i<=11;i++){
  const id=`E${String(i).padStart(2,'0')}`,lesson=lessons.find(x=>x.id===id),r=load('../'+lesson.integrationFixture),nodes=new Map(r.nodes.map(n=>[n.id,n]));assert.equal(r.schema,'rw.texture.recipe/0.3');assert.equal(lesson.graphRef,null);assert.equal(lesson.qualification,'not_run');assert.ok(!r.nodes.some(n=>n.id.startsWith('generated_')||n.op==='coord.uv@1'));
  for(const n of r.nodes){const op=inv.get(n.op);assert.ok(op,`${id}:${n.op}`);for(const [key,v] of Object.entries(n.inputs)){assert.ok(op.inputs.some(p=>p.id===key),`${id}:${key}`);if(v.node)assert.ok(nodes.has(v.node));}for(const p of op.inputs)assert.ok(Object.hasOwn(n.inputs,p.id)||p.id==='uv',`${id}:${p.id}`);}
  for(const o of r.outputs)assert.ok(nodes.has(o.source.node));
 }
});
test('canonical radians and ratios are preserved when exposing and displaying a parameter',async()=>{
 const {scalarDisplay}=await import('../ui/artist_semantics.js');const d=newDraft(),reg=registry(),op=node('coord.transform@1',[{id:'rotationRad',type:'U.float',label:'Rotation',unit:'rad',default:Math.PI/4,step:Math.PI/180}],[p('out','F.vec2')]);reg.set(op.id,op);addNode(d,op,[0,0],'rotate');exposeParameter(d,reg,'rotate','rotationRad','angle');const v=d.recipe.parameters[0];assert.equal(v.unit,'rad');assert.equal(v.default,Math.PI/4);const a=scalarDisplay(v);assert.equal(a.toDisplay(v.default),45);assert.equal(a.fromDisplay(-90),-Math.PI/2);const b=scalarDisplay({id:'duty',unit:'ratio',min:0,max:1,step:.01});assert.equal(b.toDisplay(.25),25);assert.equal(b.fromDisplay(75),.75);assert.equal(b.max,100);assert.equal(b.step,1);
});

test('exact native metadata inventory covers all static active ports and supplies usable defaults',async()=>{
 const {readFileSync}=await import('node:fs');const {uniformDefault,choices}=await import('../ui/texture_graph/model.js');const load=p=>JSON.parse(readFileSync(new URL(p,import.meta.url),'utf8'));
 const inv=load('../doc/registers/OPERATOR_REVIEW.json').generator;const table=load('../engine/rw_texture_engine/resources/RW_ARTIST_PORT_METADATA_1.json');
 const native=load('../engine/rw_texture_engine/resources/RW_PROCEDURAL_TEXTURE_NODE_REGISTRY_0_2.json').operators;const actual=new Map(native.map(o=>[o.id,o]));
 assert.equal(table.schema,'rw.artist.portMetadata/1');assert.equal(Object.keys(table.operators).length,177);let ports=0,uniform=0;
 for(const [id,entries] of Object.entries(table.operators)){const op=actual.get(id);assert.ok(op&&inv.some(o=>o.id===id));assert.deepEqual(Object.keys(entries).sort(),op.inputs.map(p=>p.id).sort());for(const p of op.inputs){ports++;const m=entries[p.id];assert.equal(m.metadataVersion,1);assert.ok(m.label&&m.tooltip);if(!p.type.startsWith('U.'))continue;uniform++;if(p.type==='U.imageRef'){assert.equal(uniformDefault({...p,...m},id),null);continue;}const v=uniformDefault({...p,...m},id);assert.deepEqual(v,m.default);assert.notEqual(v,undefined);if(p.type==='U.enum')assert.ok(choices({...p,...m}).includes(v));if(typeof v==='number'){if(m.min!==undefined)assert.ok(v>=m.min);if(m.max!==undefined)assert.ok(v<=m.max);}}}
 assert.equal(ports,522);assert.equal(uniform,327);assert.throws(()=>uniformDefault({id:'missing',type:'U.float',metadataVersion:1},'test@1'),/Missing native default/);
});
test('new lessons open as independent editable copies without publishing or mutating the source',async()=>{
 const {readFileSync}=await import('node:fs');const {artistExampleRows,artistExampleDraft}=await import('../ui/texture_graph/generator_authoring.js');
 const rows=Array.from({length:11},(_,i)=>{const id=`E${String(i+1).padStart(2,'0')}`;return {id,recipe:JSON.parse(readFileSync(new URL('../engine/rw_texture_engine/resources/pcs_foundation/'+id+'.json',import.meta.url),'utf8'))};});
 const snapshot=JSON.stringify(rows),admitted=artistExampleRows({artistExamples:rows});assert.equal(admitted.length,11);
 for(const row of admitted){const a=artistExampleDraft(row),b=artistExampleDraft(row);assert.notEqual(a.recipe.id,b.recipe.id);assert.notEqual(a.recipe.id,row.recipe.id);assert.deepEqual(a.recipe.nodes,row.recipe.nodes);assert.deepEqual(a.recipe.outputs,row.recipe.outputs);assert.equal(a.authoring.folder,'Examples / Foundation');assert.ok(a.recipe.outputs.every(o=>a.outputPositions[o.id]));a.recipe.nodes[0].inputs={};assert.notDeepEqual(a.recipe.nodes,b.recipe.nodes);}
 assert.equal(JSON.stringify(rows),snapshot);assert.throws(()=>artistExampleRows({artistExamples:[rows[0],rows[0]]}),/Invalid artist example/);assert.throws(()=>artistExampleRows({artistExamples:[{...rows[0],recipe:{...rows[0].recipe,schema:'rw.texture.recipe/0.2'}}]}),/Invalid artist example/);
});

test('typed operator families group exact variants without changing their kernel identities',async()=>{
 const {readFileSync}=await import('node:fs');const {artistOperatorGroups,artistOperatorLabel}=await import('../ui/texture_graph/model.js');const load=p=>JSON.parse(readFileSync(new URL(p,import.meta.url),'utf8'));
 const table=load('../engine/rw_texture_engine/resources/RW_ARTIST_PORT_METADATA_1.json');const registry=load('../engine/rw_texture_engine/resources/RW_PROCEDURAL_TEXTURE_NODE_REGISTRY_0_2.json').operators;
 const ops=registry.filter(o=>table.families[o.id]).map(o=>({...o,artistFamily:table.families[o.id]}));const groups=artistOperatorGroups(ops);assert.equal(groups.length,14);assert.equal(ops.length,38);assert.equal(new Set(groups.flatMap(g=>g.variants.map(o=>o.id))).size,38);
 const multiply=groups.find(g=>g.family==='multiply');assert.deepEqual(multiply.variants.map(o=>artistOperatorLabel(o)),['Multiply · Value','Multiply · Color','Multiply · Mask']);
 const add=groups.find(g=>g.family==='add');assert.deepEqual(add.variants.map(o=>o.outputs[0].type),['F.float','F.mask','F.vec2','F.height']);
 const d=newDraft();for(const op of multiply.variants)addNode(d,{...op,inputs:op.inputs.map(p=>({...p,...table.operators[op.id][p.id]}))},[0,0],op.artistFamily.variant);assert.deepEqual(d.recipe.nodes.map(n=>n.op),['math.multiply@1','color.multiply@1','mask.multiply@1']);assert.ok(!d.recipe.nodes.some(n=>n.artistFamily));
});


test('Material metadata covers all live composition operations, and Canvas ports match palette defaults',async()=>{
 const {readFileSync}=await import('node:fs');const {MATERIAL_AUTHORING}=await import('../ui/artist_semantic_rules.generated.js');const {COMPOSITION_OPERATORS,operationPorts,operationValid,materialLocalDefaults,materialLocalMetadata}=await import('../ui/material_composition.js');const {materialNode}=await import('../ui/material_editor/services/material_node_registry.js');const {scalarDisplay}=await import('../ui/artist_semantics.js');
 const table=JSON.parse(readFileSync(new URL('../engine/rw_material_system/resources/RW_ARTIST_MATERIAL_METADATA_1.json',import.meta.url),'utf8'));assert.equal(table.schema,'rw.artist.materialMetadata/1');assert.deepEqual(MATERIAL_AUTHORING,table.operators);assert.equal(COMPOSITION_OPERATORS.length,44);
 for(const id of COMPOSITION_OPERATORS){const op=createOperation(id),ports=operationPorts(op),locals=materialLocalDefaults(op);assert.ok(operationValid(op));assert.deepEqual(materialNode(id).inputs,ports.inputs);assert.deepEqual(materialNode(id).outputs,ports.outputs);assert.deepEqual(Object.keys(locals),Object.keys(materialLocalMetadata(op)));for(const [key,v] of Object.entries(locals)){assert.equal(v.type,ports.inputs.find(p=>p.id===key).type);assert.deepEqual(v.value,table.operators[id].locals[key].default);}}
 assert.equal(materialNode('value.float@1').name,'Number');assert.equal(table.operators['value.float@1'].name,'Value');assert.equal(materialNode('material.combine@1').name,'Combine Bundle');assert.equal(materialNode('material.split@1').name,'Split Bundle');assert.equal(scalarDisplay(MATERIAL_AUTHORING['material.blend@1'].locals.mask).toDisplay(.5),50);
});
test('Declared Material input default is usable without stored local; required bundle still rejects assignment',()=>{
 let p=change(project(),{kind:'insert',operation:createOperation('material.blend@1'),position:[0,0]});const b='operator/blend';p=change(p,edge('material/builtin:default-neutral','bundle',b,'base'));p=change(p,edge('material/builtin:steel-satin','bundle',b,'top'));p=change(p,edge(b,'material','material/user:result','bundle'));
 delete p.materialComposition.nodes[0].locals;p=compositionAssignmentCandidate(p,['box'],'user:result');assert.equal(p.materialComposition.nodes[0].locals,undefined);assert.doesNotThrow(()=>normalizeComposition(p.materialComposition,p));
 const bad=structuredClone(p);bad.materialComposition.edges=bad.materialComposition.edges.filter(e=>e.to.port!=='top');assert.throws(()=>normalizeComposition(bad.materialComposition,bad),/INCOMPLETE_NOT_ASSIGNABLE/);
 const invalid=structuredClone(p);invalid.materialComposition.nodes[0].locals={mask:{type:'V.mask',value:2}};assert.throws(()=>normalizeComposition(invalid.materialComposition,invalid),/MAT_GRAPH_NODE/);
});

function exactReceipt(d,ports,key='a'.repeat(64)){
 const recipe=structuredClone(d.recipe);delete recipe.presentation;const name=d.recipe.presentation.name;
 return {schema:'rw.generator.recipeSourceReceipt/1',revisionKey:key,record:{schema:'rw.texture.recipeRevision/1',name,recipe},compositeInterface:{revisionKey:key,name,parameters:recipe.parameters,...ports(recipe)}};
}
test('Smart module extraction and Expand preserve converted inbound field and retained exposed parameter',async()=>{
 const {extractCompositeSelection,replaceCompositeSelection,expandComposite}=await import('../ui/texture_graph/composite_selection.js');const {expectedCompositePorts,compositeSignature}=await import('../ui/texture_graph/composite_interface.js');
 const reg=registry(),d=newDraft();addNode(d,reg.get('field.constant.color3@1'),[0,0],'color');addNode(d,reg.get('math.multiply@1'),[1,0],'mul');exposeParameter(d,reg,'mul','a','gain');connect(d,reg,{node:'color',port:'out'},'mul','a');setConversionChannel(d,reg,'mul','a','g');addOutput(d,[2,0],'result','data');connect(d,reg,{node:'mul',port:'out'},'result','source');
 const x=extractCompositeSelection(d,reg,['mul'],'Smart Multiply',{extended:true}),receipt=exactReceipt(x.draft,expectedCompositePorts),sig=compositeSignature(receipt);reg.composites=new Map([[sig.revisionKey,sig]]);const s=createSession(d),before=JSON.stringify(s.doc);let id,ids;
 s.edit(g=>{id=replaceCompositeSelection(g,reg,x,receipt.record,sig);});assert.equal(s.doc.recipe.nodes.find(n=>n.id===id).inputs['f.input_1'].conversion.channel,'g');s.edit(g=>{ids=expandComposite(g,reg,id,receipt.record,sig);});const mul=s.doc.recipe.nodes.find(n=>n.id===ids[1]);assert.deepEqual(mul.inputs.a,{node:'color',port:'out',conversion:{policy:'colorValue@1',channel:'g'},local:{param:'gain'}});s.edit(g=>disconnect(g,mul.id,'a'));assert.deepEqual(s.doc.recipe.nodes.find(n=>n.id===mul.id).inputs.a,{param:'gain'});s.undo();s.undo();s.undo();assert.equal(JSON.stringify(s.doc),before);
});
test('Smart module Expand preserves one output conversion; rejects chained policies without changing graph',async()=>{
 const {expandComposite}=await import('../ui/texture_graph/composite_selection.js');const {expectedCompositePorts,compositeSignature}=await import('../ui/texture_graph/composite_interface.js');const {addComposite}=await import('../ui/texture_graph/model.js');
 const reg=registry(),child=newDraft();child.recipe.presentation.name='Channel';addNode(child,reg.get('field.constant.color3@1'),[0,0],'color');addOutput(child,[1,0],'data','data');connect(child,reg,{node:'color',port:'out'},'data','source');setConversionChannel(child,reg,'data','source','g');const receipt=exactReceipt(child,expectedCompositePorts),sig=compositeSignature(receipt);reg.composites=new Map([[sig.revisionKey,sig]]);
 const d=newDraft();addComposite(d,sig,[0,0],'call');addOutput(d,[1,0],'result','data');connect(d,reg,{node:'call',port:'data'},'result','source');const s=createSession(d);s.edit(g=>expandComposite(g,reg,'call',receipt.record,sig));assert.deepEqual(s.doc.recipe.outputs[0].source.conversion,{policy:'colorValue@1',channel:'g'});s.undo();s.edit(g=>{addOutput(g,[1,1],'mask','mask');connect(g,reg,{node:'call',port:'data'},'mask','source');});const before=JSON.stringify(s.doc);assert.throws(()=>s.edit(g=>expandComposite(g,reg,'call',receipt.record,sig)),/compose two conversion policies/);assert.equal(JSON.stringify(s.doc),before);
});

test('new authoring rejects all eleven retired Mask Shape cards, retaining one exact dual-output primitive',async()=>{
 const {readFileSync}=await import('node:fs');const {canAuthorOperator}=await import('../ui/texture_graph/model.js');const native=JSON.parse(readFileSync(new URL('../engine/rw_texture_engine/resources/RW_PROCEDURAL_TEXTURE_NODE_REGISTRY_0_2.json',import.meta.url),'utf8')).operators;
 const meta=JSON.parse(readFileSync(new URL('../engine/rw_texture_engine/resources/RW_ARTIST_PORT_METADATA_1.json',import.meta.url),'utf8'));const retired=native.filter(o=>o.id.startsWith('maskShape.'));assert.equal(retired.length,11);
 for(const old of retired){const shape=native.find(o=>o.id===old.id.replace('maskShape.','shape2.'));assert.deepEqual(old.inputs,shape.inputs);const exact={...shape,inputs:shape.inputs.map(p=>({...p,...meta.operators[shape.id][p.id]})),outputs:[...shape.outputs,p('mask','F.mask')]};const reg=new Map([[old.id,{...old,artistRetired:true}],[shape.id,exact]]),d=newDraft();assert.equal(canAuthorOperator(d,reg.get(old.id)),false);assert.throws(()=>addNode(d,reg.get(old.id),[0,0]),/Retired Mask Shape/);assert.equal(d.recipe.nodes.length,0);
  addNode(d,exact,[0,0],'shape');addOutput(d,[0,0],'mask','mask');connect(d,reg,{node:'shape',port:'mask'},'mask','source');const r=branchRecipe(d,reg,d.recipe.outputs[0].source,d.recipe.outputs[0]);assert.equal(r.nodes.length,1);assert.equal(r.nodes[0].op,shape.id);assert.deepEqual(r.outputs[0].source,{node:'shape',port:'mask'});
  const strict=newDraft();strict.recipe.schema='rw.texture.recipe/0.2';addNode(strict,old,[0,0],'raw');const before=JSON.stringify(d);assert.throws(()=>pasteSelection(d,copySelection(strict,['raw'])),/Retired Mask Shape/);assert.equal(JSON.stringify(d),before);
 }
});
test('implicit graph boundary stays absent in saved authoring, explicit override/reset and module extraction preserve semantics',async()=>{
 const {readFileSync}=await import('node:fs');const {setBoundaryOverride}=await import('../ui/texture_graph/model.js');const {extractCompositeSelection,replaceCompositeSelection,expandComposite}=await import('../ui/texture_graph/composite_selection.js');const {expectedCompositePorts,compositeSignature}=await import('../ui/texture_graph/composite_interface.js');
 const table=JSON.parse(readFileSync(new URL('../engine/rw_texture_engine/resources/RW_ARTIST_PORT_METADATA_1.json',import.meta.url),'utf8'));const native=JSON.parse(readFileSync(new URL('../engine/rw_texture_engine/resources/RW_PROCEDURAL_TEXTURE_NODE_REGISTRY_0_2.json',import.meta.url),'utf8')).operators;const opted=Object.entries(table.operators).filter(([,v])=>v.boundary?.defaultFrom==='tile.boundary');assert.equal(opted.length,8);
 const reg=registry();for(const [id,meta] of opted){const op=native.find(o=>o.id===id);reg.set(id,{...op,inputs:op.inputs.map(p=>({...p,...meta[p.id]}))});}
 const d=newDraft();d.recipe.tile.boundary='wrap';addNode(d,reg.get('field.constant.color3@1'),[0,0],'color');addNode(d,reg.get('filter.blurColor@1'),[1,0],'blur');connect(d,reg,{node:'color',port:'out'},'blur','source');addOutput(d,[2,0],'result','color');connect(d,reg,{node:'blur',port:'out'},'result','source');const s=createSession(d),branch=()=>branchRecipe(s.doc,reg,s.doc.recipe.outputs[0].source,s.doc.recipe.outputs[0]);assert.equal(branch().nodes[1].inputs.boundary,undefined);
 const before=JSON.stringify(s.doc);assert.throws(()=>s.edit(g=>setBoundaryOverride(g,reg,'blur','clamp')), /Wrap graph requires Wrap/);assert.equal(JSON.stringify(s.doc),before);s.edit(g=>setBoundaryOverride(g,reg,'blur','wrap'));assert.deepEqual(branch().nodes[1].inputs.boundary,{value:'wrap'});s.edit(g=>setBoundaryOverride(g,reg,'blur','auto'));assert.equal(branch().nodes[1].inputs.boundary,undefined);s.undo();assert.equal(branch().nodes[1].inputs.boundary.value,'wrap');s.redo();assert.equal(branch().nodes[1].inputs.boundary,undefined);
 const x=extractCompositeSelection(s.doc,reg,['color','blur'],'Inherited Boundary'),receipt=exactReceipt(x.draft,expectedCompositePorts),sig=compositeSignature(receipt);reg.composites=new Map([[sig.revisionKey,sig]]);assert.equal(x.draft.recipe.nodes[1].inputs.boundary,undefined);assert.equal(x.draft.recipe.tile.boundary,'wrap');let call;s.edit(g=>{call=replaceCompositeSelection(g,reg,x,receipt.record,sig);});s.edit(g=>expandComposite(g,reg,call,receipt.record,sig));assert.equal(branch().nodes.find(n=>n.op==='filter.blurColor@1').inputs.boundary,undefined);
});


test('native metadata owns every exact smart field default; new local controls retain values',async()=>{
 const {readFileSync}=await import('node:fs');const load=p=>JSON.parse(readFileSync(new URL(p,import.meta.url),'utf8'));const meta=load('../engine/rw_texture_engine/resources/RW_ARTIST_PORT_METADATA_1.json').operators;const native=load('../engine/rw_texture_engine/resources/RW_PROCEDURAL_TEXTURE_NODE_REGISTRY_0_2.json').operators;let count=0;
 const reg=registry(),d=newDraft();for(const op of native.filter(o=>meta[o.id])){const defaults=Object.fromEntries(Object.entries(meta[op.id]).filter(([,m])=>Object.hasOwn(m,'localDefault')).map(([p,m])=>[p,m.localDefault]));count+=Object.keys(defaults).length;for(const [id,v] of Object.entries(defaults)){const ty=op.inputs.find(p=>p.id===id).type;assert.ok(['F.float','F.mask','F.color3'].includes(ty));if(ty==='F.color3')assert.ok(v.length===3&&v.every(Number.isFinite));else assert.ok(Number.isFinite(v)&&(ty!=='F.mask'||v>=0&&v<=1));}if(op.id==='filter.levels@1')reg.set(op.id,{...op,inputs:op.inputs.map(p=>({...p,...meta[op.id][p.id]})),smartInputs:{defaults}});}
 assert.equal(count,82);assert.equal(meta['height.blend@1'].mask.localDefault,.5);assert.equal(meta['height.blend@1'].a.localDefault,undefined);assert.equal(meta['filter.blur@1'].source.localDefault,undefined);assert.equal(meta['normal.fromHeight@1'].height.localDefault,0);assert.deepEqual(meta['field.constant.color4@1'].value.componentBounds[3],{min:0,max:1});
 addNode(d,reg.get('filter.levels@1'),[0,0],'levels');assert.equal(d.recipe.nodes[0].inputs.source.value,.5);addNode(d,reg.get('pattern.stripe@2'),[0,0],'stripe');connect(d,reg,{node:'stripe',port:'mask'},'levels','source');assert.equal(d.recipe.nodes[0].inputs.source.local.value,.5);disconnect(d,'levels','source');assert.equal(d.recipe.nodes[0].inputs.source.value,.5);
});
test('preview compute projection excludes only valid inactive local literals, never changes the saved graph',async()=>{
 const {previewExecutionRecipe}=await import('../ui/texture_graph/model.js');const reg=registry(),d=newDraft();addNode(d,reg.get('pattern.stripe@2'),[0,0],'stripe');addNode(d,reg.get('math.multiply@1'),[0,0],'mul');connect(d,reg,{node:'stripe',port:'mask'},'mul','a');addOutput(d,[0,0],'result','data');connect(d,reg,{node:'mul',port:'out'},'result','source');const branch=()=>branchRecipe(d,reg,d.recipe.outputs[0].source,d.recipe.outputs[0]);const key=()=>JSON.stringify(previewExecutionRecipe(d,reg,branch()));const first=key();d.recipe.nodes[1].inputs.a.local.value=.25;const snapshot=JSON.stringify(d);assert.equal(key(),first);assert.equal(JSON.stringify(d),snapshot);d.recipe.nodes[1].inputs.a.local.value=1e100;assert.notEqual(key(),first);d.recipe.nodes[1].inputs.a.local.value=.25;disconnect(d,'mul','a');assert.notEqual(key(),first);assert.equal(d.recipe.nodes[1].inputs.a.value,.25);
});
test('boundary choices follow existing native periodicity; exposed Wrap parameter cannot offer Clamp',async()=>{
 const {boundaryChoices,setBoundaryOverride}=await import('../ui/texture_graph/model.js');const reg=registry(),op=node('filter.blur@1',[p('source','F.float'),{id:'boundary',type:'U.enum',values:['wrap','clamp'],default:'clamp',defaultFrom:'tile.boundary'}],[p('out','F.float')]);reg.set(op.id,op);const d=newDraft();addNode(d,op,[0,0],'blur');assert.deepEqual(boundaryChoices(d),['wrap','clamp']);setBoundaryOverride(d,reg,'blur','wrap');setBoundaryOverride(d,reg,'blur','clamp');assert.equal(d.recipe.nodes[0].inputs.boundary.value,'clamp');d.recipe.tile.boundary='wrap';assert.deepEqual(boundaryChoices(d),['wrap']);assert.throws(()=>exposeParameter(d,reg,'blur','boundary','b'),/Wrap graph requires Wrap/);setBoundaryOverride(d,reg,'blur','wrap');exposeParameter(d,reg,'blur','boundary','b');assert.deepEqual(d.recipe.parameters[0].values,['wrap']);
});


test('new library source rows and editable Examples use the same exact recipe without ID collisions',async()=>{
 const {readFileSync}=await import('node:fs');const {createHash}=await import('node:crypto');
 const {artistExampleRows,artistExampleDraft,configuredGraphCopy}=await import('../ui/texture_graph/generator_authoring.js');const {admitBuiltinCatalog}=await import('../ui/texture_graph/revisions.js');const {generatorInstanceFromRecipe,emptyGeneratorSources,normalizeGeneratorSources}=await import('../ui/scene_generator_sources.js');
 const rows=[],examples=[];for(let i=1;i<=11;i++){const id=`E${String(i).padStart(2,'0')}`,raw=readFileSync(new URL('../engine/rw_texture_engine/resources/pcs_foundation/'+id+'.json',import.meta.url)),recipe=JSON.parse(raw);examples.push({id,recipe});rows.push({id:recipe.id,revision:1,thumbnailIdentity:createHash('sha256').update(raw).digest('hex'),tile:recipe.tile,parameters:recipe.parameters.filter(p=>p.visibility==='public'),outputs:recipe.outputs,presentation:recipe.presentation,librarySection:'EXAMPLES',authoringSchema:recipe.schema});}
 const catalog=admitBuiltinCatalog({schema:'rw.pt.builtinCatalogReport/1',recipes:rows,rejected:[]});assert.equal(catalog.rows.length,11);
 for(const [i,row] of catalog.rows.entries()){const example=artistExampleRows({artistExamples:[examples[i]]})[0],d=artistExampleDraft(example);const copy=configuredGraphCopy({recipe:example.recipe},{name:row.presentation.name,tile:row.tile.defaultSizeMm,seed:0});assert.deepEqual(d.recipe.nodes,copy.recipe.nodes);assert.deepEqual(d.recipe.outputs,copy.recipe.outputs);assert.equal(new Set([...d.recipe.nodes,...d.recipe.outputs].map(n=>n.id)).size,d.recipe.nodes.length+d.recipe.outputs.length);
  const instance=generatorInstanceFromRecipe(row,{overrides:{},seed:0,tile:row.tile.defaultSizeMm},64,64);assert.deepEqual(instance.definition,{kind:'system',id:example.recipe.id,revision:row.thumbnailIdentity});assert.doesNotThrow(()=>normalizeGeneratorSources({...emptyGeneratorSources(),instances:[{...instance,id:'gi_'+'a'.repeat(32)}]},new Set(),[]));}
 const bad=structuredClone(examples[0]);bad.recipe.outputs[0].id=bad.recipe.nodes[0].id;assert.throws(()=>artistExampleRows({artistExamples:[bad]}),/node\/output ID collision/);
});
test('public catalog uses new /0.4 sources and native authoring guards, not the strict math corpus',async()=>{
 const {readFileSync}=await import('node:fs');const read=p=>readFileSync(new URL('../'+p,import.meta.url),'utf8');const native=read('engine/rw_texture_engine/src/builtin.rs');const report=native.slice(native.indexOf('pub fn builtin_catalog_report'),native.indexOf('fn catalog_report('));assert.match(report,/for \(lesson,raw\) in ARTIST_EXAMPLES/);assert.match(report,/artist_example_row\(lesson,raw\)/);assert.match(report,/catalog_row_at\(&id,raw,extent\)/);assert.match(report,/"systemModules":\[\]/);assert.doesNotMatch(report,/preset_entries|catalog_report\(RECIPES|system_module_rows\(/);const host=read('src-tauri/src/texture_graph.rs');assert.match(host,/require_pcs_authoring_recipe\(&v\["recipe"\]\)\?/);assert.match(host,/RW_TG_AUTHORING_DEPENDENCY_RETIRED/);assert.match(host,/authoring_builtin_recipe_source\(&id\)/);assert.match(read('ui/texture_graph/workspace.js'),/if\(!pcsDraft\(d\)\)\{setStatus\("Retired authoring Recipe/);
});

test('Exposed numeric components preserve native bounds, units and exact values across a module interface and copy',async()=>{
 const {readFileSync}=await import('node:fs');const {componentDisplay,parameterBounds}=await import('../ui/artist_semantics.js');const {expectedCompositePorts,compositeSignature}=await import('../ui/texture_graph/composite_interface.js');const {extractCompositeSelection,replaceCompositeSelection,expandComposite}=await import('../ui/texture_graph/composite_selection.js');
 const load=p=>JSON.parse(readFileSync(new URL('../'+p,import.meta.url),'utf8'));const metadata=load('engine/rw_texture_engine/resources/RW_ARTIST_PORT_METADATA_1.json').operators;const ops=load('engine/rw_texture_engine/resources/RW_PROCEDURAL_TEXTURE_NODE_REGISTRY_0_2.json').operators;
 const reg=registry();for(const id of ['pattern.checker@2','field.constant.color4@1','coord.transform@1']){const op=ops.find(o=>o.id===id);reg.set(id,{...op,inputs:op.inputs.map(p=>({...p,...metadata[id][p.id]})),smartInputs:{defaults:{},uv:true}});}
 const s=createSession(newDraft());s.edit(d=>{addNode(d,reg.get('pattern.checker@2'),[0,0],'checker');exposeParameter(d,reg,'checker','cells','cells');addOutput(d,[2,0],'mask','mask');connect(d,reg,{node:'checker',port:'mask'},'mask','source');});
 const original=s.doc.recipe.parameters[0];assert.deepEqual(original.min,[2,2]);assert.deepEqual(original.max,[4096,4096]);const x=extractCompositeSelection(s.doc,reg,['checker'],'Checker');const receipt=exactReceipt(x.draft,expectedCompositePorts),sig=compositeSignature(receipt);reg.composites=new Map([[sig.revisionKey,sig]]);let call;s.edit(d=>{call=replaceCompositeSelection(d,reg,x,receipt.record,sig);});const p=sig.inputs.find(p=>p.id==='p.cells');assert.deepEqual(p.min,[2,2]);assert.deepEqual(p.max,[4096,4096]);assert.equal(componentDisplay(p,1).min,2);assert.equal(componentDisplay(p,1).max,4096);s.edit(d=>expandComposite(d,reg,call,receipt.record,sig));assert.ok(s.doc.recipe.parameters.some(p=>JSON.stringify(p.min)==='[2,2]'&&JSON.stringify(p.max)==='[4096,4096]'));s.undo();s.redo();
 const d=newDraft();addNode(d,reg.get('field.constant.color4@1'),[0,0],'rgba');d.recipe.nodes[0].inputs.value.value=[-.25,2,.5,.8];exposeParameter(d,reg,'rgba','value','rgba');const color=d.recipe.parameters[0];assert.deepEqual(color.default,[-.25,2,.5,.8]);assert.deepEqual(color.min,[null,null,null,0]);assert.deepEqual(color.max,[null,null,null,1]);assert.equal(color.unit,'linear RGBA');assert.equal(componentDisplay(color,0).min,undefined);assert.equal(componentDisplay(color,1).max,undefined);const alpha=componentDisplay(color,3);assert.equal(alpha.unit,'%');assert.equal(alpha.toDisplay(.8),80);assert.equal(alpha.fromDisplay(80),.8);assert.equal(alpha.max,100);
 const clip=copySelection(d,['rgba']);const [id]=pasteSelection(d,clip,[5,5],true);const copied=d.recipe.parameters.find(p=>p.id===d.recipe.nodes.find(n=>n.id===id).inputs.value.param);assert.deepEqual(copied.default,color.default);assert.deepEqual(copied.min,color.min);assert.deepEqual(copied.max,color.max);
 addNode(d,reg.get('coord.transform@1'),[0,0],'uvTransform');d.recipe.nodes.at(-1).inputs.rotationRad.value=Math.PI/4;exposeParameter(d,reg,'uvTransform','rotationRad','angle');const {scalarDisplay}=await import('../ui/artist_semantics.js');const angle=scalarDisplay(d.recipe.parameters.at(-1));for(const deg of [-180,-90,0,45,90,180])assert.ok(Math.abs(angle.toDisplay(angle.fromDisplay(deg))-deg)<1e-10);assert.equal(angle.toDisplay(Math.PI/4),45);
 assert.deepEqual(parameterBounds({componentBounds:[{min:-5,max:5},{min:0,max:0}]},'U.vec2',[0,0]),{min:[-5,0],max:[5,0]});
});

test('all exact native parameter records preserve declared bounds and editor paths use shared component display',async()=>{
 const {readFileSync}=await import('node:fs');const {parameterBounds,componentDisplay}=await import('../ui/artist_semantics.js');const read=p=>readFileSync(new URL('../'+p,import.meta.url),'utf8');const m=JSON.parse(read('engine/rw_texture_engine/resources/RW_ARTIST_PORT_METADATA_1.json')).operators;const ops=JSON.parse(read('engine/rw_texture_engine/resources/RW_PROCEDURAL_TEXTURE_NODE_REGISTRY_0_2.json')).operators;let vectors=0,bounded=0;
 for(const op of ops.filter(o=>m[o.id]))for(const port of op.inputs){const p={...port,...m[op.id][port.id]},v=p.default;if(!Array.isArray(v)||!['U.vec2','U.vec3','U.ivec2','U.color3','U.color4'].includes(p.type))continue;vectors++;const b=parameterBounds(p,p.type,v);if(b.min||b.max)bounded++;for(const key of ['min','max'])if(b[key]){assert.equal(b[key].length,v.length);b[key].forEach((x,i)=>{if(x!==null)assert.ok(key==='min'?v[i]>=x:v[i]<=x,`${op.id}:${port.id}:${key}:${i}`);});}for(let i=0;i<v.length;i++){const a=componentDisplay(p,i),c=componentDisplay({...p,componentBounds:undefined,componentMin:undefined,componentMax:undefined,...b},i);assert.equal(a.min,c.min);assert.equal(a.max,c.max);assert.ok(Math.abs(a.fromDisplay(a.toDisplay(v[i]))-v[i])<1e-9);}}
 assert.ok(vectors>75);assert.ok(bounded>40);for(const path of ['ui/texture_graph/workspace.js','ui/material_editor/components/generator_instance_editor.js','ui/material_editor/components/procedural_preview.js'])assert.match(read(path),/componentDisplay\(p,i\)/);assert.match(read('src-tauri/src/texture_graph.rs'),/if smart\{rw_texture_engine::validate_authoring_parameter\(p\)/);
});

test('E08 all-output catalogue admission has an explicit feasible preview size, not a budget change or silent resize',async()=>{
 const {readFileSync}=await import('node:fs');const {artistExampleDraft,configuredGraphCopy}=await import('../ui/texture_graph/generator_authoring.js');const {admitBuiltinCatalog}=await import('../ui/texture_graph/revisions.js');const read=p=>readFileSync(new URL('../'+p,import.meta.url),'utf8');const r=JSON.parse(read('engine/rw_texture_engine/resources/pcs_foundation/E08.json'));
 // Existing planner cost expressions, including one implicit UV; conservative work only (not a native test).
 const worley=49*2*256+256+49*32,total=1024+1024*4+1152+worley+16;
 assert.ok(worley*1024**2>8_000_000_000);assert.ok(total*512**2>8_000_000_000);assert.ok(total*256**2<8_000_000_000);
 const row={id:'E08',recipe:r,previewAdmissionExtent:256},d=artistExampleDraft(row);assert.equal(d.settings.width,256);assert.equal(d.settings.height,256);assert.deepEqual(d.recipe.nodes,r.nodes);assert.equal(row.recipe.id,'lesson_e08');assert.equal(configuredGraphCopy(row,{name:'Noise'}).settings.width,256);
 assert.throws(()=>artistExampleDraft({...row,previewAdmissionExtent:250}),/preview extent/);const source={id:r.id,outputs:r.outputs,parameters:r.parameters,tile:r.tile,previewAdmissionExtent:256};assert.equal(admitBuiltinCatalog({schema:'rw.pt.builtinCatalogReport/1',recipes:[source],rejected:[]}).rows[0].previewAdmissionExtent,256);
 assert.match(read('engine/rw_texture_engine/src/builtin.rs'),/let extent=if \*lesson=="E08"\{256\}else\{1024\}/);assert.match(read('ui/material_editor/components/procedural_preview.js'),/if\(r.previewAdmissionExtent!==undefined\)resolution=Math.min\(512,r.previewAdmissionExtent\)/);
});

test('production authoring rejects retired source IDs and /0.2 root and dependency records before execution',async()=>{
 const {readFileSync}=await import('node:fs');const read=p=>readFileSync(new URL('../'+p,import.meta.url),'utf8');
 const t=read('src-tauri/src/texture_graph.rs');for(const f of ['rw_generator_graph_preview','rw_generator_graph_bake','transient_graph_bundle']){const start=t.indexOf('fn '+f),end=t.indexOf('\n}',start);assert.ok(start>=0&&end>start);assert.match(t.slice(start,end),/require_pcs_authoring_recipe\(/,f);}
 const live=read('src-tauri/src/live_generator_runtime.rs');assert.match(live,/SourceKind::System=>\{let raw=rw_texture_engine::authoring_builtin_recipe_source\(&i.definition.id\)/);
 const catalog=read('src-tauri/src/texture_recipe_catalog.rs');for(const f of ['get','rw_generator_recipe_source','rw_generator_recipe_publish']){const start=catalog.indexOf('fn '+f+'(');assert.ok(start>=0);assert.match(catalog.slice(start,start+1600),/require_pcs_authoring_recipe\(/,f);}
 const closure=read('src-tauri/src/texture_composite_host.rs');for(const f of ['resolve_inputs','resolve_project_inputs']){const start=closure.indexOf('fn '+f),end=closure.indexOf('\n}',start);assert.match(closure.slice(start,end),/require_authoring_closure\(&records\)\?/);}
 for(const path of ['src-tauri/src/procedural_texture_preview.rs','src-tauri/src/procedural_texture_production.rs','src-tauri/src/recipe_thumbnail.rs'])assert.match(read(path),/authoring_builtin_recipe_source\(/);
 // The strict corpus is not removed from mathematical verification in BLOCK I.
 assert.match(read('engine/rw_texture_engine/src/builtin.rs'),/pub fn source\(id:&str\).*RECIPES\.iter\(\)/);
});

test('semantic gizmos use exact native descriptor labels, units and limits without rewriting linked values',async()=>{
 const {readFileSync}=await import('node:fs');const {gizmoContext,gizmoLayout,dragValue,applyGizmoEdit,gizmoParameterText}=await import('../ui/texture_graph/semantic_gizmo_math.js');const load=p=>JSON.parse(readFileSync(new URL('../'+p,import.meta.url),'utf8'));const meta=load('engine/rw_texture_engine/resources/RW_ARTIST_PORT_METADATA_1.json').operators,ops=load('engine/rw_texture_engine/resources/RW_PROCEDURAL_TEXTURE_NODE_REGISTRY_0_2.json').operators;const op=ops.find(o=>o.id==='shape2.polygon@1');const sig={...op,inputs:op.inputs.map(p=>({...p,...meta[op.id][p.id]}))};const s=createSession(newDraft());s.edit(d=>{addNode(d,sig,[0,0],'polygon');d.recipe.nodes[0].inputs.rotationDeg={value:45};});s.markSaved();let c=gizmoContext(s.doc,s.doc.recipe.nodes[0],sig),h=gizmoLayout(c).handles.find(h=>h.key==='rotationDeg');assert.equal(gizmoParameterText(c,h.key,45),`${meta[op.id].rotationDeg.label} · 45 °`);assert.equal(dragValue(c,h,h.p,h.p),45);const [dx,dy]=h.p.map((v,i)=>v-h.center[i]),end=[h.center[0]-dy,h.center[1]+dx];const angle=dragValue(c,h,h.p,end);assert.equal(angle,135);assert.equal(s.edit(d=>applyGizmoEdit(d,c,h,angle)),true);s.undo();assert.equal(s.doc.recipe.nodes[0].inputs.rotationDeg.value,45);
 const lim={...sig,inputs:sig.inputs.map(p=>p.id==='radiusMm'?{...p,max:11}:p)};c=gizmoContext(s.doc,s.doc.recipe.nodes[0],lim);h=gizmoLayout(c).handles.find(h=>h.key==='radiusMm');assert.equal(dragValue(c,h,h.p,[h.p[0]+20,h.p[1]+20]),null);assert.throws(()=>s.edit(d=>applyGizmoEdit(d,c,h,12)),/Invalid gizmo value/);
 const locked=createSession(s.doc);locked.edit(d=>exposeParameter(d,new Map([[op.id,sig]]),'polygon','rotationDeg','angle'));c=gizmoContext(locked.doc,locked.doc.recipe.nodes[0],sig);h=gizmoLayout(c).handles.find(h=>h.key==='rotationDeg');assert.ok(h.locked);assert.equal(dragValue(c,h,h.p,[0,20]),null);assert.equal(locked.doc.recipe.parameters.find(p=>p.id==='angle').default,45);assert.match(gizmoParameterText({descriptors:{rotationRad:{id:'rotationRad',label:'Rotation',unit:'rad'}}},'rotationRad',Math.PI/4),/45 °$/);
});

test('DEV_32_FINAL source review accounts for every current Material palette entry without admitting roadmap nodes',async()=>{
 const {readFileSync}=await import('node:fs');const {MATERIAL_NODE_REGISTRY,materialNode,findMaterialNodes}=await import('../ui/material_editor/services/material_node_registry.js');const {materialAuthoring}=await import('../ui/material_composition.js');
 const review=JSON.parse(readFileSync(new URL('../doc/registers/OPERATOR_REVIEW.json',import.meta.url),'utf8')).finalDEV32SourceReview;
 assert.equal(review.status,'source_census_not_operator_acceptance');const historical=MATERIAL_NODE_REGISTRY.filter(row=>row.id!=='source.geometryAttribute@1');assert.equal(review.materialRows.length,historical.length);assert.equal(materialNode('source.geometryAttribute@1').availability,'active');
 const active=new Set(findMaterialNodes().map(row=>row.id));
 for(const [i,row] of historical.entries()){const audited=review.materialRows[i];for(const k of ['id','name','category','availability','action','nativeRef','inputs','outputs','parameters'])assert.deepEqual(audited[k],row[k],row.id+' '+k);assert.equal(active.has(row.id),row.availability==='active');if(row.action==='compositionInsert')assert.deepEqual(audited.authoring,materialAuthoring(row.id));if(row.availability!=='active')assert.equal(audited.disposition,'REFERENCE_ONLY');}
 for(const id of review.hiddenControlIdentities){assert.equal(materialNode(id).availability,'internal');assert.equal(active.has(id),false);}
 assert.equal(review.generator.foundationSources.length,11);for(const path of review.generator.foundationSources)assert.equal(JSON.parse(readFileSync(new URL('../'+path,import.meta.url),'utf8')).schema,'rw.texture.recipe/0.4');
});

test('Material direct tangent normal field sample is exact, not a scalar or color conversion',()=>{
 const c=materialConnection('F.normalTS','V.normalTS','generator');assert.deepEqual(c,{policy:'fieldSample@1'});
 for(const t of ['V.scalar','V.mask','V.color3'])assert.equal(materialConnection('F.normalTS',t,'generator'),undefined);
 assert.equal(materialConnection('F.color3','V.normalTS','generator'),undefined);
});

test('D27 Smart Bundle operators preserve semantic port identities and exact type families',async()=>{
 const {createOperation,operationPorts,operationValid,materialAuthoring}=await import('../ui/material_composition.js');
 const map=createOperation('bundle.map@1');assert.equal(operationPorts(map).inputs[0].type,'V.scalar');assert.equal(operationPorts({...map,semantic:'transmission_color'}).inputs[0].type,'V.color3');assert.equal(operationValid({...map,semantic:'specular_ior'}),false);
 const split={...createOperation('bundle.split@1'),keys:['transmission_weight','base_color']};assert.deepEqual(operationPorts(split).outputs.map(p=>[p.id,p.type]),[['transmission_weight','V.scalar'],['base_color','V.color3'],['remaining','B.material']]);assert.equal(operationValid({...split,keys:['base_color','base_color']}),false);
 const filter=createOperation('bundle.filter@1');assert.equal(materialAuthoring(filter.operator).parameters.keys.values.length,47);assert.equal(operationValid({...filter,keys:['not-a-semantic']}),false);assert.equal(operationValid({...filter,keys:['geometry_thin_walled']}),true);
 for(const id of ['bundle.combine@1','bundle.override@1'])assert.deepEqual(operationPorts(createOperation(id)).inputs.map(x=>x.type),['B.material','B.material']);
 assert.equal(operationValid({...createOperation('material.combine@1'),channels:[]}),true);
});

test('S127 distinct qualified Generator auxiliary roles retain exact stable Split socket IDs',async()=>{const {createOperation,operationValid,operationPorts}=await import('../ui/material_composition.js');const keys=['rw.generator.mask/1:first','rw.generator.mask/1:second','rw.generator.data/1:heightLike','rw.generator.color/1:swatch'];const op={...createOperation('bundle.split@1'),keys};assert.equal(operationValid(op),true);assert.deepEqual(operationPorts(op).outputs.map(p=>[p.id,p.type]),[[keys[0],'V.mask'],[keys[1],'V.mask'],[keys[2],'V.scalar'],[keys[3],'V.color3'],['remaining','B.material']]);assert.equal(operationValid({...op,keys:['rw.generator.mask/1:bad:role']}),false);});


test('PCS05 ordinary native catalog receipt preserves public dimensions, exact system pin and independent editable copy',async()=>{
 const {readFileSync}=await import('node:fs');const {createHash}=await import('node:crypto');
 const {admitBuiltinCatalog,admitPublishedRecipe,generatorPreviewInvocation}=await import('../ui/texture_graph/revisions.js');
 const {configuredGraphCopy}=await import('../ui/texture_graph/generator_authoring.js');
 const {generatorInstanceFromRecipe}=await import('../ui/scene_generator_sources.js');
 const {recipeGroups}=await import('../ui/material_editor/components/recipe_browser.js');
 const read=p=>readFileSync(new URL('../'+p,import.meta.url));
 const raw=read('engine/rw_texture_engine/resources/pcs_candidates/COMPOSITE_INDUSTRIAL_PANEL.json'),recipe=JSON.parse(raw),original=structuredClone(recipe);
 const row={id:recipe.id,revision:1,thumbnailIdentity:createHash('sha256').update(raw).digest('hex'),tile:recipe.tile,parameters:recipe.parameters.filter(p=>p.visibility==='public'),outputs:recipe.outputs,authoringSchema:recipe.schema,previewAdmissionExtent:128,presentation:{name:'Composite Industrial Panel',category:'Examples / Parameters & Relationships'},librarySection:'EXAMPLES'};
 const report={schema:'rw.pt.builtinCatalogReport/1',recipes:[row],rejected:[]};
 assert.deepEqual(admitBuiltinCatalog(report).rows,[row]);assert.equal(recipeGroups([row])[0].name,'EXAMPLES');
 assert.deepEqual(row.parameters.map(p=>[p.id,p.unit,p.min,p.max]),[['width','mm',50,90],['height','mm',40,80]]);
 const config={overrides:{width:70,height:50},seed:3,tile:[100,100]};
 const instance=generatorInstanceFromRecipe(row,config,128,128);assert.deepEqual(instance.definition,{kind:'system',id:recipe.id,revision:row.thumbnailIdentity});
 assert.deepEqual(generatorPreviewInvocation(row,'job','request',false),['rw_pt_preview',{jobId:'job',requestJson:'request'}]);
 const copy=configuredGraphCopy({recipe,previewAdmissionExtent:128},{name:'Panel copy',...config});
 assert.notEqual(copy.recipe.id,recipe.id);assert.deepEqual(copy.recipe.parameters.map(p=>p.default),[70,50]);assert.deepEqual(copy.recipe.nodes,recipe.nodes);assert.deepEqual(recipe,original);
 assert.throws(()=>generatorInstanceFromRecipe(row,{...config,overrides:{mountingRadius:2}},128,128),/USS_OVERRIDE_NOT_PUBLIC/);
 assert.throws(()=>configuredGraphCopy({recipe},{name:'bad',overrides:{mountingRadius:2}}),/Unknown source parameter/);
 const outline=JSON.parse(read('engine/rw_texture_engine/resources/pcs_candidates/CIRCLE_OUTLINE.json'));
 const bad={...row,parameters:outline.parameters};assert.throws(()=>admitBuiltinCatalog({...report,recipes:[bad]}),/PT_CATALOG_PUBLIC_INTERFACE/);
 assert.throws(()=>admitBuiltinCatalog({...report,recipes:[{...row,parameters:[row.parameters[0],row.parameters[0]]}]}),/PT_CATALOG_PUBLIC_INTERFACE/);
 const key='a'.repeat(64),published={...row,id:'custom_'+key,recipeId:recipe.id,revisionKey:key,recipeSchema:recipe.schema};assert.equal(admitPublishedRecipe(published),published);
 assert.throws(()=>admitPublishedRecipe({...published,parameters:outline.parameters}),/RW_TG_RECIPE_RECEIPT_INVALID/);
 const native=read('engine/rw_texture_engine/src/builtin.rs').toString();assert.ok(native.includes('("'+recipe.id+'",include_str!("../resources/pcs_candidates/COMPOSITE_INDUSTRIAL_PANEL.json"))'));
 assert.match(native,/public:Vec<&Value>=.*filter\(\|p\|p\["visibility"\]=="public"\)/);assert.match(native,/public catalog\/interface mismatch/);
});

test('S158 sparse Uniform Bundle admits all native property kinds without normalized coercion',async()=>{
 const m=await import('../ui/material_composition.js'),keys=Object.keys(m.uniformBundleDescriptors);assert.equal(keys.length,41);
 const empty=m.createOperation('bundle.uniform@1');assert.deepEqual(empty.properties,{});assert.deepEqual(m.operationPorts(empty).outputs.map(p=>[p.id,p.type]),[['material','B.material']]);
 for(const key of keys)assert.equal(m.uniformBundleValueValid(key,m.uniformBundleDefault(key)),true,key);
 const properties={base_weight:0,transmission_depth:300,transmission_scatter_anisotropy:-.7,emission_color:[4,2,.1],geometry_thin_walled:false,geometry_normal:{frame:'explicit-world-direction',value:[0,0,1]},thin_film_thickness:450,specular_ior:1.55};
 const op={...empty,properties};assert.ok(m.operationValid(op));assert.equal(m.materialControlMetadata(op).transmission_depth.quantity,'length');assert.equal(m.materialControlMetadata(op).geometry_thin_walled.type,'U.bool');assert.equal(m.materialControlMetadata(op).emission_color.max,undefined);assert.equal(m.materialControlMetadata(op).geometry_normal.quantity,'worldDirection');assert.equal(m.materialControlMetadata(op).thin_film_thickness.quantity,'filmThickness');assert.equal(m.materialControlMetadata(op).specular_ior.quantity,'ior');
 for(const [k,v] of [['base_weight',1.1],['emission_color',[-1,2,3]],['geometry_thin_walled',0],['geometry_normal',{frame:'tangent-space',value:[0,0,1]}],['geometry_normal',{frame:'explicit-world-direction',value:[0,0,.5]}],['transmission_depth',-1],['specular_ior',0],['unknown',1]])assert.equal(m.operationValid({...op,properties:{...properties,[k]:v}}),false,k);
 let p=change(project(),{kind:'insert',operation:op,position:[0,0]});p=change(p,edge('operator/blend','material','material/user:result','bundle'));assert.deepEqual(p.materialComposition.nodes[0].operation.properties,properties);
 const slot={target:{nodeId:'blend',portId:'transmission_depth'},control:{local:{kind:'literal',value:300}}};p.materialComposition.controls.slots.push(slot);assert.doesNotThrow(()=>m.normalizeComposition(p.materialComposition,p));assert.throws(()=>change(p,{kind:'setOperation',node:'blend',operation:{...op,properties:{...properties,transmission_depth:400}}}),/PCS_NATIVE_EDIT_REQUIRED/);
 const ports=m.materialPcsOperatorPorts(op,[slot]);assert.equal(ports.inputs.find(x=>x.id==='transmission_depth').quantity,'length');assert.equal(ports.outputs.find(x=>x.id==='transmission_depth').pcsType,'U.float');
});

test('S159 exact PCS descriptors cover every canonical Uniform property and keep frame wrappers at the Surface boundary',async()=>{
 const m=await import('../ui/material_composition.js');const keys=Object.keys(m.uniformBundleDescriptors);const properties=Object.fromEntries(keys.map(k=>[k,m.uniformBundleDefault(k)]));const op={...m.createOperation('bundle.uniform@1'),properties};
 const metadata=m.materialControlMetadata(op);assert.equal(Object.keys(metadata).length,41);
 for(const [key,qty,unit] of [['specular_ior','ior',undefined],['transmission_dispersion_abbe_number','abbeNumber',undefined],['emission_luminance','luminance','cd/m2'],['thin_film_thickness','filmThickness','um'],['transmission_scatter','transmissionScatter',undefined],['subsurface_radius_scale','radiusScale',undefined],['geometry_normal','worldDirection',undefined]]){assert.equal(metadata[key].quantity,qty,key);assert.equal(m.materialPcsUnit(qty,metadata[key].type),unit,key);}
 assert.deepEqual(m.materialControlLocal({operation:op},'geometry_normal'),[0,0,1]);assert.deepEqual(m.materialControlLocal({operation:op},'geometry_tangent'),[1,0,0]);assert.deepEqual(op.properties.geometry_normal,{frame:'explicit-world-direction',value:[0,0,1]});
 const slots=keys.map(portId=>({target:{nodeId:'physical',portId},control:{local:{kind:'literal',value:m.materialControlLocal({operation:op},portId)}}}));const ports=m.materialPcsOperatorPorts(op,slots);assert.equal(ports.inputs.length,41);assert.equal(ports.outputs.length,42);
 const doc=m.emptyComposition();doc.nodes=[{id:'physical',operation:op}];doc.controls.slots=slots;doc.controls.parameters=[{id:'direction',type:'U.vec3',quantity:'worldDirection',default:[0,0,1]},{id:'radius',type:'U.vec3',quantity:'radiusScale',default:[1,1,1]}];
 assert.deepEqual(m.materialComponentOffers(doc,metadata.geometry_normal,'x','physical'),[]);assert.ok(m.materialComponentOffers(doc,metadata.subsurface_radius_scale,'x','physical').length>0);assert.deepEqual(m.materialComponentOffers(doc,metadata.transmission_scatter,'x','physical'),[]);
});
test('S159 native PCS Canvas offers exact physical quantity links and rejects reinterpretation',async()=>{
 const m=await import('../ui/material_composition.js');const p=project();p.materialComposition.nodes=[{id:'first',operation:{operator:'bundle.uniform@1',properties:{specular_ior:1.6,geometry_normal:{frame:'explicit-world-direction',value:[0,1,0]},transmission_depth:0.4}}},{id:'second',operation:{operator:'bundle.uniform@1',properties:{coat_ior:1.3,geometry_coat_normal:{frame:'explicit-world-direction',value:[0,0,1]},thin_film_thickness:0.4}}}];
 const connect=(from,to)=>m.buildCompositionCandidate(p,{kind:'connectControl',from:{node:'operator/first',port:from},to:{node:'operator/second',port:to}}).project.materialComposition;
 for(const [from,to] of [['specular_ior','coat_ior'],['geometry_normal','geometry_coat_normal']]){const d=connect(from,to);const s=m.materialPcsSlot(d,'second',to);assert.deepEqual(s.control.source,{kind:'input',nodeId:'first',portId:from});assert.deepEqual(s.control.local.value,m.materialControlLocal(p.materialComposition.nodes[1],to));assert.equal(m.materialPcsEdges(d).length,1);}
 assert.throws(()=>connect('transmission_depth','thin_film_thickness'),/PCS_QUANTITY_MISMATCH/);assert.throws(()=>connect('specular_ior','thin_film_thickness'),/PCS_QUANTITY_MISMATCH/);
});

test('S162 semantic Bundle Route admits exact canonical aliases and preserves sparse route authoring',async()=>{
 const {bundleRouteCompatible,uniformBundleDescriptors,operationValid,operationPorts}=await import('../ui/material_composition.js');
 const keys=Object.keys(uniformBundleDescriptors);assert.equal(keys.length,41);
 const op=createOperation('bundle.route@1');assert.ok(operationValid(op));assert.deepEqual(op.routes,{});
 const identity=Object.fromEntries(keys.map(k=>[k,k]));assert.ok(operationValid({...op,routes:identity}));
 const routes={coat_ior:'specular_ior',thin_film_ior:'specular_ior',coat_roughness:'specular_roughness',base_diffuse_roughness:'specular_roughness',geometry_coat_normal:'geometry_normal',emission_color:'emission_color'};
 for(const [to,from] of Object.entries(routes))assert.ok(bundleRouteCompatible(from,to),`${from} -> ${to}`);
 assert.ok(operationValid({...op,routes}));
 for(const [to,from] of [['thin_film_thickness','transmission_depth'],['specular_roughness','base_weight'],['geometry_tangent','geometry_normal'],['base_color','emission_color'],['coat_ior','__proto__'],['rw.generator.mask/1','base_weight']])assert.equal(operationValid({...op,routes:{[to]:from}}),false,`${from} -> ${to}`);
 assert.equal(operationValid({...op,routes:[]}),false);assert.equal(operationValid({...op,routes:{coat_ior:null}}),false);
 assert.equal(operationPorts(op).inputs.length,1);assert.equal(operationPorts(op).outputs.length,1);
 let p=change(project(),{kind:'insert',operation:{...op,routes},position:[0,0]});const b='operator/blend';p=change(p,edge('material/builtin:default-neutral','bundle',b,'material'));p=change(p,edge(b,'material','material/user:result','bundle'));
 assert.deepEqual(normalizeComposition(JSON.parse(JSON.stringify(p.materialComposition)),p).nodes[0].operation.routes,routes);
});

 test('F1 auxiliary role routing keeps exact semantic type and bounded authoring',async()=>{
 const {bundleRouteCompatible,bundleRouteAuxiliaryBase,operationValid,operationPorts}=await import('../ui/material_composition.js');
 const op=createOperation('bundle.route@1');for(const kind of ['mask','data','ao','color','emissionColor','normalTS']){
  const base=`rw.generator.${kind}/1`,a=base+':source',b=base+':alias';assert.equal(bundleRouteAuxiliaryBase(a),base);assert.ok(bundleRouteCompatible(a,b));assert.ok(bundleRouteCompatible(a,base));assert.ok(bundleRouteCompatible(base,b));assert.ok(operationValid({...op,routes:{[b]:a}}));assert.ok(!bundleRouteCompatible(a,base+':1invalid'));assert.ok(!bundleRouteCompatible(a,'base_weight'));
  assert.ok(operationValid({...createOperation('bundle.map@1'),semantic:b}));const split={...createOperation('bundle.split@1'),keys:[b]};assert.ok(operationValid(split));assert.ok(operationPorts(split).outputs.some(x=>x.id===b||x.port===b||x.key===b));
 }
 assert.ok(!bundleRouteCompatible('rw.generator.data/1:source','rw.generator.mask/1:alias'));const routes=Object.fromEntries(Array.from({length:256},(_,i)=>[`rw.generator.mask/1:r${i}`,'rw.generator.mask/1:source']));assert.ok(operationValid({...op,routes}));assert.ok(!operationValid({...op,routes:{...routes,'rw.generator.mask/1:overflow':'rw.generator.mask/1:source'}}));
 });
