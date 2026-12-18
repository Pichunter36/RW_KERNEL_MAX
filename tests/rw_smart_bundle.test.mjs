import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {createSmartSurface,normalizeOpticalProfile,SMART_SURFACE_CONTRACT} from '../ui/material_optical_profile.js';
const read=p=>readFileSync(new URL('../'+p,import.meta.url),'utf8');
test('D27 sparse authoring retains absence, zero, false and group mode without filling defaults',()=>{
 const p={contract:SMART_SURFACE_CONTRACT,properties:{transmission_weight:0,geometry_thin_walled:false},groupModes:{Transmission:'OFF'}};
 assert.deepEqual(normalizeOpticalProfile(p),p);assert.notEqual(normalizeOpticalProfile(p),p);assert.equal(Object.hasOwn(normalizeOpticalProfile(p).properties,'base_color'),false);assert.deepEqual(createSmartSurface().properties,{specular_roughness:0});
 assert.throws(()=>normalizeOpticalProfile({...p,groupModes:{Transmission:'MAYBE'}}));assert.throws(()=>normalizeOpticalProfile({...p,properties:{transmission_weight:NaN}}));
});
test('pinned normative defaults have exactly the NodeDef property census',()=>{
 const defaults=JSON.parse(read('engine/rw_material_system/resources/pbr_defaults_1_1_2.json'));
 const xml=read('doc/references/openpbr_1_1_2/open_pbr_surface.mtlx');const block=xml.match(/<nodedef\b[^>]*name="ND_open_pbr_surface_surfaceshader"[\s\S]*?<\/nodedef>/)[0];
 const names=[...block.matchAll(/<input\s+name="([^"]+)"/g)].map(m=>m[1]);assert.equal(names.length,41);assert.deepEqual(Object.keys(defaults).sort(),names.sort());assert.equal(defaults.transmission_depth,0);assert.equal(defaults.subsurface_radius,10);assert.equal(defaults.specular_roughness,.3);assert.deepEqual(defaults.geometry_normal,{context:'Nworld'});
});
test('new Surface editor uses native registry projection and explicit admission',()=>{
 const ui=read('ui/material_editor/components/smart_surface_editor.js');assert.match(ui,/invoke\('rw_smart_surface_inspect'/);assert.match(ui,/r\.registry\.entries/);assert.match(ui,/r\.surface\.effective/);assert.match(ui,/if\(!r\.admission\.admitted\)/);assert.doesNotMatch(ui,/Apply Surface/);assert.match(ui,/delete draft\.properties\[k\]/);assert.match(read('src-tauri/src/main.rs'),/material_composition_host::rw_smart_surface_inspect/);
});
test('D27 current bridge keeps target admission separate from semantic resolution',()=>{
 const native=read('engine/rw_material_system/src/smart_bundle.rs');assert.match(native,/pub fn resolve_surface/);assert.match(native,/pub fn project_raw107/);assert.match(native,/Provenance::ForcedOff/);assert.match(native,/SMART_ACTIVE_SOURCE_INVALID/);assert.match(native,/SMART_BLEND_UNQUALIFIED/);const compiler=read('engine/rw_texture_compiler/src/authoring_graph.rs'),preparation=read('engine/rw_material_system/src/property_pipeline.rs');assert.match(compiler,/property_pipeline::prepare_surface_with_physical_ranges\(input.profile,input.plan,input.bindings,ranges.get\(id\)/);assert.match(preparation,/Entry::map_ir\(key,plan,root\)/);assert.match(preparation,/PreparedSurface::from_resolved\(&smart_bundle::resolve_surface\(&input\)\?\)/);assert.match(compiler,/let staged_owners=std::sync::Arc::new\(table\)/);assert.match(compiler,/staged_owners\.validate_projection\(&maps,images.len\(\),execution.as_ref\(\)\)/);assert.match(read('src-tauri/src/material_composition_host.rs'),/Candidate::Present\(Entry::constant/);
});

import {emptySurface,projectSurface,canonicalCarrier,assertCanonicalCarrier,materialBaseColorLinear} from '../ui/material_definition.js';
import {createPreviewMaterialStore,BUILTIN_PREVIEW_MATERIALS,DEFAULT_PREVIEW_MATERIAL_ID} from '../ui/preview_materials.js';
import {normalizeProjectAppearance,exportProjectAppearance} from '../ui/project_appearance.js';
import {createPreviewLightingStore} from '../ui/preview_lighting.js';
test('ONE MATERIAL CONTRACT: all 44 SYSTEM presets use Surface and default/new are sparse',()=>{
 assert.equal(BUILTIN_PREVIEW_MATERIALS.length,44);for(const row of BUILTIN_PREVIEW_MATERIALS){assert.equal(row.surface.contract,SMART_SURFACE_CONTRACT);assertCanonicalCarrier(row);assert.equal(projectSurface(row.surface).target,'BASE_CARRIER');}
 const s=createPreviewMaterialStore();const neutral=s.resolve(DEFAULT_PREVIEW_MATERIAL_ID);assert.deepEqual(neutral.surface,emptySurface());assert.deepEqual(materialBaseColorLinear(neutral),[.8,.8,.8]);assert.equal(neutral.roughness,.3);
 const a=s.createUser({name:'New'});assert.deepEqual(a.surface,emptySurface());const metal=BUILTIN_PREVIEW_MATERIALS.find(m=>m.metallic===1);const b=s.createUser({...metal,name:'Copy'});assert.deepEqual(b.surface,metal.surface);s.editUser(b.id,{roughness:.27});assert.equal(s.resolve(b.id).surface.properties.specular_roughness,.27);assert.notEqual(s.resolve(metal.id).roughness,.27);
});
test('Surface carrier uses effective values, OFF and exact linear color, not mere presence',()=>{
 const s=emptySurface();s.properties.base_color=[.123456,.234567,.345678];s.properties.transmission_color=[.1,.2,.3];assert.equal(projectSurface(s).target,'BASE_CARRIER');s.properties.transmission_weight=1;assert.equal(projectSurface(s).target,'RAW107');s.groupModes.Transmission='OFF';assert.equal(projectSurface(s).target,'BASE_CARRIER');const row=canonicalCarrier({id:'user:a',name:'A',category:'Scene',surface:s});assert.deepEqual(materialBaseColorLinear(row),s.properties.base_color);assert.throws(()=>assertCanonicalCarrier({...row,roughness:.9}),/MISMATCH/);assertCanonicalCarrier({...row,surface:{groupModes:s.groupModes,properties:s.properties,contract:s.contract}});
});
test('sparse persisted Surface rehydrates working projection without storing defaults',()=>{
 const s=createPreviewMaterialStore(),l=createPreviewLightingStore(),m=s.createUser({name:'A'});const p=exportProjectAppearance(s,l,[]);const row=p.userMaterials[0];const disk={...p,userMaterials:[{id:m.id,name:m.name,category:m.category,surface:m.surface}]};assert.deepEqual(normalizeProjectAppearance(disk,[]),p);assert.deepEqual(row.surface.properties,{});assert.throws(()=>normalizeProjectAppearance({...p,userMaterials:[{...row,roughness:.99}]},[]),/MISMATCH/);assert.match(read('src-tauri/src/rw_pilot_session.rs'),/material_definition::sparse_appearance\(&appearance\)/);assert.match(read('src-tauri/src/material_workspace_persistence.rs'),/material_definition::hydrate_appearance/);
});

// UI state is separate from Surface; exercise the real editor with a mock DOM
// and native receipt (not a browser layout or native/GPU qualification).
import {surfaceEditor,createSurfaceViewState} from '../ui/material_editor/components/smart_surface_editor.js';
class SurfaceNode {
 constructor(tag){this.tagName=tag.toUpperCase();this.children=[];this.dataset={};this.attributes={};this.events={};this.hidden=false;this.disabled=false;this.className='';this.value='';this.textContent='';this.classList={add:(...c)=>{this.className=[...new Set([...this.className.split(/\s+/),...c])].join(' ')},remove:c=>{this.className=this.className.split(/\s+/).filter(x=>x!==c).join(' ')},contains:c=>this.className.split(/\s+/).includes(c),toggle:(c,on)=>{if(on)this.classList.add(c);else this.classList.remove(c);}};}
 get isConnected(){return true;} append(...nodes){this.children.push(...nodes);} replaceChildren(...nodes){this.children=[...nodes];} setAttribute(k,v){this.attributes[k]=v;} getAttribute(k){return this.attributes[k]??null;} addEventListener(k,fn){(this.events[k]??=[]).push(fn);} fire(k){for(const f of this.events[k]??[])f({preventDefault(){},stopPropagation(){}});} click(){if(!this.disabled)this.fire('click');} contains(n){return n===this||this.children.some(c=>c.contains(n));} focus(){} querySelectorAll(){return this.children.flatMap(n=>[n,...n.querySelectorAll()]);} querySelector(s){return this.querySelectorAll().find(n=>n.tagName==='INPUT'&&s.includes(n.type))??null;}
}
test('Surface compact inspector retains sparse draft, disclosure, modes and read-only state',async()=>{
 const old=globalThis.document;globalThis.document={createElement:t=>new SurfaceNode(t),activeElement:null};
 try{
 const p=emptySurface(),view=createSurfaceViewState(),calls=[],commits=[];
 const entries=[['base_weight','Base','unit',1],['base_color','Base','reflectance_rgb',[.8,.8,.8]],['base_metalness','Base','unit',0],['specular_roughness','Specular','unit',.3],['specular_ior','Specular','positive',1.5],['transmission_weight','Transmission','unit',0],['transmission_color','Transmission','reflectance_rgb',[1,1,1]]].map(([id,group,kind,value])=>({descriptor:{id,group,kind,unit:Array.isArray(value)?'linear-srgb':'1'},default:{value},ratePolicy:'Surface'}));
 const invoke=async(_,args)=>{const a=args.profile;calls.push(structuredClone(a));const mode=a.groupModes.Transmission??'AUTO';return {schema:'rw.smartSurface.inspect/1',registry:{entries},surface:{effective:entries.map(e=>({semantic:e.descriptor.id,provenance:Object.hasOwn(a.properties,e.descriptor.id)?'LOCAL':'DEFAULT'})),properties:{entries:Object.keys(a.properties)},groups:{Transmission:{mode,available:mode!=='AUTO',featureMayBeActive:false}}},admission:{target:'BASE_CARRIER',admitted:true}};};
 const box=surfaceEditor({id:'user:a',surface:p},c=>commits.push(c),()=>{},new Set(),invoke,{view});const tick=()=>new Promise(r=>setImmediate(r));await tick();
 const all=()=>box.querySelectorAll(),button=n=>all().find(e=>e.getAttribute('aria-label')===n),row=k=>all().find(e=>e.dataset.semantic===k);
 assert.equal(all().filter(e=>e.dataset.semantic).length,4);assert.equal(button('Apply Surface'),undefined);assert.equal(row('transmission_weight'),undefined);assert.equal(row('base_weight'),undefined);
 button('Advanced base').click();assert.ok(row('base_weight'));button('Base Color details').click();assert.equal(row('base_color').querySelectorAll().filter(e=>e.type==='number').length,3);
 const n=row('base_metalness').querySelectorAll().find(e=>e.type==='number');n.value='0.42';n.fire('change');await tick();assert.deepEqual(calls.at(-1).properties,{base_metalness:.42});assert.ok(row('base_weight'));assert.equal(button('Apply Surface'),undefined);assert.deepEqual(commits.at(-1).surface.properties,{base_metalness:.42});
 button('Base Metalness: use receiver default').click();await tick();assert.deepEqual(calls.at(-1).properties,{});button('Transmission: ON').click();await tick();assert.ok(row('transmission_weight'));assert.deepEqual(calls.at(-1).properties,{});assert.equal(calls.at(-1).groupModes.Transmission,'ON');
 button('Transmission: OFF').click();await tick();assert.equal(button('Transmission: OFF').getAttribute('aria-pressed'),'true');
 const search=all().find(e=>e.type==='search');search.value='transmission_color';search.fire('input');assert.equal(all().filter(e=>e.dataset.semantic).length,1);search.value='';search.fire('input');button('Collapse all groups').click();assert.equal(all().filter(e=>e.dataset.semantic).length,0);button('Expand all groups').click();assert.equal(all().filter(e=>e.dataset.semantic).length,entries.length);
 const system=surfaceEditor({id:'builtin:a',surface:p},()=>{},()=>{},false,invoke);await tick();assert.equal(system.querySelectorAll().find(e=>e.type==='color').disabled,true);assert.equal(system.querySelectorAll().find(e=>e.getAttribute('aria-label')==='Transmission: ON').disabled,true);
 }finally{if(old===undefined)delete globalThis.document;else globalThis.document=old;}
});

function liveReceipt(profile,{graphSources,unread=[],invalid=false}={}){
 const entries=[['base_color','Base','reflectance_rgb',[.8,.8,.8]],['base_metalness','Base','unit',0],['specular_roughness','Specular','unit',.3],['specular_ior','Specular','positive',1.5],['transmission_weight','Transmission','unit',0]].map(([id,group,kind,value])=>({descriptor:{id,group,kind,unit:Array.isArray(value)?'linear-srgb':'1'},default:{value},ratePolicy:'Surface'}));
 const mode=profile.groupModes.Transmission??'AUTO';const rows=entries.map(e=>{const k=e.descriptor.id;const linked=graphSources?.[k];const value=linked&&k==='base_color'?[.2,.3,.4]:linked&&k==='transmission_weight'?.8:profile.properties[k]??e.default.value;return {semantic:k,provenance:linked??(Object.hasOwn(profile.properties,k)?'LOCAL':'DEFAULT'),source:unread.includes(k)?{kind:'graphValueUnavailable'}:{kind:'constant',value}};});
 return {schema:'rw.smartSurface.inspect/1',registry:{entries},surface:{effective:rows,properties:{entries:Object.keys(profile.properties)},groups:{Transmission:{mode,available:!!graphSources?.transmission_weight||mode!=='AUTO',featureMayBeActive:!!graphSources?.transmission_weight&&mode!=='OFF'}}},admission:{target:'BASE_CARRIER',admitted:!invalid,diagnostic:invalid?'INVALID_TEST_VALUE':null},...(graphSources?{graphSources,graphScope:unread.length?'PARTIAL_READOUT':'UNIFORM_READOUT'}:{})};
}
const surfaceTick=()=>new Promise(r=>setImmediate(r));
const surfaceDelay=ms=>new Promise(r=>setTimeout(r,ms));
test('live Surface gesture coalesces preview, commits once without Apply, cancels and rejects invalid candidates',async()=>{
 const old=globalThis.document;globalThis.document={createElement:t=>new SurfaceNode(t),activeElement:null};
 try{
 const previews=[],commits=[],calls=[];let cancels=0,held=null,valid=true;
 const invoke=async(_,args)=>{const p=structuredClone(args.profile);calls.push(p);if(p.properties.base_metalness===.6)return await new Promise(resolve=>{held=()=>resolve(liveReceipt(p));});return liveReceipt(p,{invalid:p.properties.base_metalness===.9});};
 const box=surfaceEditor({id:'user:a',surface:emptySurface()},c=>commits.push(c),()=>{},new Set(),invoke,{preview:c=>previews.push(c),cancelPreview:()=>cancels++,isCurrent:()=>valid});await surfaceTick();
 const getRange=()=>box.querySelectorAll().find(e=>e.getAttribute('aria-label')==='Base Metalness slider');
 const range=getRange();for(const n of [.1,.2,.3]){range.value=String(n);range.fire('input');}await surfaceDelay(110);assert.equal(previews.length,1);assert.equal(previews[0].surface.properties.base_metalness,.3);assert.equal(commits.length,0);assert.equal(getRange(),range,'gesture DOM must not be replaced');
 range.value='.6';range.fire('input');await surfaceDelay(110);assert.ok(held);range.value='.7';range.fire('input');range.fire('change');held();await surfaceTick();await surfaceTick();assert.equal(previews.length,1,'stale preview receipt must not publish');assert.equal(commits.length,1);assert.equal(commits[0].surface.properties.base_metalness,.7);
 let r=getRange();r.value='.4';r.fire('input');await surfaceDelay(110);assert.equal(previews.at(-1).surface.properties.base_metalness,.4);r.fire('pointercancel');await surfaceTick();assert.ok(cancels>0);assert.equal(commits.length,1);assert.equal(getRange().value,'0.7');
 r=getRange();r.value='.9';r.fire('change');await surfaceTick();assert.equal(commits.length,1);assert.ok(box.querySelectorAll().some(e=>e.textContent==='INVALID_TEST_VALUE'));box.querySelectorAll().find(e=>e.getAttribute('aria-label')==='Discard uncommitted changes').click();await surfaceTick();assert.equal(getRange().value,'0.7');
 r=getRange();r.value='.6';r.fire('change');await surfaceTick();valid=false;held();await surfaceTick();assert.equal(commits.length,1,'stale selection cannot commit');
 }finally{if(old===undefined)delete globalThis.document;else globalThis.document=old;}
});
test('native sparse graph receipt opens advanced groups and locks only actual incoming properties',async()=>{
 const old=globalThis.document;globalThis.document={createElement:t=>new SurfaceNode(t),activeElement:null};
 try{
 const profile=emptySurface(),links={base_color:'BUNDLE',transmission_weight:'BUNDLE'},commits=[];let graphRead=0;
 const invoke=async(_,args)=>liveReceipt(args.profile);
 const box=surfaceEditor({id:'user:a',surface:profile},c=>commits.push(c),()=>{},new Set(['bundle']),invoke,{inspectProfile:async p=>{graphRead++;return liveReceipt(p,{graphSources:links});}});await surfaceTick();
 const row=k=>box.querySelectorAll().find(n=>n.dataset.semantic===k);assert.ok(row('transmission_weight'));assert.equal(row('transmission_weight').querySelectorAll().find(n=>n.type==='number').value,'0.8');assert.equal(row('base_color').querySelectorAll().find(n=>n.type==='color').disabled,true);
 const rough=row('specular_roughness').querySelectorAll().find(n=>n.type==='number');assert.equal(rough.disabled,false);rough.value='.55';rough.fire('change');await surfaceTick();assert.equal(commits.length,1);assert.equal(commits[0].surface.properties.specular_roughness,.55);assert.equal(graphRead,2);
 const partial=surfaceEditor({id:'user:b',surface:profile},()=>{},()=>{},new Set(['bundle']),invoke,{inspectProfile:async p=>liveReceipt(p,{graphSources:{specular_roughness:'BUNDLE'},unread:['specular_roughness']})});await surfaceTick();const partialRow=partial.querySelectorAll().find(n=>n.dataset.semantic==='specular_roughness');assert.ok(partialRow.querySelectorAll().some(n=>n.textContent==='Graph · value not read back'));assert.ok(!partialRow.querySelectorAll().some(n=>n.type==='number'));
 }finally{if(old===undefined)delete globalThis.document;else globalThis.document=old;}
});
import {graphSurfaceInspect} from '../ui/material_editor/components/smart_surface_editor.js';
import {nativeSceneMaterialInput,nativeBaseColorInput} from '../ui/renderer/native_base_color_input.js';
import {validOpticalDraft} from '../ui/material_live_edit.js';
import {createViewportDraftHost} from '../ui/material_viewport_draft.js';
test('canonical Surface drafts preserve the material authority in graph preview and viewport leases',async()=>{
 const store=createPreviewMaterialStore(),m=store.createUser({name:'A'}),source=store.createUser({name:'B'});store.assign(['object'],m.id);
 const composition={edges:[{from:{node:'material/'+source.id,port:'bundle'},to:{node:'material/'+m.id,port:'bundle'}}]};const p={materialComposition:composition,userMaterials:[m,source],assignments:[{objectId:'object',materialId:m.id}],textureDrafts:{assets:[],bindings:[]}};
 const d={materialComposition:composition,compositionProject:p,assets:[],bindings:[]};const surface=emptySurface();surface.properties.specular_roughness=.65;const draft={id:m.id,changes:{surface}};
 assert.equal(validOpticalDraft(draft.changes),true);assert.equal(validOpticalDraft({surface:{contract:'wrong'}}),false);
 const scene=nativeSceneMaterialInput(d,{assignments:{object:m.id}},undefined,draft).compositionScene;
 const preview=nativeBaseColorInput(d,{assignments:{preview:m.id}},undefined,draft).compositionPreview.project;
 for(const row of [scene.userMaterials[0],preview.userMaterials[0]]){assertCanonicalCarrier(row);assert.equal(row.roughness,.65);assert.deepEqual(row.surface,surface);}
 assert.equal(p.userMaterials[0].roughness,.3);const calls=[];const read=graphSurfaceInspect(async(cmd,args)=>{calls.push([cmd,args]);return liveReceipt(surface);},()=>p,m.id);await read(surface);assert.equal(calls[0][0],'rw_smart_surface_graph_inspect');assertCanonicalCarrier(calls[0][1].project.userMaterials[0]);
 let changes=0;const host=createViewportDraftHost({store,stamp:()=>1,windowEpoch:()=>2,visible:()=>true,onChange:()=>changes++,setTimer:()=>1,clearTimer:()=>{}});assert.equal(host.accept({kind:'update',stamp:1,windowEpoch:2,sequence:1,...draft}),true);assert.equal(host.read().changes.surface.properties.specular_roughness,.65);assert.equal(store.resolve(m.id).roughness,.3);host.barrier(2);assert.equal(host.read(),null);assert.equal(changes,2);
});

import {nativeForegroundMaterialInput,nativeTextureTransport} from '../ui/renderer/native_base_color_input.js';
test('canonical foreground and scene transport use one sparse graphless snapshot without synthetic nodes',()=>{
 const s=createPreviewMaterialStore(),m=s.createUser({name:'Indexed ordinary'}),drafts=s.sourceDrafts();
 const appearance={assignments:{part:m.id}};
 const scene=nativeSceneMaterialInput(drafts,appearance,undefined,{id:m.id,changes:{roughness:.72}},true);
 assert.equal(scene.compositionScene.userMaterials[0].surface.properties.specular_roughness,.72);
 assert.equal(Object.hasOwn(scene.compositionScene,'materialComposition'),false);
 assert.equal(Object.hasOwn(nativeTextureTransport(scene),'compositionProject'),true);
 assert.equal(s.resolve(m.id).roughness,.3);
 const preview=nativeForegroundMaterialInput(drafts,m);assert.equal(preview.canonicalStandalone,true);assert.equal(preview.compositionPreview.materialId,m.id);assert.equal(Object.hasOwn(preview.compositionPreview.project,'materialComposition'),false);
 const neutral=nativeForegroundMaterialInput(drafts,s.resolve(DEFAULT_PREVIEW_MATERIAL_ID));assert.equal(neutral.compositionPreview.materialId,DEFAULT_PREVIEW_MATERIAL_ID);
 assert.equal(nativeSceneMaterialInput(drafts,appearance),null,'legacy explicit diagnostic callers retain their policy');
});

test('typed graph readback separates Fixed/Dynamic, retained local, OFF and independent Uniform; retry is read-only',async()=>{
 const old=globalThis.document;globalThis.document={createElement:t=>new SurfaceNode(t),activeElement:null};
 try{
 const p=emptySurface();p.properties.base_metalness=.42;p.properties.transmission_weight=.7;p.groupModes.Transmission='OFF';let reads=0,commits=0;
 const links={base_color:'BUNDLE',base_metalness:'DIRECT',specular_roughness:'BUNDLE',transmission_weight:'BUNDLE'};
 const read=async profile=>{reads++;const r=liveReceipt(profile,{graphSources:links});const row=k=>r.surface.effective.find(e=>e.semantic===k);for(const [k,rate] of [['base_color','F'],['base_metalness','D']]){row(k).source={kind:'ir',identity:'a'.repeat(64)};row(k).rate=rate;}r.registry.entries.find(e=>e.descriptor.id==='base_metalness').carrier={preparationRates:['U','F','D'],sampledDomain:'0..1'};row('base_metalness').transportScope='ORDINARY_SPATIAL_ROUTE';row('base_metalness').executionClosure={reachableRecords:2,sources:[{scope:'SELF',resourceUid:'fixture',generation:'a'.repeat(64),output:'roughness',revision:3}]};row('specular_roughness').source={kind:'constant',value:.25};row('transmission_weight').source={kind:'constant',value:0};row('transmission_weight').provenance='FORCED_OFF';r.graphScope='TYPED_READOUT';if(reads===1){row('base_color').source={kind:'graphValueUnavailable'};r.graphScope='PARTIAL_READOUT';r.graphValueDiagnostic='PT_BUSY';r.graphPropertyDiagnostics={base_color:'MAT_GRAPH_SOURCE: missing lease'};}return r;};
 const box=surfaceEditor({id:'user:a',surface:p},()=>commits++,()=>{},new Set(['bundle']),async(_,args)=>liveReceipt(args.profile),{inspectProfile:read});await surfaceTick();const all=()=>box.querySelectorAll(),row=k=>all().find(n=>n.dataset.semantic===k),has=(k,v)=>row(k).querySelectorAll().some(n=>n.textContent===v);assert.ok(has('base_color','Graph · value not read back'));assert.ok(has('base_metalness','Field · Dynamic'));assert.equal(row('specular_roughness').querySelectorAll().find(n=>n.type==='number').value,'0.25');assert.ok(!row('base_metalness').querySelectorAll().some(n=>n.type==='number'||n.type==='range'));
 row('base_color').querySelectorAll().find(n=>n.getAttribute('aria-label')==='Base Base Color details'||n.getAttribute('aria-label')?.endsWith('Color details')).click();assert.ok(has('base_color','MAT_GRAPH_SOURCE: missing lease'));
 const retry=all().find(n=>n.getAttribute('aria-label')==='Retry graph readout');assert.equal(retry.hidden,false);retry.click();await surfaceTick();assert.ok(has('base_color','Field · Fixed'));assert.equal(retry.hidden,true);assert.equal(commits,0);
 row('base_metalness').querySelectorAll().find(n=>n.getAttribute('aria-label')?.endsWith('Metalness details')).click();assert.ok(has('base_metalness','Retained local · 0.42'));assert.ok(has('base_metalness','Preparation · U / F / D · sampled domain 0..1'));assert.ok(has('base_metalness','Ordinary spatial route · target admission separate'));assert.ok(has('base_metalness','Sealed closure · 2 records · 1 sources'));assert.ok(has('base_metalness','roughness · revision 3'));
 all().find(n=>n.getAttribute('aria-label')==='Expand all groups').click();assert.ok(has('transmission_weight','OFF · effective 0'));assert.ok(has('transmission_weight','Link retained'));assert.equal(commits,0);
 }finally{if(old===undefined)delete globalThis.document;else globalThis.document=old;}
});


test('direct-only Generator readback uses native graph planner without creating a graph; failure has no effective hash',async()=>{
 const store=createPreviewMaterialStore(),m=store.createUser({name:'Direct'}),other=store.createUser({name:'Other'}),profile=emptySurface();
 const project={userMaterials:[m,other],assignments:[],generatorSources:{connections:[{materialId:m.id,input:'base_color'}]}};
 const calls=[];let fail=false;
 const invoke=async(cmd,args)=>{calls.push([cmd,args]);if(cmd==='rw_smart_surface_graph_inspect'){if(fail)throw Error('SOURCE_OFFLINE');return liveReceipt(profile,{graphSources:{base_color:'DIRECT'}});}
  const r=liveReceipt(args.profile);r.surface.effectiveIdentity='local-only';r.surface.properties={entries:[],identity:'local-export'};return r;};
 const read=graphSurfaceInspect(invoke,()=>project,m.id);assert.equal((await read(profile)).graphSources.base_color,'DIRECT');
 assert.equal(calls[0][0],'rw_smart_surface_graph_inspect');assert.equal(Object.hasOwn(calls[0][1].project,'materialComposition'),false);assert.equal(Object.hasOwn(project,'materialComposition'),false);assert.deepEqual(project.userMaterials,[m,other]);
 await graphSurfaceInspect(invoke,()=>project,other.id)(profile);assert.equal(calls.at(-1)[0],'rw_smart_surface_inspect');
 fail=true;const partial=await read(profile);assert.match(partial.graphDiagnostic,/SOURCE_OFFLINE/);assert.equal(Object.hasOwn(partial.surface,'effectiveIdentity'),false);assert.equal(Object.hasOwn(partial.surface.properties,'identity'),false);assert.equal(Object.hasOwn(partial,'graphSources'),false);
});

test('advanced named opacity receipt keeps retained local and unavailable gate distinct from spatial data',async()=>{
 const old=globalThis.document;globalThis.document={createElement:t=>new SurfaceNode(t),activeElement:null};
 try{
 const p=emptySurface();p.properties.geometry_opacity=.75;let commits=0;
 const read=async profile=>{const r=liveReceipt(profile,{graphSources:{geometry_opacity:'BUNDLE',transmission_weight:'BUNDLE'},unread:['transmission_weight']});r.registry.entries.push({descriptor:{id:'geometry_opacity',group:'Geometry',kind:'unit',unit:'1'},default:{value:1},ratePolicy:'Surface'});r.surface.effective.push({semantic:'geometry_opacity',provenance:'BUNDLE',source:{kind:'ir',identity:'a'.repeat(64)},rate:'D'});r.surface.groups.Geometry={mode:'AUTO',available:true};r.surface.groups.Transmission.featureMayBeActive=null;r.graphValueDiagnostic='SOURCE_OFFLINE';r.graphPropertyDiagnostics={transmission_weight:'SOURCE_OFFLINE'};return r;};
 const box=surfaceEditor({id:'user:a',surface:p},()=>commits++,()=>{},new Set(['bundle']),async(_,args)=>liveReceipt(args.profile),{inspectProfile:read});await surfaceTick();const all=()=>box.querySelectorAll(),row=k=>all().find(n=>n.dataset.semantic===k),has=(k,v)=>row(k).querySelectorAll().some(n=>n.textContent===v);all().find(n=>n.getAttribute('aria-label')==='Expand all groups').click();assert.ok(has('geometry_opacity','Field · Dynamic'));assert.ok(!row('geometry_opacity').querySelectorAll().some(n=>n.type==='number'||n.type==='range'));assert.ok(has('transmission_weight','Graph · value not read back'));row('geometry_opacity').querySelectorAll().find(n=>n.getAttribute('aria-label')?.endsWith('details')).click();assert.ok(has('geometry_opacity','Retained local · 0.75'));assert.equal(commits,0);
 }finally{if(old===undefined)delete globalThis.document;else globalThis.document=old;}
});

test('canonical opaque Base and Specular parameters preserve the native target route',()=>{
 const s=emptySurface();Object.assign(s.properties,{base_weight:.7,base_diffuse_roughness:.5,specular_weight:.6,specular_color:[.2,.5,.9],specular_ior:1.8,coat_weight:.5,coat_roughness:.4,coat_ior:1.7});
 assert.equal(projectSurface(s).target,'BASE_CARRIER');assertCanonicalCarrier(canonicalCarrier({id:'user:a',name:'A',category:'Scene',surface:s}));
 s.properties.transmission_weight=.3;assert.equal(projectSurface(s).target,'RAW107');s.groupModes.Transmission='OFF';assert.equal(projectSurface(s).target,'BASE_CARRIER');
 s.properties.specular_weight=1.1;assert.equal(projectSurface(s).target,'RAW107');s.properties.specular_weight=1;s.properties.specular_ior=.5;assert.equal(projectSurface(s).target,'RAW107');
});


test('S154 auxiliary execution is read-only, separately identified and available for direct-only sources',async()=>{
 const old=globalThis.document;globalThis.document={createElement:t=>new SurfaceNode(t),activeElement:null};
 try{
 const store=createPreviewMaterialStore(),m=store.createUser({name:'Aux'}),profile=emptySurface(),calls=[],commits=[];
 const project={userMaterials:[m],assignments:[],generatorSources:{connections:[{materialId:m.id,input:'geometry_normal'}]}};
 const invoke=async(cmd,args)=>{calls.push(cmd);const r=liveReceipt(profile,{graphSources:{}});r.auxiliaryExecution=[{semantic:'rw.generator.normalTS/1',provenance:'DIRECT',rate:'F',executionRoute:'DIRECT_NORMAL',source:{kind:'ir',identity:'a'.repeat(64)}},{semantic:'rw.internal.legacyEmissionRadiance/1',provenance:'FORCED_OFF',rate:'U',executionRoute:'UNIFORM',source:{kind:'constant',value:[0,0,0]}}];return r;};
 const inspect=graphSurfaceInspect(invoke,()=>project,m.id);const box=surfaceEditor(m,c=>commits.push(c),()=>{},new Set(['geometry_normal']),invoke,{inspectProfile:inspect});await surfaceTick();
 assert.equal(calls[0],'rw_smart_surface_graph_inspect');const all=()=>box.querySelectorAll();all().find(n=>n.getAttribute('aria-label')==='Auxiliary execution').click();
 assert.ok(all().some(n=>n.textContent==='Normal TS · DIRECT · DIRECT_NORMAL'));assert.ok(all().some(n=>n.textContent==='Legacy Emission Radiance · FORCED_OFF · UNIFORM'));assert.ok(all().some(n=>n.textContent==='0 / 0 / 0'));assert.equal(commits.length,0);
 const search=all().find(n=>n.type==='search');search.value='legacyEmissionRadiance';search.fire('input');assert.ok(all().some(n=>n.textContent==='Legacy Emission Radiance · FORCED_OFF · UNIFORM'));assert.ok(!all().some(n=>n.textContent==='Normal TS · DIRECT · DIRECT_NORMAL'));
 }finally{if(old===undefined)delete globalThis.document;else globalThis.document=old;}
});

test('S156 static image binding selects native graph readback without authoring mutation',async()=>{
 const store=createPreviewMaterialStore(),m=store.createUser({name:'Static'}),profile=emptySurface(),calls=[];
 const project={userMaterials:[m],assignments:[],textureDrafts:{assets:[],bindings:[{materialId:m.id,input:'specular_roughness',assetId:'fixture'}]}};
 const snapshot=JSON.stringify(project);const inspect=graphSurfaceInspect(async(cmd,args)=>{calls.push(cmd);assert.equal(args.materialId,m.id);assert.equal(args.project.textureDrafts,project.textureDrafts);return liveReceipt(profile,{graphSources:{specular_roughness:'DIRECT'}});},()=>project,m.id);
 const receipt=await inspect(profile);assert.equal(calls[0],'rw_smart_surface_graph_inspect');assert.equal(receipt.graphSources.specular_roughness,'DIRECT');assert.equal(JSON.stringify(project),snapshot);
});

test('S163 source boundary: selective and full Bundle execution share lane kernels and projected demand',()=>{
 const host=read('src-tauri/src/material_composition_host.rs'),planner=read('engine/rw_material_system/src/material_ir/planner.rs');
 assert.doesNotMatch(host,/fn (?:one_lane_bundle|lane_result|split_lane)\b/);
 assert.match(host,/projected_document\(material,"reachable"/);
 assert.match(host,/projected_document\(material,"surface_readback"/);
 assert.match(host,/Operator::LaneBlend\{channel\}/);
 assert.match(planner,/\(Some\(&x\),Some\(&y\)\)=>self\.slot_blend/);
 assert.match(planner,/self\.slot_multiply\(/);
});


test('S164 source boundary: deferred physical Uniform selection and native interpolation',()=>{
 const host=read('src-tauri/src/material_composition_host.rs'),bundle=read('engine/rw_material_system/src/smart_bundle.rs');
 assert.match(host,/enum UniformExpr\{/);
 assert.match(host,/let extra=ae\.blend\(&be,&ep\.node\)/);
 assert.match(host,/input\.selection\(d,extra\.get\(d\.id\)\.is_some\(\),named\.contains_key\(d\.id\)\)/);
 assert.match(bundle,/let origin=input\.selection\(d,/);
 assert.match(bundle,/Some\(a\),Some\(b\)\)=>a\.blend_uniform/);
 assert.match(host,/a\.blend_uniform\(&b,weight\)/);
 assert.match(host,/property_off\(&profile,key\)\|\|links\.get\(key\)==Some\(&"DIRECT"\)/);
 assert.match(host,/uniforms\.insert\(key\.clone\(\),l\.eval_uniform\(expression,0\)\)/);
 assert.match(host,/let mut memo=SampleMemo::default\(\);/);
});

test('S165 physical FP32 is explicit, semantic, and fenced from production admission',()=>{
 const contract=read('sdk/rw_material_contracts_1_0/src/physical_field.rs'),bundle=read('engine/rw_material_system/src/smart_bundle.rs');
 const lattice=read('engine/rw_material_system/src/material_ir/fixed_lattice.rs'),mips=read('engine/rw_material_system/src/semantic_mips.rs');
 const typed=read('engine/rw_kernel_gpu/src/typed_texture.rs'),artifact=read('engine/rw_kernel_gpu/src/compiled_texture.rs');
 const compiler=read('engine/rw_texture_compiler/src/physical_material.rs'),service=read('engine/rw_texture_compiler/src/lib.rs');
 assert.match(contract,/pub enum PhysicalField/);assert.match(contract,/pub struct PhysicalRange/);assert.match(contract,/pub const ALL: \[Self; 7\]/);
 assert.match(lattice,/pub fn prepare_physical_range_root/);assert.match(compiler,/range\.map_pixel\(\*p\)/);assert.match(compiler,/prepare_physical_range_root\(plan,root,range/);
 assert.match(mips,/field\.narrow\(acc\[c\]\/weight_total\)/);assert.match(typed,/compile_typed_image_impl\(src,req,None/);assert.match(typed,/compile_typed_image_impl\(src,req,Some\(field\)/);
 assert.match(artifact,/Physical\(field\)=>b\.push\(field as u8\)/);assert.match(artifact,/RW_TX_ARTIFACT_PHYSICAL_RANGE/);
 assert.match(service,/RW_TX_PHYSICAL_EXPLICIT_SOURCE_REQUIRED/);assert.match(service,/compile_physical_typed_image\(&chain\.image,field/);
 for(const path of ['engine/rw_kernel_gpu/src/compiled_material_packet.rs','engine/rw_kernel_gpu/src/compiled_texture_staging.rs'])assert.match(read(path),/RW_TX_PHYSICAL_TARGET_UNQUALIFIED/);
 assert.match(bundle,/NATIVE_EXPLICIT_RANGE_ONLY/);assert.match(read('ui/material_editor/components/smart_surface_editor.js'),/explicit range · target admission separate/);
});


test('S168 explicit optional property activation preserves authoring values and receiver defaults',()=>{
 const p=emptySurface();p.properties.transmission_weight=0.3;
 assert.equal(projectSurface(p).target,'RAW107');
 p.groupModes['property:transmission_weight']='AUTO';assert.equal(projectSurface(p).target,'BASE_CARRIER');assert.equal(p.properties.transmission_weight,0.3);
 p.groupModes['property:transmission_weight']='ON';assert.equal(projectSurface(p).target,'RAW107');
 p.groupModes['property:transmission_weight']='OFF';assert.equal(projectSurface(p).target,'BASE_CARRIER');
 assert.deepEqual(normalizeOpticalProfile(JSON.parse(JSON.stringify(p))),p);
 assert.throws(()=>normalizeOpticalProfile({...p,groupModes:{'property:base_color':'OFF'}}));
 assert.throws(()=>normalizeOpticalProfile({...p,groupModes:{'property:unknown':'ON'}}));
});


test('S172 physical bindings preserve exact range and admit bounded specular / coat Fixed and Dynamic',()=>{
 const bundle=read('engine/rw_material_system/src/smart_bundle.rs'),host=read('src-tauri/src/material_composition_host.rs'),compiler=read('engine/rw_texture_compiler/src/authoring_graph.rs'),table=read('engine/rw_kernel_gpu/src/property_index_table.rs'),native=read('engine/rw_kernel_gpu/contracts/texture/rw_compiled_material_packet_v1.h');
 assert.match(bundle,/PhysicalIr\{plan:/);assert.match(bundle,/pub fn physical_root/);assert.match(host,/compile_authored_surfaces_with_physical_roots/);assert.match(host,/PHYSICAL_FIXED_REFERENCE/);assert.match(compiler,/compile_physical_fixed_property\(input.plan,root,\*range/);assert.match(compiler,/lower_physical_specular\(input.plan,root,\*range/);assert.match(compiler,/PhysicalDynamic\{\.\.\}=>return Err/);assert.match(table,/COAT_IOR=>P::CoatIor/);assert.match(table,/id==COAT_IOR\{return Some\(4\);/);assert.match(table,/id==8\{return Some\(5\);/);assert.match(native,/h.format!=8u/);assert.match(native,/v>=\(id==4u\?0.f:1.f\)&&v<=\(id==4u\?1.f:3.f\)/);
});

test('S173 paired EDF graph readback is opt-in and never uses local fallback as graph result',async()=>{
 const store=createPreviewMaterialStore(),m=store.createUser({name:'Emission'}),profile=emptySurface();
 const project={userMaterials:[m],assignments:[],generatorSources:{connections:[{materialId:m.id,input:'base_color'}]}};
 const calls=[];let fail=false;
 const read=graphSurfaceInspect(async(cmd,args)=>{calls.push([cmd,args]);if(cmd==='rw_smart_surface_graph_inspect'&&fail)throw Error('SOURCE_OFFLINE');return {...liveReceipt(profile),physicalEmission:{scope:'UNLAYERED_CPU_EDF',probe:{edfRgb:[4000,2000,1000]}}};},()=>project,m.id);
 await read(profile);assert.equal(Object.hasOwn(calls.at(-1)[1],'emissionReference'),false);
 const r=await read(profile,{emissionReference:true});assert.equal(calls.at(-1)[1].emissionReference,true);assert.deepEqual(r.physicalEmission.probe.edfRgb,[4000,2000,1000]);
 fail=true;const partial=await read(profile,{emissionReference:true});assert.equal(calls.at(-1)[0],'rw_smart_surface_inspect');assert.equal(partial.physicalEmission.probe,undefined);assert.match(partial.physicalEmission.diagnostic,/unavailable/);
});


test('S174 outgoing EDF is explicit transient readback with no graph-to-local substitution',async()=>{
 const store=createPreviewMaterialStore(),m=store.createUser({name:'Coated emitter'}),profile=emptySurface();
 const project={userMaterials:[m],assignments:[],generatorSources:{connections:[{materialId:m.id,input:'base_color'}]}};
 const opts={viewCosine:.5,referenceWhiteCdM2:500};const calls=[];let fail=false;
 const read=graphSurfaceInspect(async(cmd,args)=>{calls.push([cmd,args]);if(cmd==='rw_smart_surface_graph_inspect'&&fail)throw Error('SOURCE_OFFLINE');return {...liveReceipt(profile),layeredEmission:{schema:'rw.emissionLayerReference/1',scope:'CPU_SINGLE_PASS_COAT',probe:{outgoingRgb:[480,480,480]}}};},()=>project,m.id);
 await read(profile);assert.equal(Object.hasOwn(calls.at(-1)[1],'emissionLayer'),false);
 const receipt=await read(profile,{emissionLayer:opts});assert.deepEqual(calls.at(-1)[1].emissionLayer,opts);assert.deepEqual(receipt.layeredEmission.probe.outgoingRgb,[480,480,480]);
 fail=true;const partial=await read(profile,{emissionLayer:opts});assert.equal(calls.at(-1)[0],'rw_smart_surface_inspect');assert.equal(Object.hasOwn(calls.at(-1)[1],'emissionLayer'),false);assert.equal(partial.layeredEmission.probe,undefined);assert.match(partial.layeredEmission.diagnostic,/unavailable/);
 const local=graphSurfaceInspect(async(cmd,args)=>{calls.push([cmd,args]);return liveReceipt(profile);},()=>null,m.id);await local(profile,{emissionLayer:opts});assert.equal(calls.at(-1)[0],'rw_smart_surface_inspect');assert.deepEqual(calls.at(-1)[1].emissionLayer,opts);
});

test('S192 absent Split remains visible without locking the local fallback; explicit zero restores the direct authority',async()=>{
 const old=globalThis.document;globalThis.document={createElement:t=>new SurfaceNode(t),activeElement:null};
 try{
 const profile=emptySurface();profile.properties.specular_roughness=.7;let present=false;const commits=[];
 const read=async p=>{const r=liveReceipt(p,{graphSources:present?{specular_roughness:'DIRECT'}:{}});r.absentDirectProperties=present?[]:['specular_roughness'];if(present)r.surface.effective.find(e=>e.semantic==='specular_roughness').source.value=0;return r;};
 const box=surfaceEditor({id:'user:a',surface:profile},c=>commits.push(c),()=>{},new Set(['specular_roughness']),async(_,args)=>liveReceipt(args.profile),{inspectProfile:read});await surfaceTick();
 const row=()=>box.querySelectorAll().find(n=>n.dataset.semantic==='specular_roughness'),number=()=>row().querySelectorAll().find(n=>n.type==='number');
 assert.ok(row().querySelectorAll().some(n=>n.textContent==='Split outlet absent'));assert.equal(number().value,'0.7');assert.equal(number().disabled,false);
 present=true;number().value='.6';number().fire('change');await surfaceTick();await surfaceTick();assert.equal(commits.length,1);assert.equal(number().value,'0');assert.equal(number().disabled,true);assert.ok(!row().querySelectorAll().some(n=>n.textContent==='Split outlet absent'));
 }finally{if(old===undefined)delete globalThis.document;else globalThis.document=old;}
});
