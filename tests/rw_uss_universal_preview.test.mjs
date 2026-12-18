import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {createPreviewMaterialStore} from '../ui/preview_materials.js';
import {createEditorServices} from '../ui/material_editor/editor_services.js';
import {MATERIAL_WORKSPACES} from '../ui/material_editor/shell.js';
import {createWorkspaceRegistry} from '../ui/material_editor/workspace_registry.js';
import {UNIVERSAL_PREVIEW_SHAPES,createUniversal3DViewer} from '../ui/material_editor/components/universal_3d_viewer.js';
import {createMaterialPreview} from '../ui/material_editor/components/material_preview.js';
import {DEFAULT_LIGHTING} from '../ui/preview_lighting.js';
import {generatorLibraryCommandGroups} from '../ui/material_editor/components/generator_library_toolbar.js';
const read=p=>readFileSync(new URL('../'+p,import.meta.url),'utf8');
const tick=()=>new Promise(r=>setImmediate(r));
const material={color:'#aabbcc',metallic:.5,roughness:.5,clearcoat:0};
const frame=i=>({contract:'rw.material-preview/0.1',width:i.width,height:i.height,rgbaBase64:Buffer.alloc(i.width*i.height*4).toString('base64')});
test('editor command authority operates before Parameters mounts and after its view detaches',async()=>{
 const store=createPreviewMaterialStore(),m=store.createUser({name:'Shared service'}),sent=[],events=[];
 const services=createEditorServices(store,{remoteIntent:async q=>{sent.push(q);return {id:m.id,updatedInstances:2};}},{refresh:()=>events.push('refresh'),busy:x=>events.push(x)});
 try{assert(services.commands.select(m.id));const result=await services.commands.performRemote('propagateGeneratorSource',{definitionId:'graph_1',expectedRevision:'exact'});assert.equal(result.updatedInstances,2);assert.equal(sent[0].id,m.id);assert.equal(sent[0].expectedRevision,'exact');assert.deepEqual(events.slice(-3),[true,false,'refresh']);let count=0;const detach=services.attachParametersView({redraw:()=>count++});services.commands.redraw();assert.equal(count,1);detach();services.commands.redraw();assert.equal(count,1);assert.equal(services.context.id,m.id);}
 finally{services.dispose();}
});
test('six actual workspace descriptors have one running lifecycle and independent lazy creation',()=>{
 const ids=['parameters','textures','tools','procedural','textureGraph','graph'];assert.deepEqual(MATERIAL_WORKSPACES.map(d=>d.id),ids);const events=[],running=new Set();
 const r=createWorkspaceRegistry(MATERIAL_WORKSPACES.map(d=>({id:d.id,create(){events.push('create:'+d.id);return {resume(){assert.equal(running.size,0);running.add(d.id);},suspend(){assert(running.delete(d.id));},dispose(){events.push('dispose:'+d.id);}};}})));
 r.show();for(const id of ids){assert(r.activate(id));assert.deepEqual([...running],[id]);}r.hide();assert.equal(running.size,0);r.show();assert.deepEqual([...running],['graph']);r.dispose();assert.equal(running.size,0);for(const id of ids){assert.equal(events.filter(x=>x==='create:'+id).length,1);assert.equal(events.filter(x=>x==='dispose:'+id).length,1);}
 const facade=read('ui/material_editor.js'),runtime=read('ui/material_editor/editor_runtime.js'),textures=read('ui/material_editor/textures_workspace.js');assert.match(facade,/return createEditorRuntime\(store,options\)/);assert.doesNotMatch(runtime,/parameter\.commands|parameters\)\.commands/);assert.doesNotMatch(textures,/createProceduralPreview|textureTaskChanged/);assert.match(runtime,/procedural:root=>remember\('procedural',createGeneratorLibraryWorkspace/);
});
test('universal viewer uses same shape controls and rejects obsolete frames across scene and authored source modes',async()=>{
 const oldDoc=globalThis.document,oldImage=globalThis.ImageData,paint=[],calls=[];
 class N{constructor(tag){this.tagName=tag;this.children=[];this.dataset={};this.attrs={};this.classList={toggle(){}};this.clientWidth=128;this.clientHeight=128;this.listeners={};}append(...xs){this.children.push(...xs);}setAttribute(k,v){this.attrs[k]=v;}addEventListener(k,f){this.listeners[k]=f;}getContext(){return {putImageData:()=>paint.push(1)};}remove(){}}
 globalThis.document={createElement:tag=>new N(tag)};globalThis.ImageData=class{};
 let mapping=null;const viewer=createUniversal3DViewer({initialShape:'plane',getLighting:()=>DEFAULT_LIGHTING,getMapping:()=>mapping,invoke:(_,{input})=>new Promise(resolve=>calls.push({input,resolve}))});
 try{assert.deepEqual(UNIVERSAL_PREVIEW_SHAPES.map(s=>s[0]),['plane','slab','box','cylinder','sphere','relay']);assert.equal(viewer.shapes.children.length,6);assert.equal(viewer.shapes.children[0].attrs['aria-pressed'],'true');viewer.renderer.setVisible(true);viewer.renderer.setMaterial(material);assert.equal(calls[0].input.shape,'plane');assert.equal(calls[0].input.previewMapping,undefined);mapping='single';viewer.select('slab');calls[0].resolve(frame(calls[0].input));await tick();assert.equal(paint.length,0);assert.equal(calls[1].input.shape,'slab');assert.equal(calls[1].input.previewMapping,'single');calls[1].resolve(frame(calls[1].input));await tick();assert.equal(paint.length,1);assert.equal(viewer.shapes.children[1].attrs['aria-pressed'],'true');viewer.select('relay');assert.equal(calls[2].input.shape,'relay');calls[2].resolve(frame(calls[2].input));await tick();assert.equal(paint.length,2);assert.equal(viewer.shapes.children[5].attrs['aria-pressed'],'true');assert.throws(()=>viewer.select('invalid'),/SHAPE_UNKNOWN/);}
 finally{viewer.dispose();globalThis.document=oldDoc;globalThis.ImageData=oldImage;}
});
test('Library is audition-only except explicit Use and catalog management; Construction retains export',()=>{
 for(const scope of ['SYSTEM','MY GENERATORS']){const actions=generatorLibraryCommandGroups({scope,document:scope==='MY GENERATORS',recipe:true,published:true,liveUse:true}).flat().map(x=>x.id);assert(actions.includes('recipe.use'));for(const id of ['recipe.save','recipe.saveAs','recipe.undo','recipe.redo'])assert(!actions.includes(id));}
 const lib=read('ui/material_editor/components/procedural_preview.js'),graph=read('ui/texture_graph/workspace.js');assert.doesNotMatch(lib,/authoring\.acquire|rw_pt_production_bake|mountUnifiedOutput/);assert.match(lib,/function editSavedDocument[\s\S]*?draft:structuredClone\(d.draft\)/);assert.match(lib,/function useGenerator[\s\S]*?await onUse\(candidate\)/);assert.doesNotMatch(lib,/function useGenerator[\s\S]*?connectGenerator\(/);assert.match(lib,/restoreOnly:false,eagerRestore:false/);assert.match(graph,/mountUnifiedOutput\(productionHost,/);assert.match(graph,/onPropagate/);assert.match(graph,/services\/preview_contract.js/);
});
test('interactive native adapters share a session-scoped resident source cache and distinct exact keys',()=>{
 const host=read('src-tauri/src/rw08_material_preview.rs');for(const key of ['static:','audition:','procedural:','saved:','edit:'])assert(host.includes(key));assert.equal((host.match(/=prepare_resident_source\(/g)||[]).length,4);assert.equal((host.match(/=prepare_resident_source_data\(client\.as_ref\(\),format!\("procedural:/g)||[]).length,1);assert.match(host,/fn prepare_resident_source\([^\n]+\{[\s\S]*?prepare_resident_source_data\(client,cache_request/);assert.match(host,/client.map\(Arc::downgrade\)/);assert.match(host,/d.request==cache_request/);assert.match(host,/a.ptr_eq\(b\)/);assert.match(host,/if !hit\{[\s\S]*?let material=prepare\(\)\?/);assert.match(host,/fn render_resident_source[\s\S]*?new_resident_preview[\s\S]*?native::render_resident/);assert.match(host,/matches!\(input.request_class,PreviewRequestClass::Interactive\)/);assert.doesNotMatch(host,/static DRAFT:Mutex/);
 const a=read('ui/material_editor/components/material_preview.js'),b=read('ui/material_editor/components/texture_pbr_preview.js');for(const code of [a,b])assert.match(code,/createUniversal3DViewer/);assert.doesNotMatch(a,/getMapping:/);assert.match(b,/getMapping:\(\)=>mapping/);
});

test('S236 foreground Preview invalidates a pending assigned-scene frame when only authority changes',async()=>{
 const oldDoc=globalThis.document,oldImage=globalThis.ImageData,paint=[],calls=[],errors=[];let clears=0;
 class N{constructor(tag){this.tagName=tag;this.children=[];this.dataset={};this.attrs={};this.classList={toggle(){},add(){},remove(){}};this.clientWidth=128;this.clientHeight=128;this.listeners={};}
  append(...xs){this.children.push(...xs);}setAttribute(k,v){this.attrs[k]=v;}addEventListener(k,f){this.listeners[k]=f;}getContext(){return {putImageData:()=>paint.push(1),clearRect:()=>clears++};}remove(){}
  querySelector(q){return q==='header'?this.header:this.label;}}
 globalThis.document={createElement:tag=>new N(tag)};globalThis.ImageData=class{};
 const section=new N('section');section.header=new N('header');section.label=new N('span');let revision='scene-A',graph=true;
 const m={...material,id:'user:fixture'},materialComposition={edges:[{to:{node:'material/user:fixture'}}]};
 const preview=createMaterialPreview(section,{getLighting:()=>DEFAULT_LIGHTING,getDrafts:()=>({assets:[],bindings:[],...(graph?{materialComposition,compositionProject:{userMaterials:[m],assignments:{},materialComposition}}:{})}),getContextRevision:()=>revision,onInteraction(){},message:e=>errors.push(e),invoke:(_,{input})=>new Promise(resolve=>calls.push({input,resolve}))});
 try{preview.setVisible(true);preview.sync(m);assert.equal(calls.length,1);assert.equal(calls[0].input.compositionPreview.materialId,m.id);const initialClears=clears;
  revision='scene-B';preview.sync(m);assert(clears>initialClears);calls[0].resolve(frame(calls[0].input));await tick();assert.equal(paint.length,0);assert.equal(calls.length,2);
  calls[1].resolve({...frame(calls[1].input),sourceRepresentation:'GAS_ASSIGNED_GEOMETRY'});await tick();assert.equal(paint.length,1);preview.sync(m);assert.equal(calls.length,2);
  graph=false;preview.sync(m);assert.equal(calls.length,3);calls[2].resolve(frame(calls[2].input));await tick();revision='scene-C';preview.sync(m);assert.equal(calls.length,3);assert.equal(paint.length,2);assert.deepEqual(errors,[]);
 }finally{preview.dispose();globalThis.document=oldDoc;globalThis.ImageData=oldImage;}
});
