// F1.5 acceptance: one parametric Icosphere, no new Scene authority or UI renderer.
import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {join,dirname,resolve} from 'node:path';
import {fileURLToPath} from 'node:url';
import {PREVIEW_TYPES} from '../ui/create_palette.js';
import {describeObjectType} from '../ui/definition_catalog.js';
import {toolbarIcon,TOOLBAR_ICON_NAMES} from '../ui/toolbar_icons.js';
import {defaultPrimitiveGraph,previewEvaluatedDimensions,applyPreviewCommand,PREVIEW_OPERATIONS,OP_PRIMITIVE_ICOSPHERE} from '../ui/construction_model.js';
import {authoredParameterValue,effectiveParameterValue,isParameterDriven} from '../ui/owned_parameter.js';
import {graphParameterInspector,defineGraphParameter,connectParameterNode} from '../ui/graph_parameters.js';
const root=resolve(dirname(fileURLToPath(import.meta.url)),'..');
const src=rel=>readFileSync(join(root,rel),'utf8');
const typeId='rw.geometry.icosphere';
const expectedBase=20*((1+Math.sqrt(5))/2)/Math.sqrt(1+((1+Math.sqrt(5))/2)**2);
const object=graph=>({id:'ico',construction:graph,graphParameterValues:{}});

test('F1.5 Icosphere is a Primitive CREATE entry with its own shared SVG icon',()=>{
 const entry=PREVIEW_TYPES.find(x=>x.typeId===typeId);
 assert.ok(entry);assert.ok(entry.capabilities.includes('geometry.mesh'));
 const definition=describeObjectType(entry);
 assert.equal(definition.category,'Primitives');assert.equal(definition.kind,'primitive');
 assert.equal(definition.icon,'primitive-icosphere');
 assert.ok(TOOLBAR_ICON_NAMES.includes(definition.icon));
 assert.match(toolbarIcon(definition.icon),/<circle/);
 const op=PREVIEW_OPERATIONS.operations.find(x=>x.operationId===OP_PRIMITIVE_ICOSPHERE);
 assert.equal(op.category,'Primitive');
 assert.deepEqual(op.parameters.map(p=>p.id),['radius','subdivisions']);
 assert.deepEqual(op.parameters.map(p=>[p.min,p.max]),[[0.001,1e8],[0,5]]);
 assert.ok(op.optionalInputs.some(p=>p.id==='radius'));
 assert.ok(op.optionalInputs.some(p=>p.id==='subdivisions'));
});

test('F1.5 Quick Create emits only Primitive + Output with two stable owned public parameters',()=>{
 const graph=defaultPrimitiveGraph(OP_PRIMITIVE_ICOSPHERE);
 assert.deepEqual(graph.nodes.map(n=>n.operationId),[OP_PRIMITIVE_ICOSPHERE,'rw.operation.output.geometry']);
 assert.equal(graph.connections.length,1);assert.equal(graph.connections[0].fromPort,'geometry');
 assert.deepEqual(graph.nodes[0].parameters,{radius:10,subdivisions:2});
 assert.deepEqual(graph.interfaceParameters.map(x=>x.uid),['gp_primitive_radius','gp_primitive_subdivisions']);
 const [radius,level]=graph.interfaceParameters;
 assert.equal(radius.valueType,'length');assert.ok(radius.directHandle);
 assert.equal(level.valueType,'integer');assert.equal(level.min,0);assert.equal(level.max,5);
 assert.equal(level.directHandle,null);
 assert.deepEqual(level.owner,{nodeId:'primitive',parameterId:'subdivisions'});
 assert.match(graphParameterInspector(object(graph),String),/Subdivision Level/);
 assert.deepEqual(previewEvaluatedDimensions(object(graph)),[20,20,20]);
});

test('F1.5 level 0 gives the exact original Icosahedron bounds, level >=1 reaches the full sphere diameter',()=>{
 const graph=defaultPrimitiveGraph(OP_PRIMITIVE_ICOSPHERE);
 const node=graph.nodes[0];
 node.parameters.subdivisions=0;
 assert.ok(previewEvaluatedDimensions(object(graph)).every(x=>Math.abs(x-expectedBase)<1e-9));
 for(let i=1;i<=5;i++){node.parameters.subdivisions=i;assert.deepEqual(previewEvaluatedDimensions(object(graph)),[20,20,20]);}
});

test('F1.5 invalid levels fail closed and never mutate the original Construction',()=>{
 const graph=defaultPrimitiveGraph(OP_PRIMITIVE_ICOSPHERE);
 for(const level of [-1,1.5,6,Number.NaN]){
  assert.throws(()=>applyPreviewCommand(graph,'construction.set_parameter',{nodeId:'primitive',parameter:'subdivisions',value:level}));
  const clone=structuredClone(graph);clone.nodes[0].parameters.subdivisions=level;
  assert.equal(previewEvaluatedDimensions(object(clone)),null);
 }
 assert.equal(graph.nodes[0].parameters.subdivisions,2);
 const g0=applyPreviewCommand(graph,'construction.set_parameter',{nodeId:'primitive',parameter:'subdivisions',value:0});
 assert.equal(g0.nodes[0].parameters.subdivisions,0);
 assert.equal(graph.nodes[0].parameters.subdivisions,2);
});

test('F1.5 Radius external Typed Override and disconnect preserve owned authored value',()=>{
 let graph=defaultPrimitiveGraph(OP_PRIMITIVE_ICOSPHERE);
 graph=defineGraphParameter(graph,{label:'External Radius',valueType:'length'});
 const independent=graph.interfaceParameters.find(p=>!p.owner);independent.defaultValue=15;
 graph=connectParameterNode(graph,independent.uid,'primitive','radius');
 const owned=graph.interfaceParameters.find(p=>p.owner?.parameterId==='radius');
 assert.equal(authoredParameterValue(object(graph),owned),10);
 assert.equal(effectiveParameterValue(object(graph),owned),15);
 assert.equal(isParameterDriven(graph,owned),true);
 assert.deepEqual(previewEvaluatedDimensions(object(graph)),[30,30,30]);
 graph.connections=graph.connections.filter(c=>c.toPort!=='radius');
 assert.equal(effectiveParameterValue(object(graph),owned),10);
 assert.deepEqual(previewEvaluatedDimensions(object(graph)),[20,20,20]);
});

test('F1.5 Subdivision Level accepts an independent integer Typed Override without erasing local Level 2',()=>{
 let graph=defaultPrimitiveGraph(OP_PRIMITIVE_ICOSPHERE);
 graph=defineGraphParameter(graph,{label:'External Level',valueType:'integer'});
 const independent=graph.interfaceParameters.find(p=>!p.owner);independent.defaultValue=0;
 graph=connectParameterNode(graph,independent.uid,'primitive','subdivisions');
 const level=graph.interfaceParameters.find(p=>p.owner?.parameterId==='subdivisions');
 assert.equal(authoredParameterValue(object(graph),level),2);
 assert.equal(effectiveParameterValue(object(graph),level),0);
 assert.ok(previewEvaluatedDimensions(object(graph)).every(x=>Math.abs(x-expectedBase)<1e-9));
 graph.connections=graph.connections.filter(c=>c.toPort!=='subdivisions');
 assert.equal(effectiveParameterValue(object(graph),level),2);
 assert.deepEqual(previewEvaluatedDimensions(object(graph)),[20,20,20]);
});

test('F1.5 native Source → Graph → Builder → Inspector → GLB route is registered for Icosphere',()=>{
 const registry=JSON.parse(src('engine/rw_kernel/src/primitive_definitions.json'));
 const ico=registry.definitions.find(d=>d.operationId==='rw.operation.primitive.icosphere');
 assert.ok(ico);
 assert.deepEqual(ico.fields.map(f=>f.id),['radius','subdivisions']);
 assert.equal(ico.fields[1].max,5);
 assert.equal(ico.objectTypes[0].icon,'primitive-icosphere');
 assert.match(src('engine/rw_kernel/src/primitive_solids.rs'),/icosphere/i);
 assert.match(src('engine/rw_kernel/src/geometry_builders.rs'),/primitive_definition_registry::definitions\(\)/);
 for(const rel of ['engine/rw_kernel/src/providers/primitives.rs','engine/rw_kernel/src/operation_graph.rs','engine/rw_kernel/src/graph_parameters.rs'])assert.match(src(rel),/primitive_definition_registry/);
 for(const rel of ['ui/app.js','ui/construction_model.js','ui/definition_catalog.js','ui/owned_parameter.js','ui/graph_parameters.js','ui/construction_node_design.js','ui/construction_add_menu.js'])assert.match(src(rel),/primitive_registry\.generated|PRIMITIVE_|owned_parameter/i);
 assert.match(src('engine/rw_kernel/src/primitive_solids/icosphere.rs'),/midpoint_projected/);
 assert.match(src('engine/rw_kernel/src/primitive_solids/icosphere.rs'),/ICOSPHERE_MAX_SUBDIVISIONS:u32=5/);
 assert.match(src('src-tauri/src/editor_document.rs'),/f15_icosphere_native_create/);
 assert.match(src('ui/app.js'),/\(o\.capabilities\|\|\[\]\)\.includes\('geometry\.mesh'\)/);
});
