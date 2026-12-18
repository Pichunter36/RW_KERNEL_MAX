import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {newDraft} from '../ui/texture_graph/model.js';
import {libraryDocuments,canonicalAuthoring,matchesSavedRecipe,persistDraft,admitSavedDraft,configuredGraphCopy,configureSavedDraft} from '../ui/texture_graph/generator_authoring.js';
const d=()=>{const v=newDraft('graph_'+'a'.repeat(32));v.authoring={role:'GENERATOR',archived:false};v.recipe.presentation.name='My Surface';return v;};
const receipt=(v)=>({catalog:{schema:'rw.generator.graphCatalog/1',graphs:v?{[v.recipe.id]:v}:{}},catalogHash:v?'hash1':null,storageMode:'SPLIT',documentHashes:v?{[v.recipe.id]:'sha256:'+'a'.repeat(64)}:{}});
const row=v=>({id:'custom_'+'b'.repeat(64),revisionKey:'b'.repeat(64),recipeId:v.recipe.id,revision:1,current:true,archived:false,outputs:[{id:'map'}],parameters:[],tile:{defaultSizeMm:[100,100]},presentation:{name:v.recipe.presentation.name}});
test('SAL saved draft visible without publishing, legacy role not guessed, archive independent',()=>{let v=d();assert.equal(libraryDocuments(receipt(v),[])[0].head,null);assert.equal(libraryDocuments(receipt(v),[])[0].role,'GENERATOR');delete v.authoring;assert.throws(()=>libraryDocuments(receipt(v),[]),/Invalid generator document/);v.authoring={role:'MODULE',archived:true};assert.equal(libraryDocuments(receipt(v),[row(v)])[0].archived,true);});
test('SAL native source matches saved graph ignoring only presentation, stale head blocked',()=>{let v=d();let r=structuredClone(v.recipe);delete r.presentation;const record={name:'My Surface',recipe:r};assert.ok(matchesSavedRecipe(v,record));v.recipe.presentation.nodeLabels.foo='layout';assert.ok(matchesSavedRecipe(v,record));v.recipe.tile.defaultSizeMm=[200,100];assert.equal(matchesSavedRecipe(v,record),false);});
test('SAL CAS save exact full draft, rejects changed document and stale context before write',async()=>{const v=d();let writes=0;const invoke=async(cmd,args)=>{if(cmd==='rw_generator_graph_catalog')return receipt();if(cmd==='rw_generator_graph_save'){writes++;assert.equal(args.expectedDocumentHash,null);return receipt(args.draft);}throw Error(cmd);};assert.equal((await persistDraft(invoke,v,null)).catalog.graphs[v.recipe.id].authoring.role,'GENERATOR');assert.equal(writes,1);await assert.rejects(persistDraft(invoke,v,'wrong'),/changed on disk/);await assert.rejects(persistDraft(invoke,v,null,null,()=>false),/context changed/);assert.equal(writes,1);});
test('SAL save is not rolled back when admission fails; archive not implicitly restored',async()=>{const v=d();let calls=0;const invoke=async(cmd)=>{calls++;if(cmd==='rw_generator_recipe_list')return [];throw Error('PT_ADMISSION_FAILURE');};assert.equal((await admitSavedDraft(invoke,v)).ready,false);assert.equal(calls,0);v.recipe.outputs=[{id:'map',source:{node:'x',port:'out'}}];assert.match((await admitSavedDraft(invoke,v)).reason,/PT_ADMISSION_FAILURE/);assert.equal(calls,2);const archivedRow={...row(v),archived:true};assert.match((await admitSavedDraft(async cmd=>{assert.equal(cmd,'rw_generator_recipe_list');return [archivedRow];},v)).reason,/archived/);});
test('SAL configured graph copy preserves current overrides, tile, seed and original; current save preserves identity/layout',()=>{const v=d();v.recipe.parameters=[{id:'radius',default:3}];v.recipe.presentation.nodePositions.x=[12,15];const config={name:'New',overrides:{radius:7},tile:[300,200],seed:11};const c=configuredGraphCopy({recipe:v.recipe},config);assert.notEqual(c.recipe.id,v.recipe.id);assert.equal(c.recipe.parameters[0].default,7);assert.equal(v.recipe.parameters[0].default,3);assert.deepEqual(c.recipe.tile.defaultSizeMm,[300,200]);assert.equal(c.settings.seed,11);const next=configureSavedDraft(v,config);assert.equal(next.recipe.id,v.recipe.id);assert.deepEqual(next.recipe.presentation.nodePositions,v.recipe.presentation.nodePositions);assert.throws(()=>configuredGraphCopy({recipe:v.recipe},{...config,overrides:{unknown:1}}),/Unknown/);});
test('SAL UI zone contract: overlay not operator browser, direct only 2D branch, production in right output',()=>{const read=p=>readFileSync(new URL('../'+p,import.meta.url),'utf8'),s=read('ui/texture_graph/workspace.js'),p=read('ui/material_editor/components/procedural_preview.js');assert.doesNotMatch(s,/openEditorDialog\(left,/);assert.match(s,/mountUnifiedOutput\(productionHost,/);assert.match(s,/else if\(view==='preview'\)bar.append\(action\(direct\?/);assert.match(s,/documentBar.append\(file,name\)/);assert.match(s,/\['NODE PROPERTIES','PARAMETERS','OUTPUT'\]/);assert.match(p,/\['SYSTEM','MY GENERATORS'\]/);assert.match(p,/matchesSavedRecipe\(d.draft,record\)/);assert.doesNotMatch(p,/mountOutput\(outPanel\)|mountUnifiedOutput|rw_pt_production_bake/);});
test('split catalog rejects missing, stale, malformed or mis-keyed document hash before any Save',async()=>{
 const v=d(),id=v.recipe.id,base=receipt(v),other='graph_'+'b'.repeat(32);
 for(const hashes of [{},{[id]:'hash1'},{[id]:'sha256:'+'A'.repeat(64)},{[id]:'sha256:'+'a'.repeat(64),[other]:'sha256:'+'b'.repeat(64)}]){
  let calls=0;await assert.rejects(persistDraft(async()=>{calls++;},v,canonicalAuthoring(v),{...base,documentHashes:hashes}),/CATALOG_IDENTITY_INVALID/);assert.equal(calls,0);
 }
 assert.throws(()=>libraryDocuments({...base,catalog:{...base.catalog,graphs:{[other]:v}}},[]),/CATALOG_IDENTITY_INVALID/);
});
test('split Save readback failure is uncertain, not implicit retry; pending document edits are not saved silently',async()=>{
 const v=d(),base=receipt(v);let calls=0;
 await assert.rejects(persistDraft(async()=>{calls++;return {...base,documentHashes:{}};},v,canonicalAuthoring(v),base),/SAVE_UNCERTAIN/);assert.equal(calls,1);
 const moving=d();await assert.rejects(persistDraft(async()=>{moving.settings.seed=123;return receipt();},moving,null),/context changed/);
});
test('revision receipt from a stale authoring context is never applied as READY',async()=>{
 const v=d();v.recipe.outputs=[{id:'map',source:{node:'x',port:'out'}}];let active=true;
 const result=await admitSavedDraft(async cmd=>{if(cmd==='rw_generator_recipe_list')return [];active=false;return row(v);},v,()=>active);
 assert.equal(result.ready,false);assert.match(result.reason,/may be committed/);
});

test('S181 revision admission never publishes a moving or archived working draft',async()=>{
 const v=d();v.recipe.outputs=[{id:'map',source:{node:'x',port:'out'}}];let calls=[];
 const result=await admitSavedDraft(async cmd=>{calls.push(cmd);v.settings.seed=42;return [];},v);
 assert.equal(result.ready,false);assert.match(result.reason,/context changed/);assert.deepEqual(calls,['rw_generator_recipe_list']);
 v.authoring.archived=true;calls=[];assert.match((await admitSavedDraft(async cmd=>{calls.push(cmd);},v)).reason,/archived/);assert.deepEqual(calls,[]);
});
test('S181 READY requires active exact HEAD receipt, never archived or superseded',async()=>{
 const v=d();v.recipe.outputs=[{id:'map',source:{node:'x',port:'out'}}];
 for(const bad of [{...row(v),current:false},{...row(v),archived:true},{...row(v),recipeId:'graph_'+'c'.repeat(32)}]){
  const r=await admitSavedDraft(async cmd=>cmd==='rw_generator_recipe_list'?[]:bad,v);
  assert.equal(r.ready,false);assert.match(r.reason,/REVISION_UNCERTAIN/);
 }
 const r=await admitSavedDraft(async(cmd,args)=>{if(cmd==='rw_generator_recipe_list')return [];assert.deepEqual(args.draft,v);return row(v);},v);
 assert.equal(r.ready,true);
});

test('S190 configured copies retain authored parameter order and boundary extensions, never a borrowed editor projection',async()=>{
 const {duplicateGeneratorDraft}=await import('../ui/texture_graph/generator_authoring.js');const v=d();v.recipe.schema='rw.texture.recipe/0.4';v.recipe.parameters=[{id:'a',visibility:'public',default:0.2},{id:'b',visibility:'internal',default:0.5}];v.recipe.presentation.parameterOrder=['b','a'];
 v.recipe.nodes=[{id:'one',op:'control.number@1',valueDescriptor:{default:0.2,min:0.1,max:0.6},inputs:{}},{id:'two',op:'math.abs@1',inputs:{x:{node:'one',port:'field'}},fieldFallbacks:{x:[{node:'one',port:'field'}]}}];v.recipe.compositeUniformExports=[{id:'number',type:'U.float',quantity:'scalar',source:{kind:'edge',nodeId:'one',portId:'out'}}];v.pcsEditorView={schema:'rw.pcs.editorView/1'};
 const c=configuredGraphCopy({recipe:v.recipe},{name:'Copy',overrides:{a:0.3},seed:2});const independent=duplicateGeneratorDraft(v);
 for(const copy of [c,independent]){assert.deepEqual(copy.recipe.presentation.parameterOrder,['b','a']);assert.deepEqual(copy.recipe.nodes,v.recipe.nodes);assert.deepEqual(copy.recipe.compositeUniformExports,v.recipe.compositeUniformExports);assert.equal(copy.pcsEditorView,undefined);assert.notEqual(copy.recipe.id,v.recipe.id);}
 assert.equal(v.recipe.parameters[0].default,0.2);assert.equal(c.recipe.parameters[0].default,0.3);assert.equal(v.pcsEditorView.schema,'rw.pcs.editorView/1');
});
