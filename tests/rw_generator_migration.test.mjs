import {test} from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync,existsSync} from 'node:fs';
import {createPreviewMaterialStore} from '../ui/preview_materials.js';
import {createPreviewLightingStore} from '../ui/preview_lighting.js';
import {normalizeProjectAppearance,exportProjectAppearance} from '../ui/project_appearance.js';
import {normalizeGeneratorSources,generatorNodeKey} from '../ui/scene_generator_sources.js';
import {projectMaterialGraph} from '../ui/material_editor/services/scene_material_graph.js';
import {nativeBaseColorInput,nativeTextureTransport} from '../ui/renderer/native_base_color_input.js';
import {createRecipeBrowserState,recipeGroups} from '../ui/material_editor/components/recipe_browser.js';
import {operatorLibraryGroup,operatorCategory,operatorDescription,compareOperatorGroups,categoryOrder} from '../ui/texture_graph/operator_presentation.js';
const file=p=>new URL('../'+p,import.meta.url),read=p=>readFileSync(file(p),'utf8');
const old=JSON.parse(read('doc/test_assets/GEN_GENERATOR_APPEARANCE.json'));
test('GEN: canonical Appearance exact pin and transport roundtrip',()=>{
 const store=createPreviewMaterialStore(),lighting=createPreviewLightingStore();
 const loaded=normalizeProjectAppearance(structuredClone(old),['body']);store.loadProjectState(loaded);lighting.loadProjectState?.(loaded.lighting);
 const graph=projectMaterialGraph({materials:store.list(),generatorSources:store.generatorSources(),assignments:loaded.assignments});
 const i=old.generatorSources.instances[0],node=graph.nodes.find(n=>n.id===i.id);
 assert.equal(node.type,'generator');assert.equal(node.key,'generator/'+i.id);assert.equal(node.key,generatorNodeKey(i.id));
 assert.deepEqual(store.generatorSources(),old.generatorSources);assert.deepEqual(store.graphPresentation(),old.graphPresentation);
 assert.deepEqual(graph.edges.map(e=>({from:e.from,output:e.output,input:e.input})),[{from:node.key,output:'color',input:'base_color'}]);
 assert.deepEqual(nativeTextureTransport(nativeBaseColorInput(store.sourceDrafts(),{assignments:{body:old.assignments[0].materialId}})),{generatorSources:old.generatorSources});
 assert.deepEqual(exportProjectAppearance(store,lighting,[{id:'body'}]),old);
});
test('GEN: obsolete and hybrid source schemas rejected',()=>{
 const v=structuredClone(old);v.generatorSources.schema='rw.scene.surfaceSources/1';assert.throws(()=>normalizeProjectAppearance(v,['body']));
 for(const v of ['0.1','0.15','0.16','0.17','0.18','0.19'])assert.throws(()=>normalizeProjectAppearance({...old,contract:'rw.kernel.max.appearance/'+v},['body']));
 const legacyId=structuredClone(old);legacyId.generatorSources.instances[0].id='si_'+'a'.repeat(32);assert.throws(()=>normalizeProjectAppearance(legacyId,['body']));
 const mixed=structuredClone(old);mixed.surfaceSources=mixed.generatorSources;assert.throws(()=>normalizeProjectAppearance(mixed,['body']));
 const dangling=structuredClone(old);dangling.graphPresentation.positions[1].key='surface/'+old.generatorSources.instances[0].id;assert.throws(()=>normalizeProjectAppearance(dangling,['body']));
 assert.throws(()=>normalizeGeneratorSources(v.generatorSources,new Set(old.userMaterials.map(m=>m.id))));
});
test('GEN: old browser preference ignored, catalog headings not mutated',()=>{
 const values=new Map([['rw.surfaceBrowser.v1.MY SURFACES',JSON.stringify({mode:'visual',collapsed:['MY SURFACES/Folder','PROFESSIONAL SURFACES/Panels']})]]),storage={getItem:k=>values.get(k)??null,setItem:(k,v)=>values.set(k,v)};
 const state=createRecipeBrowserState('MY GENERATORS',storage);assert.equal(state.mode,'compact');assert.equal(state.collapsed.size,0);assert.equal(values.size,1);state.save();assert.equal(values.size,2);
 const row={id:'checker',librarySection:'PROFESSIONAL SURFACES',presentation:{name:'Real surface',category:'Panels'}};const groups=recipeGroups([row]);assert.equal(groups[0].name,'PROFESSIONAL GENERATORS');assert.equal(row.librarySection,'PROFESSIONAL SURFACES');assert.equal(row.presentation.name,'Real surface');
});
test('GEN: artist workflow classifies every current registry signature without Other',()=>{
 for(const id of ['maskShape.circle@1','shape2.rectangle@1'])assert.equal(operatorLibraryGroup(id,operatorCategory(id)),'Shapes');
 for(const id of ['pattern.checker@2','pattern.gradient@1'])assert.equal(operatorLibraryGroup(id),'Patterns & Gradients');
 assert.equal(operatorLibraryGroup('noise.fbm@1'),'Noise');assert.equal(operatorLibraryGroup('coord.uv@1'),'Coordinates / UV');assert.equal(operatorLibraryGroup('color.ramp@1'),'Color / Blend');assert.equal(operatorLibraryGroup('profile.vGroove@1'),'Surface Features');assert.equal(operatorLibraryGroup('shape2.difference@1'),'Shape & SDF Operations');assert.equal(operatorCategory('maskShape.circle@1'),'Mask Shapes');
 const registry=JSON.parse(read('engine/rw_texture_engine/resources/RW_PROCEDURAL_TEXTURE_NODE_REGISTRY_0_2.json'));assert.equal(registry.operators.length,178);
 for(const op of registry.operators){const category=operatorLibraryGroup(op.id);assert.ok(categoryOrder.includes(category)&&category!=='Unclassified',op.id);const description=operatorDescription(op.id,op);assert.ok(description.length>10&&description!==op.semantics,op.id);}
 assert.deepEqual(['Noise','Patterns & Gradients','Shapes','Values','Math'].sort(compareOperatorGroups),['Values','Shapes','Patterns & Gradients','Noise','Math']);
});
test('GEN: native namespace separate from legacy ingress and geometry',()=>{
 assert.match(read('engine/rw_material_system/src/generator_sources.rs'),/pub struct SceneGeneratorSources/);
 assert.match(read('engine/rw_texture_engine/src/generator_interface.rs'),/pub struct GeneratorInterface/);
 for(const p of ['src-tauri/src/rw_gpu_editor_adapter.rs','src-tauri/src/rw08_material_preview.rs'])assert.match(read(p),/rename="generatorSources"\)\] generator_sources:Option<rw_material_system::generator_sources::SceneGeneratorSources>/);
 assert.ok(existsSync(file('src-tauri/src/live_generator_runtime.rs')));assert.ok(!existsSync(file('src-tauri/src/live_surface_runtime.rs')));assert.ok(existsSync(file('engine/rw_kernel/src/surface.rs')));
});
