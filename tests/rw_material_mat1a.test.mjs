import {test} from 'node:test';
import {createMaterialEditor} from '../ui/material_editor.js';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {BUILTIN_PREVIEW_MATERIALS,createPreviewMaterialStore,hexToLinear} from '../ui/preview_materials.js';
import {createPreviewLightingStore} from '../ui/preview_lighting.js';
import {createNativeBeautyAppearance} from '../ui/native_beauty_bridge.js';
import {canonicalCarrier,projectSurface} from '../ui/material_definition.js';
import {validateNativeBeautyAppearance} from '../ui/renderer/native_beauty_input.js';
const catalog=JSON.parse(readFileSync(new URL('../engine/rw_material_system/resources/builtin_surface_v2.json',import.meta.url),'utf8'));
test('module is single builtin catalog source; immutable projection and stable old IDs',()=>{
 assert.equal(typeof createMaterialEditor,'function'); // Link the complete editor module tree in DEV as well.
 assert.deepEqual(BUILTIN_PREVIEW_MATERIALS,catalog.map(canonicalCarrier)); assert.equal(catalog.length,44);
 const ids=['default-neutral','steel-satin','steel-polished','steel-blasted','aluminum','aluminum-anodized','titanium','brass','copper','black-oxide','paint-red','paint-white','paint-graphite','plastic-abs','plastic-pom','rubber','ceramic','clay','matcap-dark'];
 assert.deepEqual(catalog.slice(0,19).map(m=>m.id),ids.map(id=>'builtin:'+id));
 assert.equal(new Set(catalog.map(m=>m.id)).size,catalog.length);
 assert(Object.isFrozen(BUILTIN_PREVIEW_MATERIALS));assert(BUILTIN_PREVIEW_MATERIALS.every(Object.isFrozen));
});
test('expanded canonical library and existing native packet budget; old uncalibrated panel is not emission',()=>{
 const store=createPreviewMaterialStore();const lighting=createPreviewLightingStore();
 for(let i=0;i<128;i++) store.createUser({name:'Custom '+i,color:'#abcdef'});
 store.assign(['body'],'builtin:emissive-warm');
 const appearance=validateNativeBeautyAppearance(createNativeBeautyAppearance(lighting,store));
 assert.equal(appearance.materials.length,172);
 const m=appearance.materials.find(m=>m.id==='builtin:emissive-warm');
 assert.equal(m.emissionStrength??0,0);assert.deepEqual(m.baseColorLinear,projectSurface(catalog.find(x=>x.id===m.id).surface).baseColorLinear);
 assert.equal(store.materialFor('body').id,'builtin:emissive-warm');
 assert.throws(()=>store.editUser('builtin:emissive-warm',{roughness:.2}));
});

test('S173 independent emission color survives persistence, duplicate and native transport; INHERIT is absent',async()=>{
 const {exportProjectAppearance,normalizeProjectAppearance}=await import('../ui/project_appearance.js');
 const {applyMaterialIntent,materialAuthorityStamp}=await import('../ui/material_window/host.js');
 const store=createPreviewMaterialStore(),lighting=createPreviewLightingStore();
 const m=store.createUser({name:'Emitter',color:'#ff0000',emissionStrength:4,emissionColor:'#00FF80'});
 const saved=exportProjectAppearance(store,lighting,[]);assert.equal(saved.contract,'rw.kernel.max.appearance/1.0');
 assert.equal(saved.userMaterials[0].emissionColor,'#00ff80');assert(!saved.textureDrafts);
 const fresh=createPreviewMaterialStore();fresh.loadProjectState(normalizeProjectAppearance(JSON.parse(JSON.stringify(saved))));
 assert.deepEqual(exportProjectAppearance(fresh,lighting,[]),saved);
 const copy=fresh.createUser(fresh.resolve(m.id));fresh.editUser(m.id,{color:'#0000ff',emissionColor:'#000000'});
 const wire=validateNativeBeautyAppearance(createNativeBeautyAppearance(lighting,fresh)).materials;
 assert.deepEqual(wire.find(x=>x.id===m.id).emissionColorLinear,[0,0,0]);
 assert.deepEqual(wire.find(x=>x.id===copy.id).emissionColorLinear,hexToLinear('#00ff80'));
 const stamp=materialAuthorityStamp(fresh,1,[]);
 applyMaterialIntent(fresh,{kind:'edit',id:m.id,stamp,changes:{emissionColor:null}},{stamp,selection:[]});
 assert(!Object.hasOwn(fresh.resolve(m.id),'emissionColor'));
 assert(!Object.hasOwn(createNativeBeautyAppearance(lighting,fresh).materials.find(x=>x.id===m.id),'emissionColorLinear'));
 for(const invalid of [null,'red','#zzzzzz',3]){const bad=structuredClone(saved);bad.userMaterials[0].emissionColor=invalid;assert.throws(()=>normalizeProjectAppearance(bad));}
 assert.throws(()=>normalizeProjectAppearance({...saved,contract:'rw.kernel.max.appearance/0.5'}));
 for(const invalid of [null,[0,1],[0,0,2],[0,0,NaN]]){const bad=createNativeBeautyAppearance(lighting,store);bad.materials.at(-1).emissionColorLinear=invalid;assert.throws(()=>validateNativeBeautyAppearance(bad));}
});

// Editor command/context contract: both entrypoints use the same owner.
test('editor commands own local mutations and invalidate old selection guards',async()=>{
 const {createEditorContext}=await import('../ui/material_editor/editor_context.js');
 const {createEditorCommands}=await import('../ui/material_editor/editor_commands.js');
 const store=createPreviewMaterialStore(),context=createEditorContext(store),effects=[];
 const view=Object.fromEntries(['redraw','setBusy','customCategory','drawCategories','invalidatePreview','syncPreview','draft','optimistic','localEdit','afterEdit'].map(k=>[k,(...args)=>{effects.push([k,...args]);return true;}]));
 const commands=createEditorCommands(store,context,{getSelection:()=>['obj-a'],remoteIntent:null,remotePreview:()=>{},onChange:()=>{},onLibraryChange:()=>{},message:()=>{},view});
 const builtin=context.id,old=commands.guard();commands.changeMaterial({roughness:.61});const id=context.id;
 assert.notEqual(id,builtin);assert.equal(store.resolve(id).roughness,.61);assert(!old());assert.equal(store.resolve(builtin).id,builtin);
 commands.apply();assert.equal(store.assignedId('obj-a'),id);commands.clear();assert.notEqual(store.assignedId('obj-a'),id);
 commands.duplicate();const copy=context.id;assert.notEqual(copy,id);commands.remove();assert(!store.resolve(copy));assert.equal(context.id,builtin);
 const captured=commands.guard();commands.redraw();assert(!captured());const hidden=commands.guard();commands.suspend();assert(!hidden());const final=commands.guard();commands.dispose();assert(!final());assert.equal(commands.select(id),false);
});
test('editor remote commands are single flight; delayed replies never change a newer selection or disposed view',async()=>{
 const {createEditorContext}=await import('../ui/material_editor/editor_context.js');
 const {createEditorCommands}=await import('../ui/material_editor/editor_commands.js');
 const store=createPreviewMaterialStore(),context=createEditorContext(store),a=store.createUser({name:'A'}),b=store.createUser({name:'B'}),effects=[],sent=[];
 const view=Object.fromEntries(['redraw','setBusy','customCategory','drawCategories','invalidatePreview','syncPreview','draft','optimistic','localEdit','afterEdit'].map(k=>[k,(...args)=>{effects.push([k,...args]);return true;}]));
 let reply;const commands=createEditorCommands(store,context,{getSelection:()=>[],remoteIntent:payload=>{sent.push(payload);return new Promise(resolve=>{reply=resolve;});},remotePreview:()=>{},onChange:()=>assert.fail('remote local write'),onLibraryChange:()=>assert.fail('remote local write'),message:()=>{},view});
 commands.select(a.id);const guard=commands.guard(),p=commands.performRemote('duplicate');assert(commands.busy);assert(!guard());commands.changeMaterial({roughness:.8});await commands.performRemote('delete');assert.equal(sent.length,1);
 commands.select(b.id);reply({id:a.id});await p;assert.equal(context.id,b.id);assert(!commands.busy);assert(!guard());
 const q=commands.performRemote('duplicate');commands.dispose();const count=effects.length;reply({id:a.id});await q;assert.equal(effects.length,count);assert.equal(context.id,b.id);assert.equal(store.resolve(a.id).name,'A');
});

test('workspace lifecycle is exclusive, lazy and preserves initialized views across hide/show',async()=>{
 const {createWorkspaceRegistry}=await import('../ui/material_editor/workspace_registry.js');
 const events=[],entries=['parameters','textures','graph'].map(id=>({id,create(){events.push('create:'+id);return Object.fromEntries(['resume','suspend','dispose'].map(op=>[op,()=>events.push(op+':'+id)]));}}));
 const r=createWorkspaceRegistry(entries,{onActivate:id=>events.push('activate:'+id)});
 assert.deepEqual(events,['create:parameters','activate:parameters']);r.show();r.show();assert(r.isRunning('parameters'));
 assert(r.activate('textures'));assert(!r.isRunning('parameters'));assert(r.isRunning('textures'));r.hide();r.hide();assert(!r.isRunning('textures'));assert(r.activate('graph'));assert(!r.isRunning('graph'));r.show();r.activate('parameters');assert(r.isRunning('parameters'));assert(!r.activate('invalid'));r.dispose();r.show();assert(!r.activate('graph'));
 assert.deepEqual(events,['create:parameters','activate:parameters','resume:parameters','create:textures','suspend:parameters','activate:textures','resume:textures','suspend:textures','create:graph','activate:graph','resume:graph','suspend:graph','activate:parameters','resume:parameters','suspend:parameters','dispose:parameters','dispose:textures','dispose:graph']);
});

test('workspace column preferences are independent and preserve legacy Parameters key',async()=>{
 const {createMaterialWorkspaceColumns,MATERIAL_COLUMN_LAYOUT_KEY}=await import('../ui/material_workspace_columns.js');
 const saved=new Map(),storage={getItem:k=>saved.get(k),setItem:(k,v)=>saved.set(k,v)};
 function host(){const listeners=new Map(),grip={dataset:{column:'library'},addEventListener:(n,fn)=>listeners.set(n,fn),removeEventListener:n=>listeners.delete(n)};return {style:{},getBoundingClientRect:()=>({width:1200}),querySelectorAll:()=>[grip],key(key){listeners.get('keydown')({key,currentTarget:grip,preventDefault(){},stopPropagation(){}});}};}
 const a=host(),b=host(),key='rw.kernel.max.material.columns.textures.v1',defaults={library:.25,properties:.27};
 const p=createMaterialWorkspaceColumns(a,{storage}),t=createMaterialWorkspaceColumns(b,{storage,key,defaults});
 a.key('ArrowRight');const before=a.style.gridTemplateColumns;b.key('ArrowLeft');const changed=b.style.gridTemplateColumns;
 assert(saved.has(MATERIAL_COLUMN_LAYOUT_KEY));assert(saved.has(key));assert.notEqual(saved.get(key),saved.get(MATERIAL_COLUMN_LAYOUT_KEY));assert.equal(a.style.gridTemplateColumns,before);
 t.dispose();const restored=host(),t2=createMaterialWorkspaceColumns(restored,{storage,key,defaults});assert.equal(restored.style.gridTemplateColumns,changed);restored.key('Home');assert.deepEqual(JSON.parse(saved.get(key)),defaults);assert.equal(a.style.gridTemplateColumns,before);p.dispose();t2.dispose();
});

// S151: canonical anisotropy does not select the bounded optical route.
test('canonical anisotropic base and coat retain independent opaque tangents',()=>{
 const p={contract:'rw.pbr.surface/2',properties:{specular_roughness:.4,specular_roughness_anisotropy:.8,coat_weight:.5,coat_roughness_anisotropy:.6,geometry_tangent:{frame:'explicit-world-direction',value:[1,0,0]},geometry_coat_tangent:{frame:'explicit-world-direction',value:[0,1,0]}},groupModes:{}};
 const projected=projectSurface(p);assert.equal(projected.target,'BASE_CARRIER');assert.deepEqual(projected.surface,p);assert.equal(projected.opticalProfile,undefined);
 const other=structuredClone(p);other.properties.geometry_coat_normal={frame:'explicit-world-direction',value:[0,0,1]};assert.equal(projectSurface(other).target,'RAW107');
});
