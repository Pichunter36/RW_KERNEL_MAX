import {test} from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {createSurface,normalizeOpticalProfile,opticalKind,validateOpticalProject,setAdvancedOptics,hasAdvancedOptics} from '../ui/material_optical_profile.js';
import {normalizeProjectAppearance,PROJECT_APPEARANCE_CONTRACT} from '../ui/project_appearance.js';
import {normalizeLighting,normalizePreviewMaterial} from '../ui/preview_materials.js';
import {nativePreviewRequest,assertNativePreviewFrame} from '../ui/native_material_preview_service.js';
// Endpoint fixtures differ only in values, never in authored shape or mode.
const endpoint=(kind='SURFACE')=>{if(kind==='OPAQUE')return null;const p=createSurface(),v=p.properties;
 if(kind==='GLASS'||kind==='THIN')v.transmission_weight=1;
 if(kind==='THIN')v.geometry_thin_walled=true;
 if(kind==='SUBSURFACE')v.subsurface_weight=1;
 if(kind==='COVERAGE')v.geometry_opacity=.5;
 if(kind==='SURFACE'){v.transmission_weight=.25;v.subsurface_weight=.25;}
 return p;};
const material=(kind='GLASS')=>normalizePreviewMaterial({id:'user:optical-fixture',name:'Fixture',color:'#ffffff',metallic:0,clearcoat:0,roughness:.45,opticalProfile:endpoint(kind)});
const project=m=>({contract:PROJECT_APPEARANCE_CONTRACT,userMaterials:[m],assignments:[{objectId:'body',materialId:m.id}],lighting:normalizeLighting({})});
const read=p=>readFileSync(new URL('../'+p,import.meta.url),'utf8');
test('single authored Surface contract, all endpoints share shape and independent copies',()=>{for(const kind of ['COVERAGE','GLASS','THIN','SUBSURFACE','SURFACE']){const p=endpoint(kind);assert.equal(opticalKind(normalizeOpticalProfile(p)),'SURFACE');assert.equal(Object.keys(p.properties).length,18);assert.notEqual(normalizeOpticalProfile(p).properties,p.properties);}const old={contract:'rw.pbr.opticalProfile/1',properties:{geometry_opacity:.5}};assert.throws(()=>normalizeOpticalProfile(old));const missing=createSurface();delete missing.properties.base_color;assert.throws(()=>normalizeOpticalProfile(missing));});
test('profile rejects unknown properties, missing constants and unsupported optical domains',()=>{for(const edit of [p=>delete p.properties.specular_ior,p=>p.properties.unknown=0,p=>p.properties.geometry_opacity=.5,p=>p.properties.specular_roughness=.01,p=>p.properties.transmission_color=[0,1,1],p=>p.properties.transmission_depth=0]){const p=endpoint('GLASS');edit(p);assert.throws(()=>normalizeOpticalProfile(p),/RW_PBR_OPTICAL_PROFILE_INVALID/);}const p=endpoint('THIN');p.properties.specular_roughness=.5;assert.throws(()=>normalizeOpticalProfile(p));});
test('appearance round trip preserves exact optical profile, assignment and absent legacy shape',()=>{const p=project(material());assert.deepEqual(normalizeProjectAppearance(JSON.parse(JSON.stringify(p)),['body']),p);const old=project(material('OPAQUE'));assert.equal(Object.hasOwn(normalizeProjectAppearance(old).userMaterials[0],'opticalProfile'),false);p.userMaterials[0].opticalProfile=null;assert.throws(()=>normalizeProjectAppearance(p));});
test('neutral legacy lobes and graph/direct binding gates are explicit',()=>{const m=material();assert.throws(()=>normalizePreviewMaterial({...m,metallic:.5}),/NEUTRAL_LEGACY_LOBES/);const p=project(m);const e={from:{node:'generator/a',port:'value'},to:{node:'material/'+m.id,port:'specular_roughness'}};validateOpticalProject(p,{edges:[e]});validateOpticalProject(p,{edges:[{...e,to:{...e.to,port:'base_color'}}]});assert.throws(()=>validateOpticalProject(p,{edges:[{...e,to:{...e.to,port:'coat_weight'}}]}),/GRAPH_PORT/);assert.throws(()=>validateOpticalProject(p,{edges:[{from:e.to,to:e.from}]}),/GRAPH_PORT/);assert.throws(()=>validateOpticalProject({...p,textureDrafts:{bindings:[{materialId:m.id}]}}),/DIRECT_BINDING/);});
test('native preview request carries exact profile and rejects nonqualified shape, lighting, size',()=>{const m=material(),lighting=normalizeLighting({mode:'HDRI'});const req=nativePreviewRequest({material:m,lighting});assert.deepEqual(req.opticalProfile,m.opticalProfile);assert.notEqual(req.opticalProfile,m.opticalProfile);for(const opts of [{shape:'relay'},{width:512},{lighting:normalizeLighting({mode:'STUDIO'})},{sampleSizeMm:10}])assert.throws(()=>nativePreviewRequest({material:m,lighting,...opts}),/RW_PBR_OPTICAL_PREVIEW/);const frame={contract:'rw.material-preview/0.1',width:req.width,height:req.height,rgbaBase64:''};assert.throws(()=>assertNativePreviewFrame(frame,req));assert.equal(assertNativePreviewFrame({...frame,sourceRepresentation:'RAW107_OPTICAL'},req).sourceRepresentation,'RAW107_OPTICAL');});
test('source integration retains versioned owner transport and explicit preview receipt (not hardware evidence)',()=>{assert.match(read('src-tauri/src/rw_gpu_managed_viewport.rs'),/regional_optical_packet/);assert.match(read('src-tauri/src/rw_gpu_managed_viewport.rs'),/0x00080903/);assert.match(read('src-tauri/src/rw08_material_preview.rs'),/rw08_host_material_preview_optical_v1/);assert.match(read('engine/rw_kernel_gpu/adapters/raster_dcomp/rw08_viewport_host.cpp'),/rw08_host_material_preview_optical_v1/);assert.match(read('ui/material_thumbnail_cache.js'),/m\.opticalProfile/);});

test('advanced optical groups are atomic, explicit and independently editable',()=>{
 let p=endpoint('GLASS');for(const g of ['SCATTER','DISPERSION','FILM']){p=setAdvancedOptics(p,g,true);assert.ok(hasAdvancedOptics(p.properties,g));}
 assert.equal(Object.keys(p.properties).length,25);assert.deepEqual(normalizeOpticalProfile(p),p);
 const m=normalizePreviewMaterial({...material(),opticalProfile:p});assert.deepEqual(normalizeProjectAppearance(JSON.parse(JSON.stringify(project(m))),['body']),project(m));
 p.properties.transmission_dispersion_scale=.7;assert.deepEqual(setAdvancedOptics(p,'DISPERSION',true),p);
 const original=structuredClone(p);for(const g of ['SCATTER','DISPERSION','FILM'])p=setAdvancedOptics(p,g,false);
 assert.deepEqual(p,endpoint('GLASS'));assert.equal(original.properties.transmission_dispersion_scale,.7);
});
test('advanced optical admission rejects incomplete groups and unsupported domains',()=>{
 const groups=['SCATTER','DISPERSION','FILM'];let p=endpoint('GLASS');for(const g of groups)p=setAdvancedOptics(p,g,true);
 for(const mutate of [v=>delete v.transmission_dispersion_abbe_number,v=>v.transmission_dispersion_abbe_number=8,v=>v.specular_ior=3,v=>v.transmission_scatter=[1,0,1.1],v=>v.transmission_scatter_anisotropy=1,v=>v.transmission_depth=.0001,v=>v.thin_film_thickness=6,v=>v.specular_roughness=.3,v=>v.geometry_thin_walled=true]){const next=structuredClone(p);mutate(next.properties);assert.throws(()=>normalizeOpticalProfile(next),/RW_PBR_OPTICAL_PROFILE_INVALID/);}
 assert.throws(()=>setAdvancedOptics(endpoint('THIN'),'FILM',true));assert.ok(setAdvancedOptics(endpoint('COVERAGE'),'SCATTER',true));
});
test('new native sidecar uses existing owner route and shader transport (source guard only)',()=>{
 const shader=read('engine/rw_kernel_gpu/backends/rt_beauty/rw_rt_optical_transport.hlsli');for(const term of ['rwAdvFilm','rwOpticalHG','rwOpticalIor','sigmaS','sigmaA','inverseMass','freeFlight'])assert.ok(shader.includes(term));
 assert.match(shader,/channel==3u&&advanced.normalStart!=0u/);assert.match(shader,/rwAdvFreeFlight\(rate,survival\)/);assert.match(shader,/weight\/=roulette.mass/);assert.match(read('engine/rw_kernel_gpu/backends/rt_beauty/rw_rt_regional_surfaces.h'),/o.padding\[0\]=next_advanced/);
});

test('pure SSS is an endpoint of the same Surface, exact appearance round trip and strict boundaries',()=>{
 const p=endpoint('SUBSURFACE');assert.equal(opticalKind(normalizeOpticalProfile(p)),'SURFACE');assert.equal(Object.keys(p.properties).length,18);
 const m=material('SUBSURFACE');assert.deepEqual(normalizeProjectAppearance(JSON.parse(JSON.stringify(project(m))),['body']),project(m));
 assert.throws(()=>normalizePreviewMaterial({...m,clearcoat:.4}),/NEUTRAL_LEGACY_LOBES/);
 for(const mutate of [v=>v.subsurface_radius_scale=[1,0,1],v=>v.subsurface_radius=.001,v=>v.geometry_thin_walled=true,v=>v.geometry_opacity=.5,v=>v.thin_film_weight=1]){const next=structuredClone(p);mutate(next.properties);assert.throws(()=>normalizeOpticalProfile(next));}
 assert.ok(setAdvancedOptics(p,'DISPERSION',true));
});
test('optical preview and MG02S use valid custom SPP policy (source only)',()=>{const preview=read('engine/rw_kernel_gpu/adapters/raster_dcomp/rw08_viewport_host.cpp'),smoke=read('engine/rw_kernel_gpu/backends/d3d12_raster/raster_smoke.cpp');assert.match(preview,/quality_preset=opticalSamples==16u\?0u:5u/);assert.match(preview,/custom_target_spp=opticalSamples==16u\?0u:opticalSamples/);assert.match(smoke,/quality_preset=5u;q.target_spp=64;raw.v11.v10.custom_target_spp=64/);});

test('Unified Surface owns explicit metal/transmission/SSS/diffuse values and round trips',()=>{
 const p=endpoint('SURFACE');assert.equal(opticalKind(normalizeOpticalProfile(p)),'SURFACE');assert.equal(Object.keys(p.properties).length,18);
 p.properties.base_weight=.6;p.properties.base_metalness=.2;p.properties.transmission_weight=.3;p.properties.subsurface_weight=.4;
 const m=normalizePreviewMaterial({...material(),opticalProfile:p});assert.deepEqual(normalizeProjectAppearance(JSON.parse(JSON.stringify(project(m))),['body']),project(m));
 const key='material/'+m.id;for(const port of ['base_color','base_metalness','specular_roughness'])validateOpticalProject(project(m),{edges:[{from:{node:'operator/u',port:'value'},to:{node:key,port}}]});
 assert.throws(()=>validateOpticalProject(project(m),{edges:[{from:{node:'operator/u',port:'value'},to:{node:key,port:'coat_weight'}}]}));
 assert.throws(()=>normalizePreviewMaterial({...m,metallic:.5}),/NEUTRAL_LEGACY_LOBES/);
 for(const edit of [v=>delete v.base_color,v=>v.specular_roughness=.3,v=>v.base_metalness=1.1,v=>v.geometry_opacity=.5,v=>v.geometry_thin_walled=true,v=>v.subsurface_radius_scale=[1,0,1]]){const bad=structuredClone(p);edit(bad.properties);assert.throws(()=>normalizeOpticalProfile(bad));}
 const rough=structuredClone(p);rough.properties.subsurface_weight=1;rough.properties.specular_roughness=.3;assert.deepEqual(normalizeOpticalProfile(rough),rough);
});
test('Surface advanced groups are real atomic inputs with explicit diffuse qualification boundary',()=>{
 let p=endpoint('SURFACE');p=setAdvancedOptics(p,'SCATTER',true);assert.ok(hasAdvancedOptics(p.properties,'SCATTER'));
 assert.throws(()=>setAdvancedOptics(p,'FILM',true));assert.throws(()=>setAdvancedOptics(p,'DISPERSION',true));
 p.properties.subsurface_weight=1;p=setAdvancedOptics(p,'FILM',true);p=setAdvancedOptics(p,'DISPERSION',true);assert.equal(Object.keys(p.properties).length,25);assert.deepEqual(normalizeOpticalProfile(p),p);
 const bad=structuredClone(p);bad.properties.subsurface_weight=.5;assert.throws(()=>normalizeOpticalProfile(bad));
});
test('Surface integration uses exact owner medium identity, discrete proposal and reciprocal diffuse normalization (source guards)',()=>{
 const h=read('engine/rw_kernel_gpu/backends/rt_beauty/rw_rt_optical_transport.hlsli');for(const token of ['boundaryRow[count]=row','medium[count]=activeRow','rwOpticalMixPick','mixCorrection','rwOpticalDiffuseAverageT','rwOpticalConductor'])assert.ok(h.includes(token));
 assert.match(read('src-tauri/src/material_composition_host.rs'),/row\.metallic=0\./);assert.match(read('engine/rw_kernel_gpu/backends/rt_beauty/rw_rt_regional_surfaces.h'),/o\.padding\[1\]=next_advanced/);
});

test('optical graph presentation offers only admitted ports and no direct texture route',async()=>{
 const {projectMaterialGraph}=await import('../ui/material_editor/services/scene_material_graph.js');
 const {graphIndex,graphConnectionIntent,materialCanvasAdapter}=await import('../ui/material_editor/services/material_graph_view.js');
 for(const kind of ['SURFACE','GLASS']){
  const m=material(kind),g=projectMaterialGraph({materials:[m]});
  const n=graphIndex(g).nodes.get('material/'+m.id);
  assert.deepEqual(n.ins.map(p=>p.id),['base_color','base_metalness','specular_roughness']);
  assert.equal(n.outs.length,0);assert.equal(materialCanvasAdapter.presentation(n.node).portMode,undefined);
  assert.equal(graphConnectionIntent({key:'texture/a',type:'texture',editable:true},'image',n.node,'base_color','image','F.color'),null);
 }
});

test('Coverage is independent for reflective Surface and lossless thin Surface; bulk coverage fails closed',()=>{
 const p=createSurface();p.properties.geometry_opacity=.35;assert.deepEqual(normalizeOpticalProfile(p),p);
 const metal=structuredClone(p);metal.properties.base_metalness=1;metal.properties.specular_roughness=.3;assert.deepEqual(normalizeOpticalProfile(metal),metal);
 const thin=endpoint('THIN');thin.properties.geometry_opacity=.35;assert.deepEqual(normalizeOpticalProfile(thin),thin);
 for(const field of ['transmission_weight','subsurface_weight']){const v=structuredClone(p);v.properties[field]=.1;assert.throws(()=>normalizeOpticalProfile(v));}
 const bad=structuredClone(thin);bad.properties.subsurface_weight=.1;assert.throws(()=>normalizeOpticalProfile(bad));
 assert.ok(!read('ui/material_editor/components/optical_profile_editor.js').includes("segments(['OPAQUE','COVERAGE'"));
});
test('reflective-only surface uses no bulk stack entry; same owner wire and shader',()=>{
 const h=read('engine/rw_kernel_gpu/backends/rt_beauty/rw_rt_optical_transport.hlsli');assert.match(h,/bool hasBulk=!thin&&p.padding.z==0u/);assert.match(h,/if\(hasBulk&&!entering\)/);assert.match(h,/if\(hasBulk\)\{if\(s.transmit\)/);
 const native=read('engine/rw_kernel_gpu/runtime/dcomp/rw_optical_scene_policy.h');assert.match(native,/!p.thin&&!p.reflectiveOnly/);assert.match(native,/p.reflectiveOnly=!thin&&!volume/);
});

test('F82 tint, rough diffuse and bounded physical coat use the same authored Surface',()=>{
 const metal=createSurface();Object.assign(metal.properties,{base_metalness:1,specular_weight:.4,specular_color:[.4,.8,1],specular_roughness:.3});assert.deepEqual(normalizeOpticalProfile(metal),metal);
 const matte=createSurface();Object.assign(matte.properties,{specular_weight:0,base_diffuse_roughness:.8,base_weight:.6});assert.deepEqual(normalizeOpticalProfile(matte),matte);assert.throws(()=>setAdvancedOptics(matte,'COAT',true));
 const smooth=structuredClone(matte);smooth.properties.base_diffuse_roughness=0;const coat=setAdvancedOptics(smooth,'COAT',true);assert.equal(Object.keys(coat.properties).length,24);assert.deepEqual(normalizeOpticalProfile(coat),coat);
 for(const edit of [v=>v.coat_roughness=.1,v=>v.coat_color=[.5,1,1],v=>v.transmission_weight=.2,v=>v.specular_weight=1]){const bad=structuredClone(coat);edit(bad.properties);assert.throws(()=>normalizeOpticalProfile(bad));}
});
