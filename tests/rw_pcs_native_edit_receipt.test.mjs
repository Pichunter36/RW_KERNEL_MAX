import {test} from 'node:test';
import assert from 'node:assert/strict';
import {prepareNativeEdit} from '../ui/graph_ui/native_edit_receipt.js';
const sha=x=>x.repeat(64);
function fixture(){
 let state={scope:'session-a/graph-a',revision:1,contextKey:'seed:1',documentJson:'{"old":true}',documentSha256:sha('a')};
 let count=0;
 const response={beforeSha256:sha('a'),afterSha256:sha('b'),documentJson:'{"new":true}',effectiveBeforeSha256:sha('c'),effectiveAfterSha256:sha('c'),retainedReferences:['parameter:mainRadius']};
 const api={readSnapshot:()=>state,requestNative:async(s,req)=>{assert.equal(s.documentJson,state.documentJson);assert.equal(JSON.parse(req).expectedDocumentSha256,s.documentSha256);return response;},commitExact:(before,after)=>{assert.equal(before.revision,state.revision);count++;state={...state,revision:state.revision+1,documentJson:after.documentJson,documentSha256:after.afterSha256};return true;}};
 return {api,response,update:changes=>{state={...state,...changes};},count:()=>count};
}
const command={kind:'copySelection',nodeIds:{a:'b'}};
test('native receipt remains immutable until explicit single domain commit',async()=>{
 const f=fixture();const p=await prepareNativeEdit(f.api,command);assert.equal(f.count(),0);assert.deepEqual(p.receipt.retainedReferences,['parameter:mainRadius']);
 f.response.documentJson='malicious mutation';f.response.retainedReferences.push('late');assert.equal(p.receipt.documentJson,'{"new":true}');assert.equal(p.receipt.retainedReferences.length,1);
 assert.equal(p.commit(),true);assert.equal(f.count(),1);assert.throws(()=>p.commit(),/PCS_EDIT_STALE/);assert.equal(f.count(),1);
});
test('late receipt is rejected before any history mutation',async()=>{
 const f=fixture();let resolve;f.api.requestNative=()=>new Promise(r=>{resolve=r;});
 const p=prepareNativeEdit(f.api,command);f.update({revision:2});resolve(f.response);await assert.rejects(p,/PCS_EDIT_STALE/);assert.equal(f.count(),0);
});
test('session, revision, exact bytes and context changes fence an already prepared receipt',async()=>{
 for(const update of [{scope:'session-b/graph-a'},{revision:2},{contextKey:'seed:2'},{documentJson:'{"old":false}'},{documentSha256:sha('d')}]){
  const f=fixture();const p=await prepareNativeEdit(f.api,command);f.update(update);assert.throws(()=>p.commit(),/PCS_EDIT_STALE/);assert.equal(f.count(),0);
 }
});
test('invalid or failed native reply never installs candidate',async()=>{
 for(const patch of [{beforeSha256:sha('d')},{afterSha256:'bad'},{documentJson:null},{retainedReferences:[null]}]){
  const f=fixture();Object.assign(f.response,patch);await assert.rejects(prepareNativeEdit(f.api,command),/PCS_EDIT_RECEIPT/);assert.equal(f.count(),0);
 }
 const f=fixture();f.api.requestNative=async()=>{throw Error('PCS_CYCLE');};await assert.rejects(prepareNativeEdit(f.api,command),/PCS_CYCLE/);assert.equal(f.count(),0);
});

import {admitEditorView,makePcsDraft,pcsExpression,pcsConnect,proposePcsEdit,admitMigratedDraft,pcsPreviewRecipe,pcsPreviewOutput,pcsPersistentDraft,applyPcsReceipt} from '../ui/texture_graph/pcs_editor.js';
import {createSession} from '../ui/texture_graph/model.js';
import {generatorCanvasAdapter} from '../ui/texture_graph/canvas.js';
import {readFileSync} from 'node:fs';
const recipe=JSON.parse(readFileSync(new URL('../engine/rw_texture_engine/resources/pcs_candidates/CIRCLE_OUTLINE.json',import.meta.url),'utf8'));
// Mock only transport, not arithmetic: native values are supplied by fixture.
const row=(nodeId,portId,effective)=>({nodeId,portId,type:'U.float',quantity:'Length',components:[''],default:10,min:0,max:null,effective});
const view={schema:'rw.pcs.editorView/1',controls:[row('radius','value',20),row('outerRadius','a',20),row('outerRadius','b',5),row('inner','radiusMm',20),row('outer','radiusMm',25)],outputs:[row('radius','out',20),row('outerRadius','out',25)]};
test('PCS editor admission presents exact Uniform edges without altering authored data',()=>{
 const d=makePcsDraft(recipe,view,'Outline');const r=JSON.stringify(d.recipe);
 const reg=new Map([['shape2.circle@1',{inputs:[{id:'radiusMm',type:'U.float'}],outputs:[{id:'shape',type:'S.shape2'}]}],['shape2.difference@1',{inputs:[{id:'a',type:'S.shape2'},{id:'b',type:'S.shape2'}],outputs:[{id:'shape',type:'S.shape2'}]}]]);
 const adapter=generatorCanvasAdapter(()=>reg),index=adapter.index(d);
 assert.equal(index.nodes.get('radius').outs[0].type,'U.float');assert.equal(index.nodes.get('inner').ins[0].id,'radiusMm');
 assert.equal(index.edges.get('inner\0radiusMm')?.source.node??[...index.edges.values()].find(e=>e.target==='inner'&&e.port==='radiusMm').source.node,'radius');
 assert.equal(pcsConnect(d,{node:'radius',port:'out'},'inner','radiusMm'),true);assert.equal(pcsConnect(d,{node:'radius',port:'out'},'radius','value'),false);
 assert.equal(JSON.stringify(d.recipe),r);assert.throws(()=>admitEditorView(recipe,{...view,controls:[row('missing','value',0)]}),/PCS_EDITOR_VIEW_ENDPOINT/);
});
test('PCS expression parser only constructs exact parameter AST and ref table',()=>{
 const expr=pcsExpression('= mainRadius + 5mm',recipe.parameters);
 assert.deepEqual(JSON.parse(JSON.stringify(expr)),{kind:'expr',language:'rw.quantity.ast/1',ast:{op:'add',args:[{input:'mainRadius'},{const:5,type:'length'}]},refs:{mainRadius:{kind:'param',paramId:'mainRadius'}}});
 assert.throws(()=>pcsExpression('unknown + 1',recipe.parameters),/UNKNOWN_IDENTIFIER/);
});
function editorFixture(){
 const session=createSession(makePcsDraft(recipe,view,'Outline'));session.markSaved();let revision=0,scope='existing-editor';const before=session.doc;
 const changed=JSON.parse(JSON.stringify(before.recipe));changed.parameters[0].default=30;const nextView={...view,controls:view.controls.map(r=>r.nodeId==='inner'?{...r,effective:30}:r)};
 const receipt={documentJson:JSON.stringify(changed),beforeSha256:sha('a'),afterSha256:sha('b'),effectiveBeforeSha256:sha('c'),effectiveAfterSha256:sha('d'),retainedReferences:[],editorView:nextView};let calls=0;
 const api={read:()=>({scope,revision,doc:session.doc}),request:async(raw,req,settings)=>{calls++;assert.equal(raw,JSON.stringify(before.recipe));assert.equal(settings.width,512);if(req===null)return {documentSha256:sha('a'),effectiveSha256:sha('c'),editorView:view};assert.equal(JSON.parse(req).expectedDocumentSha256,sha('a'));return receipt;},commit:(recipe,projection)=>{revision++;return session.edit(d=>{d.recipe=recipe;d.pcsEditorView=projection;});}};
 return {api,session,before,receipt,calls:()=>calls,changeScope:()=>{scope='other-editor';}};
}
test('existing Generator session applies one native receipt and undoes authoring and derived view together',async()=>{
 const f=editorFixture();const p=await proposePcsEdit(f.api,{kind:'setParameterDefault',paramId:'mainRadius',value:30});assert.equal(f.calls(),2);assert.equal(f.session.doc,f.before);assert.equal(f.session.history.undo,false);
 assert.equal(p.commit(),true);assert.equal(f.session.doc.recipe.parameters[0].default,30);assert.equal(f.session.doc.pcsEditorView.controls.find(r=>r.nodeId==='inner').effective,30);
 assert.equal(f.session.undo(),true);assert.equal(f.session.doc,f.before);assert.equal(f.session.redo(),true);assert.equal(f.session.doc.recipe.parameters[0].default,30);
});
test('PCS proposal refuses stale session or forged projection before history commit',async()=>{
 const f=editorFixture(),p=await proposePcsEdit(f.api,{kind:'setParameterDefault',paramId:'mainRadius',value:30});f.changeScope();assert.throws(()=>p.commit(),/PCS_EDIT_STALE/);assert.equal(f.session.history.undo,false);
 const g=editorFixture();g.receipt.editorView={...view,controls:[row('unknown','value',0)]};await assert.rejects(proposePcsEdit(g.api,{kind:'setParameterDefault',paramId:'mainRadius',value:30}),/PCS_EDITOR_VIEW_ENDPOINT/);assert.equal(g.session.history.undo,false);
});
test('actual Generator workspace routes native candidates through existing canvas, history and preview and supports exact revision admission after draft persistence',()=>{
 const s=readFileSync(new URL('../ui/texture_graph/workspace.js',import.meta.url),'utf8');
 assert.match(s,/proposePcsEdit\(/);assert.match(s,/session\.edit\(g=>\{applyPcsReceipt\(g,recipe,projection,position\);\}\)/);assert.match(s,/recipe=isPcs\?pcsTransportRecipe\(graph,id\):branchRecipe/);assert.match(s,/pcsDraft\(snapshot\)\?pcsPersistentDraft\(snapshot\):snapshot/);assert.match(s,/admitSavedDraft\(invoke,stored,\(\)=>alive\(\)&&!session\.dirty\)/);assert.match(s,/function mountProduction\(\).*?mountUnifiedOutput\(productionHost/);assert.doesNotMatch(s,/function mountProduction\(\).*?if\(pcsDraft\(doc\(\)\)\)return/);assert.match(s,/openPcsExample\(pcsRecipe,pcsLabel,pcsSettings\)/);
});

import {readGraphPreviewFrame} from '../ui/material_editor/services/preview_contract.js';
import {pcsExampleRows,controlOperatorLabel} from '../ui/texture_graph/pcs_editor.js';
import {createHash} from 'node:crypto';
test('graph preview admits exact binary PNG receipt, including absent optional quality and reported clipping',()=>{
 const png=readFileSync(new URL('../doc/EXAMPLES/RW_MAT_CHECKER_128.png',import.meta.url));
 const width=png.readUInt32BE(16),height=png.readUInt32BE(20);
 const encoding=png[25]===2?'srgb8.rgb':png[25]===6?'srgb8.rgba':png[24]===16?'data16.r':'data8.r';
 const count={'srgb8.rgb':3,'srgb8.rgba':4,'data16.r':1,'data8.r':1}[encoding];
 const recipe={id:'pcs_fixture',outputs:[{id:'result',semantic:'mask',encoding}]};
 const header={schema:'rw.pt.draftTransport/1',recipeId:recipe.id,profile:'rw.pt.cpu.preview/1',width,height,identity:{generationSha256:sha('c')},outputs:[{...recipe.outputs[0],offset:0,length:png.length,sha256:createHash('sha256').update(png).digest('hex'),channels:Array.from({length:count},()=>({min:-0.1,max:1.1,clipped:1}))}]};
 const pack=h=>{const body=Buffer.from(JSON.stringify(h)),n=Buffer.alloc(4);n.writeUInt32LE(body.length);return Buffer.concat([n,body,png]);};
 const bytes=pack(header),frame=readGraphPreviewFrame(bytes,recipe,width,height);
 assert.deepEqual(frame.distanceQuality,{});assert.deepEqual(Buffer.from(frame.png),png);
 assert.deepEqual(readGraphPreviewFrame(bytes.buffer.slice(bytes.byteOffset,bytes.byteOffset+bytes.length),recipe,width,height).entry,header.outputs[0]);
 assert.throws(()=>readGraphPreviewFrame(pack({...header,recipeId:'wrong'}),recipe,width,height),/Invalid graph preview receipt/);
 assert.throws(()=>readGraphPreviewFrame(pack({...header,outputs:null}),recipe,width,height),/Invalid graph preview receipt/);
 assert.throws(()=>readGraphPreviewFrame(pack({...header,outputs:[{...header.outputs[0],offset:1}]}),recipe,width,height),/Invalid graph preview receipt/);
});
test('PCS palette receives exact native variant IDs and no development menu remains',()=>{
 const catalog=['control.length@1','control.div.lengthLength@1'];
 assert.deepEqual(admitEditorView(recipe,{...view,controlOperators:catalog}).controlOperators,catalog);
 assert.throws(()=>admitEditorView(recipe,{...view,controlOperators:[catalog[0],catalog[0]]}),/PCS_EDITOR_CONTROL_CATALOG/);
 assert.equal(controlOperatorLabel(catalog[0]),'Length');assert.equal(pcsExampleRows.length,21);
 const source=readFileSync(new URL('../ui/texture_graph/workspace.js',import.meta.url),'utf8');
 assert.doesNotMatch(source,/PCS examples \(DEV\)|choosePcsExample/);assert.doesNotMatch(source,/appendPcsExamples|artistExampleRows|EXAMPLES'/);assert.match(source,/kind:'insertControl'/);
 assert.match(source,/setView\('preview'\);void showPreview\(doc\(\)\.recipe\.outputs\[0\]\.id,true\)/);
});

import {loadPcsExampleCatalog,configurePcsExampleRecipe} from '../ui/texture_graph/pcs_editor.js';
import {generatorLibraryRows,allGeneratorThumbnailRows,recipeGroups} from '../ui/material_editor/components/recipe_browser.js';
import {generatorLibraryCommandGroups} from '../ui/material_editor/components/generator_library_toolbar.js';
test('PCS examples use the normal GENERATOR browser and use exact native thumbnail cache without becoming assignable revisions',async()=>{
 const raw=JSON.parse(readFileSync(new URL('../engine/rw_texture_engine/resources/pcs_candidates/CIRCLE_OUTLINE.json',import.meta.url),'utf8'));
 const calls=[];const result=await loadPcsExampleCatalog(async(cmd,args)=>{assert.equal(cmd,'rw_generator_graph_pcs_example');calls.push(args.id);if(args.id==='circleOutline')return raw;throw Error('fixture unavailable');});
 assert.equal(calls.length,21);assert.equal(result.rows.length,1);assert.equal(result.warnings.length,20);
 const [row]=result.rows;assert.equal(row.id,'example:pcs:circleOutline');assert.deepEqual(row.parameters.map(p=>p.id),['mainRadius']);
 assert.deepEqual(generatorLibraryRows(result.rows,[],'SYSTEM',null),[row]);assert.deepEqual(generatorLibraryRows(result.rows,[],'MY GENERATORS',null),[]);
 assert.equal(recipeGroups(result.rows)[0].name,'EXAMPLES');assert.deepEqual(allGeneratorThumbnailRows(result.rows,[],null),[row.thumbnailRow]);assert.equal(row.thumbnailRow.id,row.id);assert.equal(row.thumbnailRow.thumbnailIdentity,JSON.stringify(raw));assert.equal(row.thumbnailRow.draftHash,undefined);
 assert.deepEqual(generatorLibraryCommandGroups({scope:'SYSTEM',recipe:true,example:true,liveUse:true}).flat().map(a=>a.id),['recipe.open','recipe.refresh']);
 const changed=configurePcsExampleRecipe(row,{overrides:{mainRadius:30},tile:[120,90]});assert.equal(changed.parameters[0].default,30);assert.equal(raw.parameters[0].default,20);assert.deepEqual(changed.nodes,raw.nodes);assert.deepEqual(changed.tile.defaultSizeMm,[120,90]);assert.throws(()=>configurePcsExampleRecipe(row,{overrides:{border:8}}),/PRIVATE_OVERRIDE/);
});
test('ordinary PCS palette consumes a unique native spatial insert catalog',()=>{
 const ids=['shape2.circle@1','shape2.rectangle@1'];assert.deepEqual(admitEditorView(recipe,{...view,spatialOperators:ids}).spatialOperators,ids);
 assert.throws(()=>admitEditorView(recipe,{...view,spatialOperators:[ids[0],ids[0]]}),/SPATIAL_CATALOG/);
 assert.throws(()=>admitEditorView(recipe,{...view,spatialOperators:['<bad>']}),/SPATIAL_CATALOG/);
 const s=readFileSync(new URL('../ui/texture_graph/workspace.js',import.meta.url),'utf8');assert.match(s,/kind:'insertSpatial'/);assert.match(s,/kind:'connectSpatial'/);
 const lib=readFileSync(new URL('../ui/material_editor/components/procedural_preview.js',import.meta.url),'utf8');assert.doesNotMatch(lib,/loadPcsExampleCatalog\(invoke\)/);assert.match(lib,/fetchRecipeCatalog\(invoke\)/);const native=readFileSync(new URL('../engine/rw_texture_engine/src/builtin.rs',import.meta.url),'utf8');assert.match(native,/for \(id,raw\) in extra_authoring_sources\(\)/);assert.match(lib,/readGraphPreviewFrame\(raw,example,width,height\)/);assert.match(lib,/!graphPick\|\|!r\.pcsExampleRecipe/);
});

const oldStripe=JSON.parse(readFileSync(new URL('../engine/rw_texture_engine/resources/artist_examples/E01.json',import.meta.url),'utf8'));
function migrationFixture(){
 const draft={schema:'rw.generator.graphDraft/1',recipe:structuredClone(oldStripe),settings:{width:512,height:512,seed:7},outputPositions:{mask:[480,90]},autoOutputs:{}};
 const next=structuredClone(draft.recipe);next.schema='rw.texture.recipe/0.4';for(const [k,v] of Object.entries(next.nodes[0].inputs))next.nodes[0].inputs[k]={control:{local:{kind:'literal',value:v.value}}};
 const receipt={recipe:next,effectiveSha256:sha('a'),editorView:{schema:'rw.pcs.editorView/1',controls:[{nodeId:'stripe',portId:'count',type:'U.int',quantity:'Count',effective:8,components:['']}],outputs:[],enumControls:[{nodeId:'stripe',portId:'axis',effective:'u',choices:['u','v'],hasDefault:true}]}};
 return {draft,receipt};
}
test('ordinary graph migration preserves exact layout and settings, Undo restores old graph',()=>{
 const {draft,receipt}=migrationFixture(),before=JSON.stringify(draft),next=admitMigratedDraft(draft,receipt);assert.equal(JSON.stringify(draft),before);assert.deepEqual(next.outputPositions,draft.outputPositions);assert.deepEqual(next.settings,draft.settings);assert.deepEqual(next.recipe.presentation,draft.recipe.presentation);
 const session=createSession(draft);assert.ok(session.edit(d=>Object.assign(d,next)));assert.equal(session.doc.recipe.schema,'rw.texture.recipe/0.4');assert.ok(session.undo());assert.deepEqual(session.doc,draft);assert.ok(session.redo());assert.equal(session.doc.recipe.schema,'rw.texture.recipe/0.4');
});
test('migration rejects altered topology and malformed enum projection',()=>{
 const {draft,receipt}=migrationFixture();receipt.recipe.nodes[0].id='other';assert.throws(()=>admitMigratedDraft(draft,receipt),/PCS_MIGRATION_TOPOLOGY/);
 const f=migrationFixture();f.receipt.editorView.enumControls[0].effective='bad';assert.throws(()=>admitMigratedDraft(f.draft,f.receipt),/PCS_EDITOR_ENUM_ENDPOINT/);
});

test('PCS multi-output selection retains all nodes and original document, sends one selected output',()=>{
 const {receipt}=migrationFixture(),r=receipt.recipe;r.outputs.push({...structuredClone(r.outputs[0]),id:'second'});
 const before=JSON.stringify(r);const projected=pcsPreviewRecipe(r,'second');assert.deepEqual(projected.outputs,[r.outputs[1]]);assert.deepEqual(projected.nodes,r.nodes);assert.deepEqual(projected.parameters,r.parameters);assert.equal(JSON.stringify(r),before);
 assert.equal(pcsPreviewOutput({recipe:r},'second','mask'),'second');assert.equal(pcsPreviewOutput({recipe:r},'node','second'),'second');assert.equal(pcsPreviewOutput({recipe:r},null,null),'mask');assert.throws(()=>pcsPreviewRecipe(r,'missing'),/PCS_PREVIEW_OUTPUT/);
});

import {createAuthoringSessions} from '../ui/texture_graph/generator_session.js';
import {admitSavedDraft,persistDraft,canonicalAuthoring} from '../ui/texture_graph/generator_authoring.js';
test('outputless graph and output layout participate in one existing history transaction',()=>{
 const d=makePcsDraft(recipe,view,'Outline'),next=structuredClone(d.recipe);next.outputs=[];
 const session=createSession(d);session.markSaved();assert.equal(session.edit(g=>applyPcsReceipt(g,next,view)),true);assert.deepEqual(session.doc.outputPositions,{});assert.equal(pcsPreviewOutput(session.doc,null,null),undefined);
 const added=structuredClone(next);added.outputs=[{...recipe.outputs[0],id:'newOutput'}];assert.equal(session.edit(g=>applyPcsReceipt(g,added,view,[500,30])),true);assert.deepEqual(session.doc.outputPositions,{newOutput:[500,30]});
 assert.ok(session.undo());assert.deepEqual(session.doc.outputPositions,{});assert.ok(session.undo());assert.deepEqual(session.doc.outputPositions,d.outputPositions);assert.ok(session.redo());assert.ok(session.redo());
});
test('PCS draft CAS stores authored data only and reopens the same shared session',async()=>{
 const d=makePcsDraft(recipe,view,'Outline');d.recipe.id='graph_'+'a'.repeat(32);const stored=pcsPersistentDraft(d);assert.equal(Object.hasOwn(stored,'pcsEditorView'),false);assert.ok(d.pcsEditorView);assert.deepEqual(stored.recipe,d.recipe);
 const baseline={storageMode:'SPLIT',documentHashes:{},catalog:{schema:'rw.generator.graphCatalog/1',graphs:{}}};let calls=0;
 const result=await persistDraft(async(cmd,args)=>{calls++;assert.equal(cmd,'rw_generator_graph_save');assert.deepEqual(args.draft,stored);assert.equal(args.expectedDocumentHash,null);return {...baseline,catalog:{...baseline.catalog,graphs:{[stored.recipe.id]:stored}},documentHashes:{[stored.recipe.id]:'sha256:'+sha('a')}};},stored,null,baseline);
 assert.equal(calls,1);assert.equal(canonicalAuthoring(result.catalog.graphs[stored.recipe.id]),canonicalAuthoring(stored));
 const a=createAuthoringSessions(),s=a.acquire(stored,d);assert.equal(s.dirty,false);assert.deepEqual(s.doc.pcsEditorView,view);s.edit(g=>{g.recipe.presentation.name='edited'});assert.equal(a.acquire(stored,d),s);assert.ok(a.dirty(stored.recipe.id));
 assert.equal(a.lookup(s).baseline,canonicalAuthoring(stored));assert.equal(Object.hasOwn(a.lookup(s).snapshot,'pcsEditorView'),false);
 const row={id:'custom_'+sha('b'),revisionKey:sha('b'),recipeId:stored.recipe.id,revision:1,current:true,archived:false,recipeSchema:stored.recipe.schema,outputs:stored.recipe.outputs,parameters:stored.recipe.parameters.filter(p=>p.visibility==='public'),tile:stored.recipe.tile,presentation:{name:'Outline'}};
 const commands=[];const admission=await admitSavedDraft(async(cmd,args)=>{commands.push(cmd);if(cmd==='rw_generator_recipe_list')return [];assert.equal(cmd,'rw_generator_recipe_publish');assert.deepEqual(args.draft,stored);return row;},stored);assert.equal(admission.ready,true);assert.deepEqual(commands,['rw_generator_recipe_list','rw_generator_recipe_publish']);
 const invalid=await admitSavedDraft(async()=>{throw Error('native rejection');},stored);assert.equal(invalid.ready,false);
});

test('PCS revision source receipt exposes only public parameters and keeps exact private controls in graph',async()=>{
 const {admitPublishedSource}=await import('../ui/texture_graph/reuse.js');
 const {configuredGraphCopy}=await import('../ui/texture_graph/generator_authoring.js');
 const {customNodeRows}=await import('../ui/texture_graph/custom_node_browser.js');
 const r=structuredClone(recipe);r.id='graph_'+'a'.repeat(32);delete r.presentation;
 const key=sha('c'),record={schema:'rw.texture.recipeRevision/1',name:'Outline',recipe:r};
 const row={id:'custom_'+key,revisionKey:key,recipeId:r.id,revision:1,recipeSchema:r.schema,parameters:r.parameters.filter(p=>p.visibility==='public'),outputs:r.outputs,tile:r.tile,presentation:{name:record.name},current:true};
 const {expectedCompositePorts}=await import('../ui/texture_graph/composite_interface.js');
 const receipt={schema:'rw.generator.recipeSourceReceipt/1',revisionKey:key,record,generatorInterface:{recipeId:r.id},compositeInterface:{revisionKey:key,name:record.name,parameters:row.parameters,...expectedCompositePorts(r)}};
 const source=admitPublishedSource(receipt,row);assert.deepEqual(source,record);assert.deepEqual(customNodeRows([row]),[]);assert.equal(customNodeRows([row],'',r.tile,null,undefined,r.schema).length,1);
 const {compositeSignature}=await import('../ui/texture_graph/composite_interface.js');const sig=compositeSignature(receipt);assert.deepEqual(sig.inputs.map(p=>p.id),['recipe','p.mainRadius']);assert.throws(()=>admitPublishedSource({...receipt,compositeInterface:{...receipt.compositeInterface,parameters:r.parameters}},row));assert.throws(()=>admitPublishedSource({...receipt,compositeInterface:undefined},row));
 const privateParam=r.parameters.find(p=>p.visibility==='internal');assert.ok(privateParam);
 assert.throws(()=>admitPublishedSource(receipt,{...row,parameters:r.parameters}),/RECEIPT_INVALID/);
 assert.throws(()=>configuredGraphCopy(source,{name:'Copy',overrides:{[privateParam.id]:privateParam.default}}),/Unknown source parameter/);
 const publicParam=row.parameters[0];const d=configuredGraphCopy(source,{name:'Copy',overrides:{[publicParam.id]:30}});assert.equal(d.recipe.parameters.find(p=>p.id===publicParam.id).default,30);assert.deepEqual(d.recipe.parameters.find(p=>p.id===privateParam.id),privateParam);assert.notEqual(d.recipe.id,r.id);
});

import {shapeExampleRows,pcsShapePreviewRecipe,pcsShapePreviewSource,pcsPreviewTarget} from '../ui/texture_graph/pcs_editor.js';
test('all 11 dual Shape lesson rows match native policy and remain in ordinary GENERATOR Examples',async()=>{
 const source=readFileSync(new URL('../engine/rw_texture_engine/src/authoring.rs',import.meta.url),'utf8');
 const native=[...source.match(/const SHAPES:&\[&str\]=&\[(.*?)\];/)[1].matchAll(/"([^"]+)"/g)].map(m=>m[1]);
 assert.equal(native.length,11);assert.deepEqual(new Set(shapeExampleRows.map(r=>r.id.slice(6))),new Set(native));
 const mock=structuredClone(recipe);mock.nodes=[{id:'shape',op:'shape2.circle@1',inputs:{}}];mock.parameters=[];mock.outputs=[{id:'result',semantic:'mask',encoding:'data8.r',source:{node:'shape',port:'mask'}}];
 const result=await loadPcsExampleCatalog(async(_cmd,{id})=>{if(!id.startsWith('shape:'))throw Error('not a Shape lesson');return {...mock,nodes:[{...mock.nodes[0],op:id.slice(6)}]};});
 assert.equal(result.rows.length,11);assert.equal(result.warnings.length,10);
 const groups=recipeGroups(generatorLibraryRows(result.rows,[],'SYSTEM',null));
 assert.equal(groups[0].name,'EXAMPLES');assert.equal(groups[0].groups[0].name,'Shapes · Shape & Mask');assert.equal(groups[0].groups[0].rows.length,11);
 assert.deepEqual(allGeneratorThumbnailRows(result.rows,[],null),result.rows.map(r=>r.thumbnailRow));assert.ok(result.rows.every(r=>r.thumbnailRow.id===r.id&&r.thumbnailRow.thumbnailIdentity===JSON.stringify(r.pcsExampleRecipe)));
});
test('selected dual Shape preview makes only a transient output and works before authoring an Output',()=>{
 const d={recipe:{...structuredClone(recipe),nodes:[{id:'shape',op:'shape2.circle@1',inputs:{radiusMm:{control:{local:{kind:'default'}}}}},{id:'preview_shape',op:'control.number@1',inputs:{}}],outputs:[]}};
 const sig={id:'shape2.circle@1',outputs:[{id:'shape',type:'S.shape2'},{id:'mask',type:'F.mask'}]};const before=structuredClone(d);
 const get=id=>id==='shape'?sig:undefined;
 assert.equal(pcsPreviewTarget(d,'shape',null,get),'shape');assert.equal(pcsPreviewTarget(d,null,'shape',get),'shape');
 assert.deepEqual(pcsShapePreviewSource(d,'shape',sig),{node:'shape',port:'mask'});
 const r=pcsShapePreviewRecipe(d,'shape',sig);assert.deepEqual(r.outputs,[{id:'preview_shape_1',semantic:'mask',encoding:'data8.r',source:{node:'shape',port:'mask'}}]);assert.deepEqual(r.nodes,d.recipe.nodes);assert.deepEqual(d,before);
 assert.equal(pcsPreviewTarget(d,'preview_shape',null,get),undefined);
 assert.throws(()=>pcsShapePreviewRecipe(d,'shape',{...sig,outputs:[sig.outputs[0]]}),/PCS_SHAPE_PREVIEW_PORT/);
 d.recipe.outputs=[{id:'result',semantic:'mask',encoding:'data8.r',source:{node:'shape',port:'mask'}}];
 assert.equal(pcsPreviewTarget(d,'result','shape',get),'result');assert.equal(pcsPreviewTarget(d,'shape','result',get),'shape');
});

import {pcsMissingSpatial,pcsMathPaletteGroups} from '../ui/texture_graph/pcs_editor.js';
import {graphPreviewSource} from '../ui/texture_graph/generator_session.js';
import {graphOutputSource,createUnifiedOutput} from '../ui/texture_graph/unified_output.js';
test('native required input projection blocks preview and bake but is not persisted',async()=>{
 const raw=structuredClone(recipe);raw.nodes.push({id:'pending',op:'shape2.difference@1',inputs:{}});
 const missing=[{nodeId:'pending',portId:'a',type:'S.shape2'},{nodeId:'pending',portId:'b',type:'S.shape2'}];
 const d=makePcsDraft(raw,{...view,missingSpatialInputs:missing},'Draft');
 assert.deepEqual(pcsMissingSpatial(d),missing);assert.equal(pcsPreviewTarget(d,'result',null,()=>null),undefined);
 assert.throws(()=>graphPreviewSource(d),/Connect required spatial inputs/);
 const source=graphOutputSource(d);assert.equal(source.incomplete,true);assert.equal('pcsEditorView' in source.draft,false);
 let calls=0;const c=createUnifiedOutput(async()=>{calls++;throw Error('must not invoke');});
 assert.equal(await c.bake(source,{name:'Draft',max:'64',profile:'DEFAULT'}),false);assert.equal(calls,0);
 const adapter=generatorCanvasAdapter(()=>new Map());assert.equal(adapter.presentation(raw.nodes.at(-1),d,undefined).missing,true);
 for(const row of [{...missing[0],nodeId:'unknown'},{...missing[0],type:'U.float'},{nodeId:'ring',portId:'a',type:'S.shape2'}])assert.throws(()=>admitEditorView(raw,{...view,missingSpatialInputs:[row]}),/SPATIAL_INPUT_ENDPOINT/);
 assert.throws(()=>admitEditorView(raw,{...view,missingSpatialInputs:[missing[0],missing[0]]}),/SPATIAL_INPUT_ENDPOINT/);
});
test('native exact math variants share a palette family without changing operator IDs',()=>{
 const ids=['control.number@1','control.mul.scalar@1','control.mul.lengthScalar@1','control.div.scalar@1'];
 const ops=[{id:'color.multiply@1',artistFamily:{id:'multiply',variant:'Color'}},{id:'math.divide@1'},{id:'shape2.circle@1'}];
 const result=pcsMathPaletteGroups(ids,ops);
 assert.deepEqual(result.groups.find(x=>x.label==='Math / Multiply').rows.map(x=>[x.kind,x.op]),[['control',ids[1]],['control',ids[2]],['spatial',ops[0].id]]);
 assert.deepEqual(result.remaining,[ops[2]]);
 assert.deepEqual(pcsMathPaletteGroups(ids,ops,'color').groups.flatMap(g=>g.rows.map(r=>r.op)),[ops[0].id]);
});

test('ordinary new Generator is PCS; blank shell is not native admitted',async()=>{
 const {newGeneratorDraft,newDraft}=await import('../ui/texture_graph/model.js');
 const {pcsAwaitingAdmission}=await import('../ui/texture_graph/pcs_editor.js');
 const id='graph_'+'a'.repeat(32),d=newGeneratorDraft(id);
 assert.equal(d.recipe.schema,'rw.texture.recipe/0.4');assert.equal(d.recipe.id,id);assert.equal(d.authoring.role,'GENERATOR');
 assert.deepEqual(d.recipe.nodes,[]);assert.deepEqual(d.recipe.outputs,[]);assert.equal(pcsAwaitingAdmission(d),true);
 assert.equal(newDraft(id).recipe.schema,'rw.texture.recipe/0.3');
 const empty={schema:'rw.pcs.editorView/1',controls:[],outputs:[],controlOperators:['control.number@1'],spatialOperators:['shape2.circle@1']};
 d.pcsEditorView=admitEditorView(d.recipe,empty);assert.equal(pcsAwaitingAdmission(d),false);
 assert.equal(Object.hasOwn(pcsPersistentDraft(d),'pcsEditorView'),false);
});
test('PCS graph settings admit complete context in native and commit one undoable edit',async()=>{
 const {proposePcsContextEdit}=await import('../ui/texture_graph/pcs_editor.js');
 const s=createSession(makePcsDraft(recipe,view,'Outline'));s.markSaved();const original=s.doc;let calls=0;
 const api={read:()=>({scope:'a',revision:0,doc:s.doc}),request:async(raw,req,settings)=>{
  calls++;assert.equal(req,null);const r=JSON.parse(raw);assert.deepEqual(r.tile.defaultSizeMm,[300,200]);assert.equal(r.tile.boundary,'wrap');assert.deepEqual(settings,{width:256,height:128,seed:42});assert.deepEqual(r.nodes,original.recipe.nodes);
  return {documentSha256:sha('a'),effectiveSha256:sha('b'),editorView:view};
 },commit:next=>s.edit(g=>Object.assign(g,next))};
 const p=await proposePcsContextEdit(api,{tileSizeMm:[300,200],boundary:'wrap',width:256,height:128,seed:42});
 assert.equal(calls,1);assert.equal(s.doc,original);assert.equal(s.history.undo,false);assert.equal(p.commit(),true);
 assert.deepEqual(s.doc.settings,{width:256,height:128,seed:42});assert.equal(s.history.undo,true);assert.equal(s.undo(),true);assert.deepEqual(s.doc,original);assert.equal(s.redo(),true);assert.equal(s.doc.recipe.tile.boundary,'wrap');assert.throws(()=>p.commit(),/PCS_CONTEXT_STALE/);
});
test('PCS graph settings reject invalid context, bad native receipt and late responses without history mutation',async()=>{
 const {proposePcsContextEdit}=await import('../ui/texture_graph/pcs_editor.js');
 const s=createSession(makePcsDraft(recipe,view,'Outline'));s.markSaved();let revision=0,resolve,commits=0,calls=0;
 const api={read:()=>({scope:'a',revision,doc:s.doc}),request:async()=>{calls++;return {documentSha256:sha('a'),effectiveSha256:sha('b'),editorView:view};},commit:()=>{commits++;return true;}};
 for(const c of [{width:1025},{height:0},{seed:-1},{seed:1.5},{tileSizeMm:[1,Infinity]},{boundary:'unknown'},{recipe:{}},{}])await assert.rejects(proposePcsContextEdit(api,c),/PCS_CONTEXT_/);
 assert.equal(calls,0);api.request=async()=>({documentSha256:'bad',effectiveSha256:sha('b'),editorView:view});await assert.rejects(proposePcsContextEdit(api,{width:128}),/PCS_CONTEXT_RECEIPT/);
 api.request=()=>new Promise(r=>resolve=r);const p=proposePcsContextEdit(api,{seed:1});revision++;resolve({documentSha256:sha('a'),effectiveSha256:sha('b'),editorView:view});await assert.rejects(p,/PCS_CONTEXT_STALE/);
 api.request=async()=>{throw Error('PT_RANGE');};await assert.rejects(proposePcsContextEdit(api,{seed:1}),/PT_RANGE/);
 assert.equal(commits,0);assert.equal(s.dirty,false);assert.equal(s.history.undo,false);
});
test('normal Generator workspace uses PCS factory, guarded native startup, existing palette gestures and compact settings',()=>{
 const s=readFileSync(new URL('../ui/texture_graph/workspace.js',import.meta.url),'utf8');
 assert.match(s,/session=createSession\(newGeneratorDraft\(\)\)/);
 assert.match(s,/const create=action\('New Generator','add',\(\)=>requestDiscard\(\(\)=>void newPcsGraph\(\)\)/);
 assert.match(s,/async function newPcsGraph\(clean=false\)\{await installPcsDraft\(newGeneratorDraft\(\),clean\)/);
 assert.match(s,/ensureInitialPcsDraft\(\)[\s\S]*initialAdmission=installPcsDraft\(d,true\)/);
 assert.match(s,/async function openRecipe\([^\n]*if\(initialAdmission\)await initialAdmission/);
 assert.match(s,/async function save\(as=false,newName=null\)\{if\(pcsAwaitingAdmission\(doc\(\)\)/);
 assert.match(s,/function pcsNodeRow[\s\S]*bindPaletteActivation[\s\S]*bindGraphPaletteDrag/);
 assert.match(s,/function changePcsContext[\s\S]*proposePcsContextEdit[\s\S]*session\.edit/);
 assert.match(s,/function pcsDocumentProperties[\s\S]*compactProperty[\s\S]*changePcsContext/);
});

 test('ordinary PCS Module shares exact /0.4 history without JS rewriting native declarations',async()=>{
 const {newModuleDraft,createSession}=await import('../ui/texture_graph/model.js');
 const d=newModuleDraft('graph_'+'e'.repeat(32));assert.equal(d.authoring.role,'MODULE');assert.equal(d.recipe.schema,'rw.texture.recipe/0.4');
 const s=createSession(d);s.markSaved();const pin={kind:'RECIPE',ref:{scope:'SELF',resourceUid:'workspace_recipe_revision_'+'b'.repeat(64),acceptedRevision:1}};
 s.edit(g=>{g.recipe.dependencies.child=pin;g.recipe.nodes.push({id:'call',op:'recipe.call@1',inputs:{recipe:{dependency:'child'},'p.mainRadius':{control:{local:{kind:'default'}}}}});g.recipe.compositeExports=[{id:'raw',type:'F.float',source:{node:'call',port:'mask'}}];});
 const exact=structuredClone(s.doc);s.undo();assert.deepEqual(s.doc,d);s.redo();assert.deepEqual(s.doc,exact);assert.deepEqual(s.doc.recipe.dependencies.child,pin);
 });

test('extraction proposal is read only and fenced by exact parent bytes',async()=>{
 const {admitPcsExtractionProposal}=await import('../ui/texture_graph/pcs_editor.js');
 const raw='{"parent":true}',snapshot={documentSha256:sha('a'),effectiveSha256:sha('b')},moduleId='graph_'+sha('c').slice(0,32);
 const receipt={beforeSha256:sha('a'),afterSha256:sha('a'),documentJson:raw,effectiveBeforeSha256:sha('b'),effectiveAfterSha256:sha('b'),extractedModule:{revisionKey:sha('c'),recipe:{schema:'rw.texture.recipe/0.4',id:moduleId,nodes:[{id:'one'}],outputs:[{id:'out'}],presentation:{name:'Module'}}}};
 const result=admitPcsExtractionProposal(raw,snapshot,receipt,moduleId);assert.deepEqual(result,receipt.extractedModule);result.recipe.nodes[0].id='changed';assert.equal(receipt.extractedModule.recipe.nodes[0].id,'one');
 for(const change of [{afterSha256:sha('d')},{documentJson:'{}'},{effectiveAfterSha256:sha('d')},{extractedModule:{...receipt.extractedModule,revisionKey:'bad'}},{extractedModule:{...receipt.extractedModule,recipe:{...receipt.extractedModule.recipe,id:'wrong'}}}])assert.throws(()=>admitPcsExtractionProposal(raw,snapshot,{...receipt,...change},moduleId),/PCS_EXTRACTION_RECEIPT/);
});

// Native strict JSON forbids null; omission is the canonical remove declaration.
test('PCS interface removal uses omitted declaration rather than JSON null',()=>{
 const workspace=readFileSync(new URL('../ui/texture_graph/workspace.js',import.meta.url),'utf8');
 assert.match(workspace,/action\('Remove '\+direction[\s\S]*?pcsEdit\(\{kind:'setInterface',direction,portId:p\.id\}\)/);
 assert.doesNotMatch(workspace,/kind:'setInterface'[^}]*declaration:null/);
 const engine=readFileSync(new URL('../engine/rw_texture_engine/src/pcs/authoring_candidate.rs',import.meta.url),'utf8');
 assert.match(engine,/SetInterface\s*\{[\s\S]*?#\[serde\(default\)\] declaration:Option<Value>/);
});


test('PCS typed branch preview makes isolated explicit diagnostic ports',async()=>{
 const {pcsNodePreviewRecipe,pcsNodePreviewOffers,pcsNodePreviewSource}=await import('../ui/texture_graph/pcs_editor.js');
 const d={recipe:{...structuredClone(recipe),nodes:[{id:'sample',op:'fixture@1',inputs:{}}],outputs:[],parameters:[],compositeExports:[{id:'preview_result'}]}};
 const sig={id:'fixture@1',outputs:[{id:'value',type:'U.float'},{id:'rgb',type:'F.color3'},{id:'uv',type:'F.vec2'},{id:'height',type:'F.height'}]};const before=structuredClone(d);
 assert.deepEqual(pcsNodePreviewOffers(d,'sample',sig).map(p=>p.id),['rgb','uv','height']);
 assert.equal(pcsNodePreviewSource(d,'sample',sig,'value'),null);
 const rgb=pcsNodePreviewRecipe(d,'sample',sig,'rgb');assert.deepEqual(rgb.outputs,[{id:'preview_result_1',semantic:'color',encoding:'srgb8.rgb',source:{node:'sample',port:'rgb'}}]);
 const uv=pcsNodePreviewRecipe(d,'sample',sig,'uv');assert.deepEqual(uv.nodes.slice(1).map(n=>n.op),['coord.split@1','field.constant.float@1','channel.packData@1']);assert.equal(uv.outputs[0].semantic,'packedData');
 const height=pcsNodePreviewRecipe(d,'sample',sig,'height');assert.equal(height.nodes.at(-1).op,'height.normal@1');assert.equal(height.outputs[0].semantic,'normalTS');assert.deepEqual(d,before);
});
test('wire-origin search only offers exact native quantities or allowed spatial types',async()=>{
 const {pcsInsertTargets}=await import('../ui/texture_graph/pcs_editor.js');
 const d={pcsEditorView:{insertPorts:[{op:'target',portId:'radius',type:'U.float',quantity:'Length'},{op:'target',portId:'scalar',type:'U.float',quantity:'Scalar'},{op:'target',portId:'mask',type:'F.mask'}]}};
 assert.deepEqual(pcsInsertTargets(d,{port:'out'},'target',{outputs:[{id:'out',type:'U.float',quantity:'Length'}]},()=>true).map(p=>p.portId),['radius']);
 assert.deepEqual(pcsInsertTargets(d,{port:'out'},'target',{outputs:[{id:'out',type:'F.mask'}]},(a,b)=>a===b).map(p=>p.portId),['mask']);
});
test('PCS DIRECT uses native-admitted effective values and fences linked or stale controls',async()=>{
 const {pcsGizmoContext,pcsGizmoEditCommand}=await import('../ui/texture_graph/semantic_gizmo_math.js');
 const d={recipe:{...structuredClone(recipe),nodes:[{id:'shape',op:'shape2.circle@1',inputs:{centerMm:{control:{local:{kind:'default'}}},radiusMm:{control:{local:{kind:'literal',value:8}}}}}]},pcsEditorView:{controls:[{nodeId:'shape',portId:'centerMm',effective:[0,0],components:['x','y']},{nodeId:'shape',portId:'radiusMm',effective:20,min:1,max:50,components:['']} ]}};
 const c=pcsGizmoContext(d,d.recipe.nodes[0],{inputs:[]});assert.ok(c);assert.equal(c.values.radiusMm,20);
 assert.deepEqual(pcsGizmoEditCommand(d,c,{key:'radiusMm'},25),{kind:'setLocal',nodeId:'shape',portId:'radiusMm',local:{kind:'literal',value:25}});
 assert.throws(()=>pcsGizmoEditCommand(d,c,{key:'radiusMm'},51),/Invalid/);assert.throws(()=>pcsGizmoEditCommand(structuredClone(d),c,{key:'radiusMm'},25),/changed/);
 d.recipe.nodes[0].inputs.radiusMm.control.source={kind:'param',paramId:'x'};assert.throws(()=>pcsGizmoEditCommand(d,c,{key:'radiusMm'},25),/linked/);
});

import {capturePcsClipboard,pcsPasteCommand,canProposeLegacyCopyMigration} from '../ui/texture_graph/pcs_editor.js';
test('PCS clipboard preserves immutable authored data and allocates new node IDs, no editor projection',()=>{
 const d=makePcsDraft(recipe,view,'Outline'),before=JSON.stringify(d.recipe),clip=capturePcsClipboard(d,['radius','inner']);
 d.recipe.parameters[0].default=32;let n=0;const cmd=pcsPasteCommand(clip,d,[100,200],()=>`fresh${++n}`);
 assert.equal(JSON.stringify(cmd.sourceRecipe),before);assert.deepEqual(cmd.nodeIds,{radius:'fresh1',inner:'fresh2'});assert.deepEqual(cmd.position,[100,200]);assert.equal(cmd.sourceRecipe.pcsEditorView,undefined);
 cmd.sourceRecipe.parameters[0].default=99;assert.equal(JSON.stringify(clip.recipe),before);
 assert.throws(()=>capturePcsClipboard(d,['result']),/authored nodes only/);assert.throws(()=>capturePcsClipboard(d,['radius','radius']),/authored nodes only/);assert.throws(()=>pcsPasteCommand(clip,{recipe:d.recipe},[0,0],()=> 'fresh'),/PCS_PASTE_CONTEXT/);
});
test('legacy independent copy scope and migration receipt preserve exact declarations',()=>{
 const {draft,receipt}=migrationFixture();assert.equal(canProposeLegacyCopyMigration(draft.recipe,draft),true);
 assert.equal(canProposeLegacyCopyMigration({...draft.recipe,dependencies:{child:{}}}),false);assert.equal(canProposeLegacyCopyMigration(draft.recipe,{graphRoutes:[{}]}),false);
 draft.recipe.compositeExports=[{id:'raw',type:'F.mask',source:{node:'stripe',port:'mask'}}];receipt.recipe.compositeExports=structuredClone(draft.recipe.compositeExports);
 assert.deepEqual(admitMigratedDraft(draft,receipt).recipe.compositeExports,draft.recipe.compositeExports);receipt.recipe.compositeExports[0].id='changed';assert.throws(()=>admitMigratedDraft(draft,receipt),/PCS_MIGRATION_TOPOLOGY/);
});

import {pcsOperatorLibraryGroups} from '../ui/texture_graph/pcs_editor.js';
import {operatorDescription,operatorIcon} from '../ui/texture_graph/operator_presentation.js';
import {createRecipeThumbnailCache,thumbnailDimensions,thumbnailKey} from '../ui/material_editor/components/recipe_thumbnail_cache.js';
import {PROPERTY_ICONS} from '../ui/material_editor/components/property_controls.js';
test('GEN palette orders native control and spatial rows together and searches descriptions and categories',()=>{
 const ops=JSON.parse(readFileSync(new URL('../engine/rw_texture_engine/resources/RW_PROCEDURAL_TEXTURE_NODE_REGISTRY_0_2.json',import.meta.url),'utf8')).operators;
 const families=JSON.parse(readFileSync(new URL('../engine/rw_texture_engine/resources/RW_ARTIST_PORT_METADATA_1.json',import.meta.url),'utf8')).families;for(const op of ops)op.artistFamily=families[op.id];
 const ids=['control.mul.scalar@1','control.add.scalar@1','control.vector3@1','control.number@1','control.color@1'];
 const groups=pcsOperatorLibraryGroups(ids,ops,op=>op.id);
 assert.deepEqual(groups.slice(0,4).map(g=>g.label),['Values','Shapes','Patterns & Gradients','Noise']);
 assert.deepEqual(groups[0].rows.slice(0,3).map(r=>r.op),['control.number@1','control.color@1','control.vector3@1']);
 assert.equal(groups.flatMap(g=>g.rows).length,ops.length+ids.length);assert.equal(new Set(groups.flatMap(g=>g.rows.map(r=>r.op))).size,ops.length+ids.length);
 assert.ok(groups.find(g=>g.label==='Math').rows.some(r=>r.label.startsWith('Add · Uniform')));
 assert.ok(groups.find(g=>g.label==='Color / Blend').rows.some(r=>r.op==='color.multiply@1'));assert.ok(groups.find(g=>g.label==='Mask Operations').rows.some(r=>r.op==='mask.multiply@1'));
 for(const r of groups.flatMap(g=>g.rows)){assert.ok(r.description.length>10,r.op);assert.ok(PROPERTY_ICONS[operatorIcon(r.op)],r.op);}
 assert.ok(pcsOperatorLibraryGroups(ids,ops,op=>op.id,'cellular').flatMap(g=>g.rows).some(r=>r.op==='noise.worley@1'));
 assert.ok(pcsOperatorLibraryGroups(ids,ops,op=>op.id,'coordinates / uv').flatMap(g=>g.rows).some(r=>r.op==='coord.uv@1'));
 const ws=readFileSync(new URL('../ui/texture_graph/workspace.js',import.meta.url),'utf8'),css=readFileSync(new URL('../ui/styles/60-generator-construction.css',import.meta.url),'utf8');
 assert.match(ws,/librarySection\(label,q\);for\(const r of rows\)items.append\(pcsNodeRow/);assert.match(ws,/List with descriptions/);assert.match(css,/data-mode=detailed[^}]*rw-sc-operator-description/);assert.match(css,/data-mode=visual[^}]*repeat\(auto-fill,minmax/);
});
test('all admitted PCS example thumbnail rows enter the same bounded queue by ID only',async()=>{
 const raw=JSON.parse(readFileSync(new URL('../engine/rw_texture_engine/resources/pcs_candidates/CIRCLE_OUTLINE.json',import.meta.url),'utf8'));
 const result=await loadPcsExampleCatalog(async(_cmd,{id})=>({...raw,id:'pcs_'+id}));
 assert.equal(result.rows.length,21);const rows=allGeneratorThumbnailRows(result.rows,[],null);assert.equal(rows.length,21);assert.equal(new Set(rows.map(thumbnailKey)).size,21);
 const calls=[];const cache=createRecipeThumbnailCache({invoke:async(cmd,q)=>{if(cmd==='rw_pt_cancel')return;assert.equal(cmd,'rw_pt_recipe_thumbnail');calls.push(q);const row=rows.find(r=>r.id===q.id);const a=new Uint8Array(34);a[0]=1;a.set([137,80,78,71,13,10,26,10],1);const d=new DataView(a.buffer);d.setUint32(9,13);d.setUint32(13,0x49484452);const[w,h]=thumbnailDimensions(row);d.setUint32(17,w);d.setUint32(21,h);return a;},guard:()=>()=>true,busy:()=>false,changed:()=>{},delay:1,makeUrl:()=>String(calls.length),revoke:()=>{}});
 try{cache.activate();cache.refresh(rows);cache.visible(rows.slice(0,2));for(let i=0;i<100&&cache.summary().ready<2;i++)await new Promise(r=>setTimeout(r,5));assert.equal(cache.summary().ready,2);assert.deepEqual(calls.map(q=>q.id),rows.slice(0,2).map(r=>r.id));assert.ok(calls.every(q=>Object.keys(q).sort().join(',')==='force,id,jobId'));cache.populate(rows);for(let i=0;i<200&&cache.summary().ready<21;i++)await new Promise(r=>setTimeout(r,5));assert.equal(cache.summary().ready,21);assert.equal(calls.length,21);}finally{cache.dispose();}
});


test('bidirectional PCS wire offers match quantities, native conversions and explicit Output semantics',async()=>{
 const {pcsInsertSources,pcsInsertTargets,pcsWireCompatible,pcsWireDestination,pcsInsertionLink}=await import('../ui/texture_graph/pcs_editor.js');
 const {compatibleTypes,isField}=await import('../ui/artist_semantics.js');const {SEMANTIC_RULES}=await import('../ui/artist_semantic_rules.generated.js');
 const compat=(a,b)=>isField(a)&&isField(b)&&compatibleTypes({rules:SEMANTIC_RULES},a,b);
 const outputs=[{op:'length',portId:'out',type:'U.float',quantity:'Length'},{op:'scalar',portId:'out',type:'U.float',quantity:'Scalar',directOutputs:[{semantic:'data',encoding:'data8.r'}]},{op:'scalar',portId:'field',type:'F.float'},{op:'shape',portId:'shape',type:'S.shape2'},{op:'shape',portId:'mask',type:'F.mask'},{op:'angle',portId:'out',type:'U.float',quantity:'Angle'}];
 const d={recipe:{outputs:[{id:'result',semantic:'data',encoding:'data8.r'}]},pcsEditorView:{controls:[{nodeId:'circle',portId:'radiusMm',type:'U.float',quantity:'Length'}],insertOutputs:outputs,insertPorts:[{op:'circle',portId:'radiusMm',type:'U.float',quantity:'Length'},{op:'circle',portId:'angle',type:'U.float',quantity:'Angle'},{op:'circle',portId:'shape',type:'S.shape2'}]}};
 const to={node:'circle',port:'radiusMm',direction:'in'},dst=pcsWireDestination(d,to,null);
 assert.deepEqual(pcsInsertSources(d,to,'length',dst,compat).map(p=>p.portId),['out']);
 assert.deepEqual(pcsInsertSources(d,to,'scalar',dst,compat),[]);assert.deepEqual(pcsInsertSources(d,to,'angle',dst,compat),[]);
 assert.deepEqual(pcsInsertTargets(d,{port:'out'},'circle',{outputs:[{id:'out',type:'U.float',quantity:'Length'}]},compat).map(p=>p.portId),['radiusMm']);
 assert.equal(pcsWireCompatible({type:'U.float'},dst,compat),false);
 assert.equal(pcsWireCompatible({type:'U.float',quantity:'length'},dst,compat),true);
 assert.equal(pcsWireCompatible({type:'S.shape2'},{type:'F.mask'},compat),true);
 assert.equal(pcsWireCompatible({type:'F.mask'},{type:'S.shape2'},compat),false);
 const out={node:'result',port:'source',direction:'in'},target=pcsWireDestination(d,out,null);
 assert.deepEqual(pcsInsertSources(d,out,'scalar',target,compat).map(p=>p.portId),['out','field']);
 assert.deepEqual(pcsInsertSources(d,out,'length',target,compat),[]);
 assert.deepEqual(pcsInsertionLink(to,'out'),{connectTo:{targetNodeId:'circle',targetPortId:'radiusMm',sourcePortId:'out'}});
 assert.deepEqual(pcsInsertionLink({node:'circle',port:'shape'},'shape'),{connectFrom:{sourceNodeId:'circle',sourcePortId:'shape',targetPortId:'shape'}});
 assert.throws(()=>pcsInsertionLink(to),/exact compatible port/);
});
test('reverse link highlight uses the same endpoint compatibility and excludes known cycles',async()=>{
 const {generatorCanvasAdapter}=await import('../ui/texture_graph/canvas.js');
 const {wireKey}=await import('../ui/graph_ui/layout.js');
 const d=makePcsDraft(recipe,view,'Outline');
 const reg=new Map();reg.policy={rules:[]};const adapter=generatorCanvasAdapter(()=>reg),idx=adapter.index(d);
 const to={node:'outerRadius',port:'a',direction:'in'};
 const sources=adapter.sources(d,to,idx);
 assert.ok(sources.has(wireKey('radius','out')));assert.ok(!sources.has(wireKey('outerRadius','out')));
 assert.ok(adapter.targets(d,{node:'radius',port:'out'},idx).has(wireKey(to.node,to.port)));
 assert.equal(adapter.canConnect(d,{node:'outerRadius',port:'out'},'radius','value'),false);
});

test('DEV33 PCS draft visual metadata survives save shell, history and exact native receipt without affecting recipe',async()=>{
 const {setAnnotation,setWireRoute}=await import('../ui/texture_graph/graph_layout.js');
 const d=makePcsDraft(recipe,view,'Outline'),s=createSession(d),before=JSON.stringify(d.recipe),annotation={id:'note_'+'a'.repeat(32),kind:'frame',text:'Surface',x:0,y:0,w:240,h:120};
 s.markSaved();assert.equal(s.edit(g=>{setAnnotation(g,annotation);setWireRoute(g,'inner','radiusMm',[100,200]);setWireRoute(g,'ring','a',[200,300]);setWireRoute(g,'result','source',[400,300]);}),true);
 assert.equal(JSON.stringify(s.doc.recipe),before);assert.equal(s.doc.graphRoutes.length,3);assert.equal(s.dirty,true);
 const saved=pcsPersistentDraft(s.doc);assert.equal(saved.pcsEditorView,undefined);assert.deepEqual(saved.graphAnnotations,[annotation]);assert.deepEqual(saved.graphRoutes,s.doc.graphRoutes);
 const reopened=createSession({...JSON.parse(JSON.stringify(saved)),pcsEditorView:view});assert.deepEqual(reopened.doc.graphRoutes,saved.graphRoutes);
 assert.equal(capturePcsClipboard(s.doc,['radius','inner']).recipe.id,d.recipe.id);
 const changed=structuredClone(s.doc.recipe);delete changed.nodes.find(n=>n.id==='inner').inputs.radiusMm.control.source;
 s.edit(g=>applyPcsReceipt(g,changed,view));assert.deepEqual(s.doc.graphRoutes.map(r=>r.target),['ring','result']);assert.deepEqual(s.doc.graphAnnotations,[annotation]);
 assert.ok(s.undo());assert.equal(s.doc.graphRoutes.length,3);assert.equal(JSON.stringify(s.doc.recipe),before);assert.ok(s.redo());assert.equal(s.doc.graphRoutes.length,2);
 assert.throws(()=>s.edit(g=>setWireRoute(g,'inner','radiusMm',[0,0])),/no longer/);
 assert.throws(()=>s.edit(g=>{g.recipe.nodes.find(n=>n.id==='inner').inputs.radiusMm.control.source={kind:'edge',nodeId:'radius',portId:'out',component:'x'};setWireRoute(g,'inner','radiusMm',[0,0]);}),/no longer/);
 assert.equal(s.doc.graphRoutes.length,2);
 const w=readFileSync(new URL('../ui/texture_graph/workspace.js',import.meta.url),'utf8');assert.match(w,/onAnnotation:a=>annotationDialog\(a\),onRoute:/);assert.doesNotMatch(w,/pcsTransformAllowed/);
});

test('S185 public port rename is one native draft transaction, not revision repin',()=>{
 const workspace=readFileSync(new URL('../ui/texture_graph/workspace.js',import.meta.url),'utf8');
 assert.match(workspace,/function renamePcsInterface[\s\S]*?canonical\(doc\(\)\)!==base[\s\S]*?pcsEdit\(\{kind:'renameInterface',direction,portId,newPortId:field.value.trim\(\)\}\)/);
 const engine=readFileSync(new URL('../engine/rw_texture_engine/src/pcs/authoring_candidate.rs',import.meta.url),'utf8');assert.match(engine,/Command::RenameInterface[\s\S]*?ordinary output ID collision[\s\S]*?row\["id"\]=json!\(new_port_id\)/);
});

test('S187 parameter rename reuses guarded native transaction in both editors',()=>{
 const workspace=readFileSync(new URL('../ui/texture_graph/workspace.js',import.meta.url),'utf8');
 assert.match(workspace,/function renamePcsInterface[\s\S]*?canonical\(doc\(\)\)!==base[\s\S]*?pcsEdit\(\{kind:'renameParameter',paramId:portId,newParamId:field.value.trim\(\)\}\)/);
 const inspector=readFileSync(new URL('../ui/material_editor/components/composition_inspector.js',import.meta.url),'utf8');
 assert.match(inspector,/commitPcs\(\{kind:'renameParameter',paramId:selected.id,newParamId:name.value.trim\(\)\}\)/);
});

test('S188 authored Value descriptor survives projection, history, persistence and clipboard; forged bounds reject',()=>{
 const raw=structuredClone(recipe),n=raw.nodes.find(n=>n.id==='radius');
 n.valueDescriptor={default:20,min:5,max:60};
 const native=structuredClone(view);
 for(const r of [...native.controls,...native.outputs])if(r.nodeId==='radius')Object.assign(r,n.valueDescriptor);
 const d=makePcsDraft(raw,native,'Bounded alias'),session=createSession(d);
 const stored=pcsPersistentDraft(session.doc);assert.deepEqual(stored.recipe.nodes.find(n=>n.id==='radius').valueDescriptor,n.valueDescriptor);assert.equal(stored.pcsEditorView,undefined);
 const clip=capturePcsClipboard(session.doc,['radius']);assert.deepEqual(clip.recipe.nodes.find(n=>n.id==='radius').valueDescriptor,n.valueDescriptor);
 const cmd=pcsPasteCommand(clip,session.doc,[0,0],()=> 'newAlias');assert.deepEqual(cmd.sourceRecipe.nodes.find(n=>n.id==='radius').valueDescriptor,n.valueDescriptor);
 const reopened=makePcsDraft(JSON.parse(JSON.stringify(stored.recipe)),native,'Bounded alias');assert.deepEqual(reopened.recipe.nodes.find(n=>n.id==='radius').valueDescriptor,n.valueDescriptor);
 const changed=structuredClone(session.doc.recipe);changed.nodes.find(n=>n.id==='radius').inputs.value.control.local={kind:'literal',value:30};
 session.edit(g=>{applyPcsReceipt(g,changed,admitEditorView(changed,native));});assert.deepEqual(session.doc.recipe.nodes.find(n=>n.id==='radius').valueDescriptor,n.valueDescriptor);
 session.undo();assert.deepEqual(session.doc.recipe.nodes.find(n=>n.id==='radius').valueDescriptor,n.valueDescriptor);
 session.redo();assert.deepEqual(session.doc.recipe.nodes.find(n=>n.id==='radius').valueDescriptor,n.valueDescriptor);
 for(const k of ['default','min','max'])for(const kind of ['controls','outputs']){
  const bad=structuredClone(native);bad[kind].find(r=>r.nodeId==='radius')[k]=99;
  assert.throws(()=>admitEditorView(raw,bad),/PCS_EDITOR_VALUE_DESCRIPTOR_PROJECTION/);
 }
});

test('S189 authored boundary receipts preserve exact stack order and Uniform descriptor',()=>{
 const r=structuredClone(recipe),v=structuredClone(view);
 r.nodes.push({id:'call',op:'recipe.call@1',inputs:{recipe:{dependency:'dep'}}});
 r.nodes[0].fieldFallbacks={signal:[{node:'inner',port:'mask'},{node:'outer',port:'mask'}]};
 r.compositeUniformExports=[{id:'size',type:'U.float',quantity:'length',unit:'mm',source:{kind:'edge',nodeId:'radius',portId:'out'},default:10,min:0}];
 v.outputs.push({...row('call','size',20),directOutputs:[]});
 v.fieldFallbacks=[{nodeId:r.nodes[0].id,portId:'signal',edges:structuredClone(r.nodes[0].fieldFallbacks.signal)}];
 v.uniformExports=[{id:'size',descriptor:{type:'U.float',quantity:'length',unit:'mm',default:10,min:0},effective:20}];
 const admitted=admitEditorView(r,v);assert.deepEqual(admitted,v);
 assert.deepEqual(pcsPersistentDraft({recipe:r,pcsEditorView:admitted}),{recipe:r});
 const reversed=structuredClone(v);reversed.fieldFallbacks[0].edges.reverse();assert.throws(()=>admitEditorView(r,reversed),/FIELD_FALLBACK_PROJECTION/);
 const forged=structuredClone(v);forged.uniformExports[0].descriptor.min=-1;assert.throws(()=>admitEditorView(r,forged),/UNIFORM_EXPORT_PROJECTION/);
 assert.throws(()=>admitEditorView(r,{...v,fieldFallbacks:[]}),/FIELD_FALLBACK_PROJECTION/);
});
test('S189 exact composite interface includes typed Uniform output and rejects duplicate output IDs',async()=>{
 const {expectedCompositePorts,compositeSignature}=await import('../ui/texture_graph/composite_interface.js');
 const r=structuredClone(recipe);r.id='graph_'+'a'.repeat(32);delete r.presentation;
 r.compositeUniformExports=[{id:'size',type:'U.float',quantity:'length',unit:'mm',source:{kind:'edge',nodeId:'radius',portId:'out'},default:10,min:0}];
 const ports=expectedCompositePorts(r),key='a'.repeat(64),parameters=r.parameters.filter(p=>p.visibility==='public');
 const receipt={schema:'rw.generator.recipeSourceReceipt/1',revisionKey:key,record:{schema:'rw.texture.recipeRevision/1',name:'Boundary',recipe:r},compositeInterface:{revisionKey:key,name:'Boundary',parameters,...ports}};
 const sig=compositeSignature(receipt);assert.deepEqual(sig.outputs.at(-1),{id:'size',type:'U.float',quantity:'length',unit:'mm',default:10,min:0});
 const duplicate=structuredClone(r);duplicate.compositeUniformExports[0].id=r.outputs[0].id;assert.throws(()=>expectedCompositePorts(duplicate),/COMPOSITE_INTERFACE_INVALID/);
 const partial=structuredClone(receipt);partial.compositeInterface.outputs.pop();assert.throws(()=>compositeSignature(partial),/COMPOSITE_INTERFACE_INVALID/);
});

test('F1 Generator native broadcast offers admit only matching local scalar, RGB and coverage sockets',async()=>{
 const {pcsWireCompatible,pcsWireDestination,pcsInsertTargets,pcsInsertSources}=await import('../ui/texture_graph/pcs_editor.js');
 const exact=(a,b)=>a===b;
 const scalar={type:'U.float',quantity:'Scalar',broadcastSource:true},mask={type:'U.float',quantity:'Coverage',broadcastSource:true},rgb={type:'U.color3',quantity:'LinearColor',broadcastSource:true};
 const rows=[
  {op:'math.abs@1',portId:'x',type:'F.float',broadcast:{type:'U.float',quantity:'Scalar'}},
  {op:'mask.invert@1',portId:'mask',type:'F.mask',broadcast:{type:'U.float',quantity:'Coverage'}},
  {op:'color.multiply@1',portId:'a',type:'F.color3',broadcast:{type:'U.color3',quantity:'LinearColor'}},
  {op:'filter.blur@1',portId:'source',type:'F.float'}
 ];
 for(const [src,i] of [[scalar,0],[mask,1],[rgb,2]])for(const [j,row] of rows.entries())assert.equal(pcsWireCompatible(src,row,exact),i===j);
 assert.equal(pcsWireCompatible({...scalar,broadcastSource:false},rows[0],exact),false);
 assert.equal(pcsWireCompatible({...scalar,quantity:'Length'},rows[0],exact),false);
 assert.equal(pcsWireCompatible({type:'F.float'},scalar,exact),false);
 const d={recipe:{outputs:[],nodes:[{id:'abs',op:'math.abs@1',inputs:{}}]},pcsEditorView:{controls:[],insertPorts:rows,insertOutputs:[{op:'control.number@1',portId:'out',...scalar},{op:'control.mask@1',portId:'out',...mask}]}};
 const to={node:'abs',port:'x'},sig={inputs:[{id:'x',type:'F.float'}]};
 const dst=pcsWireDestination(d,to,sig);
 assert.deepEqual(dst.broadcast,rows[0].broadcast);
 assert.equal(pcsInsertTargets(d,{port:'out'},'math.abs@1',{outputs:[{id:'out',...scalar}]},exact).length,1);
 assert.equal(pcsInsertSources(d,to,'control.number@1',dst,exact).length,1);
 assert.equal(pcsInsertSources(d,to,'control.mask@1',dst,exact).length,0);
 d.recipe.nodes[0].fieldFallbacks={x:[{node:'previous',port:'out'}]};
 assert.equal(pcsWireCompatible(scalar,pcsWireDestination(d,to,sig),exact),false);
});

test('F1 exact module Uniform broadcast is projected only by admitted native endpoint',async()=>{
 const {nodeSignature}=await import('../ui/texture_graph/composite_interface.js');
 const {pcsWireCompatible}=await import('../ui/texture_graph/pcs_editor.js');
 const key='a'.repeat(64),module={id:'call',op:'recipe.call@1',inputs:{recipe:{dependency:'dep'}}};
 const r=structuredClone(recipe);r.nodes.push(module);r.dependencies.dep={kind:'RECIPE',ref:{scope:'SELF',resourceUid:'workspace_recipe_revision_'+key,acceptedRevision:1}};
 const output={...row('call','amount',0.25),quantity:'Scalar',broadcastSource:true};
 const admitted={...view,outputs:[...view.outputs,output]};
 admitEditorView(r,admitted);
 const decl={id:'recipe.call@1',inputs:[],outputs:[{id:'amount',type:'U.float',quantity:'scalar'}]};
 const reg={composites:new Map([[key,decl]])},target={type:'F.float',broadcast:{type:'U.float',quantity:'Scalar'}};
 const projected=nodeSignature({recipe:r,pcsEditorView:admitted},reg,module).outputs[0];
 assert.equal(pcsWireCompatible(projected,target,(a,b)=>a===b),true);
 assert.equal(pcsWireCompatible(nodeSignature({recipe:r,pcsEditorView:view},reg,module).outputs[0],target,(a,b)=>a===b),false);
 assert.throws(()=>admitEditorView(r,{...view,outputs:[...view.outputs,{...output,quantity:'Length'}]}),/BROADCAST_SOURCE/);
});
