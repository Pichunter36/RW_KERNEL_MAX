import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {newDraft} from '../ui/texture_graph/model.js';
import {canonicalAuthoring,configureSavedDraft} from '../ui/texture_graph/generator_authoring.js';
import {createAuthoringSessions,libraryConfiguration,graphPreviewSource} from '../ui/texture_graph/generator_session.js';
const read=p=>readFileSync(new URL('../'+p,import.meta.url),'utf8');
const draft=()=>{const d=newDraft('graph_'+'a'.repeat(32));d.recipe.parameters=[{id:'gain',type:'U.float',default:1}];return d;};
const change=(s,d,seed,gain=2)=>s.edit(g=>Object.assign(g,configureSavedDraft(d,{overrides:{gain},tile:[300,200],seed})));
test('Library and Construction retain one session and undo/redo stack',()=>{const d=draft(),a=createAuthoringSessions(),s=a.acquire(d);change(s,d,17);const other=a.acquire(structuredClone(d));assert.equal(s,other);assert.equal(other.dirty,true);assert.equal(other.history.undo,true);assert.deepEqual(libraryConfiguration(d,other.doc),{overrides:{gain:2},seed:17,tile:[300,200]});other.undo();assert.equal(s.dirty,false);other.redo();assert.equal(s.doc.settings.seed,17);assert.equal(s.dirty,true);});
test('save updates shared CAS baseline without replacing history; discard restores saved document',()=>{const d=draft(),a=createAuthoringSessions(),s=a.acquire(d);change(s,d,17);const saved=structuredClone(s.doc);s.markSaved(saved);a.record(s,saved);assert.equal(a.acquire(saved),s);assert.equal(a.lookup(s).baseline,canonicalAuthoring(saved));assert.equal(s.history.undo,true);change(s,saved,18,3);assert.equal(s.dirty,true);assert.equal(s.discard(),true);assert.equal(s.dirty,false);assert.equal(s.doc.settings.seed,17);assert.equal(s.history.undo,false);});
test('dirty session rejects a different disk baseline and retains its working document',()=>{const d=draft(),a=createAuthoringSessions(),s=a.acquire(d);change(s,d,17);const changed=structuredClone(d);changed.settings.seed=99;assert.throws(()=>a.acquire(changed),/changed on disk/);assert.equal(s.doc.settings.seed,17);assert.equal(a.acquire(d),s);assert.equal(a.lookup(s).baseline,canonicalAuthoring(d));s.discard();assert.notEqual(a.acquire(changed),s);});
test('Library projection cannot substitute old executable source for a structurally changed graph',()=>{const d=draft(),w=configureSavedDraft(d,{overrides:{gain:2},tile:[300,200],seed:17});assert.ok(libraryConfiguration(d,w));w.recipe.tile.boundary='wrap';assert.equal(libraryConfiguration(d,w),null);w.recipe.tile.boundary='clamp';w.recipe.presentation.name='Another';assert.equal(libraryConfiguration(d,w),null);});
test('graph 3D source excludes graph layout, preserves aspect and changes with source or seed',()=>{const d=draft();d.recipe.outputs=[{id:'color',semantic:'baseColor',encoding:'srgb8.rgb',source:{node:'node_1',port:'out'}}];d.recipe.tile.defaultSizeMm=[300,200];const a=graphPreviewSource(d),q=JSON.parse(a.requestJson);assert.equal(q.width,512);assert.equal(q.height,341);assert.equal(q.recipeId,d.recipe.id);assert.equal(JSON.parse(a.graphRecipeJson).presentation,undefined);d.recipe.presentation.nodePositions.node_1=[5,12];assert.deepEqual(graphPreviewSource(d),a);d.settings.seed=4;assert.notEqual(graphPreviewSource(d).requestJson,a.requestJson);d.recipe.parameters[0].default=2;assert.notEqual(graphPreviewSource(d).graphRecipeJson,a.graphRecipeJson);d.recipe.outputs[0].source=null;assert.throws(()=>graphPreviewSource(d),/Connect all/);});
test('native working-graph route admits workspace exact dependencies and previews without publishing or staging',()=>{const graph=read('src-tauri/src/texture_graph.rs').split('pub(crate) fn transient_graph_bundle')[1].split('#[cfg(test)]')[0],host=read('src-tauri/src/rw08_material_preview.rs'),pbr=read('ui/material_editor/components/texture_pbr_preview.js');assert.match(graph,/is_graph_id/);assert.match(graph,/resolve_pcs_inputs[\s\S]*?make_plan\(&r,key,q,true,false[\s\S]*?get_or_build/);assert.match(graph,/project:\{\}/);assert.match(graph,/pack_transient_graph/);assert.doesNotMatch(graph,/stage_graph\(|write_verified\(|recipe_publish/);assert.match(host,/graph_recipe_json.is_some\(\).*?session.production_connection/);assert.match(host,/cache_request[\s\S]*?d.request==cache_request/);assert.match(pbr,/graphRecipeJson:current.graphRecipeJson/);});
test('zone routing guards dirty navigation and keeps direct out of 3D',()=>{const graph=read('ui/texture_graph/workspace.js'),lib=read('ui/material_editor/components/procedural_preview.js'),shell=read('ui/material_editor/editor_runtime.js');assert.match(graph,/else if\(view==='preview'\)bar.append\(action\(direct\?/);assert.match(graph,/graphPreviewSource\(doc\(\)\)/);assert.doesNotMatch(lib,/UNSAVED SURFACE|SAVE & CONTINUE/);assert.match(lib,/PREVIEW PARAMETERS/);assert.match(shell,/from==='procedural'\)return view.requestLeave/);assert.match(shell,/from==='textureGraph'[\s\S]*?view.requestLeave/);assert.match(graph,/requestDiscard/);});
test('S182 a superseded clean session cannot replace the new exact baseline or resurrect after clear',()=>{
 const d=draft(),a=createAuthoringSessions(),old=a.acquire(d);const changed=structuredClone(d);changed.settings.seed=99;const latest=a.acquire(changed);assert.notEqual(old,latest);
 assert.throws(()=>a.record(old,d),/Another working session/);assert.equal(a.lookup(latest).baseline,canonicalAuthoring(changed));assert.equal(a.lookup(old),null);
 a.clear();assert.throws(()=>a.record(latest,changed),/Another working session/);assert.notEqual(a.acquire(changed),latest);
});
test('S182 document identity and internal parameter edits cannot become public configuration',()=>{
 const d=draft(),a=createAuthoringSessions(),different=structuredClone(d);different.recipe.id='graph_'+'b'.repeat(32);assert.throws(()=>a.acquire(d,different),/identity mismatch/);
 const s=a.acquire(d);assert.throws(()=>a.record(s,different),/identity mismatch/);
 d.recipe.schema='rw.texture.recipe/0.4';d.recipe.parameters[0].visibility='internal';const w=structuredClone(d);w.recipe.parameters[0].default=2;assert.equal(libraryConfiguration(d,w),null);
});
test('S183 Generator history snapshots and exact saved baseline cannot be mutated outside their owner',()=>{
 const d=draft(),a=createAuthoringSessions(),s=a.acquire(d);const baseline=canonicalAuthoring(d);let escaped;const input={id:'extra',type:'U.float',default:3};
 s.edit(g=>{g.recipe.parameters.push(input);escaped=g;});input.default=99;escaped.recipe.parameters[0].default=77;
 assert.equal(s.doc.recipe.parameters[0].default,1);assert.equal(s.doc.recipe.parameters[1].default,3);
 assert.throws(()=>{s.doc.recipe.parameters[0].default=100;},TypeError);
 const row=a.lookup(s);row.snapshot.recipe.parameters[0].default=50;row.baseline='forged';assert.equal(a.lookup(s).baseline,baseline);assert.equal(a.lookup(s).snapshot.recipe.parameters[0].default,1);
 const changed=JSON.stringify(s.doc);assert.throws(()=>s.edit(g=>{g.recipe.id='graph_'+'b'.repeat(32);}),/identity mismatch/);assert.equal(JSON.stringify(s.doc),changed);
 assert.throws(()=>s.markSaved({...s.doc,recipe:{...s.doc.recipe,id:'graph_'+'b'.repeat(32)}}),/identity mismatch/);
 assert(s.undo());assert.equal(s.dirty,false);assert(s.redo());assert.equal(JSON.stringify(s.doc),changed);assert(s.discard());assert.equal(s.dirty,false);assert.deepEqual(s.history,{undo:false,redo:false});
});

test('S190 derived native view hydration and reordered keys do not dirty authored state or destroy redo',()=>{
 const d=draft();d.recipe.schema='rw.texture.recipe/0.4';const view={schema:'rw.pcs.editorView/1',controls:[]};const sessions=createAuthoringSessions();const s=sessions.acquire(d,{...d,pcsEditorView:view});
 assert.equal(s.dirty,false);assert.equal(s.edit(g=>{g.settings.seed=4;}),true);assert(s.undo());assert.equal(s.dirty,false);
 assert.equal(s.edit(g=>{g.pcsEditorView={...view,controls:[{effective:1}]};g.settings={seed:0,height:512,width:512};}),false);
 assert.equal(s.dirty,false);assert.equal(s.history.redo,true);assert.equal(s.doc.pcsEditorView.controls.length,1);
 assert(s.redo());assert.equal(s.doc.settings.seed,4);assert.equal(s.dirty,true);assert(s.undo());assert.equal(s.dirty,false);
 const forged=structuredClone(d);forged.settings.seed=77;assert.throws(()=>sessions.acquire(d,forged),/identity mismatch/);
});
test('S190 failed or reentrant document transaction cannot change authored state, baseline, or history',()=>{
 const s=createAuthoringSessions().acquire(draft());s.edit(g=>{g.settings.seed=8;});s.undo();const before=s.doc;
 for(const fn of [g=>{g.settings.seed=99;s.redo();},g=>{g.settings.seed=99;s.markSaved();},g=>{g.settings.seed=99;throw Error('rejected');},g=>{g.settings.seed=99;return Promise.resolve();}]){
  assert.throws(()=>s.edit(fn));assert.equal(s.doc,before);assert.equal(s.dirty,false);assert.deepEqual(s.history,{undo:false,redo:true});
 }
 assert(s.redo());const saved=s.doc;s.edit(g=>{g.settings.seed=11;});s.markSaved(saved);assert.equal(s.dirty,true);assert(s.discard());assert.equal(s.doc.settings.seed,8);assert.equal(s.dirty,false);
});

test('S191 clean re-acquire refreshes only derived view, dirty re-acquire retains working state and redo',()=>{
 const d=draft();d.recipe.schema='rw.texture.recipe/0.4';d.recipe.parameters[0].visibility='public';const sessions=createAuthoringSessions();
 const hydrated={...d,pcsEditorView:{schema:'rw.pcs.editorView/1',controls:[{effective:1}]}};const s=sessions.acquire(hydrated);
 assert.equal(sessions.lookup(s).baseline,canonicalAuthoring(d));assert.equal(sessions.lookup(s).snapshot.pcsEditorView,undefined);
 s.edit(g=>{g.settings.seed=9;});assert(s.undo());
 const fresh={...d,pcsEditorView:{schema:'rw.pcs.editorView/1',controls:[{effective:2}]}};
 assert.equal(sessions.acquire(d,fresh),s);assert.equal(s.doc.pcsEditorView.controls[0].effective,2);assert.equal(s.dirty,false);assert.equal(s.history.redo,true);
 assert(s.redo());const working=s.doc;assert.equal(sessions.acquire(d,fresh),s);assert.equal(s.doc,working);assert.equal(s.doc.settings.seed,9);
 assert.deepEqual(libraryConfiguration(d,{...s.doc,pcsEditorView:fresh.pcsEditorView}),{overrides:{},seed:9,tile:d.recipe.tile.defaultSizeMm});
 const saved=s.doc;s.markSaved(saved);sessions.record(s,saved);assert.equal(sessions.lookup(s).snapshot.pcsEditorView,undefined);assert.equal(sessions.acquire(saved),s);
});
