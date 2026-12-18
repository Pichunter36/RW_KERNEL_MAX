import {NAMED_SURFACE_INPUTS} from '../ui/artist_semantic_rules.generated.js';
import {test} from 'node:test';
import assert from 'node:assert/strict';
import {createPreviewMaterialStore,DEFAULT_PREVIEW_MATERIAL_ID} from '../ui/preview_materials.js';
import {createMaterialWindowHost,MAT_EVENTS} from '../ui/material_window/host.js';
import {emptyGeneratorSources,connectGenerator} from '../ui/scene_generator_sources.js';
import {affectedMaterialIds,buildGraphCandidate,buildGraphMaterialCandidate,textureConnectionCandidate,projectMaterialGraph,graphUsages,suggestGeneratorLinks} from '../ui/material_editor/services/scene_material_graph.js';
const color={id:'color',semantic:'baseColor',encoding:'srgb8.rgb'},rough={id:'roughness',semantic:'roughness',encoding:'data8.r'};
const colorLink={outputId:'color',input:'base_color',channels:'rgb'},roughLink={outputId:'roughness',input:'specular_roughness',channels:'r'};
const instanceId='gi_'+'a'.repeat(32),uniqueId='gi_'+'b'.repeat(32);
const asset={id:'texw_'+'d'.repeat(64)+'_srgb',imageSha256:'c'.repeat(64),workspaceSource:{bundleKey:'e'.repeat(64),output:'image',semantic:'importColor',encoding:'png8.c3'},descriptor:{contract:'rw.texture/1.0',kind:'image2d',imageEntry:'image.png',encoding:'png',width:2,height:1,channels:3,bitDepth:8,colorEncoding:'srgb',alphaSemantics:'none',orientation:'top-left'},displayName:'Color'};
const fixture=()=>{const store=createPreviewMaterialStore(),a=store.createUser(store.resolve(DEFAULT_PREVIEW_MATERIAL_ID)),b=store.createUser(store.resolve(DEFAULT_PREVIEW_MATERIAL_ID)),c=store.createUser(store.resolve(DEFAULT_PREVIEW_MATERIAL_ID));store.assign(['body'],a.id);store.importTextureAsset(asset);store.commitGeneratorSources(connectGenerator(emptyGeneratorSources(),{id:'metal',thumbnailIdentity:'a'.repeat(64),presentation:{name:'Metal'},outputs:[color,rough]},{overrides:{},seed:2,tile:[100,80]},a.id,instanceId,100,80));store.attachTextureDraft(b.id,'base_color',asset,'rgb',50,70);const sources=store.generatorSources(),drafts=store.textureDrafts(),users=new Set([a.id,b.id,c.id]);return {store,a,b,c,sources,drafts,users};};
const link=(materialId,links=[colorLink,roughLink],mode='replaceMatching')=>({kind:'connectGenerator',instanceId,materialId,mode,links});
test('one scene projection, exact slot edges, global shared usages without scope filters',()=>{const {store,a,b,c,sources,drafts,users}=fixture();const connected=buildGraphCandidate(sources,drafts,users,link(c.id));store.commitSourceAssignment(connected.sources,connected.drafts);const project=store.exportProjectState();const graph=projectMaterialGraph({materials:store.list(),textureDrafts:store.textureDrafts(),generatorSources:store.generatorSources(),assignments:project.assignments});assert.equal(graph.nodes.length,5);assert.equal(graph.edges.length,5);assert.equal(graphUsages(graph,'generator/'+instanceId).length,2);assert.equal(graph.nodes.filter(n=>n.type==='material'&&n.uses.includes('body')).length,1);assert.ok(graph.nodes.some(n=>n.id===b.id));assert.deepEqual(store.exportProjectState(),project);});
test('batch Fill Empty protects static, Replace Matching removes only overlapping bindings, dedup and explicit ambiguity',()=>{const {a,b,sources,drafts,users}=fixture();const filled=buildGraphCandidate(sources,drafts,users,link(b.id,[colorLink,roughLink],'fillEmpty'));assert.deepEqual(filled.drafts,drafts);assert.equal(filled.sources.connections.filter(c=>c.materialId===b.id).length,1);const replaced=buildGraphCandidate(sources,drafts,users,link(b.id));assert.equal(replaced.drafts.bindings.length,0);assert.deepEqual(replaced.drafts.assets,drafts.assets);assert.deepEqual(replaced.sources.connections.filter(c=>c.materialId===a.id),sources.connections);assert.deepEqual(buildGraphCandidate(replaced.sources,replaced.drafts,users,link(b.id)).sources,replaced.sources);assert.throws(()=>buildGraphCandidate(sources,drafts,users,link(b.id,[colorLink,colorLink])),/AMBIGUOUS/);assert.throws(()=>buildGraphCandidate(sources,drafts,users,link(b.id,[{...colorLink,input:'height'}])));assert.deepEqual(suggestGeneratorLinks([color,rough,{...color,id:'other'}, {id:'generic',semantic:'color',encoding:'srgb8.rgb'},{id:'height',semantic:'height',encoding:'data16.r'}]),[roughLink]);});
test('Make Unique rewires only target pair, duplicate remains unused, disconnect leaves node, explicit remove safeguards',()=>{const {a,b,sources,drafts,users}=fixture();const shared=buildGraphCandidate(sources,drafts,users,link(b.id));const unique=buildGraphCandidate(shared.sources,shared.drafts,users,{kind:'makeUnique',instanceId,materialId:b.id},{allocateId:()=>uniqueId});assert.equal(unique.createdInstanceId,uniqueId);assert.deepEqual(unique.sources.instances[1].definition,sources.instances[0].definition);assert.deepEqual(unique.sources.instances[1].overrides,sources.instances[0].overrides);assert.ok(unique.sources.connections.filter(c=>c.materialId===b.id).every(c=>c.instanceId===uniqueId));assert.ok(unique.sources.connections.filter(c=>c.materialId===a.id).every(c=>c.instanceId===instanceId));assert.deepEqual(buildGraphCandidate(unique.sources,unique.drafts,users,{kind:'makeUnique',instanceId:uniqueId,materialId:b.id}).sources,unique.sources);const dup=buildGraphCandidate(sources,drafts,users,{kind:'duplicateGenerator',instanceId},{allocateId:()=>uniqueId});assert.equal(dup.sources.instances.length,2);assert.deepEqual(dup.sources.connections,sources.connections);const d1=buildGraphCandidate(sources,drafts,users,{kind:'disconnect',materialId:a.id,input:colorLink.input,sourceKey:'generator/'+instanceId,output:colorLink.outputId,channels:colorLink.channels});const d2=buildGraphCandidate(d1.sources,d1.drafts,users,{kind:'disconnect',materialId:a.id,input:roughLink.input,sourceKey:'generator/'+instanceId,output:roughLink.outputId,channels:roughLink.channels});assert.equal(d2.sources.instances.length,1);assert.equal(d2.sources.connections.length,0);assert.throws(()=>buildGraphCandidate(sources,drafts,users,{kind:'removeGenerator',instanceId,disconnect:false}),/IN_USE/);assert.equal(buildGraphCandidate(d2.sources,d2.drafts,users,{kind:'removeGenerator',instanceId,disconnect:false}).sources.instances.length,0);});
test('affected owners include relation-only additions/removals and all shared consumers, even unassigned',()=>{const {a,b,c,sources,drafts,users}=fixture();const before={sources,drafts};const joined=buildGraphCandidate(sources,drafts,users,link(c.id));assert.deepEqual([...affectedMaterialIds(before,joined)],[c.id]);const changed=structuredClone(joined);changed.sources.instances[0].seed++;assert.deepEqual(new Set(affectedMaterialIds(joined,changed)),new Set([a.id,c.id]));const replaced=textureConnectionCandidate(joined.sources,joined.drafts,users,{materialId:a.id,input:'base_color',asset,channels:'rgb',repeatMm:40,repeatVMm:80});assert.equal(replaced.sources.connections.filter(c=>c.materialId===a.id).length,1);assert.equal(replaced.sources.instances.length,1);assert.equal(replaced.drafts.bindings.length,2);assert.deepEqual([...affectedMaterialIds(joined,replaced)],[a.id]);assert.deepEqual(replaced.drafts.bindings.find(b=>b.materialId===a.id).repeatVMm,80);});
test('create/duplicate/from Surface and delete material operate on full appearance without implicit assignment or source deletion',()=>{const {store,a,sources}=fixture(),project=store.exportProjectState(),materials=store.list(),allocateMaterialId=()=> 'user:mg-test';const create=buildGraphMaterialCandidate(project,materials,{kind:'createMaterial',name:'New'},{allocateMaterialId});assert.deepEqual(create.project.assignments,project.assignments);assert.equal(create.project.userMaterials.length,4);const dup=buildGraphMaterialCandidate(project,materials,{kind:'duplicateMaterial',materialId:a.id},{allocateMaterialId});assert.equal(dup.sources.connections.filter(c=>c.materialId==='user:mg-test').length,2);assert.equal(dup.sources.instances.length,1);assert.deepEqual(dup.project.assignments,project.assignments);const from=buildGraphMaterialCandidate(project,materials,{kind:'createMaterialFromGenerator',name:'Panel',instanceId},{allocateMaterialId});assert.equal(from.sources.connections.filter(c=>c.materialId==='user:mg-test').length,0);assert.deepEqual(from.project.materialComposition.edges.at(-1),{from:{node:'generator/'+instanceId,port:'bundle'},to:{node:'material/user:mg-test',port:'bundle'}});const {id,...instance}=sources.instances[0];const fresh=buildGraphMaterialCandidate(project,materials,{kind:'createMaterialFromGenerator',name:'Panel',instance},{allocateMaterialId,allocateGeneratorId:()=>uniqueId});assert.equal(fresh.createdInstanceId,uniqueId);assert.equal(fresh.sources.instances.length,2);assert.throws(()=>buildGraphMaterialCandidate(project,materials,{kind:'deleteMaterial',materialId:a.id,clearAssignments:false}),/IN_USE/);const removed=buildGraphMaterialCandidate(project,materials,{kind:'deleteMaterial',materialId:a.id,clearAssignments:true});assert.equal(removed.project.assignments.length,0);assert.equal(removed.sources.instances.length,1);assert.deepEqual(store.exportProjectState(),project);store.restoreHistoryState(fresh.project);assert.deepEqual(store.exportProjectState(),fresh.project);});
async function hostFixture(invoke){const f=fixture(),sent=[],listeners=new Map();let seq=0,sceneRevision=1;const host=createMaterialWindowHost({store:f.store,getSelection:()=>['body'],getSceneRevision:()=>sceneRevision,getLighting:()=>({}),events:{listen:async(n,fn)=>{listeners.set(n,fn);return()=>listeners.delete(n);},emitTo:async(_w,_n,p)=>sent.push(p)},invoke,onChange:()=>{},onLibraryChange:()=>{},message:()=>{}});await host.open(f.a.id);return {...f,host,changeScene:()=>sceneRevision++,send:async(kind,extra={})=>{const state=sent.at(-1);await listeners.get(MAT_EVENTS.intent)({payload:{kind,id:f.a.id,stamp:state.stamp,windowEpoch:state.windowEpoch,requestId:++seq,...extra}});return sent.at(-1).reply;}};}
const accepted={schema:'rw.uss.candidate/1',accepted:true,images:1,records:1};
test('Host graphEdit native admission of unassigned target, reject/invalid receipt/undo/redo, no partial commits',async()=>{let reject=true,wrong=false,args,checks=0;const f=await hostFixture(async(n,a)=>{if(n==='rw_uss_prepare_candidate'){checks++;args=a;if(reject)throw Error('USS_OUTPUT_TYPE_MISMATCH');return wrong?{...accepted,images:113}:accepted;}});try{const before=f.store.exportProjectState();const action=link(f.c.id);assert.equal((await f.send('graphEdit',{action})).ok,false);assert.deepEqual(f.store.exportProjectState(),before);assert.ok(args.owners.includes(f.c.id)&&args.owners.includes(f.a.id));reject=false;wrong=true;assert.equal((await f.send('graphEdit',{action})).ok,false);assert.deepEqual(f.store.exportProjectState(),before);wrong=false;assert.equal((await f.send('graphEdit',{action})).ok,true);const after=f.store.exportProjectState();assert.notDeepEqual(after,before);assert.equal((await f.send('graphEdit',{action})).ok,true);assert.equal(checks,3);assert.equal((await f.send('undoOptical')).ok,true);assert.deepEqual(f.store.exportProjectState(),before);assert.equal((await f.send('redoOptical')).ok,true);assert.deepEqual(f.store.exportProjectState(),after);}finally{await f.host.dispose();}});
test('Host legacy commitGeneratorSources includes new unchanged-instance consumer in candidate owners',async()=>{let owners;const f=await hostFixture(async(n,a)=>{if(n==='rw_uss_prepare_candidate'){owners=a.owners;return accepted;}});try{const next=buildGraphCandidate(f.sources,f.drafts,f.users,link(f.c.id));assert.equal((await f.send('commitGeneratorSources',{sources:next.sources})).ok,true);assert.ok(owners.includes(f.c.id));}finally{await f.host.dispose();}});
test('Host graphMaterial admits new material with exact existing source, one Undo restores whole appearance',async()=>{let args;const f=await hostFixture(async(n,a)=>{if(n==='rw_material_composition_validate')return {schema:'rw.materialComposition.candidate/2',accepted:true};if(n==='rw_uss_prepare_candidate'){args=a;return accepted;}});try{const before=f.store.exportProjectState();const reply=await f.send('graphMaterial',{action:{kind:'createMaterialFromGenerator',name:'Panel',instanceId}});assert.equal(reply.ok,true,JSON.stringify(reply));assert.ok(args.users.includes(reply.id)&&args.owners.includes(reply.id));assert.equal(f.store.generatorSources().connections.filter(c=>c.materialId===reply.id).length,0);assert.deepEqual(f.store.exportProjectState().materialComposition.edges.at(-1),{from:{node:'generator/'+instanceId,port:'bundle'},to:{node:'material/'+reply.id,port:'bundle'}});assert.deepEqual(f.store.exportProjectState().assignments,before.assignments);assert.equal((await f.send('undoOptical')).ok,true);assert.deepEqual(f.store.exportProjectState(),before);}finally{await f.host.dispose();}});
test('Texture over Surface uses exact import then combined native admission, rejection leaves original and undo restores',async()=>{let reject=true,order=[];const f=await hostFixture(async(n,a)=>{if(n!=='rw_material_editor_open')order.push(n);if(n==='rw_material_texture_import_workspace'){const {displayName,...receipt}=asset;return {asset:receipt,repeatSizeMm:[50,70]};}if(n==='rw_uss_prepare_candidate'){assert.ok(a.staticDrafts.bindings.some(b=>b.input==='base_color'));if(reject)throw Error('BUDGET');return accepted;}});try{const before=f.store.exportProjectState(),args={assetId:asset.id,input:'base_color',channels:'rgb'};assert.equal((await f.send('assignTextureAsset',args)).ok,false);assert.deepEqual(f.store.exportProjectState(),before);reject=false;assert.equal((await f.send('graphConnectTexture',args)).ok,true);assert.deepEqual(order,['rw_material_texture_import_workspace','rw_uss_prepare_candidate','rw_material_texture_import_workspace','rw_uss_prepare_candidate']);assert.equal(f.store.generatorSources().connections.filter(c=>c.materialId===f.a.id).length,1);assert.equal(f.store.generatorSources().instances.length,1);assert.equal((await f.send('undoOptical')).ok,true);assert.deepEqual(f.store.exportProjectState(),before);}finally{await f.host.dispose();}});
test('late native receipt cannot commit after scene revision change',async()=>{let release,started;const ready=new Promise(r=>started=r);const f=await hostFixture(async(n)=>{if(n==='rw_uss_prepare_candidate'){started();return new Promise(r=>release=r);}});try{const before=f.store.exportProjectState(),pending=f.send('graphEdit',{action:link(f.c.id)});await ready;f.changeScene();release(accepted);assert.equal((await pending).ok,false);assert.deepEqual(f.store.exportProjectState(),before);}finally{await f.host.dispose();}});
test('configure shared instance retains exact pins and changes only target; unused cleanup all-or-none',()=>{const {a,c,sources,drafts,users}=fixture();const shared=buildGraphCandidate(sources,drafts,users,link(c.id));const configured=buildGraphCandidate(shared.sources,shared.drafts,users,{kind:'configureGenerator',instanceId,configuration:{overrides:{},seed:7,tileSizeMm:[200,80],resolution:200},mapping:{transform:{rotationDeg:30,offsetU:.5,offsetV:.5},address:'source'}});assert.deepEqual(configured.sources.instances[0].definition,sources.instances[0].definition);assert.deepEqual(configured.sources.connections,shared.sources.connections);assert.deepEqual(new Set(affectedMaterialIds(shared,configured)),new Set([a.id,c.id]));const dup=buildGraphCandidate(configured.sources,configured.drafts,users,{kind:'duplicateGenerator',instanceId},{allocateId:()=>uniqueId});assert.throws(()=>buildGraphCandidate(dup.sources,dup.drafts,users,{kind:'removeUnusedGenerators',instanceIds:[uniqueId,instanceId]}),/IN_USE/);assert.deepEqual(buildGraphCandidate(dup.sources,dup.drafts,users,{kind:'removeUnusedGenerators',instanceIds:[uniqueId]}).sources,configured.sources);});
test('native rejection of new material or unused source keeps exact appearance and does not create history',async()=>{const f=await hostFixture(async(n)=>{if(n==='rw_uss_prepare_candidate')throw Error('MISSING_SOURCE');});try{const before=f.store.exportProjectState();const {id,...instance}=f.sources.instances[0];assert.equal((await f.send('graphEdit',{action:{kind:'addGenerator',instance}})).ok,false);assert.equal((await f.send('graphMaterial',{action:{kind:'createMaterialFromGenerator',name:'Panel',instanceId}})).ok,false);assert.equal((await f.send('undoOptical')).ok,false);assert.deepEqual(f.store.exportProjectState(),before);}finally{await f.host.dispose();}});
test('10/50/100 material authoring projections preserve all shared wires and unused nodes; model ceilings fail closed',()=>{for(const count of [10,50,100]){const {store,a,sources,drafts}=fixture();while(store.exportProjectState().userMaterials.length<count)store.createUser(a);const materials=store.list(),users=new Set(materials.filter(m=>m.id.startsWith('user:')).map(m=>m.id));const next=store.generatorSources(),graph=projectMaterialGraph({materials,textureDrafts:store.textureDrafts(),generatorSources:next,assignments:store.exportProjectState().assignments});assert.equal(graph.nodes.filter(n=>n.type==='material').length,count);assert.equal(graphUsages(graph,'generator/'+instanceId).length,count-2);assert.equal(graph.edges.length,(count-2)*2+1);assert.equal(graph.edges.filter(e=>e.to==='material/'+a.id).length,2);const base=next.instances[0];const max={...next,instances:Array.from({length:128},(_,i)=>({...base,id:'gi_'+i.toString(16).padStart(32,'0')})) ,connections:[]};assert.throws(()=>buildGraphCandidate(max,drafts,users,{kind:'duplicateGenerator',instanceId:max.instances[0].id},{allocateId:()=> 'gi_'+'f'.repeat(32)}),/BUDGET/);}const f=fixture();while(f.store.exportProjectState().userMaterials.length<128)f.store.createUser(f.a);assert.throws(()=>buildGraphMaterialCandidate(f.store.exportProjectState(),f.store.list(),{kind:'createMaterial',name:'Too many'}),/MG_MATERIAL_INVALID/);});

import {exportProjectAppearance,normalizeProjectAppearance} from '../ui/project_appearance.js';
import {createPreviewLightingStore} from '../ui/preview_lighting.js';
import {graphView,graphIndex,graphChannels,graphConnectionIntent,generatorInterface,ensureGraphPositions,materialCanvasAdapter} from '../ui/material_editor/services/material_graph_view.js';
import {emptyGraphPresentation,graphPresentationDomain,normalizeGraphPresentation} from '../ui/material_graph_presentation.js';
test('II-B layout persists only when authored, leaves source execution unchanged and rejects orphans',()=>{
 const {store,a}=fixture(),lighting=createPreviewLightingStore(),objects=[{id:'body'}],base=exportProjectAppearance(store,lighting,objects),source=store.sourceDrafts();
 assert.equal(base.contract,'rw.kernel.max.appearance/1.0');
 const key='material/'+a.id;store.editGraphPresentation({kind:'move',positions:[{key,position:[12,34]}]});
 const saved=exportProjectAppearance(store,lighting,objects);assert.equal(saved.contract,'rw.kernel.max.appearance/1.0');assert.equal(saved.baseContract,undefined);assert.deepEqual(store.sourceDrafts(),source);
 const restored=createPreviewMaterialStore();restored.loadProjectState(normalizeProjectAppearance(JSON.parse(JSON.stringify(saved)),['body']));assert.deepEqual(restored.graphPresentation(),store.graphPresentation());assert.deepEqual(restored.sourceDrafts(),source);
 const invalid=structuredClone(saved);invalid.graphPresentation.positions[0].key='material/unknown';assert.throws(()=>normalizeProjectAppearance(invalid,['body']),/POSITION_INVALID/);invalid.graphPresentation.positions[0]={key,position:[1e7,0]};assert.throws(()=>normalizeProjectAppearance(invalid,['body']),/POSITION_INVALID/);
 assert.throws(()=>normalizeProjectAppearance({...saved,baseContract:saved.contract},['body']),/SCHEMA_INVALID/);
});
test('II-B Host layout and its Undo/Redo never invoke native evaluation',async()=>{let calls=[];const f=await hostFixture(async(n)=>{calls.push(n);});try{const before=f.store.exportProjectState();const action={kind:'move',positions:[{key:'material/'+f.a.id,position:[50,60]}]};assert.equal((await f.send('graphPresentation',{action})).ok,true);const after=f.store.exportProjectState();assert.ok(after.graphPresentation);assert.equal((await f.send('undoOptical')).ok,true);assert.deepEqual(f.store.exportProjectState(),before);assert.equal((await f.send('redoOptical')).ok,true);assert.deepEqual(f.store.exportProjectState(),after);assert.deepEqual(calls,['rw_material_editor_open']);}finally{await f.host.dispose();}});
test('II-B canvas projection retains accepted wires during interface resolution and exposes exact targets',()=>{const {store,a,sources,drafts}=fixture(),g=projectMaterialGraph({materials:store.list(),textureDrafts:drafts,generatorSources:sources,assignments:store.exportProjectState().assignments}),positions=ensureGraphPositions(g.nodes,new Map()),source='generator/'+instanceId,instance=sources.instances[0];let v=graphView(g,g,{assets:drafts.assets,interfaces:new Map(),positions});assert.equal(graphIndex(v).edges.size,g.edges.length);assert.equal(materialCanvasAdapter.targets(v,{node:source,port:'color'}).size,0);const receipt={schema:'rw.uss.interface/1',definition:instance.definition,interface:{recipeId:instance.definition.id,outputs:[color,rough]}};const outputs=generatorInterface(receipt,instance);assert.throws(()=>generatorInterface({...receipt,definition:{...receipt.definition,revision:'wrong'}},instance));v=graphView(g,g,{assets:drafts.assets,interfaces:new Map([[instanceId,outputs]]),positions});assert.deepEqual(graphChannels(v.nodes.find(n=>n.key===source),'roughness','specular_roughness'),['r']);assert.equal(graphChannels(v.nodes.find(n=>n.key===source),'roughness','base_color').length,0);assert.ok(materialCanvasAdapter.targets(v,{node:source,port:'roughness'}).size>0);});
test('II-B route references exact current wire and prunes on disconnect',()=>{const {store,a}=fixture();const action={kind:'route',target:'material/'+a.id,port:'base_color',source:'generator/'+instanceId,sourcePort:'color',position:[180,90],replace:true};store.editGraphPresentation(action);assert.equal(store.graphPresentation().routes.length,1);assert.throws(()=>store.editGraphPresentation({...action,sourcePort:'invalid'}),/ROUTE_INVALID/);const s=store.generatorSources();store.commitGeneratorSources({...s,connections:s.connections.filter(c=>!(c.materialId===a.id&&c.input==='base_color'))});assert.equal(store.graphPresentation().routes.length,0);});

import {generatorInstanceFromRecipe,normalizeGeneratorSources} from '../ui/scene_generator_sources.js';
import {generatorPreviewProjection,MATERIAL_PORT_ORDER} from '../ui/material_editor/services/material_graph_view.js';
import {generatorLibraryCommandGroups} from '../ui/material_editor/components/generator_library_toolbar.js';
import {nativePreviewRequest} from '../ui/native_material_preview_service.js';
import {nativeBaseColorInput} from '../ui/renderer/native_base_color_input.js';
import {DEFAULT_LIGHTING} from '../ui/preview_lighting.js';
test('II-C Carbon Fiber visual port order matches material order without changing receipt or wires',()=>{
 const {store,a,sources,drafts}=fixture(),normal={id:'normal',semantic:'normalTS',encoding:'normal8.rgb'},metal={id:'metallic',semantic:'metalness',encoding:'data8.r'},coat={id:'coat',semantic:'coat',encoding:'data8.r'},emission={id:'emission',semantic:'emissionColor',encoding:'srgb8.rgb'};
 const outputs=[color,normal,rough,metal,emission,coat],before=structuredClone(outputs);
 const graph=projectMaterialGraph({materials:store.list(),textureDrafts:drafts,generatorSources:sources,assignments:store.exportProjectState().assignments});
 const g=graphView(graph,graph,{assets:drafts.assets,interfaces:new Map([[instanceId,outputs]]),positions:ensureGraphPositions(graph.nodes,new Map())}),idx=graphIndex(g);
 assert.deepEqual(idx.nodes.get('generator/'+instanceId).outs.map(p=>[p.id,p.type]),[['bundle','B.material'],['color','F.color3'],['metallic','F.float'],['roughness','F.float'],['coat','F.float'],['normal','F.normalTS'],['emission','F.color3']]);
 assert.deepEqual(idx.nodes.get('material/'+a.id).ins.map(p=>p.id),['bundle','base_color','specular_roughness']);assert.deepEqual(outputs,before);assert.equal(idx.edges.size,graph.edges.length);
 const reversed=graphView(graph,graph,{assets:drafts.assets,interfaces:new Map([[instanceId,[...outputs].reverse()]]),positions:g.positions});assert.deepEqual(graphIndex(reversed).nodes.get('generator/'+instanceId).outs,idx.nodes.get('generator/'+instanceId).outs);
});
test('II-C full library Add builds an unconnected instance with chosen exact pin, seed, size and overrides; no hidden Assign',()=>{
 const {store,sources,drafts,users}=fixture(),before=store.exportProjectState(),config={overrides:{grain:.5},seed:22,tile:[80,160]};
 const recipe={id:'custom_'+'e'.repeat(64),recipeId:'graph_'+'c'.repeat(32),revisionKey:'e'.repeat(64),presentation:{name:'Library Surface'}};
 const instance=generatorInstanceFromRecipe(recipe,config,256,512);const result=buildGraphCandidate(sources,drafts,users,{kind:'addGenerator',instance},{allocateId:()=>uniqueId});
 assert.deepEqual(result.sources.instances.at(-1),{id:uniqueId,name:'Library Surface',definition:{kind:'project',id:recipe.recipeId,revision:recipe.revisionKey},overrides:{grain:.5},seed:22,tileSizeMm:[80,160],width:256,height:512});
 assert.deepEqual(result.sources.connections,sources.connections);assert.deepEqual(result.drafts,drafts);assert.deepEqual(store.exportProjectState(),before);
 config.overrides.grain=.9;config.tile[0]=1;assert.equal(instance.overrides.grain,.5);assert.equal(instance.tileSizeMm[0],80);
 for(const scope of ['SYSTEM','MY GENERATORS']){const group=generatorLibraryCommandGroups({scope,recipe:true,liveUse:true,graphPick:true}).flat();assert.equal(group.find(x=>x.id==='recipe.use').caption,'Add');assert.equal(group.length,2);assert.equal(generatorLibraryCommandGroups({scope,recipe:true,liveUse:true}).flat().find(x=>x.id==='recipe.use').caption,'Assign');}
});
test('II-C standalone Generator preview uses exact transient native inputs without scene mutation or authoring assets',()=>{
 const {store,sources}=fixture(),instance=sources.instances[0],before=store.exportProjectState(),projection=generatorPreviewProjection(instance,[rough,color]);assert.ok(projection);
 const {material,drafts}=projection;assert.equal(store.resolve(material.id),null);assert.deepEqual(drafts.assets,[]);assert.deepEqual(drafts.bindings,[]);assert.deepEqual(drafts.generatorSources.instances,[instance]);assert.equal(drafts.generatorSources.connections.length,0);assert.equal(drafts.materialComposition.edges.length,1);normalizeGeneratorSources(drafts.generatorSources,new Set([material.id]));
 const input=nativePreviewRequest({material,lighting:DEFAULT_LIGHTING,textures:nativeBaseColorInput(drafts,{assignments:{preview:material.id}})});assert.deepEqual(input.compositionPreview.project.generatorSources,drafts.generatorSources);assert.equal(input.workspaceTextures,undefined);assert.deepEqual(store.exportProjectState(),before);assert.equal(generatorPreviewProjection(instance,[{id:'height',semantic:'height',encoding:'data16.r'}]).drafts.materialComposition.edges.length,1);
});
test('II-C integrated exact scene roundtrip: shared source, unique variant, texture replacement and presentation history',()=>{
 const {store,a,b,c,sources,drafts,users}=fixture();const shared=buildGraphCandidate(sources,drafts,users,link(c.id));store.commitSourceAssignment(shared.sources,shared.drafts);
 const unique=buildGraphCandidate(shared.sources,shared.drafts,users,{kind:'makeUnique',instanceId,materialId:c.id},{allocateId:()=>uniqueId});store.commitSourceAssignment(unique.sources,unique.drafts);
 const replaced=textureConnectionCandidate(unique.sources,unique.drafts,users,{materialId:c.id,input:'base_color',asset,channels:'rgb',repeatMm:40,repeatVMm:80});store.commitSourceAssignment(replaced.sources,replaced.drafts);
 store.assign(['cover'],c.id);store.editGraphPresentation({kind:'move',positions:[{key:'generator/'+uniqueId,position:[321,45]},{key:'material/'+c.id,position:[600,45]}]});
 const lighting=createPreviewLightingStore(),objects=[{id:'body'},{id:'cover'}],saved=exportProjectAppearance(store,lighting,objects),fresh=createPreviewMaterialStore();fresh.loadProjectState(normalizeProjectAppearance(JSON.parse(JSON.stringify(saved)),objects.map(o=>o.id)));assert.deepEqual(exportProjectAppearance(fresh,lighting,objects),saved);assert.deepEqual(fresh.sourceDrafts(),store.sourceDrafts());assert.equal(fresh.generatorSources().instances.length,2);assert.equal(fresh.generatorSources().connections.filter(x=>x.instanceId===uniqueId&&x.materialId===c.id).length,1);assert.equal(fresh.getAssignments().get('body'),a.id);assert.equal(fresh.getAssignments().get('cover'),c.id);assert.equal(fresh.resolve(b.id).id,b.id);
});
test('layout acknowledgement overlay retains moved and implicit node positions until accepted or rejected',async()=>{const {pendingGraphMove,overlayGraphMove,ensureGraphPositions}=await import('../ui/material_editor/services/material_graph_view.js');const nodes=[{key:'generator/a',type:'generator'},{key:'generator/b',type:'generator'},{key:'material/c',type:'material'}],presentation={positions:[]},accepted=ensureGraphPositions(nodes,new Map()),pending=pendingGraphMove(nodes,accepted,presentation,new Map([['generator/a',[60,40]]]));assert.equal(pending.size,3);assert.deepEqual(overlayGraphMove(accepted,nodes,pending).get('generator/a'),[60,40]);assert.deepEqual(overlayGraphMove(accepted,nodes,pending).get('generator/b'),accepted.get('generator/b'));assert.deepEqual(accepted.get('generator/a'),[20,0]);assert.deepEqual(overlayGraphMove(accepted,nodes,null),accepted);const next=ensureGraphPositions(nodes,new Map(pending));assert.deepEqual(overlayGraphMove(next,nodes,null),overlayGraphMove(accepted,nodes,pending));assert.equal(overlayGraphMove(new Map(),nodes.slice(1),pending).has('generator/a'),false);});

// RC348: one static catalog; only real Host actions can be opened.
import {MATERIAL_NODE_REGISTRY,MATERIAL_NODE_CATEGORIES,findMaterialNodes,materialNodeSvg,materialNode} from '../ui/material_editor/services/material_node_registry.js';
import {sanitizeNodeBrowserPreferences} from '../ui/material_editor/components/node_browser.js';
test('Material node catalog: unique versioned ids, typed port families, glyphs and active action whitelist',()=>{
 const registry=MATERIAL_NODE_REGISTRY;assert.equal(new Set(registry.map(x=>x.id)).size,registry.length);assert.equal(registry.length,127);
 for(const row of registry){assert.match(row.id,/^[a-z][a-zA-Z0-9.-]+@1$/);assert.ok(MATERIAL_NODE_CATEGORIES.includes(row.category));assert.ok(row.description&&row.name);assert.ok(Object.isFrozen(row)&&Object.isFrozen(row.inputs));assert.equal(new Set(row.inputs.map(x=>x.id)).size,row.inputs.length);assert.equal(new Set(row.outputs.map(x=>x.id)).size,row.outputs.length);for(const p of [...row.inputs,...row.outputs])assert.match(p.type,/^(?:U|F|V|B|C)\.[a-zA-Z0-9*]+$/);assert.match(materialNodeSvg(row.id),/^<svg[^>]+viewBox="0 0 24 24"/);assert.doesNotMatch(materialNodeSvg(row.id),/<(?:script|foreignObject|image|use)\b|\bon\w+=|\b(?:href|src)=|undefined/i);if(row.availability!=='active')assert.equal(row.action,null);}
 assert.deepEqual(findMaterialNodes().filter(x=>!['compositionInsert','controlInsert'].includes(x.action)).map(x=>x.action).sort(),['addGenerator','createMaterial','importTexture']);assert.equal(findMaterialNodes().filter(x=>x.action==='compositionInsert').length,44);assert.equal(findMaterialNodes().filter(x=>x.action==='controlInsert').length,52);assert.equal(materialNode('missing'),null);assert.throws(()=>materialNodeSvg('missing'),/UNKNOWN/);
});
test('Palette search is pure, tokenized and explicit about roadmap visibility and context',()=>{
 assert.deepEqual(findMaterialNodes('material blend').map(x=>x.name),['Material Blend']);assert.ok(findMaterialNodes('mix',{roadmap:true}).some(x=>x.name==='Material Blend'));assert.equal(findMaterialNodes('rnM',{roadmap:true})[0].name,'Normal Combine');assert.ok(findMaterialNodes('Sample Field',{roadmap:true}).length);assert.equal(materialNode('source.material@1'),null);assert.equal(findMaterialNodes('',{allowed:r=>r.action==='createMaterial'}).length,1);assert.equal(findMaterialNodes('',{favorites:[]}).length,0);assert.equal(findMaterialNodes('',{roadmap:true,recent:['material.blend@1']})[0].name,'Material Blend');
});
test('Palette preferences reject stale IDs and malformed state, not authoring data',()=>{
 const ids=new Set(MATERIAL_NODE_REGISTRY.map(x=>x.id));assert.deepEqual(sanitizeNodeBrowserPreferences({mode:'broken',favorites:['missing','material.blend@1','material.blend@1'],recent:17,collapsed:['Masks','Masks',false],roadmap:'yes'},ids),{mode:'detailed',favorites:['material.blend@1'],recent:[],collapsed:['Masks'],roadmap:false});assert.equal(sanitizeNodeBrowserPreferences(null,ids).mode,'detailed');
});

test('RC349 direct material placement is atomic, bounded and persisted with creation',async()=>{
 let reject=false;const f=await hostFixture(async(n)=>{if(n==='rw_uss_prepare_candidate'){if(reject)throw Error('QA reject');return accepted;}});
 try{const before=f.store.exportProjectState(),action={kind:'createMaterial',name:'Material',position:[-23.25,403.5]};
 const r=await f.send('graphMaterial',{action});assert.equal(r.ok,true,JSON.stringify(r));const after=f.store.exportProjectState();assert.deepEqual(after.assignments,before.assignments);assert.deepEqual(after.graphPresentation.positions.find(p=>p.key==='material/'+r.id).position,action.position);
 assert.equal((await f.send('undoOptical')).ok,true);assert.deepEqual(f.store.exportProjectState(),before);assert.equal((await f.send('redoOptical')).ok,true);assert.deepEqual(f.store.exportProjectState(),after);
 for(const position of [[NaN,0],[0,Infinity],[1000001,0],[1],[1,2,3],null])assert.throws(()=>buildGraphMaterialCandidate(before,f.store.list(),{...action,position}),/POSITION_INVALID/);
 assert.throws(()=>buildGraphMaterialCandidate(after,f.store.list(),{kind:'deleteMaterial',materialId:r.id,clearAssignments:true,position:[0,0]}),/POSITION_INVALID/);
 reject=true;assert.equal((await f.send('graphMaterial',{action:{...action,name:'Rejected'}})).ok,false);assert.deepEqual(f.store.exportProjectState(),after);
 }finally{await f.host.dispose();}
});


test('RC349 pointer palette drag has one drop, real hit gating and cancellation cleanup',async()=>{
 const {bindGraphPaletteDrag}=await import('../ui/material_editor/components/node_browser.js');const oldWindow=globalThis.window,oldDocument=globalThis.document;
 const ghosts=new Set(),drops=[];let allowed=true;
 class Element extends EventTarget{constructor(){super();this.classes=new Set();this.style={};this.capture=null;this.classList={add:k=>this.classes.add(k),remove:k=>this.classes.delete(k),toggle:(k,v)=>v?this.classes.add(k):this.classes.delete(k)};}setPointerCapture(i){this.capture=i;}hasPointerCapture(i){return this.capture===i;}releasePointerCapture(i){if(this.capture===i){this.capture=null;this.dispatchEvent(new Event('lostpointercapture'));}}remove(){ghosts.delete(this);}}
 const event=(target,type,props={})=>{const e=new Event(type,{cancelable:true});for(const [k,v] of Object.entries(props))Object.defineProperty(e,k,{value:v});target.dispatchEvent(e);return e;};
 const pointer=(row,type,x,y)=>event(row,type,{pointerId:1,button:0,isPrimary:true,clientX:x,clientY:y});
 globalThis.window=new EventTarget();globalThis.document={createElement:()=>new Element(),body:{append:e=>ghosts.add(e)}};
 try{const row=new Element(),stop=bindGraphPaletteDrag(row,{label:'Material',canStart:()=>allowed,dropPoint:(x,y)=>x>=50&&y>=50?[x/2,y/2]:null,onDrop:p=>drops.push(p)});
 pointer(row,'pointerdown',0,0);pointer(row,'pointermove',3,4);pointer(row,'pointerup',3,4);assert.equal(drops.length,0);assert.equal(ghosts.size,0);
 pointer(row,'pointerdown',0,0);pointer(row,'pointermove',80,100);assert.equal(ghosts.size,1);pointer(row,'pointerup',80,100);assert.deepEqual(drops,[[40,50]]);assert.equal(ghosts.size,0);assert.equal(row.capture,null);assert.equal(event(row,'dblclick').defaultPrevented,true);
 for(const cancel of [()=>event(window,'keydown',{key:'Escape'}),()=>event(window,'pointerdown',{button:2}),()=>event(window,'blur'),()=>event(row,'pointercancel'),()=>stop()]){pointer(row,'pointerdown',0,0);pointer(row,'pointermove',80,80);cancel();pointer(row,'pointerup',80,80);assert.equal(ghosts.size,0);assert.equal(row.capture,null);assert.equal(drops.length,1);}
 pointer(row,'pointerdown',0,0);pointer(row,'pointermove',80,80);pointer(row,'pointerup',20,20);assert.equal(drops.length,1);
 pointer(row,'pointerdown',0,0);pointer(row,'pointermove',80,80);allowed=false;pointer(row,'pointerup',80,80);assert.equal(drops.length,1);assert.equal(ghosts.size,0);
 }finally{if(oldWindow===undefined)delete globalThis.window;else globalThis.window=oldWindow;if(oldDocument===undefined)delete globalThis.document;else globalThis.document=oldDocument;}
});


test('RC351 clean cut rejects experimental blend material records and commands',()=>{
 const {store,sources,users}=fixture(),before=store.exportProjectState();
 const legacy=structuredClone(sources);legacy.connections[0].maskBlend={base:[0,0,0],top:[1,1,1]};
 assert.throws(()=>normalizeGeneratorSources(legacy,users),/USS_CONNECTION_INVALID_OR_OCCUPIED/);
 for(const kind of ['createMaterialBlend','createMaskBlend'])assert.throws(()=>buildGraphMaterialCandidate(before,store.list(),{kind}));
 assert.equal(materialNode('material.blend@1').action,'compositionInsert');
 assert.equal(MATERIAL_NODE_REGISTRY.some(n=>n.id==='action.mask-blend@1'),false);
 assert.deepEqual(store.exportProjectState(),before);
});

import {buildCompositionCandidate,createOperation,compositionKey,normalizeComposition,emptyComposition,operationPorts,materialKey,materialPorts,rawPort} from '../ui/material_composition.js';
test('RC353: standalone operators in empty scene, old document rejected, direct Bundle edges and global cycles',()=>{
 const empty={userMaterials:[],assignments:[]};const one=buildCompositionCandidate(empty,{kind:'insert',operation:createOperation('material.blend@1'),position:[10,20]},{allocateId:()=> 'node_empty'});assert.equal(one.project.userMaterials.length,0);assert.equal(one.project.materialComposition.nodes.length,1);assert.equal(one.project.materialComposition.edges.length,0);assert.throws(()=>normalizeComposition({schema:'rw.scene.materialComposition/1',definitions:[],instances:[]},empty),/SCHEMA/);for(const id of ['source.material@1','source.generator@1','material.output@1'])assert.throws(()=>createOperation(id),/OPERATOR/);
 const {store,a,b,c}=fixture();let p=store.exportProjectState(),serial=0;const options={allocateId:prefix=>prefix+(++serial)};
 const insert=operation=>{const r=buildCompositionCandidate(p,{kind:'insert',operation,position:[serial*20,30]},options);p=r.project;return compositionKey(r.nodeId);};
 const blend=insert(createOperation('material.blend@1')),mask=insert(createOperation('value.mask@1')),second=insert(createOperation('material.blend@1')),scalar=insert(createOperation('value.float@1'));
 const sys=materialKey('builtin:steel-satin'),base=materialKey(a.id),top=materialKey(b.id),result=materialKey(c.id);
 const connect=(a,ap,b,bp)=>{p=buildCompositionCandidate(p,{kind:'connect',edge:{from:{node:a,port:ap},to:{node:b,port:bp}},replace:true},options).project;};
 connect(sys,'bundle',blend,'base');connect(top,'bundle',blend,'top');connect(mask,'value',blend,'mask');connect(blend,'material',second,'base');connect(base,'bundle',second,'top');connect(mask,'value',second,'mask');connect(second,'material',result,'bundle');connect(scalar,'value',result,'specular_roughness');
 assert.equal(p.userMaterials.length,3);assert.equal(p.materialComposition.nodes.length,4);assert.throws(()=>connect(mask,'value',blend,'base'),/TYPE/);assert.throws(()=>connect(result,'bundle',blend,'base'),/CYCLE/);assert.throws(()=>connect(result,'bundle',sys,'bundle'),/TYPE/);assert.throws(()=>connect(result,'bundle',base,'bundle'),/CYCLE|NOT_ASSIGNABLE/);
 const beforeReplace=structuredClone(p),replaceEdge={from:{node:scalar,port:'value'},to:{node:base,port:'specular_roughness'}};
 assert.throws(()=>buildCompositionCandidate(p,{kind:'connect',edge:replaceEdge,replace:false},options),/OCCUPIED/);
 const replaced=buildCompositionCandidate(p,{kind:'connect',edge:replaceEdge,replace:true},options).project;
 assert.ok(!replaced.generatorSources.connections.some(c=>c.materialId===a.id&&c.input==='specular_roughness'));
 assert.ok(replaced.generatorSources.connections.some(c=>c.materialId===a.id&&c.input==='base_color'));assert.deepEqual(p,beforeReplace);
 const g=projectMaterialGraph({materials:store.list(),textureDrafts:p.textureDrafts,generatorSources:p.generatorSources,assignments:p.assignments,composition:p.materialComposition}),v=graphView(g,g,{assets:p.textureDrafts.assets,interfaces:new Map(),positions:ensureGraphPositions(g.nodes,new Map())}),idx=graphIndex(v);assert.equal(idx.edges.size,g.edges.length);assert.ok(idx.nodes.has(sys)&&idx.nodes.has(result)&&idx.nodes.has(blend));assert.equal(idx.nodes.get(sys).ins.length,0);assert.ok(idx.nodes.get(sys).outs.some(p=>p.id==='bundle'));assert.ok(idx.nodes.get(result).ins.some(p=>p.id==='bundle'));assert.ok(idx.nodes.get(result).ins.some(p=>p.id==='specular_roughness'));assert.ok(materialCanvasAdapter.targets(v,{node:sys,port:'bundle'}).has(JSON.stringify([blend,'base'])));assert.equal(operationPorts(createOperation('material.blend@1')).outputs[0].type,'B.material');
 store.restoreHistoryState(p);assert.throws(()=>store.assign(['body'],c.id),/NOT_ASSIGNABLE/);assert.throws(()=>store.removeUser(a.id),/REFERENCED/);const original=store.sourceDrafts();store.editGraphPresentation({kind:'portMode',key:result,input:'split',output:'split'});assert.deepEqual(store.sourceDrafts(),original);assert.throws(()=>store.editGraphPresentation({kind:'portMode',key:sys,input:'split',output:'bundle'}),/PORT_MODE/);const splitView=graphView(g,g,{assets:p.textureDrafts.assets,interfaces:new Map(),positions:v.positions,presentation:store.graphPresentation()}),split=graphIndex(splitView);assert.equal(split.edges.size,idx.edges.size);assert.deepEqual(split.nodes.get(result).ins.map(p=>p.id),['bundle','base_color','base_metalness','specular_roughness','geometry_normal']);assert.equal(split.nodes.get(result).outs.length,4);
 const saved=exportProjectAppearance(store,createPreviewLightingStore(),[{id:'body'}]);const reopened=createPreviewMaterialStore();reopened.loadProjectState(normalizeProjectAppearance(JSON.parse(JSON.stringify(saved)),['body']));assert.deepEqual(reopened.materialComposition(),p.materialComposition);assert.deepEqual(reopened.graphPresentation(),store.graphPresentation());
 const t=nativeBaseColorInput(reopened.sourceDrafts(),{assignments:{preview:c.id}});assert.equal(t.compositionPreview.materialId,c.id);const request=nativePreviewRequest({material:reopened.resolve(c.id),lighting:DEFAULT_LIGHTING,textures:t});assert.ok(request.compositionPreview);assert.equal(request.workspaceTextures,undefined);assert.equal(request.generatorSources,undefined);
 const dup=reopened.createUser(reopened.resolve(c.id));assert.deepEqual(reopened.materialComposition().nodes,p.materialComposition.nodes);assert.equal(reopened.materialComposition().edges.filter(e=>e.to.node===materialKey(dup.id)).length,2);
});
test('Exact raw field endpoints retained, one visible Generator port with advanced explicit sampling and direct automatic sampling',()=>{const {store,sources,c}=fixture();let p=store.exportProjectState(),i=0;const insert=op=>{const r=buildCompositionCandidate(p,{kind:'insert',operation:createOperation(op),position:[0,0]},{allocateId:()=>`node_${++i}`});p=r.project;return compositionKey(r.nodeId);};const sample=insert('mapping.sample@1'),mapping=insert('mapping.metric@1'),blend=insert('material.blend@1');const gen='generator/'+sources.instances[0].id,raw=rawPort('mask','F.mask');const connect=(a,ap,b,bp)=>{p=buildCompositionCandidate(p,{kind:'connect',edge:{from:{node:a,port:ap},to:{node:b,port:bp}},replace:true}).project;};assert.throws(()=>connect(gen,raw,blend,'mask'),/TYPE/);connect(gen,raw,sample,'field');connect(mapping,'mapping',sample,'mapping');connect(sample,'value',blend,'mask');const g=projectMaterialGraph({materials:store.list(),textureDrafts:p.textureDrafts,generatorSources:p.generatorSources,assignments:p.assignments,composition:p.materialComposition}),v=graphView(g,g,{assets:p.textureDrafts.assets,interfaces:new Map([[instanceId,[{id:'mask',semantic:'mask',encoding:'data8.r'}]]]),positions:ensureGraphPositions(g.nodes,new Map())});const idx=graphIndex(v),outs=idx.nodes.get(gen).outs;assert.equal(outs.filter(p=>p.id==='mask'||p.id===raw).length,1);assert.ok(outs.some(p=>p.id==='mask'&&p.type==='F.mask'));assert.ok(materialCanvasAdapter.targets(v,{node:gen,port:'mask'}).has(JSON.stringify([sample,'field'])));assert.ok(materialCanvasAdapter.targets(v,{node:gen,port:'mask'}).has(JSON.stringify([blend,'mask'])));const from=v.nodes.find(n=>n.key===gen),b=v.nodes.find(n=>n.key===blend),s=v.nodes.find(n=>n.key===sample);assert.deepEqual(graphConnectionIntent(from,'mask',s,'field','F.mask','F.mask'),{kind:'composition',output:raw,conversion:null});assert.deepEqual(graphConnectionIntent(from,'mask',b,'mask','F.mask','V.mask'),{kind:'composition',output:raw,conversion:{policy:'fieldSample@1'}});assert.equal(idx.edges.get(JSON.stringify([sample,'field'])).source.port,'mask');assert.equal(p.materialComposition.edges.find(e=>e.to.node===sample&&e.to.port==='field').from.port,raw);assert.equal(p.materialComposition.nodes.length,3);});
test('RC353: Host global insertion and placement commit together; refusal rolls back, Undo/Redo restores DAG',async()=>{
 let reject=false;const f=await hostFixture(async(n,a)=>{if(n==='rw_material_composition_pcs_transaction'){if(reject)throw Error('QA rejected graph');return fakePcsReceipt(a,completeMock(a));}if(n==='rw_material_composition_validate')return {schema:'rw.materialComposition.candidate/2',accepted:true};if(n==='rw_uss_prepare_candidate')return accepted;});
 try{const before=f.store.exportProjectState();const action={kind:'insert',operation:createOperation('material.blend@1'),position:[20,30]};const r=await f.send('compositionEdit',{action});assert.equal(r.ok,true,JSON.stringify(r));const after=f.store.exportProjectState();assert.deepEqual(after.userMaterials,before.userMaterials);assert.equal(after.materialComposition.nodes.length,1);assert.deepEqual(after.graphPresentation.positions.find(p=>p.key===compositionKey(r.nodeId)).position,action.position);assert.equal((await f.send('undoOptical')).ok,true);assert.deepEqual(f.store.exportProjectState(),before);assert.equal((await f.send('redoOptical')).ok,true);assert.deepEqual(f.store.exportProjectState(),after);reject=true;assert.equal((await f.send('compositionEdit',{action})).ok,false);assert.deepEqual(f.store.exportProjectState(),after);}
 finally{await f.host.dispose();}
});

import {portModeToggleSpec} from '../ui/texture_graph/canvas.js';
test('RC354 single SVG toggle per direction changes mode, not document',()=>{for(const side of ['input','output']){const a=portModeToggleSpec(side,'bundle'),b=portModeToggleSpec(side,a.next);assert.equal(a.next,'split');assert.equal(b.next,'bundle');assert.equal(a.pressed,false);assert.equal(b.pressed,true);assert.notEqual(a.path,b.path);assert.equal(a.transform,b.transform);assert.match(a.caption,/Bundle → Split/);assert.match(b.caption,/Split → Bundle/);}assert.notEqual(portModeToggleSpec('input','split').transform,portModeToggleSpec('output','split').transform);});

import {compositionAssignmentCandidate,hasAssignedComposition} from '../ui/material_composition.js';
import {nativeSceneMaterialInput,nativeTextureTransport} from '../ui/renderer/native_base_color_input.js';
test('RC355: assigned composition is admitted atomically, mixed scene transport and history preserve exact roots',async()=>{
 let reject=false,receiptProject;const f=await hostFixture(async(n,a)=>{if(n==='rw_material_composition_pcs_transaction')return fakePcsReceipt(a,completeMock(a));if(n==='rw_material_composition_validate'){receiptProject=a.project;if(reject)throw Error('QA packet rejected');return {schema:'rw.materialComposition.candidate/2',accepted:true};}if(n==='rw_uss_prepare_candidate')return accepted;});
 try{
 const r=await f.send('compositionEdit',{action:{kind:'insert',operation:createOperation('value.float@1'),position:[10,20]}});assert.equal(r.ok,true,JSON.stringify(r));
 const edge={from:{node:compositionKey(r.nodeId),port:'value'},to:{node:materialKey(f.c.id),port:'specular_roughness'}};const c=await f.send('compositionEdit',{action:{kind:'connect',edge,replace:true}});assert.equal(c.ok,true,JSON.stringify(c));
 const before=f.store.exportProjectState();reject=true;assert.equal((await f.send('assign',{id:f.c.id,selection:['body']})).ok,false);assert.deepEqual(f.store.exportProjectState(),before);assert.ok(hasAssignedComposition(receiptProject));reject=false;
 const a=await f.send('assign',{id:f.c.id,selection:['body']});assert.equal(a.ok,true,JSON.stringify(a));const after=f.store.exportProjectState();assert.ok(hasAssignedComposition(after));assert.equal(after.assignments[0].materialId,f.c.id);
 assert.equal((await f.send('undoOptical')).ok,true);assert.deepEqual(f.store.exportProjectState(),before);assert.equal((await f.send('redoOptical')).ok,true);assert.deepEqual(f.store.exportProjectState(),after);
 const mixed=compositionAssignmentCandidate(after,['body2'],f.c.id);mixed.assignments.push({objectId:'ordinary',materialId:f.b.id});f.store.restoreHistoryState(mixed);
 const appearance={assignments:Object.fromEntries(mixed.assignments.map(a=>[a.objectId,a.materialId]))};const transport=nativeTextureTransport(nativeSceneMaterialInput(f.store.sourceDrafts(),appearance));assert.ok(transport.compositionProject);assert.equal(transport.compositionPreview,undefined);assert.equal(transport.workspaceTextures,undefined);assert.equal(transport.compositionProject.assignments.length,3);assert.equal(transport.compositionProject.graphPresentation,undefined);assert.deepEqual(transport.compositionProject.textureDrafts.bindings,mixed.textureDrafts.bindings);
 assert.ok(nativeTextureTransport(nativeSceneMaterialInput(f.store.sourceDrafts(),{assignments:{ordinary:f.b.id}})).workspaceTextures);
 }finally{await f.host.dispose();}
});


test('One exact Generator output fans out to direct binding and typed operator; routes project without changing storage',()=>{
 const {store,a,sources,drafts}=fixture(),gen='generator/'+instanceId,raw=rawPort('color','F.color3');let p=store.exportProjectState();
 const added=buildCompositionCandidate(p,{kind:'insert',operation:{operator:'material.combine@1',channels:['baseColor']},position:[10,10]},{allocateId:()=> 'combine'});p=added.project;
 const target=compositionKey(added.nodeId),intent={kind:'connect',edge:{from:{node:gen,port:raw},to:{node:target,port:'baseColor'},conversion:{policy:'fieldSample@1'}},replace:true};p=buildCompositionCandidate(p,intent).project;
 const graph=projectMaterialGraph({materials:store.list(),textureDrafts:drafts,generatorSources:sources,assignments:p.assignments,composition:p.materialComposition});
 const direct=graph.edges.find(e=>e.from===gen&&e.output==='color');assert.ok(direct);
 const r={target,port:'baseColor',source:gen,sourcePort:raw,x:50,y:60},before=JSON.stringify([p,graph,r]);
 const opts={assets:drafts.assets,positions:ensureGraphPositions(graph.nodes,new Map()),presentation:{routes:[r]}};
 const v=graphView(graph,graph,{...opts,interfaces:new Map([[instanceId,[color,rough]]])}),idx=graphIndex(v),node=v.nodes.find(n=>n.key===gen),m=v.nodes.find(n=>n.key==='material/'+a.id),op=v.nodes.find(n=>n.key===target);
 assert.equal(idx.nodes.get(gen).outs.filter(o=>o.id==='color'||o.id===raw).length,1);
 assert.equal(idx.edges.get(JSON.stringify([target,'baseColor'])).source.port,'color');assert.equal(idx.edges.get(JSON.stringify([direct.to,direct.input])).source.port,'color');
 assert.deepEqual(graphConnectionIntent(node,'color',m,'base_color','F.color3','V.color3'),{kind:'binding',output:'color',channels:['rgb']});assert.deepEqual(graphConnectionIntent(node,'color',op,'baseColor','F.color3','V.color3'),{kind:'composition',output:raw,conversion:{policy:'fieldSample@1'}});
 assert.equal(graphConnectionIntent(node,'color',op,'baseColor','unavailable','V.color3'),null);
 assert.equal(v.graphRoutes[0].sourcePort,'color');assert.equal(r.sourcePort,raw);
 const stale=graphView(graph,graph,{...opts,interfaces:new Map()}),si=graphIndex(stale);assert.equal(si.edges.get(JSON.stringify([target,'baseColor'])).source.port,raw);assert.equal(stale.graphRoutes[0].sourcePort,raw);assert.equal(materialCanvasAdapter.targets(stale,{node:gen,port:raw}).size,0);assert.equal(JSON.stringify([p,graph,r]),before);
});

test('E01 authored Stripe interface routes into Blend and survives assignment, JSON roundtrip and detach',async()=>{
 const {readFileSync}=await import('node:fs');const recipe=JSON.parse(readFileSync(new URL('../engine/rw_texture_engine/resources/artist_examples/E01.json',import.meta.url),'utf8'));
 const {store,c,users}=fixture();let p=store.exportProjectState();const revision='f'.repeat(64),recipeId='graph_'+'e'.repeat(32),row={id:'custom_'+revision,recipeId,revisionKey:revision,presentation:recipe.presentation};
 const instance=generatorInstanceFromRecipe(row,{overrides:{},seed:0,tile:recipe.tile.defaultSizeMm},64,64);
 const added=buildGraphCandidate(p.generatorSources,p.textureDrafts,users,{kind:'addGenerator',instance},{allocateId:()=>uniqueId});p={...p,generatorSources:added.sources,textureDrafts:added.drafts};
 const ins=buildCompositionCandidate(p,{kind:'insert',operation:createOperation('material.blend@1'),position:[0,0]},{allocateId:()=> 'stripe_blend'});p=ins.project;const b=compositionKey(ins.nodeId),g='generator/'+uniqueId;
 const connect=(from,port,to,input,conversion)=>{p=buildCompositionCandidate(p,{kind:'connect',edge:{from:{node:from,port},to:{node:to,port:input},...(conversion?{conversion}:{})},replace:true}).project;};
 connect('material/builtin:default-neutral','bundle',b,'base');connect('material/builtin:steel-satin','bundle',b,'top');connect(b,'material','material/'+c.id,'bundle');
 p=buildCompositionCandidate(p,{kind:'setLocal',node:ins.nodeId,port:'mask',value:.25}).project;
 const view=()=>{const graph=projectMaterialGraph({materials:store.list(),textureDrafts:p.textureDrafts,generatorSources:p.generatorSources,assignments:p.assignments,composition:p.materialComposition});return graphView(graph,graph,{assets:p.textureDrafts.assets,interfaces:new Map([[uniqueId,recipe.outputs]]),positions:ensureGraphPositions(graph.nodes,new Map())});};
 let v=view();const source=v.nodes.find(n=>n.key===g),target=v.nodes.find(n=>n.key===b),port=recipe.outputs[0].id;
 assert.equal(graphIndex(v).nodes.get(g).outs.filter(o=>o.id===port).length,1);const intent=graphConnectionIntent(source,port,target,'mask','F.mask','V.mask');assert.deepEqual(intent,{kind:'composition',output:rawPort(port,'F.mask'),conversion:{policy:'fieldSample@1'}});
 connect(g,intent.output,b,'mask',intent.conversion);p=compositionAssignmentCandidate(p,['box'],c.id);p=JSON.parse(JSON.stringify(p));assert.doesNotThrow(()=>normalizeComposition(p.materialComposition,p));
 v=view();assert.equal(graphIndex(v).edges.get(JSON.stringify([b,'mask'])).source.port,port);assert.equal(p.generatorSources.instances.find(i=>i.id===uniqueId).definition.revision,revision);
 p=buildCompositionCandidate(p,{kind:'disconnect',edge:{from:{node:g,port:intent.output},to:{node:b,port:'mask'}}}).project;assert.equal(p.materialComposition.nodes.find(n=>n.id===ins.nodeId).locals.mask.value,.25);assert.ok(p.generatorSources.instances.some(i=>i.id===uniqueId));assert.ok(p.assignments.some(a=>a.materialId===c.id));
});

// History must use the existing native composition candidate admission, not
// restore a once-valid snapshot after a source/compiled dependency has failed.
test('composition history rejects failed or stale native receipt without consuming Undo/Redo',async()=>{
 let mode='ok',checks=0,proof=null,release;
 const f=await hostFixture(async(n,args)=>{if(n==='rw_material_composition_pcs_transaction')return fakePcsReceipt(args,completeMock(args));if(n==='rw_material_composition_validate'){checks++;proof=structuredClone(args.project);if(mode==='reject')throw Error('QA source unavailable');if(mode==='wrong')return {accepted:true};if(mode==='wait')await new Promise(r=>{release=r;});return {schema:'rw.materialComposition.candidate/2',accepted:true};}if(n==='rw_uss_prepare_candidate')return accepted;});
 try{
  const inserted=await f.send('compositionEdit',{action:{kind:'insert',operation:createOperation('value.float@1'),position:[10,20]}});assert.equal(inserted.ok,true);
  const edge={from:{node:compositionKey(inserted.nodeId),port:'value'},to:{node:materialKey(f.c.id),port:'specular_roughness'}};
  assert.equal((await f.send('compositionEdit',{action:{kind:'connect',edge,replace:true}})).ok,true);
  const before=f.store.exportProjectState();assert.equal((await f.send('assign',{id:f.c.id,selection:['body']})).ok,true);const after=f.store.exportProjectState();
  mode='reject';assert.equal((await f.send('undoOptical')).ok,false);assert.deepEqual(f.store.exportProjectState(),after);assert.deepEqual(proof,before);
  mode='ok';assert.equal((await f.send('undoOptical')).ok,true);assert.deepEqual(f.store.exportProjectState(),before);
  mode='wrong';assert.equal((await f.send('redoOptical')).ok,false);assert.deepEqual(f.store.exportProjectState(),before);assert.deepEqual(proof,after);
  mode='ok';assert.equal((await f.send('redoOptical')).ok,true);assert.deepEqual(f.store.exportProjectState(),after);
  // Presentation changes do not require compilation, even with an assigned graph.
  const n=checks;const key=materialKey(f.c.id);assert.equal((await f.send('graphPresentation',{action:{kind:'portMode',key,input:'split',output:'split'}})).ok,true);
  const split=f.store.exportProjectState();mode='reject';assert.equal((await f.send('undoOptical')).ok,true);assert.deepEqual(f.store.exportProjectState(),after);assert.equal((await f.send('redoOptical')).ok,true);assert.deepEqual(f.store.exportProjectState(),split);assert.equal(checks,n);
  mode='ok';assert.equal((await f.send('undoOptical')).ok,true);
  mode='wait';const pending=f.send('undoOptical');assert.equal(typeof release,'function');f.changeScene();release();assert.equal((await pending).ok,false);assert.deepEqual(f.store.exportProjectState(),after);
 }finally{await f.host.dispose();}
});

test('Generator usages include downstream Blend chains, but Make Unique remains direct-binding-only',async()=>{
 const {graphConsumers,graphMaterialConsumers,directGeneratorMaterialConsumers}=await import('../ui/material_editor/services/scene_material_graph.js');
 const graph={edges:[{from:'generator/g',to:'operator/blend',composition:true},{from:'operator/blend',to:'operator/nested',composition:true},{from:'operator/nested',to:'material/user:result',composition:true},{from:'generator/g',to:'material/user:direct'},{from:'generator/g',to:'material/user:override',composition:true},{from:'material/user:direct',to:'operator/nested',composition:true},{from:'generator/g',to:'material/user:direct'}]};
 const before=structuredClone(graph);assert.deepEqual(new Set(graphConsumers(graph,'generator/g')),new Set(['operator/blend','operator/nested','material/user:result','material/user:direct','material/user:override']));assert.deepEqual(new Set(graphMaterialConsumers(graph,'generator/g')),new Set(['material/user:result','material/user:direct','material/user:override']));assert.deepEqual(directGeneratorMaterialConsumers(graph,'generator/g'),['material/user:direct']);assert.deepEqual(graph,before);
});

import {materialWireOffers,materialGraphLinkIntent} from '../ui/material_editor/services/material_graph_view.js';
test('D22 Material catalogue is workflow-ordered and exposes current capabilities only',()=>{
 assert.deepEqual(MATERIAL_NODE_CATEGORIES.slice(0,4),['Values','Materials','Sources','Material Composition']);
 assert.equal(MATERIAL_NODE_CATEGORIES.length,16);assert.equal(MATERIAL_NODE_REGISTRY.length,127);
 assert.equal(materialNode('action.material@1').name,'RW_PBR Surface');assert.match(materialNode('action.material@1').description,/six-slot.*not yet enabled/);
 assert.deepEqual(MATERIAL_NODE_REGISTRY.filter(r=>r.category==='Values'&&r.availability==='active').slice(0,3).map(r=>r.name),['Number','Color','Mask']);
 assert.equal(findMaterialNodes().filter(r=>r.action==='compositionInsert').length,44);
 assert.ok(MATERIAL_NODE_REGISTRY.every((r,i)=>!i||MATERIAL_NODE_CATEGORIES.indexOf(r.category)>=MATERIAL_NODE_CATEGORIES.indexOf(MATERIAL_NODE_REGISTRY[i-1].category)));
});
test('D22 wire-origin offers are typed both ways, variant-aware and exclude cycles/unsupported nodes',()=>{
 const n=(id,op)=>({key:'operator/'+id,id,type:'operator',editable:true,operation:createOperation(op)});
 const a=n('value','value.float@1'),b=n('blend','material.blend@1'),c=n('mask','mask.invert@1'),e=n('sample','mapping.sample@1');
 const d={nodes:[a,b,c,e],edges:[{from:c.key,output:'mask',to:b.key,input:'mask'}],positions:new Map()};
 const offers=materialWireOffers(d,{node:b.key,port:'mask',direction:'in'});assert.ok(offers.some(o=>o.row.id==='value.mask@1'&&o.port.type==='V.mask'&&!o.conversion));
 assert.ok(offers.some(o=>o.row.id==='value.parameter@1'&&o.operation.default.type==='V.mask'));
 assert.ok(offers.some(o=>o.row.id==='mapping.sample@1'&&o.operation.fieldType==='F.mask'));
 assert.ok(offers.every(o=>o.row.availability==='active'&&o.row.action==='compositionInsert'&&o.direction==='in'));
 assert.ok(!offers.some(o=>o.port.type==='B.material'||o.port.type==='V.normalTS'));
 const forward=materialWireOffers(d,{node:a.key,port:'value'},'mask');assert.ok(forward.some(o=>o.row.id==='mask.invert@1'&&o.conversion));
 assert.deepEqual(materialWireOffers(d,{node:'missing',port:'value'}),[]);
 assert.ok(materialCanvasAdapter.sources(d,{node:b.key,port:'mask'}).has(JSON.stringify([c.key,'mask'])));
 assert.equal(materialGraphLinkIntent(d,{node:b.key,port:'material'},c.key,'a'),null);
 const x=n('x','mask.invert@1'),y=n('y','mask.invert@1'),cyclic={nodes:[x,y],edges:[{from:x.key,output:'mask',to:y.key,input:'a'}],positions:new Map()};
 assert.ok(!materialCanvasAdapter.targets(cyclic,{node:y.key,port:'mask'}).has(JSON.stringify([x.key,'a'])));
 assert.ok(!materialCanvasAdapter.sources(cyclic,{node:x.key,port:'a'}).has(JSON.stringify([y.key,'mask'])));
});
test('D22 connected insert admits one final project and placement, invalid source retains prior history',async()=>{
 let reject=false,checks=0,proof;const f=await hostFixture(async(n,a)=>{if(n==='rw_material_composition_pcs_transaction'){checks++;if(reject)throw Error('QA rejected graph');const d=completeMock(a);proof={...structuredClone(a.project),materialComposition:d};return fakePcsReceipt(a,d);}if(n==='rw_material_composition_validate')return {schema:'rw.materialComposition.candidate/2',accepted:true};if(n==='rw_uss_prepare_candidate')return accepted;});
 try{const before=f.store.exportProjectState();const action={kind:'insertConnected',operation:createOperation('value.float@1'),position:[8,9],direction:'in',origin:{node:materialKey(f.c.id),port:'specular_roughness'},port:'value',conversion:null};
 const r=await f.send('compositionEdit',{action});assert.equal(r.ok,true,JSON.stringify(r));assert.equal(checks,1);const after=f.store.exportProjectState();assert.equal(after.materialComposition.edges.length,1);assert.deepEqual(proof.materialComposition,after.materialComposition);assert.equal(after.materialComposition.edges[0].from.node,compositionKey(r.nodeId));assert.deepEqual(after.graphPresentation.positions.find(p=>p.key===compositionKey(r.nodeId)).position,[8,9]);
 reject=true;assert.equal((await f.send('compositionEdit',{action})).ok,false);assert.deepEqual(f.store.exportProjectState(),after);reject=false;
 const invalid={...action,operation:createOperation('value.normal@1')};assert.throws(()=>buildCompositionCandidate(after,invalid),/TYPE/);assert.deepEqual(f.store.exportProjectState(),after);
 assert.equal((await f.send('undoOptical')).ok,true);assert.deepEqual(f.store.exportProjectState(),before);assert.equal((await f.send('redoOptical')).ok,true);assert.deepEqual(f.store.exportProjectState(),after);
 const next=buildCompositionCandidate(after,{kind:'insertConnected',operation:createOperation('material.combine@1'),position:[10,20],direction:'out',origin:{node:compositionKey(r.nodeId),port:'value'},port:'roughness',conversion:null});assert.equal(next.project.materialComposition.edges.length,2);assert.equal(next.project.materialComposition.edges[1].to.node,compositionKey(next.nodeId));assert.deepEqual(f.store.exportProjectState(),after);
 }finally{await f.host.dispose();}
});

import {materialPcsTransaction,materialPcsSlot,isMaterialPcs,materialLocalDefaults,materialControlMetadata} from '../ui/material_composition.js';
import {createHash} from 'node:crypto';
const pcsHash=s=>createHash('sha256').update(s).digest('hex');
// Transport mock only: native semantics are covered by the separate Rust test.
const completeMock=args=>{assert.equal(args.action.kind,'complete');const d=JSON.parse(args.documentJson);assert.ok(isMaterialPcs(d));for(const n of d.nodes)for(const [port,meta] of Object.entries(materialControlMetadata(n.operation))){if(meta.type==='V.normalTS'||materialPcsSlot(d,n.id,port)||d.edges.some(e=>e.to.node===compositionKey(n.id)&&e.to.port===port))continue;d.controls.slots.push({target:{nodeId:n.id,portId:port},control:{local:{kind:'literal',value:n.locals?.[port]?.value??n.operation[port]??meta.default}}});}return d;};
const fakePcsReceipt=(args,document)=>{const raw=JSON.stringify(document);return {schema:'rw.materialComposition.pcsReceipt/1',beforeSha256:args.expectedSha256,afterSha256:pcsHash(raw),documentJson:raw,retainedReferences:[]};};
test('D22 ordinary first insertion commits exact PCS native receipt, undo and stale rejection',async()=>{
 let deny=false,corrupt=false,stale=false,checks=0;let f;
 f=await hostFixture(async(n,a)=>{if(n==='rw_material_composition_pcs_transaction'){
  checks++;assert.equal(a.expectedSha256,pcsHash(a.documentJson));assert.deepEqual(JSON.parse(a.documentJson),a.project.materialComposition);
  if(deny)throw Error('native rejection');const d=JSON.parse(a.documentJson);
  if(a.action.kind==='complete'){assert.ok(isMaterialPcs(d));assert.ok(d.controls);for(const node of d.nodes)if(node.operation.operator==='material.blend@1'&&!materialPcsSlot(d,node.id,'mask'))d.controls.slots.push({target:{nodeId:node.id,portId:'mask'},control:{local:{kind:'literal',value:node.locals.mask.value}}});}
  else if(a.action.command.kind==='setLocal'){const c=a.action.command;const slot=materialPcsSlot(d,c.nodeId,c.portId);slot.control.local=c.local;d.nodes.find(n=>n.id===c.nodeId).locals[c.portId].value=c.local.value;}
  else throw Error('unexpected command');
  if(stale)f.changeScene();const r=fakePcsReceipt(a,d);if(corrupt)r.afterSha256='0'.repeat(64);return r;
 }if(n==='rw_material_composition_validate')return {schema:'rw.materialComposition.candidate/2',accepted:true};});
 try{const before=f.store.exportProjectState();const inserted=await f.send('compositionEdit',{action:{kind:'insert',operation:createOperation('material.blend@1'),position:[8,9]}});assert.equal(inserted.ok,true,JSON.stringify(inserted));const first=f.store.exportProjectState();assert.ok(isMaterialPcs(first.materialComposition));assert.equal(checks,1);const action={kind:'setLocal',node:inserted.nodeId,port:'mask',value:0.25};assert.equal((await f.send('compositionEdit',{action})).ok,true);const second=f.store.exportProjectState();assert.equal(materialPcsSlot(second.materialComposition,inserted.nodeId,'mask').control.local.value,0.25);const saved=exportProjectAppearance(f.store,createPreviewLightingStore(),[{id:'body'}]);const reopened=createPreviewMaterialStore();reopened.loadProjectState(normalizeProjectAppearance(JSON.parse(JSON.stringify(saved)),['body']));assert.deepEqual(reopened.materialComposition(),second.materialComposition);
 for(const mode of ['deny','corrupt']){deny=mode==='deny';corrupt=mode==='corrupt';stale=mode==='stale';assert.equal((await f.send('compositionEdit',{action:{...action,value:0.75}})).ok,false);assert.deepEqual(f.store.exportProjectState(),second);}
 deny=corrupt=stale=false;assert.equal((await f.send('undoOptical')).ok,true);assert.deepEqual(f.store.exportProjectState(),first);assert.equal((await f.send('undoOptical')).ok,true);assert.deepEqual(f.store.exportProjectState(),before);assert.equal((await f.send('redoOptical')).ok,true);assert.deepEqual(f.store.exportProjectState(),first);assert.equal((await f.send('redoOptical')).ok,true);assert.deepEqual(f.store.exportProjectState(),second);
 stale=true;assert.equal((await f.send('compositionEdit',{action:{...action,value:0.75}})).ok,false);assert.deepEqual(f.store.exportProjectState(),second);
 }finally{await f.host.dispose();}
});
test('D22 PCS structural candidate preserves active sources, refuses loss and keeps retained locals',()=>{
 const p={userMaterials:[],assignments:[],materialComposition:{schema:'rw.scene.materialComposition/4',nodes:[{id:'blend',operation:createOperation('material.blend@1'),locals:materialLocalDefaults(createOperation('material.blend@1'))},{id:'mask',operation:{operator:'value.mask@1',value:0.8}}],edges:[],controls:{parameters:[{id:'mix',type:'U.float',quantity:'coverage',unit:'ratio',visibility:'internal',default:0.25}],nodes:[],slots:[{target:{nodeId:'blend',portId:'mask'},control:{local:{kind:'literal',value:0.5},source:{kind:'param',paramId:'mix'}}}]}}};
 const before=structuredClone(p);const edge={from:{node:'operator/mask',port:'value'},to:{node:'operator/blend',port:'mask'}};
 assert.deepEqual(normalizeComposition(p.materialComposition,p),p.materialComposition);assert.throws(()=>buildCompositionCandidate(p,{kind:'connect',edge,replace:true}),/DISCONNECT_FIRST/);assert.throws(()=>buildCompositionCandidate(p,{kind:'delete',node:'blend'}),/DISCONNECT_FIRST/);assert.throws(()=>buildCompositionCandidate(p,{kind:'setLocal',node:'blend',port:'mask',value:0.1}),/NATIVE_EDIT_REQUIRED/);assert.deepEqual(p,before);
 delete p.materialComposition.controls.slots[0].control.source;const next=buildCompositionCandidate(p,{kind:'connect',edge,replace:true}).project;assert.equal(next.materialComposition.controls.slots.length,0);assert.equal(next.materialComposition.nodes[0].locals.mask.value,0.5);assert.deepEqual(next.materialComposition.controls.parameters,p.materialComposition.controls.parameters);
 // No implicit default may replace a PCS literal when an explicit mirror is absent.
 delete p.materialComposition.nodes[0].locals;p.materialComposition.controls.slots[0].control.local.value=0.37;
 const noMirror=buildCompositionCandidate(p,{kind:'connect',edge,replace:true}).project;
 assert.equal(noMirror.materialComposition.nodes[0].locals.mask.value,0.37);
});

test('Single Material authoring format: /4 required at scene ingress and first creation',()=>{const p={userMaterials:[],assignments:[]};const d=emptyComposition();assert.equal(d.schema,'rw.scene.materialComposition/4');assert.deepEqual(normalizeComposition(d,p),d);for(const schema of ['rw.scene.materialComposition/3','rw.material.resolvedGraph/1'])assert.throws(()=>normalizeComposition({...d,schema},p),/SCHEMA/);const missing=structuredClone(d);delete missing.controls;assert.throws(()=>normalizeComposition(missing,p),/SCHEMA/);const a=buildCompositionCandidate(p,{kind:'insert',operation:createOperation('material.blend@1'),position:[0,0]},{allocateId:()=> 'blend'});assert.equal(a.project.materialComposition.schema,d.schema);assert.deepEqual(a.project.materialComposition.controls,d.controls);});

test('Native PCS value target survives structure; old operation-field edit cannot bypass it',()=>{const p={userMaterials:[],assignments:[],materialComposition:emptyComposition()};const d=p.materialComposition;d.nodes.push({id:'number',operation:{operator:'value.float@1',value:0.125}});d.controls.slots.push({target:{nodeId:'number',portId:'value'},control:{local:{kind:'literal',value:0.125}}});assert.deepEqual(normalizeComposition(d,p),d);assert.throws(()=>buildCompositionCandidate(p,{kind:'setOperation',node:'number',operation:{operator:'value.float@1',value:0.75}}),/PCS_NATIVE_EDIT_REQUIRED/);assert.throws(()=>buildCompositionCandidate(p,{kind:'setLocal',node:'number',port:'value',value:0.75}),/PCS_NATIVE_EDIT_REQUIRED/);const next=buildCompositionCandidate(p,{kind:'insert',operation:createOperation('material.blend@1'),position:[0,0]},{allocateId:()=> 'blend'}).project;assert.deepEqual(materialPcsSlot(next.materialComposition,'number','value'),d.controls.slots[0]);assert.deepEqual(Object.keys(materialLocalDefaults(d.nodes[0].operation)),[]);});

test('Material PCS Uniform and Mapping ports use one typed bidirectional offer and authored source',async()=>{
 const p={userMaterials:[],assignments:[],materialComposition:emptyComposition()};
 const d=p.materialComposition;const operation=createOperation('mapping.metric@1');d.nodes.push({id:'map',operation});
 for(const [port,meta] of Object.entries(materialControlMetadata(operation)))d.controls.slots.push({target:{nodeId:'map',portId:port},control:{local:{kind:'literal',value:operation[port]??meta.default}}});
 const view=x=>projectMaterialGraph({materials:[],composition:x.materialComposition});
 const target={node:'operator/map',port:'rotationDeg',direction:'in'},offers=materialWireOffers(view(p),target);
 assert.ok(offers.some(o=>o.row.id==='control.angle@1'&&o.kind==='pcs'));assert.ok(offers.some(o=>o.row.id==='control.add.angle@1'));assert.ok(!offers.some(o=>o.row.id==='value.float@1'||o.row.id==='control.length@1'));
 const action={kind:'insertPcsConnected',operation:{operator:'control.add.angle@1'},position:[12,34],direction:'in',origin:{node:target.node,port:target.port},port:'out'};
 const before=structuredClone(p),next=buildCompositionCandidate(p,action,{allocateId:()=> 'angleMath'});assert.deepEqual(p,before);assert.equal(next.project.materialComposition.edges.length,0);
 assert.deepEqual(next.placements,[{key:'operator/angleMath',position:[12,34]}]);assert.deepEqual(materialPcsSlot(next.project.materialComposition,'map','rotationDeg').control.source,{kind:'edge',nodeId:'angleMath',portId:'out'});
 assert.deepEqual(normalizeComposition(next.project.materialComposition,next.project),next.project.materialComposition);
 const graph=view(next.project);assert.equal(graph.nodes.find(n=>n.id==='angleMath').type,'control');assert.ok(graph.edges.some(e=>e.pcs&&e.from==='operator/angleMath'&&e.to==='operator/map'&&e.input==='rotationDeg'));
 const {graphPresentationDomain}=await import('../ui/material_graph_presentation.js');const domain=graphPresentationDomain(next.project);assert.ok(domain.keys.has('operator/angleMath'));assert.deepEqual(domain.routes.get(JSON.stringify(['operator/map','rotationDeg'])),['operator/angleMath','out']);
 assert.ok(materialWireOffers(graph,{node:'operator/angleMath',port:'out',direction:'out'}).some(o=>o.row.id==='control.sub.angle@1'));assert.throws(()=>buildCompositionCandidate(p,{...action,operation:{operator:'control.length@1'}},{allocateId:()=> 'wrong'}),/PCS_QUANTITY_MISMATCH/);
});

test('Material component picker offers exact quantity atoms, including Uniform math',async()=>{
 const {materialComponentOffers}=await import('../ui/material_composition.js');const d=emptyComposition();d.controls.parameters.push({id:'dimensions',type:'U.vec2',quantity:'length'},{id:'scalar',type:'U.float',quantity:'scalar'});
 d.controls.nodes.push({id:'scale',op:'control.mul.lengthScalar@1'},{id:'angle',op:'control.angle@1'});
 const meta=materialControlMetadata(createOperation('mapping.metric@1')).repeatMm;
 assert.deepEqual(materialComponentOffers(d,meta,'x','map').map(o=>o.source),[{kind:'param',paramId:'dimensions',component:'x'},{kind:'param',paramId:'dimensions',component:'y'},{kind:'edge',nodeId:'scale',portId:'out'}]);
 assert.deepEqual(materialComponentOffers(d,meta,'z','map'),[]);
});

test('Host Material Uniform wire-origin insert is a single admitted commit; rejection and Undo preserve previous graph',async()=>{
 let deny=false,calls=0;const f=await hostFixture(async(n,a)=>{if(n==='rw_material_composition_pcs_transaction'){calls++;if(deny)throw Error('QA native refused');return fakePcsReceipt(a,completeMock(a));}if(n==='rw_material_composition_validate')return {schema:'rw.materialComposition.candidate/2',accepted:true};});
 try{const inserted=await f.send('compositionEdit',{action:{kind:'insert',operation:createOperation('mapping.metric@1'),position:[8,9]}});assert.equal(inserted.ok,true,JSON.stringify(inserted));const before=f.store.exportProjectState();const action={kind:'insertPcsConnected',operation:{operator:'control.angle@1'},position:[28,39],direction:'in',origin:{node:'operator/'+inserted.nodeId,port:'rotationDeg'},port:'out'};
 deny=true;assert.equal((await f.send('compositionEdit',{action})).ok,false);assert.deepEqual(f.store.exportProjectState(),before);deny=false;const result=await f.send('compositionEdit',{action});assert.equal(result.ok,true,JSON.stringify(result));assert.equal(calls,3);const after=f.store.exportProjectState();assert.equal(after.materialComposition.edges.length,before.materialComposition.edges.length);assert.equal(after.materialComposition.controls.nodes.length,before.materialComposition.controls.nodes.length+1);assert.deepEqual(materialPcsSlot(after.materialComposition,inserted.nodeId,'rotationDeg').control.source,{kind:'edge',nodeId:result.nodeId,portId:'out'});assert.deepEqual(after.graphPresentation.positions.find(p=>p.key==='operator/'+result.nodeId).position,[28,39]);assert.equal((await f.send('undoOptical')).ok,true);assert.deepEqual(f.store.exportProjectState(),before);assert.equal((await f.send('redoOptical')).ok,true);assert.deepEqual(f.store.exportProjectState(),after);
 }finally{await f.host.dispose();}
});

test('Material Generator public PCS port, atomic local mirror receipt, and ordinary render route',async()=>{
 const {materialPcsTransaction,materialUsesGeneratorControls}=await import('../ui/material_composition.js');
 const {graphView}=await import('../ui/material_editor/services/material_graph_view.js');
 const {nativeBaseColorInput,nativeSceneMaterialInput}=await import('../ui/renderer/native_base_color_input.js');
 const {store,a,sources}=fixture();const p=store.exportProjectState();const i=p.generatorSources.instances[0];i.definition={kind:'project',id:'graph_'+'a'.repeat(32),revision:'a'.repeat(64)};i.overrides={mainRadius:15};p.materialComposition=emptyComposition();
 const view=projectMaterialGraph({materials:store.list(),generatorSources:p.generatorSources,composition:p.materialComposition});
 const descriptor={id:'mainRadius',type:'U.float',quantity:'length',unit:'mm',default:20,min:0};
 const graph=graphView(view,view,{assets:[],interfaces:new Map(),positions:new Map(),interfaceParameters:new Map([[i.id,[descriptor]]])});
 const target={node:'generator/'+i.id,port:'parameter:mainRadius',direction:'in'};
 const offers=materialWireOffers(graph,target);assert.ok(offers.some(o=>o.row.id==='control.length@1'));assert.ok(!offers.some(o=>o.row.id==='value.float@1'||o.row.id==='control.angle@1'));
 const linked=buildCompositionCandidate(p,{kind:'insertPcsConnected',operation:{operator:'control.length@1'},position:[12,34],direction:'in',origin:{node:target.node,port:target.port},port:'out'},{allocateId:()=> 'lengthNode'}).project;
 assert.equal(linked.materialComposition.edges.length,0);assert.deepEqual(materialPcsSlot(linked.materialComposition,i.id,target.port).control,{local:{kind:'literal',value:15},source:{kind:'edge',nodeId:'lengthNode',portId:'out'}});
 assert.ok(materialUsesGeneratorControls(linked.materialComposition,linked.generatorSources,a.id));
 const direct={...linked.textureDrafts,generatorSources:linked.generatorSources,materialComposition:linked.materialComposition,compositionProject:linked};const appearance={assignments:{body:a.id}};
 assert.equal(nativeBaseColorInput(direct,appearance).compositionPreview.materialId,a.id);assert.ok(nativeSceneMaterialInput(direct,appearance).compositionScene);
 const command={kind:'setLocal',nodeId:i.id,portId:target.port,local:{kind:'literal',value:17}},before=structuredClone(linked);
 const mock=async(_name,args)=>{const doc=JSON.parse(args.documentJson);materialPcsSlot(doc,i.id,target.port).control.local=command.local;const s=structuredClone(linked.generatorSources);s.instances[0].overrides.mainRadius=17;const r=fakePcsReceipt(args,doc);const raw=JSON.stringify(s);return {...r,generatorSourcesJson:raw,generatorSourcesSha256:pcsHash(raw)};};
 await assert.rejects(materialPcsTransaction(async(n,args)=>{const r=await mock(n,args);delete r.generatorSourcesJson;delete r.generatorSourcesSha256;return r;},linked,{kind:'edit',command}),/PCS_EDIT_RECEIPT/);assert.deepEqual(linked,before);
 await assert.rejects(materialPcsTransaction(async(n,args)=>{const r=await mock(n,args);const s=JSON.parse(r.generatorSourcesJson);s.instances[0].seed++;r.generatorSourcesJson=JSON.stringify(s);r.generatorSourcesSha256=pcsHash(r.generatorSourcesJson);return r;},linked,{kind:'edit',command}),/PCS_EDIT_RECEIPT/);assert.deepEqual(linked,before);
 linked.materialComposition=await materialPcsTransaction(mock,linked,{kind:'edit',command});assert.equal(linked.generatorSources.instances[0].overrides.mainRadius,17);assert.equal(materialPcsSlot(linked.materialComposition,i.id,target.port).control.source.nodeId,'lengthNode');
 assert.throws(()=>buildGraphCandidate(linked.generatorSources,linked.textureDrafts,new Set(linked.userMaterials.map(m=>m.id)),{kind:'duplicateGenerator',instanceId:i.id},{composition:linked.materialComposition}),/COPY_PENDING/);
});

test('Native CopySelection Host uses one receipt and one history commit with cloned layout',async()=>{
 let deny=false,calls=0;
 const f=await hostFixture(async(n,a)=>{if(n==='rw_material_composition_pcs_transaction'){
  if(a.action.kind==='complete')return fakePcsReceipt(a,completeMock(a));
  calls++;assert.equal(a.action.command.kind,'copySelection');if(deny)throw Error('QA native refused');
  const d=JSON.parse(a.documentJson);for(const [old,id] of Object.entries(a.action.command.nodeIds)){const n=d.controls.nodes.find(n=>n.id===old);d.controls.nodes.push({...structuredClone(n),id});}return fakePcsReceipt(a,d);
 }if(n==='rw_material_composition_validate')return {schema:'rw.materialComposition.candidate/2',accepted:true};if(n==='rw_uss_prepare_candidate')return accepted;});
 try{
  const r=await f.send('compositionEdit',{action:{kind:'insertControl',op:'control.length@1',position:[10,20]}});assert.equal(r.ok,true,JSON.stringify(r));
  const before=f.store.exportProjectState(),action={kind:'copySelection',selection:[{key:'operator/'+r.nodeId,position:[50,60]}]};
  deny=true;assert.equal((await f.send('compositionEdit',{action})).ok,false);assert.deepEqual(f.store.exportProjectState(),before);deny=false;
  const copy=await f.send('compositionEdit',{action});assert.equal(copy.ok,true,JSON.stringify(copy));assert.equal(calls,2);const after=f.store.exportProjectState();assert.equal(after.materialComposition.controls.nodes.length,2);
  assert.deepEqual(after.materialComposition.controls.nodes[1].inputs,after.materialComposition.controls.nodes[0].inputs);assert.deepEqual(after.graphPresentation.positions.find(p=>p.key===copy.nodeKeys[0]).position,[50,60]);
  assert.equal((await f.send('undoOptical')).ok,true);assert.deepEqual(f.store.exportProjectState(),before);assert.equal((await f.send('redoOptical')).ok,true);assert.deepEqual(f.store.exportProjectState(),after);
 }finally{await f.host.dispose();}
});

test('Generator copy receipt fences exact instance clone, local controls and direct Make Unique',async()=>{
 const {materialCopyIntent,materialPcsTransaction}=await import('../ui/material_composition.js');const {store,a,c}=fixture(),p=store.exportProjectState(),i=p.generatorSources.instances[0];
 i.definition={kind:'project',id:'graph_'+'a'.repeat(32),revision:'a'.repeat(64)};i.overrides={mainRadius:15};p.materialComposition=emptyComposition();p.materialComposition.controls.slots.push({target:{nodeId:i.id,portId:'parameter:mainRadius'},control:{local:{kind:'literal',value:15}}});p.generatorSources.connections.push({instanceId:i.id,materialId:c.id,...colorLink});
 const action={kind:'copySelection',selection:[{key:'generator/'+i.id,position:[5,9]}],uniqueMaterialId:c.id},proof=materialCopyIntent(p,action,{allocateId:()=>uniqueId}),request={kind:'edit',command:proof.command};
 const mock=async(_name,args)=>{const d=JSON.parse(args.documentJson);d.controls.slots.push({...structuredClone(d.controls.slots[0]),target:{nodeId:uniqueId,portId:'parameter:mainRadius'}});const s=structuredClone(p.generatorSources);s.instances.push({...structuredClone(i),id:uniqueId,name:i.name+' copy'});s.connections=s.connections.map(cn=>cn.materialId===c.id?{...cn,instanceId:uniqueId}:cn);const raw=JSON.stringify(s);return {...fakePcsReceipt(args,d),generatorSourcesJson:raw,generatorSourcesSha256:pcsHash(raw)};};
 const before=structuredClone(p);await assert.rejects(materialPcsTransaction(async(n,a)=>{const r=await mock(n,a);const s=JSON.parse(r.generatorSourcesJson);s.instances[1].definition.revision='b'.repeat(64);const raw=JSON.stringify(s);return {...r,generatorSourcesJson:raw,generatorSourcesSha256:pcsHash(raw)};},p,request),/PCS_EDIT_RECEIPT/);assert.deepEqual(p,before);
 const d=await materialPcsTransaction(mock,p,request);assert.equal(d.controls.slots.length,2);assert.equal(p.generatorSources.connections.find(cn=>cn.materialId===a.id).instanceId,i.id);assert.equal(p.generatorSources.connections.find(cn=>cn.materialId===c.id).instanceId,uniqueId);assert.deepEqual(p.generatorSources.instances[1].definition,i.definition);
 assert.throws(()=>materialCopyIntent(before,{...action,selection:[{key:'material/'+a.id,position:[0,0]}]}),/PCS_COPY_INVALID/);
});

test('Typed Uniform readout is selected, exact, read-only and stale-safe',async()=>{
 let stale=false,bad=false,owner;const f=await hostFixture(async(n,a)=>{if(n==='rw_material_composition_pcs_transaction'){
  if(a.action.kind==='complete')return fakePcsReceipt(a,completeMock(a));assert.equal(a.action.kind,'inspect');if(stale)owner.changeScene();return {schema:'rw.materialComposition.pcsReadout/1',documentSha256:a.expectedSha256,nodeId:a.action.nodeId,values:{value:20,out:bad?'bad':20}};
 }});owner=f;try{
  const r=await f.send('compositionEdit',{action:{kind:'insertControl',op:'control.length@1',position:[10,20]}});assert.equal(r.ok,true,JSON.stringify(r));const before=f.store.exportProjectState();
  const result=await f.send('compositionInspect',{nodeId:r.nodeId});assert.equal(result.ok,true,JSON.stringify(result));assert.equal(result.presentationOnly,true);assert.deepEqual(result.readout.values,{value:20,out:20});assert.deepEqual(f.store.exportProjectState(),before);
  bad=true;assert.equal((await f.send('compositionInspect',{nodeId:r.nodeId})).ok,false);assert.deepEqual(f.store.exportProjectState(),before);bad=false;stale=true;assert.equal((await f.send('compositionInspect',{nodeId:r.nodeId})).ok,false);assert.deepEqual(f.store.exportProjectState(),before);
 }finally{await f.host.dispose();}
});

test('Native CopySelection for an ordinary Generator creates no empty composition',async()=>{
 const f=await hostFixture(async(n,a)=>{if(n==='rw_material_composition_pcs_transaction'){
  assert.equal(a.action.command.kind,'copySelection');const [old,id]=Object.entries(a.action.command.generatorIds)[0],s=structuredClone(a.project.generatorSources),i=s.instances.find(i=>i.id===old);s.instances.push({...structuredClone(i),id,name:i.name+' copy'});const raw=JSON.stringify(s);return {...fakePcsReceipt(a,JSON.parse(a.documentJson)),generatorSourcesJson:raw,generatorSourcesSha256:pcsHash(raw)};
 }if(n==='rw_uss_prepare_candidate')return accepted;});
 try{const before=f.store.exportProjectState();assert.equal(before.materialComposition,undefined);const r=await f.send('compositionEdit',{action:{kind:'copySelection',selection:[{key:'generator/'+instanceId,position:[20,30]}]}});assert.equal(r.ok,true,JSON.stringify(r));const after=f.store.exportProjectState();assert.equal(after.materialComposition,undefined);assert.equal(after.generatorSources.instances.length,2);assert.deepEqual(after.generatorSources.connections,before.generatorSources.connections);assert.equal((await f.send('undoOptical')).ok,true);assert.deepEqual(f.store.exportProjectState(),before);assert.equal((await f.send('redoOptical')).ok,true);assert.deepEqual(f.store.exportProjectState(),after);}finally{await f.host.dispose();}
});


test('Selected Bundle preview uses a disposable exact native composition snapshot, no authoring mutation',async()=>{
 const {materialBundlePreviewProjection}=await import('../ui/material_editor/services/material_graph_view.js');
 const {store,c:a}=fixture(),p=store.exportProjectState();p.materialComposition=emptyComposition();
 p.materialComposition.nodes.push({id:'complete',operation:{operator:'material.combine@1',channels:['baseColor','metalness','roughness','coatWeight','normal','emission']}});
 const original=structuredClone(p),preview=materialBundlePreviewProjection(p,'complete','material');assert.ok(preview);assert.deepEqual(p,original);
 const {material,drafts}=preview,project=drafts.compositionProject;assert.equal(store.resolve(material.id),null);assert.deepEqual(project.assignments,[]);assert.deepEqual(project.generatorSources,p.generatorSources);assert.deepEqual(project.materialComposition.controls,p.materialComposition.controls);
 assert.deepEqual(project.materialComposition.edges.at(-1),{from:{node:'operator/complete',port:'material'},to:{node:'material/'+material.id,port:'bundle'}});
 const transport=nativeBaseColorInput(drafts,{assignments:{preview:material.id}});assert.equal(transport.compositionPreview.materialId,material.id);assert.deepEqual(transport.compositionPreview.project.materialComposition,project.materialComposition);assert.equal(materialBundlePreviewProjection(p,'complete','not-a-port'),null);assert.equal(materialBundlePreviewProjection(p,'missing','material'),null);
 const collision=structuredClone(p);collision.userMaterials.push(material);assert.equal(materialBundlePreviewProjection(collision,'complete','material'),null);
});
test('Controlled Generator standalone preview preserves exact source closure and PCS controls',()=>{
 const {store}=fixture(),p=store.exportProjectState(),instance=p.generatorSources.instances[0];instance.definition={kind:'project',id:'graph_'+'a'.repeat(32),revision:'a'.repeat(64)};instance.overrides={radius:15};p.materialComposition=emptyComposition();
 const target={node:'generator/'+instance.id,port:'parameter:radius'};
 const linked=buildCompositionCandidate(p,{kind:'insertPcsConnected',operation:{operator:'control.length@1'},position:[12,34],direction:'in',origin:{node:target.node,port:target.port},port:'out'},{allocateId:()=> 'lengthNode'}).project;
 const before=structuredClone(linked),projection=generatorPreviewProjection(linked.generatorSources.instances[0],[color,rough],linked);assert.ok(projection);assert.deepEqual(linked,before);
 const {material,drafts}=projection,transport=nativeBaseColorInput(drafts,{assignments:{preview:material.id}});
 assert.equal(transport.compositionPreview.materialId,material.id);assert.deepEqual(transport.compositionPreview.project.materialComposition,{...linked.materialComposition,edges:[...linked.materialComposition.edges,{from:{node:'generator/'+instance.id,port:'bundle'},to:{node:'material/'+material.id,port:'bundle'}}]});assert.deepEqual(transport.compositionPreview.project.generatorSources.instances,linked.generatorSources.instances);
 assert.deepEqual(transport.compositionPreview.project.generatorSources.connections.slice(0,linked.generatorSources.connections.length),linked.generatorSources.connections);assert.equal(transport.compositionPreview.project.generatorSources.connections.filter(c=>c.materialId===material.id).length,0);
 const changed={...instance,seed:123};assert.equal(generatorPreviewProjection(changed,[color],linked),null);
});

test('Generator interface cache key includes the exact request context in both directions',async()=>{
 const {generatorInterfaceKey}=await import('../ui/material_editor/services/material_graph_view.js');const {sources}=fixture(),instance=sources.instances[0];
 const ordinary=generatorInterfaceKey(instance);assert.equal(ordinary,generatorInterfaceKey(structuredClone(instance),null));assert.notEqual(ordinary,JSON.stringify(instance));
 const context={materialComposition:emptyComposition()},controlled=generatorInterfaceKey(instance,context);assert.notEqual(controlled,ordinary);assert.equal(controlled,generatorInterfaceKey(structuredClone(instance),structuredClone(context)));
 const changed=structuredClone(context);changed.materialComposition.controls.parameters.push({id:'changed'});assert.notEqual(controlled,generatorInterfaceKey(instance,changed));assert.notEqual(ordinary,generatorInterfaceKey({...instance,seed:instance.seed+1}));
});

test('Selected Generator field preview uses exact effective readback and native encoding',async()=>{
 const {generatorFieldPreviewRequest,validateGeneratorFieldPreview}=await import('../ui/material_editor/services/generator_field_preview.js');
 const {sources}=fixture(),instance={...sources.instances[0],definition:{kind:'project',id:'graph_'+ 'a'.repeat(32),revision:'a'.repeat(64)},overrides:{radius:12},tileSizeMm:[100,50]};
 const output={id:'normal',semantic:'normalTS',encoding:'normal8.rgb',fieldType:'F.normalTS'},receipt={schema:'rw.uss.interface/1',definition:instance.definition,interface:{recipeId:instance.definition.id,outputs:[output]},effectiveOverrides:{radius:25}};
 const before=structuredClone(instance),r=generatorFieldPreviewRequest(instance,receipt,'normal','job');assert.equal(r.invocation[0],'rw_generator_recipe_preview');assert.deepEqual(JSON.parse(r.invocation[1].requestJson),{recipeId:'custom_'+instance.definition.revision,overrides:{radius:25},seed:instance.seed,tileSizeMm:[100,50],width:512,height:256,output:'normal'});assert.deepEqual(instance,before);
 assert.throws(()=>generatorFieldPreviewRequest(instance,{...receipt,effectiveOverrides:undefined},'normal','job'),/OVERRIDES_MISSING/);
 assert.throws(()=>generatorFieldPreviewRequest(instance,{...receipt,definition:{...receipt.definition,revision:'b'.repeat(64)}},'normal','job'));
 assert.throws(()=>generatorFieldPreviewRequest(instance,receipt,'other','job'));
 const b=new Uint8Array(33);b.set([137,80,78,71,13,10,26,10]);const d=new DataView(b.buffer);d.setUint32(8,13);d.setUint32(12,0x49484452);d.setUint32(16,512);d.setUint32(20,256);b[24]=8;b[25]=2;assert.deepEqual(validateGeneratorFieldPreview(b,r),b);b[25]=0;assert.throws(()=>validateGeneratorFieldPreview(b,r),/INVALID_FORMAT/);
});
test('Selected Generator field preview cancels and serializes native jobs and suppresses stale frames',async()=>{
 const {createGeneratorFieldPreviewLoader}=await import('../ui/material_editor/services/generator_field_preview.js');const {sources}=fixture(),instance={...sources.instances[0],tileSizeMm:[100,100]};
 const outputs=['a','b'].map(id=>({id,semantic:'data',encoding:'data8.r',fieldType:'F.float'}));const receipt={schema:'rw.uss.interface/1',definition:instance.definition,interface:{recipeId:instance.definition.id,outputs},effectiveOverrides:{}};
 const b=new Uint8Array(33);b.set([137,80,78,71,13,10,26,10]);const d=new DataView(b.buffer);d.setUint32(8,13);d.setUint32(12,0x49484452);d.setUint32(16,512);d.setUint32(20,512);b[24]=8;b[25]=0;
 let release;let job=0;const frames=[],calls=[],errors=[],tick=()=>new Promise(r=>setImmediate(r));const loader=createGeneratorFieldPreviewLoader({invoke:async(n,p)=>{calls.push([n,p]);if(n==='rw_uss_instance_interface')return receipt;if(n==='rw_pt_cancel')return;if(!release)return new Promise(r=>{release=r;});return b;},newJob:()=>String(++job),onFrame:(_bytes,r)=>frames.push(r.output.id),onError:e=>errors.push(e)});
 const a=loader.load(instance,null,'a');await tick();assert.ok(release);const next=loader.load(instance,null,'b');await tick();assert.equal(calls.filter(([n])=>n==='rw_pt_preview'||n==='rw_generator_recipe_preview').length,1);assert.ok(calls.some(([n,p])=>n==='rw_pt_cancel'&&p.jobId==='1'));release(b);await Promise.all([a,next]);assert.deepEqual(frames,['b']);assert.deepEqual(errors,[]);loader.dispose();
});

test('Extended Uniform math projection preserves dimensional ports, safe defaults and bidirectional insertion',async()=>{
 const {PCS_CONTROL_AUTHORING}=await import('../ui/artist_semantic_rules.generated.js');
 const {controlPaletteGroups}=await import('../ui/texture_graph/pcs_editor.js');
 const {operatorLibraryGroup,operatorIcon}=await import('../ui/texture_graph/operator_presentation.js');
 assert.equal(Object.keys(PCS_CONTROL_AUTHORING).length,55);
 const clamp=PCS_CONTROL_AUTHORING['control.clamp.length@1'];assert.deepEqual(Object.keys(clamp.inputs),['value','min','max']);assert.equal(clamp.inputs.max.default,1);assert.equal(clamp.output.quantity,'length');
 const mix=PCS_CONTROL_AUTHORING['control.mix.angle@1'];assert.equal(mix.inputs.t.quantity,'scalar');assert.equal(mix.inputs.t.default,.5);assert.equal(mix.output.quantity,'angle');
 const sin=PCS_CONTROL_AUTHORING['control.sin.angle@1'];assert.equal(sin.inputs.value.quantity,'angle');assert.equal(sin.output.quantity,'scalar');
 const groups=controlPaletteGroups(Object.keys(PCS_CONTROL_AUTHORING));assert.ok(groups.find(g=>g.label==='Math / Clamp').rows.some(r=>r.op==='control.clamp.length@1'));
 assert.equal(operatorLibraryGroup('control.sin.angle@1'),'Math');assert.equal(operatorIcon('control.sin.angle@1'),'scMathWave');assert.equal(materialNode('control.div.angleScalar@1').name,'Divide · Angle / Scalar');
 const p={userMaterials:[],assignments:[],materialComposition:emptyComposition()};
 const result=buildCompositionCandidate(p,{kind:'insertControl',op:'control.sin.angle@1',position:[0,0]},{allocateId:()=> 'sin'}).project;
 const graph=projectMaterialGraph({materials:[],composition:result.materialComposition});
 const incoming=materialWireOffers(graph,{node:'operator/sin',port:'value',direction:'in'});assert.ok(incoming.some(o=>o.row.id==='control.mix.angle@1'));assert.ok(!incoming.some(o=>o.row.id==='control.clamp.length@1'));
 const outgoing=materialWireOffers(graph,{node:'operator/sin',port:'out',direction:'out'});assert.ok(outgoing.some(o=>o.row.id==='control.clamp.scalar@1'));assert.ok(!outgoing.some(o=>o.row.id==='control.clamp.length@1'));
 const next=buildCompositionCandidate(result,{kind:'insertPcsConnected',operation:{operator:'control.mix.angle@1'},position:[1,2],direction:'in',origin:{node:'operator/sin',port:'value'},port:'out'},{allocateId:()=> 'mix'}).project;
 assert.equal(next.materialComposition.edges.length,0);assert.deepEqual(next.materialComposition.controls.nodes.find(n=>n.id==='sin').inputs.value.control.source,{kind:'edge',nodeId:'mix',portId:'out'});assert.deepEqual(normalizeComposition(next.materialComposition,next),next.materialComposition);
});

test('Cross-document resource Clipboard preserves live controls and exact PROJECT pins with a joint receipt',async()=>{
 const {materialPasteIntent,materialPcsTransaction}=await import('../ui/material_composition.js');const {store}=fixture(),project=store.exportProjectState();project.materialComposition=emptyComposition();const before=structuredClone(project);
 const source=emptyComposition(),instance={...structuredClone(project.generatorSources.instances[0]),definition:{kind:'project',id:'graph_'+'a'.repeat(32),revision:'a'.repeat(64)},overrides:{mainRadius:15}};
 const sourceGeneratorSources={...emptyGeneratorSources(),instances:[instance]};
 source.controls.parameters.push({id:'radius',type:'U.float',quantity:'length',unit:'mm',visibility:'internal',default:25});
 source.controls.slots.push({target:{nodeId:instance.id,portId:'parameter:mainRadius'},control:{local:{kind:'literal',value:15},source:{kind:'param',paramId:'radius'}}});
 source.nodes.push({id:'bundle',operation:{operator:'material.combine@1',channels:['baseColor']}});
 source.edges.push({from:{node:'generator/'+instance.id,port:'raw:F.color3:color'},to:{node:'operator/bundle',port:'baseColor'},conversion:{policy:'fieldSample@1'}});
 const selection=[{key:'generator/'+instance.id,position:[0,0]},{key:'operator/bundle',position:[50,0]}];let serial=0;
 const action={kind:'pasteSelection',sourceDocument:source,sourceGeneratorSources,selection},intent=materialPasteIntent(project,action,{allocateId:p=>p==='gi_'?uniqueId:p+(++serial)}),c=intent.command;
 const expected=emptyComposition();expected.nodes.push({...source.nodes[0],id:c.nodeIds.bundle});expected.controls.parameters.push({...source.controls.parameters[0],id:c.parameterIds.radius});expected.controls.slots.push({...source.controls.slots[0],target:{...source.controls.slots[0].target,nodeId:uniqueId},control:{...source.controls.slots[0].control,source:{kind:'param',paramId:c.parameterIds.radius}}});expected.edges.push({...source.edges[0],from:{...source.edges[0].from,node:'generator/'+uniqueId},to:{...source.edges[0].to,node:'operator/'+c.nodeIds.bundle}});
 const expectedSources=structuredClone(project.generatorSources);expectedSources.instances.push({...instance,id:uniqueId});let next=structuredClone(expected),sources=structuredClone(expectedSources),omit=false;
 const mock=async(_name,args)=>{const raw=JSON.stringify(sources);return {...fakePcsReceipt(args,next),...(omit?{}:{generatorSourcesJson:raw,generatorSourcesSha256:pcsHash(raw)})};};
 assert.throws(()=>materialPasteIntent(project,{...action,selection:selection.slice(1),sourceGeneratorSources:undefined}),/PCS_PASTE_EXTERNAL_REFERENCE|PCS_PASTE_INVALID/);
 for(const tamper of [s=>{s.instances.at(-1).definition.revision='b'.repeat(64);},s=>{s.instances.at(-1).seed++;},s=>{s.connections=[];}]){sources=structuredClone(expectedSources);tamper(sources);await assert.rejects(materialPcsTransaction(mock,project,{kind:'edit',command:c}),/PCS_EDIT_RECEIPT/);assert.deepEqual(project,before);}
 sources=structuredClone(expectedSources);omit=true;await assert.rejects(materialPcsTransaction(mock,project,{kind:'edit',command:c}),/PCS_EDIT_RECEIPT/);omit=false;
 next.controls.slots[0].control.source.paramId='radius';await assert.rejects(materialPcsTransaction(mock,project,{kind:'edit',command:c}),/PCS_EDIT_RECEIPT|PCS_CONTROL_SOURCE/);next=expected;
 assert.deepEqual(await materialPcsTransaction(mock,project,{kind:'edit',command:c}),expected);assert.deepEqual(project.generatorSources,expectedSources);
});

test('Resource-only Clipboard commits through existing host history with no empty composition',async()=>{
 const f=await hostFixture(async(n,a)=>{if(n==='rw_material_composition_pcs_transaction'){
  const c=a.action.command;assert.equal(c.kind,'pasteSelection');const s=structuredClone(a.project.generatorSources);for(const i of c.sourceGeneratorSources.instances)s.instances.push({...i,id:c.nodeIds[i.id]});const raw=JSON.stringify(s);return {...fakePcsReceipt(a,JSON.parse(a.documentJson)),generatorSourcesJson:raw,generatorSourcesSha256:pcsHash(raw)};
 }if(n==='rw_uss_prepare_candidate')return accepted;});
 try{const before=f.store.exportProjectState(),instance=before.generatorSources.instances[0],action={kind:'pasteSelection',sourceDocument:emptyComposition(),sourceGeneratorSources:{...emptyGeneratorSources(),instances:[instance]},selection:[{key:'generator/'+instance.id,position:[30,40]}]};const r=await f.send('compositionEdit',{action});assert.equal(r.ok,true,JSON.stringify(r));const after=f.store.exportProjectState();assert.equal(after.materialComposition,undefined);assert.equal(after.generatorSources.instances.length,2);assert.deepEqual(after.generatorSources.connections,before.generatorSources.connections);assert.equal((await f.send('undoOptical')).ok,true);assert.deepEqual(f.store.exportProjectState(),before);assert.equal((await f.send('redoOptical')).ok,true);assert.deepEqual(f.store.exportProjectState(),after);}finally{await f.host.dispose();}
});

test('Selected sampled scalar/color/mask 3D preview uses ordinary exact graph without authoring mutation',async()=>{
 const {materialOutputPreviewProjection}=await import('../ui/material_editor/services/material_graph_view.js');
 const {store}=fixture(),p=store.exportProjectState();p.materialComposition=emptyComposition();
 p.materialComposition.nodes.push(...[['scalar','scalar.multiply@1'],['rgb','color.tint@1'],['coverage','mask.invert@1'],['normal','value.normal@1']].map(([id,k])=>({id,operation:createOperation(k)})));
 const before=structuredClone(p);
 for(const [id,port,slot] of [['scalar','value','specular_roughness'],['rgb','color','base_color'],['coverage','mask','base_color']]){
  const preview=materialOutputPreviewProjection(p,id,port);assert.ok(preview);assert.match(preview.context,/3D surface/);assert.deepEqual(p,before);
  const {material,drafts}=preview,graph=drafts.compositionProject.materialComposition;
  assert.equal(store.resolve(material.id),null);assert.deepEqual(drafts.compositionProject.assignments,[]);assert.deepEqual(drafts.generatorSources,p.generatorSources);assert.deepEqual(graph.controls,p.materialComposition.controls);
  assert.equal(graph.edges.at(-1).to.port,slot);
  if(id==='coverage'){assert.equal(graph.nodes.at(-1).operation.operator,'color.mix@1');assert.deepEqual(graph.edges.at(-2).from,{node:'operator/coverage',port:'mask'});assert.deepEqual(graph.nodes.at(-1).locals.a.value,[0,0,0]);assert.deepEqual(graph.nodes.at(-1).locals.b.value,[1,1,1]);}else assert.deepEqual(graph.edges.at(-1).from,{node:'operator/'+id,port});
  assert.deepEqual(nativeBaseColorInput(drafts,{assignments:{preview:material.id}}).compositionPreview.project.materialComposition,graph);
 }
 assert.equal(materialOutputPreviewProjection(p,'normal','value'),null);assert.equal(materialOutputPreviewProjection(p,'scalar','wrong'),null);
 const conflict=structuredClone(p);conflict.materialComposition.nodes.push({id:'mg_preview_mask',operation:createOperation('value.float@1')});assert.equal(materialOutputPreviewProjection(conflict,'coverage','mask'),null);
});

test('Standalone sampled Math and Color palette offers exact typed ports, retained locals and PCS bindings',()=>{
 const {store}=fixture();const p=store.exportProjectState();p.materialComposition=emptyComposition();
 const next=buildCompositionCandidate(p,{kind:'insert',operation:createOperation('scalar.multiply@1'),position:[0,0]},{allocateId:()=> 'multiply'}).project;
 const graph=projectMaterialGraph({materials:store.list(),composition:next.materialComposition});
 const offers=materialWireOffers(graph,{node:'operator/multiply',port:'a',direction:'in'});assert.ok(offers.some(o=>o.row.id==='scalar.mix@1'));assert.ok(offers.filter(o=>o.row.id==='color.mix@1').every(o=>o.conversion?.policy));
 assert.equal(operationPorts(createOperation('color.tint@1')).outputs[0].type,'V.color3');
 const edited=buildCompositionCandidate(next,{kind:'setLocal',node:'multiply',port:'a',value:.25}).project;
 assert.equal(edited.materialComposition.nodes[0].locals.a.value,.25);assert.throws(()=>buildCompositionCandidate(next,{kind:'setLocal',node:'multiply',port:'a',value:2}));
});

test('Selected Material 2D reference preview is disposable and preserves typed output identity',async()=>{
 const {materialOutputPreviewProjection}=await import('../ui/material_editor/services/material_graph_view.js');
 const {materialFieldPreviewRequest,validateMaterialFieldPreview}=await import('../ui/material_editor/services/generator_field_preview.js');
 const {store}=fixture(),p=store.exportProjectState();p.materialComposition=emptyComposition();
 p.materialComposition.nodes.push(...[['scalar','scalar.multiply@1'],['rgb','color.tint@1'],['coverage','mask.invert@1'],['normal','value.normal@1']].map(([id,k])=>({id,operation:createOperation(k)})));
 const before=structuredClone(p);
 for(const [id,port,kind,slot,ct] of [['scalar','value','V.scalar','specular_roughness',0],['rgb','color','V.color3','base_color',2],['coverage','mask','V.mask','base_color',0],['normal','value','V.normalTS','geometry_normal',2]]){
  const projection=materialOutputPreviewProjection(p,id,port,'2D');assert.equal(projection.kind,kind);assert.match(projection.context,/CPU reference/);assert.deepEqual(p,before);
  const req=materialFieldPreviewRequest(projection,128,500,'job');assert.equal(req.invocation[0],'rw_material_field_preview');assert.deepEqual(req.invocation[1].planeMm,[500,500]);assert.equal(req.invocation[1].project.materialComposition.edges.at(-1).to.port,slot);assert.deepEqual(req.invocation[1].project.assignments,[]);
  const png=new Uint8Array(33);png.set([137,80,78,71,13,10,26,10]);const view=new DataView(png.buffer);view.setUint32(8,13);view.setUint32(12,0x49484452);view.setUint32(16,128);view.setUint32(20,128);png[24]=8;png[25]=ct;assert.equal(validateMaterialFieldPreview(png,req),png);png[25]=ct===0?2:0;assert.throws(()=>validateMaterialFieldPreview(png,req));
  assert.throws(()=>materialFieldPreviewRequest(projection,4096,500,'bad'));assert.throws(()=>materialFieldPreviewRequest(projection,128,0,'bad'));
 }
 assert.equal(materialOutputPreviewProjection(p,'normal','value','3D'),null);assert.equal(materialOutputPreviewProjection(p,'normal','missing','2D'),null);
});
test('Material 2D preview cancels and drops stale frames through the shared foreground queue',async()=>{
 const {createMaterialFieldPreviewLoader}=await import('../ui/material_editor/services/generator_field_preview.js');
 const {materialOutputPreviewProjection}=await import('../ui/material_editor/services/material_graph_view.js');
 const {store}=fixture(),p=store.exportProjectState();p.materialComposition=emptyComposition();p.materialComposition.nodes.push({id:'s',operation:createOperation('scalar.multiply@1')});
 const projection=materialOutputPreviewProjection(p,'s','value','2D');
 const png=new Uint8Array(33);png.set([137,80,78,71,13,10,26,10]);const v=new DataView(png.buffer);v.setUint32(8,13);v.setUint32(12,0x49484452);v.setUint32(16,64);v.setUint32(20,64);png[24]=8;png[25]=0;
 let release;let job=0;const frames=[],calls=[],errors=[],tick=()=>new Promise(r=>setImmediate(r));
 const loader=createMaterialFieldPreviewLoader({newJob:()=>`job-${++job}`,invoke:async(n,a)=>{calls.push([n,a]);if(n==='rw_pt_cancel')return;if(a.jobId==='job-1')await new Promise(r=>release=r);return png;},onFrame:(_,r)=>frames.push(r.mm),onError:e=>errors.push(e)});
 const first=loader.load(projection,64,100);await tick();const second=loader.load(projection,64,500);await tick();assert.ok(calls.some(([n,a])=>n==='rw_pt_cancel'&&a.jobId==='job-1'));assert.equal(calls.filter(([n])=>n==='rw_material_field_preview').length,1);release();await Promise.all([first,second]);assert.deepEqual(frames,[500]);assert.deepEqual(errors,[]);loader.dispose();
});


test('Mask Mix and Mask Colorize share exact typed ports and bounded PCS locals',()=>{
 const {store}=fixture(),p=store.exportProjectState();p.materialComposition=emptyComposition();
 const mix=createOperation('mask.mix@1'),colorize=createOperation('mask.colorize@1');
 assert.deepEqual(operationPorts(mix).inputs.map(x=>[x.id,x.type]),[['a','V.mask'],['b','V.mask'],['mask','V.mask']]);
 assert.deepEqual(operationPorts(colorize).inputs.map(x=>[x.id,x.type]),[['background','V.color3'],['foreground','V.color3'],['mask','V.mask']]);
 assert.equal(operationPorts(mix).outputs[0].type,'V.mask');assert.equal(operationPorts(colorize).outputs[0].type,'V.color3');
 const next=buildCompositionCandidate(p,{kind:'insert',operation:mix,position:[0,0]},{allocateId:()=> 'mix'}).project;
 const edited=buildCompositionCandidate(next,{kind:'setLocal',node:'mix',port:'mask',value:.25}).project;
 assert.equal(edited.materialComposition.nodes[0].locals.mask.value,.25);assert.throws(()=>buildCompositionCandidate(next,{kind:'setLocal',node:'mix',port:'mask',value:1.5}));
 assert.ok(findMaterialNodes().some(r=>r.id==='mask.mix@1'&&r.action==='compositionInsert'));assert.ok(findMaterialNodes().some(r=>r.id==='mask.colorize@1'&&r.action==='compositionInsert'));
});

test('S127 library Assign is one native-admitted Bundle edge with atomic undo/redo and retained direct sources',async()=>{
 let reject=true,proof;const f=await hostFixture(async(n,a)=>{if(n==='rw_material_composition_validate'){proof=a.project;if(reject)throw Error('SMART_GENERATOR_BUNDLE_SOURCE');return {schema:'rw.materialComposition.candidate/2',accepted:true};}});
 try{const before=f.store.exportProjectState(),instance={...f.sources.instances[0],id:uniqueId};assert.equal((await f.send('assignGeneratorBundle',{instance})).ok,false);assert.deepEqual(f.store.exportProjectState(),before);reject=false;assert.equal((await f.send('assignGeneratorBundle',{instance})).ok,true);const after=f.store.exportProjectState();assert.deepEqual(after,proof);assert.deepEqual(after.generatorSources.connections,before.generatorSources.connections);assert.equal(after.generatorSources.instances.length,before.generatorSources.instances.length+1);assert.deepEqual(after.materialComposition.edges,[{from:{node:'generator/'+uniqueId,port:'bundle'},to:{node:'material/'+f.a.id,port:'bundle'}}]);assert.equal((await f.send('undoOptical')).ok,true);assert.deepEqual(f.store.exportProjectState(),before);assert.equal((await f.send('redoOptical')).ok,true);assert.deepEqual(f.store.exportProjectState(),after);
 }finally{await f.host.dispose();}
});
test('S127 replacing a generator Bundle preserves other ports and cannot remove a referenced generator',async()=>{
 const {assignGeneratorBundleCandidate}=await import('../ui/material_editor/services/scene_material_graph.js');const {store,a,sources,drafts,users}=fixture();const p=store.exportProjectState(),first={...sources.instances[0],id:uniqueId},second={...first,id:'gi_'+'c'.repeat(32)};const next=assignGeneratorBundleCandidate(p,a.id,first),last=assignGeneratorBundleCandidate(next,a.id,second);assert.deepEqual(last.generatorSources.connections,p.generatorSources.connections);assert.equal(last.materialComposition.edges.length,1);assert.equal(last.materialComposition.edges[0].from.node,'generator/'+second.id);assert.equal(last.generatorSources.instances.length,3);assert.throws(()=>buildGraphCandidate(last.generatorSources,drafts,users,{kind:'removeUnusedGenerators',instanceIds:[second.id]},{composition:last.materialComposition}),/IN_USE/);
});

 test('live FP32 scalar data16 output routes without expanding stored PNG admission',async()=>{
 const {workspaceSceneChannels,generatorSceneChannels}=await import('../ui/material_editor/workspace_textures.js');
 const rough16={id:'rough16',semantic:'roughness',encoding:'data16.r'};
 const generic={id:'generic',semantic:'data',encoding:'data16.r'};
 const height={id:'height',semantic:'height',encoding:'data16.r'};
 const mask={id:'mask',semantic:'mask',encoding:'data16.r'};
 const node={type:'generator',editable:true,outputs:[rough16,generic,height,mask]};
 assert.deepEqual(graphChannels(node,'rough16','specular_roughness'),['r']);
 assert.deepEqual(graphChannels(node,'generic','base_metalness'),['r']);
 assert.deepEqual(graphChannels(node,'rough16','base_metalness'),[]);
 assert.deepEqual(graphChannels(node,'height','specular_roughness'),[]);
 assert.deepEqual(generatorSceneChannels(mask,'specular_roughness'),[]);
 assert.deepEqual(workspaceSceneChannels(rough16,'specular_roughness'),[]);
 assert.deepEqual(suggestGeneratorLinks([rough16,generic,height,mask]),[{outputId:'rough16',input:'specular_roughness',channels:'r'}]);
 assert.deepEqual(suggestGeneratorLinks([rough16,{...rough16,id:'duplicate'}]),[]);
 });

 test('S153 canonical direct semantic input registry, exact typed connection, persistence and legacy separation',()=>{
 const {store,c}=fixture();const target=materialKey(c.id);let p=store.exportProjectState();const ports=materialPorts(true);assert.equal(Object.keys(NAMED_SURFACE_INPUTS).length,17);for(const [key,type] of Object.entries(NAMED_SURFACE_INPUTS)){assert.ok(ports.inputs.some(x=>x.id==='property:'+key&&x.type===type));assert.ok(!ports.outputs.some(x=>x.id==='property:'+key));}assert.ok(ports.inputs.some(x=>x.id==='emission_color'));assert.ok(ports.inputs.some(x=>x.id==='property:emission_color'));
 const insert=buildCompositionCandidate(p,{kind:'insert',operation:createOperation('value.float@1'),position:[0,0]},{allocateId:()=> 'node_weight'});p=insert.project;const from=compositionKey(insert.nodeId);const connect=port=>buildCompositionCandidate(p,{kind:'connect',edge:{from:{node:from,port:'value'},to:{node:target,port}},replace:true}).project;assert.throws(()=>connect('property:coat_color'),/TYPE/);assert.throws(()=>connect('property:specular_ior'),/TYPE/);p=connect('property:base_weight');assert.equal(p.materialComposition.edges.at(-1).to.port,'property:base_weight');assert.deepEqual(normalizeComposition(JSON.parse(JSON.stringify(p.materialComposition)),p),p.materialComposition);
 const g=projectMaterialGraph({materials:store.list(),textureDrafts:p.textureDrafts,generatorSources:p.generatorSources,assignments:p.assignments,composition:p.materialComposition});const v=graphView(g,g,{assets:p.textureDrafts.assets,interfaces:new Map(),positions:ensureGraphPositions(g.nodes,new Map())});const idx=graphIndex(v);assert.ok(idx.nodes.get(target).ins.some(x=>x.id==='property:base_weight'));assert.equal(idx.edges.get(JSON.stringify([target,'property:base_weight'])).source.node,from);
 const gen={key:'generator/'+instanceId,type:'generator',outputs:[rough]},mat={key:target,type:'material',editable:true};assert.deepEqual(graphConnectionIntent(gen,'roughness',mat,'property:base_weight','F.float','V.scalar'),{kind:'composition',output:rawPort('roughness','F.float'),conversion:{policy:'fieldSample@1'}});
 });

test('S155 explicit typed Generator projections preserve exact component intent and reject cross-family ports',async()=>{
 const {generatorProjectionPorts,projectedPort,parseRawPort}=await import('../ui/material_composition.js');
 const rgba={id:'rgba',semantic:'colorAlpha',encoding:'srgb8.rgba',fieldType:'F.color4'},packed={id:'packed',semantic:'packedData',encoding:'data8.rgb',fieldType:'F.vec3'};
 assert.deepEqual(generatorProjectionPorts(rgba).map(p=>[p.id,p.type]),[['projected:rgb:rgba','F.color3'],['projected:a:rgba','F.float']]);
 assert.deepEqual(generatorProjectionPorts(packed).map(p=>[p.id,p.type]),['r','g','b'].map(c=>[projectedPort('packed',c),'F.float']));
 assert.deepEqual(generatorProjectionPorts({...rgba,projectionPorts:generatorProjectionPorts(rgba)}),generatorProjectionPorts(rgba));assert.deepEqual(generatorProjectionPorts({...rgba,projectionPorts:[]}),[]);
 assert.deepEqual(generatorProjectionPorts({...rgba,fieldType:'F.vec3'}),[]);assert.deepEqual(generatorProjectionPorts({...packed,semantic:'height'}),[]);
 assert.deepEqual(parseRawPort('projected:a:rgba'),{type:'F.float',id:'rgba',projection:'a'});assert.equal(parseRawPort('projected:alpha:rgba'),null);assert.equal(parseRawPort('projected:a:rgba:extra'),null);
 const source={key:'generator/'+instanceId,type:'generator',outputs:[rgba,packed]},target={key:'material/user:result',type:'material',editable:true};
 const intent=(p,f,t)=>graphConnectionIntent(source,p,target,'property:base_weight',f,t);
 assert.deepEqual(intent('projected:a:rgba','F.float','V.scalar'),{kind:'composition',output:'projected:a:rgba',conversion:{policy:'fieldSample@1'}});
 assert.deepEqual(intent('projected:rgb:rgba','F.color3','V.color3'),{kind:'composition',output:'projected:rgb:rgba',conversion:{policy:'fieldSample@1'}});
 for(const c of ['r','g','b'])assert.equal(intent(projectedPort('packed',c),'F.float','V.scalar').output,projectedPort('packed',c));
 assert.equal(intent('projected:a:packed','F.float','V.scalar'),null);assert.equal(intent('projected:r:rgba','F.float','V.scalar'),null);assert.equal(intent('projected:rgb:rgba','F.color3','V.scalar'),null);
});

test('S161 explicit common-lattice operations retain raw sockets and require Metric Sample',()=>{
 const {store,sources,c}=fixture();let p=store.exportProjectState(),i=0;
 const insert=(op)=>{const r=buildCompositionCandidate(p,{kind:'insert',operation:op,position:[0,0]},{allocateId:()=>`node_${++i}`});p=r.project;return compositionKey(r.nodeId);};
 const g='generator/'+sources.instances[0].id;
 const connect=(a,ap,b,bp)=>{p=buildCompositionCandidate(p,{kind:'connect',edge:{from:{node:a,port:ap},to:{node:b,port:bp}},replace:true}).project;};
 for(const [op,type,output,target] of [['normal.fieldBlend@1','F.normalTS','normal','geometry_normal'],['normal.fieldCombine@1','F.normalTS','normal','geometry_normal'],['scalar.fieldMultiply@1','F.float','value','specular_roughness'],['scalar.fieldMix@1','F.float','value','specular_roughness'],['color.fieldMix@1','F.color3','color','base_color'],['color.fieldTint@1','F.color3','color','base_color'],['mask.fieldMix@1','F.mask','mask',null],['mask.fieldMultiply@1','F.mask','mask',null],['mask.fieldInvert@1','F.mask','mask',null]]){
  const operation=createOperation(op),ports=operationPorts(operation),node=insert(operation);
  assert.ok(ports.inputs.every(port=>port.type.startsWith('F.')));assert.equal(ports.outputs[0].type,type);
  for(const port of ports.inputs)connect(g,rawPort(port.type==='F.normalTS'?'normal':port.type==='F.color3'?'color':port.type==='F.mask'?'mask':'roughness',port.type),node,port.id);
  const sample=insert({...createOperation('mapping.sample@1'),fieldType:type});const mapping=insert(createOperation('mapping.metric@1'));
  if(target)assert.throws(()=>connect(node,output,materialKey(c.id),target),/TYPE/);
  connect(node,output,sample,'field');connect(mapping,'mapping',sample,'mapping');
  if(target)connect(sample,'value',materialKey(c.id),target);
 }
 assert.deepEqual(normalizeComposition(JSON.parse(JSON.stringify(p.materialComposition)),p),p.materialComposition);
});

test('S163 compiler lane operations are not authoring operators',()=>{
 for(const id of ['compiler.laneBlend@1','compiler.laneMultiply@1','compiler.laneAffine@1','compiler.rgbRebase@1'])assert.throws(()=>createOperation(id));
});


test('S168 compact sockets: explicit ON, exact Bundle membership and OFF retained wire',()=>{
 const {c}=fixture(),key=materialKey(c.id),port='property:coat_roughness',source=compositionKey('scalar');
 const surface=structuredClone(c.surface);surface.groupModes={};surface.properties={};
 const node={key,id:c.id,type:'material',editable:true,surface,portMode:{input:'split',output:'split'}};
 const op={key:source,id:'scalar',type:'operator',operation:createOperation('value.float@1')};
 const view={nodes:[node,op],edges:[]};const ins=()=>graphIndex(view).nodes.get(key).ins;
 assert.deepEqual(ins().map(p=>p.id),['base_color','base_metalness','specular_roughness','geometry_normal']);
 node.surfaceReceipt={graphSources:{coat_roughness:'BUNDLE'}};assert.ok(ins().some(p=>p.id===port));assert.ok(!ins().some(p=>p.id==='property:coat_color'));
 node.surfaceReceipt=undefined;assert.ok(!ins().some(p=>p.id===port));
 node.portMode.input='bundle';surface.groupModes[port]='ON';assert.ok(ins().some(p=>p.id===port));
 view.edges.push({from:source,output:'value',to:key,input:port});surface.groupModes[port]='OFF';
 const before=structuredClone(view);assert.ok(ins().find(p=>p.id===port).masked);assert.equal(graphIndex(view).edges.size,1);assert.deepEqual(view,before);
 assert.equal(materialCanvasAdapter.targets(view,{node:source,port:'value'}).has(JSON.stringify([key,port])),false);
 view.edges=[];assert.ok(!ins().some(p=>p.id===port));
 surface.groupModes[port]='AUTO';node.portMode.input='split';node.surfaceReceipt={graphSources:{coat_roughness:'BUNDLE'}};assert.ok(ins().some(p=>p.id===port));
});

test('S169 authored physical range bundle persists exact endpoints and exposes only its typed input',async()=>{
 const {operationValid,operationPorts,normalizeComposition}=await import('../ui/material_composition.js');
 const {PHYSICAL_REFERENCE_FIELDS}=await import('../ui/material_editor/services/physical_field_preview.js');
 const {store}=fixture(),p=store.exportProjectState();p.materialComposition=emptyComposition();
 for(const field of PHYSICAL_REFERENCE_FIELDS){const ep=v=>Array.from({length:3},(_,i)=>i<field.channels?v:0);const op={operator:'bundle.physicalRange@1',semantic:field.id,start:ep(field.end),end:ep(field.start)};assert.ok(operationValid(op));assert.deepEqual(operationPorts(op).inputs.map(x=>[x.id,x.type]),[['value',field.channels===3?'V.color3':'V.scalar']]);assert.deepEqual(operationPorts(op).outputs.map(x=>[x.id,x.type]),[['material','B.material']]);assert.equal(operationValid({...op,start:[-1,0,0]}),false);}
 const op={...createOperation('bundle.physicalRange@1'),semantic:'coat_ior',start:[1.2,0,0],end:[1.8,0,0]};p.materialComposition.nodes.push({id:'number',operation:{operator:'value.float@1',value:.25}},{id:'range',operation:op});p.materialComposition.edges.push({from:{node:'operator/number',port:'value'},to:{node:'operator/range',port:'value'}});
 const restored=normalizeComposition(JSON.parse(JSON.stringify(p.materialComposition)),p);assert.deepEqual(restored.nodes.find(n=>n.id==='range').operation,op);
 for(const invalid of [{...op,semantic:'transmission_depth'},{...op,start:[0,0,0]},{...op,start:[1,1,0]},{...op,end:[1e100,0,0]},{...op,extra:true}])assert.equal(operationValid(invalid),false);
});
test('S169 physical reference uses authored endpoints and exact input without modifying the saved graph',async()=>{
 const {materialOutputPreviewProjection}=await import('../ui/material_editor/services/material_graph_view.js');const {materialFieldPreviewRequest}=await import('../ui/material_editor/services/generator_field_preview.js');
 const {store}=fixture(),p=store.exportProjectState();p.materialComposition=emptyComposition();
 const op={...createOperation('bundle.physicalRange@1'),start:[1500,0,0],end:[500,0,0]};p.materialComposition.nodes.push({id:'number',operation:{operator:'value.float@1',value:.25}},{id:'range',operation:op});p.materialComposition.edges.push({from:{node:'operator/number',port:'value'},to:{node:'operator/range',port:'value'}});const original=structuredClone(p);
 const projection=materialOutputPreviewProjection(p,'range','material','2D');assert.equal(projection.kind,'V.scalar');assert.equal(projection.authoredRangeNode,'range');assert.deepEqual(projection.authoredPhysicalRange,{semantic:op.semantic,start:op.start,end:op.end});
 const req=materialFieldPreviewRequest(projection,64,100,'test',{semantic:'coat_ior',start:[1,0,0],end:[2,0,0],mode:'compare',mip:2});assert.deepEqual(req.physicalRange,{semantic:op.semantic,start:op.start,end:op.end,mode:'compare',mip:2});assert.equal(req.invocation[1].authoredRangeNode,'range');assert.deepEqual(req.invocation[1].project.materialComposition.edges.at(-1),{from:{node:'operator/number',port:'value'},to:{node:'material/user:mg-value-preview',port:'specular_roughness'}});assert.deepEqual(p,original);
 p.materialComposition.edges=[];assert.equal(materialOutputPreviewProjection(p,'range','material','2D'),null);
});
test('S169 physical range endpoint controls preserve quantity and cannot bypass native PCS',async()=>{
 const {materialControlMetadata,materialControlLocal,materialPcsOperatorPorts}=await import('../ui/material_composition.js');
 const op={...createOperation('bundle.physicalRange@1'),semantic:'coat_ior',start:[1.2,0,0],end:[2,0,0]},node={id:'range',operation:op};
 assert.equal(materialControlMetadata(op).start.quantity,'ior');assert.equal(materialControlLocal(node,'start'),1.2);
 for(const [semantic,quantity] of [['emission_luminance','luminance'],['thin_film_thickness','filmThickness'],['emission_color','linearColor'],['specular_weight','scalar']])assert.equal(materialControlMetadata({...op,semantic}).end.quantity,quantity);
 const p={userMaterials:[],assignments:[],materialComposition:emptyComposition()},d=p.materialComposition;d.nodes.push(node);d.controls.slots.push(...['start','end'].map(port=>({target:{nodeId:'range',portId:port},control:{local:{kind:'literal',value:op[port][0]}}})));
 assert.equal(materialPcsOperatorPorts(op,d.controls.slots).inputs.find(p=>p.id==='start').quantity,'ior');
 assert.throws(()=>buildCompositionCandidate(p,{kind:'setOperation',node:'range',operation:{...op,end:[3,0,0]}}),/PCS_NATIVE_EDIT_REQUIRED/);
 const next={...op,semantic:'emission_luminance',start:[0,0,0],end:[1500,0,0]};assert.equal(buildCompositionCandidate(p,{kind:'setOperation',node:'range',operation:next}).project.materialComposition.controls.slots.length,0);
 d.controls.parameters.push({id:'ior',type:'U.float',quantity:'ior',default:1.6});d.controls.slots[0].control.source={kind:'param',paramId:'ior'};
 assert.throws(()=>buildCompositionCandidate(p,{kind:'setOperation',node:'range',operation:next}),/PCS_DISCONNECT_FIRST/);
});
test('S169 bound physical preview uses effective native range without rewriting retained local',async()=>{
 const {materialOutputPreviewProjection}=await import('../ui/material_editor/services/material_graph_view.js');const {materialFieldPreviewRequest}=await import('../ui/material_editor/services/generator_field_preview.js');
 const {store}=fixture(),p=store.exportProjectState();p.materialComposition=emptyComposition();const op=createOperation('bundle.physicalRange@1');p.materialComposition.nodes.push({id:'number',operation:{operator:'value.float@1',value:.25}},{id:'range',operation:op});p.materialComposition.edges.push({from:{node:'operator/number',port:'value'},to:{node:'operator/range',port:'value'}});
 const projection=materialOutputPreviewProjection(p,'range','material','2D',{start:500,end:2500});assert.deepEqual(projection.authoredPhysicalRange.start,[500,0,0]);assert.deepEqual(projection.authoredPhysicalRange.end,[2500,0,0]);assert.deepEqual(p.materialComposition.nodes[1].operation,op);assert.throws(()=>materialOutputPreviewProjection(p,'range','material','2D',{start:500}),/READBACK_REQUIRED/);
 const req=materialFieldPreviewRequest(projection,64,100,'test');assert.deepEqual(req.physicalRange.end,[2500,0,0]);
});

test('S236 Geometry Attribute typed authoring, exact persisted selector and rejection',async()=>{
 const {operationValid}=await import('../ui/material_composition.js');const {store,c:a}=fixture(),p=store.exportProjectState();p.materialComposition=emptyComposition();
 const op={operator:'source.geometryAttribute@1',selector:{uid:'paint',domain:'Corner',projection:'Red'}};
 assert.equal(operationValid(op),true);assert.equal(createOperation(op.operator).selector.projection,'Rgb');
 for(const projection of ['Rgb','Red','Green','Blue','Alpha','Mask']){const operation={...op,selector:{...op.selector,projection}};assert.equal(operationValid(operation),true);assert.equal(operationPorts(operation).outputs[0].type,projection==='Rgb'?'V.color3':projection==='Mask'?'V.mask':'V.scalar');}
 for(const selector of [{...op.selector,uid:''},{...op.selector,uid:'x'.repeat(257)},{...op.selector,domain:'CORNER'},{...op.selector,projection:'X'},{...op.selector,payload:[1]}])assert.equal(operationValid({...op,selector}),false);
 p.materialComposition.nodes.push({id:'gas',operation:op});p.materialComposition.edges.push({from:{node:compositionKey('gas'),port:'value'},to:{node:materialKey(a.id),port:'specular_roughness'}});
 const restored=normalizeComposition(JSON.parse(JSON.stringify(p.materialComposition)),p);assert.deepEqual(restored.nodes[0].operation,op);
 assert.throws(()=>normalizeComposition({...p.materialComposition,nodes:[{id:'gas',operation:{...op,selector:{...op.selector,projection:'Rgb'}}}]},p));
});


test('S236 Geometry Attribute Host authoring lifecycle uses one exact selector and transactional history',async()=>{
 let reject=false,seen;const f=await hostFixture(async(n,a)=>{if(n==='rw_material_composition_pcs_transaction')return fakePcsReceipt(a,completeMock(a));if(n==='rw_material_composition_validate'){seen=structuredClone(a.project);if(reject)throw Error('GAS_ATTRIBUTE_UNAVAILABLE');return {schema:'rw.materialComposition.candidate/2',accepted:true};}if(n==='rw_uss_prepare_candidate')return accepted;});
 try{
  const op={operator:'source.geometryAttribute@1',selector:{uid:'paint',domain:'Corner',projection:'Red'}};
  const inserted=await f.send('compositionEdit',{action:{kind:'insert',operation:op,position:[10,20]}});assert.equal(inserted.ok,true,JSON.stringify(inserted));
  const edge={from:{node:compositionKey(inserted.nodeId),port:'value'},to:{node:materialKey(f.c.id),port:'specular_roughness'}};
  assert.equal((await f.send('compositionEdit',{action:{kind:'connect',edge,replace:true}})).ok,true);
  const before=f.store.exportProjectState();reject=true;assert.equal((await f.send('assign',{id:f.c.id,selection:['body']})).ok,false);assert.deepEqual(f.store.exportProjectState(),before);
  reject=false;assert.equal((await f.send('assign',{id:f.c.id,selection:['body']})).ok,true);const after=f.store.exportProjectState();
  assert.deepEqual(seen.materialComposition.nodes.find(n=>n.id===inserted.nodeId).operation,op);
  assert.deepEqual(normalizeComposition(JSON.parse(JSON.stringify(after.materialComposition)),after).nodes.find(n=>n.id===inserted.nodeId).operation,op);
  reject=true;assert.equal((await f.send('undoOptical')).ok,false);assert.deepEqual(f.store.exportProjectState(),after);
  reject=false;assert.equal((await f.send('undoOptical')).ok,true);assert.deepEqual(f.store.exportProjectState(),before);
  assert.equal((await f.send('redoOptical')).ok,true);assert.deepEqual(f.store.exportProjectState(),after);
 }finally{await f.host.dispose();}
});
