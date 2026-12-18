import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {filterRuntimeLines,runtimeLogReport,LOG_FILTERS} from '../ui/renderer/runtime_diagnostics.js';
const lines=['2026-11-24T12:00:00Z pid=12 source=raster [INFO] init','2026-11-24T12:00:01Z pid=12 source=raster [INFO] frame=42 reset=0','2026-11-24T12:00:02Z pid=12 source=viewport [ERROR] failed'];
const snapshot={lines,processId:12,truncated:true};
test('generic log filters select real events',()=>{assert.deepEqual(LOG_FILTERS,['ALL','FRAME','ERRORS']);assert.deepEqual(filterRuntimeLines(snapshot),lines);assert.deepEqual(filterRuntimeLines(snapshot,'FRAME'),[lines[1]]);assert.deepEqual(filterRuntimeLines(snapshot,'ERRORS'),[lines[2]]);assert.deepEqual(filterRuntimeLines(null),[]);});
test('report contains all events independent of viewer filter',()=>{const report=runtimeLogReport(snapshot,'S20F116');for(const line of lines)assert.ok(report.includes(line));assert.match(report,/Build: S20F116/);assert.match(report,/Process: 12/);assert.match(report,/truncated/);assert.equal(runtimeLogReport({error:'fail'},'x'),'');});
const read=p=>readFileSync(new URL('../'+p,import.meta.url),'utf8');
test('native file ownership, bounded read, actual invoke and original panel wiring',()=>{
 const sink=read('engine/rw_kernel_gpu/runtime/rw_gpu_runtime_log.h'),reader=read('engine/rw_kernel_gpu/src/diagnostics.rs'),host=read('src-tauri/src/main.rs'),ui=read('ui/app.js');
 assert.match(sink,/max_bytes=2u\*1024u\*1024u/);assert.match(sink,/fs::rename\(path,previous,ec\)/);assert.match(sink,/catch\(\.\.\.\)/);assert.match(reader,/file\.take\(TAIL_BYTES\)/);assert.match(reader,/std::process::id\(\)/);assert.match(reader,/nth\(1\)!=Some\(marker\.as_str\(\)\)/);assert.match(host,/rw_kernel_gpu::diagnostics::runtime_log_snapshot\(\)/);assert.match(host,/generate_handler!\[\s*rw_gpu_runtime_log,/);assert.match(ui,/invoke\('rw_gpu_runtime_log'\)/);assert.match(ui,/runtimeLogLive&&state\.inspect==='diagnostics'/);assert.match(ui,/runtimePanel\.dataset\.gpuRuntimeLog/);assert.match(ui,/safe\(lines\.join/);
});

import {MG_DIAGNOSTIC_VARIANTS,createMaterialGeometryDiagnosticState,admitMaterialGeometryDiagnostic,createMaterialGeometryDiagnosticPanel} from '../ui/material_geometry_diagnostic.js';
const mgReceipt=variant=>({schema:'rw.materialGeometry.diagnostic/1',fixture:'MG01',scope:'CPU_REFERENCE_NOT_GPU',status:'PASS',variant,gpuVisualStatus:'NOT_EXECUTED',instanceCount:3,meshCount:2,sharedBoxMesh:true,ownerCount:3,attributeBytes:1024,samples:['A','B','FRAME'].flatMap(specimen=>['FACE','BODY'].map(region=>({specimen,region,materialUid:'user:steel',materialSlotNumber:7,globalOwnerIndex:0,sample:{bodyUid:'body',surfaceUid:'surface',slotUid:'body',worldContext:{space:'WORLD'},triangle:0},carrierAttributes:{'vertex-color':[0.5,0.25,0.25,1],'corner-mask':0.5}}))),mirrorOracle:{handedness:-1}});
test('MG01 receipt never claims GPU acceptance and rejects stale or incomplete native samples',()=>{
 for(const variant of MG_DIAGNOSTIC_VARIANTS){const r=mgReceipt(variant);assert.equal(admitMaterialGeometryDiagnostic(r,variant),r);}
 const r=mgReceipt('BASE');assert.throws(()=>admitMaterialGeometryDiagnostic(r,'UV'),/MG_DIAG_RECEIPT_INVALID/);
 assert.throws(()=>admitMaterialGeometryDiagnostic({...r,gpuVisualStatus:'PASS'},'BASE'),/MG_DIAG_RECEIPT_INVALID/);
 assert.throws(()=>admitMaterialGeometryDiagnostic({...r,samples:[...r.samples.slice(0,5),r.samples[0]]},'BASE'),/MG_DIAG_RECEIPT_INVALID/);
 assert.throws(()=>admitMaterialGeometryDiagnostic({...r,instanceCount:2},'BASE'),/MG_DIAG_RECEIPT_INVALID/);
});
test('MG01 diagnostic panel invokes read-only native model, clears stale state, copies exact report',async()=>{
 const doc={createElement(tag){return {tag,dataset:{},style:{},children:[],events:{},append(...children){this.children.push(...children)},setAttribute(k,v){this[k]=v},addEventListener(k,v){this.events[k]=v}}}};
 const state=createMaterialGeometryDiagnosticState();let calls=[],copies=[],refreshes=0,fail=false;
 const args={document:doc,state,invoke:async(cmd,payload)=>{calls.push([cmd,payload]);if(fail)throw Error('native fail');return mgReceipt(payload.command.payload.variant)},refresh:()=>refreshes++,clipboard:{writeText:async text=>copies.push(JSON.parse(text))}};
 let panel=createMaterialGeometryDiagnosticPanel(args);const controls=panel.children[2];await controls.children[1].events.click();
 assert.equal(refreshes,2);assert.equal(state.busy,false);assert.equal(state.report.variant,'BASE');assert.deepEqual(calls[0],['editor_dispatch',{command:{id:'scene.material_geometry_diagnostic',payload:{variant:'BASE'}}}]);
 panel=createMaterialGeometryDiagnosticPanel(args);await panel.children.at(-1).events.click();assert.deepEqual(copies,[state.report]);
 const select=panel.children[2].children[0];select.value='UV';select.events.change();assert.equal(state.report,null);assert.equal(state.variant,'UV');
 fail=true;await createMaterialGeometryDiagnosticPanel(args).children[2].children[1].events.click();assert.equal(state.report,null);assert.match(state.error,/native fail/);assert.equal(state.busy,false);
});
test('MG01 reuses Diagnostic and native document path; MG01R uses guarded real indexed GPU draws',()=>{
 const app=read('ui/app.js'),commands=read('src-tauri/src/editor_document/commands.rs'),backend=read('engine/rw_kernel_gpu/backends/d3d12_raster/raster_d3d12.cpp'),smoke=read('engine/rw_kernel_gpu/backends/d3d12_raster/raster_smoke.cpp');
 assert.match(app,/createMaterialGeometryDiagnosticPanel\(\{document,state:materialGeometryDiagnosticState/);assert.match(commands,/scene\.material_geometry_diagnostic/);
 assert.match(backend,/MG_REGIONAL_RASTER_SCOPE_UNSUPPORTED/);assert.match(backend,/DrawIndexedInstanced\(draw_range\.index_count,1,draw_range\.first_index,0,0\)/);
 assert.match(smoke,/MG_REGIONAL_QA_BASELINE_PARITY/);assert.match(smoke,/MG_REGIONAL_QA_OWNER_PIXEL_ISOLATION/);assert.match(smoke,/rw_gpu_raster_debug_readback_v1/);
});

test('RELAY is shared by the ordinary preview and regional compiled GPU QA with exact owner routing',()=>{
 const b=read('engine/rw_kernel_gpu/backends/d3d12_raster/raster_d3d12.cpp'),h=read('engine/rw_kernel_gpu/backends/d3d12_raster/rw_raster_backend_abi.h'),smoke=read('engine/rw_kernel_gpu/backends/d3d12_raster/raster_smoke.cpp'),p=read('engine/rw_kernel_gpu/adapters/raster_dcomp/rw08_material_preview_geometry.h'),f=read('engine/rw_kernel_gpu/backends/d3d12_raster/tests/rw_relay_material_qa.h');
 assert.match(p,/rw_relay::build\(2\)/);assert.match(f,/model\(rw_relay::build\(density\)\)/);assert.match(h,/rw_gpu_raster_draw_regional_compiled_v1/);
 for(const x of ['regional->owners[material_owner]','has_owner(compiled->execution,material_owner)','owner_to_table[material_owner]','MG_REGIONAL_RAY_OWNER_UNSUPPORTED','MG_REGIONAL_EMISSION_PROFILE_UNSUPPORTED'])assert.ok(b.includes(x),x);
 for(const x of ['--relay-material','RELAY_QA_DIRECT_OWNER','RELAY_QA_DYNAMIC_OWNER','RELAY_QA_OWNER_ISOLATION','RELAY_QA_BAD_OWNER_COUNT','RELAY_QA_BAD_RANGE','poison[j].base_color_linear'])assert.ok(smoke.includes(x),x);
});

test('II.4 managed regional snapshot is an explicit opaque raster and RAW107 owner path, with D24 resource layout',async()=>{
 const {readFileSync}=await import('node:fs');const read=p=>readFileSync(new URL('../'+p,import.meta.url),'utf8');
 const host=read('src-tauri/src/rw_gpu_managed_viewport.rs'),dcomp=read('engine/rw_kernel_gpu/runtime/dcomp/rw_gpu_dcomp_session.cpp'),raster=read('engine/rw_kernel_gpu/backends/d3d12_raster/raster_d3d12.cpp'),snapshot=read('engine/rw_kernel_gpu/runtime/dcomp/rw_owned_regional_material.h');
 for(const token of ['prepare_managed_regional_scene','prepare_cached_regional_material_scene','apply_owner_uniforms','regional_material_rows','scene_v5','MG_MANAGED_REGIONAL_REQUIRES_OPAQUE_RASTER','!regional_transition'])assert.ok(host.includes(token),token);
 for(const token of ['RwGpuDcompSceneV5','Snapshot::capture(*regional,d)','rw08_host_prepare_regional_scene_v2','regional->base.owner_count','geo.regional','geometry->regional'])assert.ok(dcomp.includes(token),token);
 for(const token of ['rw_gpu_raster_draw_regional_scene_v2','regional_v2->emission_colors[material_owner]','!regional&&aa1_jitter','!regional&&aa1_velocity'])assert.ok(raster.includes(token),token);
 assert.match(snapshot,/validate\(r.instances,r.instance_count,r.spans,r.span_count,triangles.data\(\),triangles.size\(\),r.owner_count,admitted_attribute_count\)/);
 assert.match(snapshot,/size_t admitted_attribute_count=0u/);
 assert.match(snapshot,/validate\(src,draw,admitted_attribute_count\);auto out=std::make_shared<Snapshot>/);
 assert.match(read('src-tauri/src/editor_document/material_geometry.rs'),/MG_MANAGED_GAS_SHADER_UNSUPPORTED/);
 const plan=read('doc/architecture/MASTER_PLAN.md');assert.match(plan,/SYSTEM Materials\/Textures\/Generators/);assert.match(plan,/«Параметры» \/ «Сцена»/);
});

test('regional DXR separates geometry from material ownership with bounded RAW107 admission',()=>{
 const host=read('src-tauri/src/rw_gpu_managed_viewport.rs'),dcomp=read('engine/rw_kernel_gpu/runtime/dcomp/rw_gpu_dcomp_session.cpp'),rt=read('engine/rw_kernel_gpu/backends/rt_beauty/rt1b_shared_device.h'),shader=read('engine/rw_kernel_gpu/backends/rt_beauty/rt3c2_pathtrace.hlsl'),resolve=read('engine/rw_kernel_gpu/backends/rt_beauty/rw_rt_regional_surfaces.hlsli'),smoke=read('engine/rw_kernel_gpu/backends/d3d12_raster/raster_smoke.cpp');
 for(const token of ['MG_MANAGED_REGIONAL_REQUIRES_OPAQUE_RASTER_OR_RAW107','input.rt_diagnostic_view==107','input.rt_quality_scale_percent==100'])assert.ok(host.includes(token),token);
 assert.match(dcomp,/regional&&rw_rt5::progressive\(h->current->mode\)&&profile!=0u/);
 for(const token of ['rw_rt_regional_surfaces::append(typed,*regional,draw,compiled,gas?gas->source().attribute_count():0u)','compiled->instance_count!=materialOwnerCount','materialView.Buffer.NumElements=materialOwnerCount','(!rawCoat&&!gasFinal&&!opticalFinal)||(finalAdaptive&&!gasFinal&&!opticalFinal)'])assert.ok(rt.includes(token),token);
 assert.match(rt,/const bool opticalFinal=finalReference&&!gas&&diagnosticView==0u&&!interactive&&!rr1dActive&&rt3c2b_enabled_&&rt3d_temporal_&&beauty.lighting_mode==0u&&rw_optical_scene::final_optical_scope\(regional,compiled\)/);
 assert.match(rt,/const bool gasFinal=gas&&finalReference&&diagnosticView==0u&&!interactive&&!rr1dActive&&rt3c2b_enabled_&&rt3d_temporal_&&beauty.lighting_mode==0u/);
 for(const token of ['geometryNormalStart','rwRtResolveRegional','GeometryIndex()','materialOwner'])assert.ok(shader.includes(token),token);
 for(const fn of ['rwRtMaterialFootprint','rwRtMaterialEvaluate','rwRtMaterialCoat','rwRtMappedNormal','rwRtMaterialEmission'])assert.match(shader,new RegExp(fn+'\\(materialOwner,'));
 assert.match(resolve,/span.normalStart!=count-ownerCount\+span.padding.z/);assert.doesNotMatch(resolve,/GetDimensions/);
 for(const token of ['--relay-rt','RELAY_RT_BASELINE_PARITY','RELAY_RT_DIRECT_OWNER','RELAY_RT_DYNAMIC_OWNER','RELAY_RT_EMISSION_PARITY','RELAY_RT_RESTORE','RELAY_RT_UNSUPPORTED_RECONSTRUCTION'])assert.ok(smoke.includes(token),token);
});

import {createPhotometricDiagnosticState,photometricSceneRequest,admitPhotometricReceipt,createPhotometricDiagnosticPanel} from '../ui/photometric_scene_diagnostic.js';
const photoScene=()=>photometricSceneRequest({revision:17},[{id:'user:other'},{id:'user:emit'}],[{objectId:'b',materialId:'user:other'},{objectId:'a',materialId:'user:emit'}]);
const photoRequest=(reference=true)=>({scene:photoScene(),references:reference?{'user:emit':{luminanceCdM2:1000,color:[1,1,1],coatWeight:0,coatIor:1.5,coatColor:[1,1,1]}}:{},scale:{whiteCdM2:1000},sample:reference?{random:[0.5,0.25,0.5],receiverMm:[0,0,1000]}:null});
function photoReceipt(request){const active=Object.hasOwn(request.references,'user:emit'),exitance=active?1000*Math.PI:null,flux=active?exitance*.01:null;return {schema:'rw.photometricEmitterPlan/1',scope:'EXPLICIT_UNIFORM_REFERENCE_NOT_SCENE_LIGHTING',documentRevision:request.scene.expectedRevision,sceneCalibration:'UNDEFINED',targetAdmission:'UNQUALIFIED',sidePolicy:'ONE_SIDED_TRANSFORMED_WINDING',scale:request.scale,owners:[{ownerIndex:0,materialUid:'user:emit',areaM2:.01,triangleCount:2,degenerateCount:0,explicitReference:active,referenceExitanceLmM2:exitance,referenceFluxLm:flux},{ownerIndex:1,materialUid:'user:other',areaM2:.02,triangleCount:3,degenerateCount:1,explicitReference:false,referenceExitanceLmM2:null,referenceFluxLm:null}],emitterTriangleCount:active?2:0,totalReferenceFluxLm:flux??0,sample:active?{instanceUid:'a',triangle:1,ownerIndex:0,materialUid:'user:emit',barycentric:[.5,.25,.25],positionMm:[0,0,0],geometricNormal:[0,0,1],triangleProbability:.5,areaPdfM2:100,distanceM:1,exitCosine:1,solidAnglePdf:100,outgoingRgbCdM2:[1000,1000,1000],relativeRgb:[1,1,1]}:null};}
test('S175 photometric receipt keeps unknown owners distinct, validates flux and area-to-solid-angle PDF',()=>{
 const request=photoRequest(),report=photoReceipt(request);assert.deepEqual(request.scene.knownMaterials,['user:emit','user:other']);assert.equal(admitPhotometricReceipt(report,request),report);
 for(const edit of [r=>r.documentRevision++,r=>r.targetAdmission='PASS',r=>r.sceneCalibration='CALIBRATED',r=>r.owners[1].referenceFluxLm=0,r=>r.owners[0].referenceFluxLm*=2,r=>r.emitterTriangleCount++,r=>r.sample.solidAnglePdf=99,r=>r.sample.relativeRgb[0]=2,r=>r.sample.ownerIndex=1,r=>r.sample.geometricNormal=[0,0,2]]){const r=structuredClone(report);edit(r);assert.throws(()=>admitPhotometricReceipt(r,request),/RW_PHOTO_RECEIPT_INVALID/);}
 const back=structuredClone(report);back.sample.exitCosine=-1;back.sample.solidAnglePdf=null;back.sample.outgoingRgbCdM2=[0,0,0];back.sample.relativeRgb=[0,0,0];assert.equal(admitPhotometricReceipt(back,request),back);
 const empty=photoRequest(false);assert.equal(admitPhotometricReceipt(photoReceipt(empty),empty).totalReferenceFluxLm,0);
});
test('S175 diagnostic captures actual revision and rejects stale results without writing scene or appearance',async()=>{
 const doc={createElement(tag){return {tag,dataset:{},style:{},children:[],events:{},append(...children){this.children.push(...children)},setAttribute(k,v){this[k]=v},addEventListener(k,v){this.events[k]=v}}}};
 const state=createPhotometricDiagnosticState();let revision=17,stale=false;const calls=[];const getSceneRequest=()=>({...photoScene(),expectedRevision:revision});
 const args={document:doc,state,getSceneRequest,refresh:()=>{},invoke:async(cmd,payload)=>{calls.push([cmd,payload]);const r=photoReceipt(payload.command.payload);if(stale)revision++;return r;}};
 let panel=createPhotometricDiagnosticPanel(args);assert.equal(panel.open,false);await panel.children[2].events.click();assert.equal(state.capture.owners.length,2);assert.equal(state.report,null);assert.equal(calls[0][1].command.id,'scene.photometric_reference');
 panel=createPhotometricDiagnosticPanel(args);const stage=panel.children.find(c=>c.textContent==='STAGE & SAMPLE');assert.ok(stage);await stage.events.click();assert.equal(state.report.totalReferenceFluxLm,10*Math.PI);assert.equal(calls[1][1].command.payload.references['user:emit'].coatWeight,0);
 stale=true;await createPhotometricDiagnosticPanel(args).children[2].events.click();assert.equal(state.report,null);assert.equal(state.capture,null);assert.match(state.error,/STALE_SCENE/);
});
test('S175 native emitter table uses admitted MAS spans, expanded instance budget and separate material proof; production gates unchanged',()=>{
 const source=read('engine/rw_kernel_gpu/src/photometric_emitters.rs'),cmd=read('src-tauri/src/editor_document/commands.rs'),host=read('src-tauri/src/editor_document/material_geometry.rs'),compiler=read('engine/rw_texture_compiler/src/physical_reference.rs');
 for(const token of ['plan.instances()','plan.spans()','MAX_VISITED_TRIANGLES','MAX_EMITTER_TRIANGLES','RW_PHOTO_REFERENCE_OWNER_MISSING','partition_point','emission_coat_exitance','pdf*distance*distance/mu'])assert.ok(source.includes(token),token);
 assert.ok(cmd.indexOf('scene.photometric_reference')<cmd.indexOf('let before=s.data.clone()'));assert.match(host,/EmitterPlan::prepare\(&plan,&request.references/);assert.match(compiler,/uniform_emitter_reference/);assert.match(compiler,/layer_entry\(surface,"geometry_opacity"\)\?\.uniform\(\)!=Some\(UniformValue::Number\(1\.0\)\)/);
 assert.match(read('ui/app.js'),/createPhotometricDiagnosticPanel\(\{document,state:photometricDiagnosticState/);
});
test('S175 resolved emitter receipt distinguishes unqualified physical owners and rejects stale appearance',async()=>{
 const request={...photoRequest(),resolved:true};const r=photoReceipt(request);r.scope='RESOLVED_UNIFORM_PHYSICAL_REFERENCE_NOT_SCENE_LIGHTING';r.projectSha256='a'.repeat(64);r.resolvedReferences=request.references;r.unqualifiedOwners={'user:other':'RW_PHOTO_UNIFORM_EMITTER_UNQUALIFIED'};assert.equal(admitPhotometricReceipt(r,request),r);
 const missing=structuredClone(r);delete missing.unqualifiedOwners['user:other'];assert.throws(()=>admitPhotometricReceipt(missing,request),/RW_PHOTO_RECEIPT_INVALID/);
 const doc={createElement(tag){return {tag,dataset:{},style:{},children:[],events:{},append(...children){this.children.push(...children)},setAttribute(k,v){this[k]=v},addEventListener(k,v){this.events[k]=v}}}};let rev=1,stale=false;const state=createPhotometricDiagnosticState(),project={userMaterials:[],assignments:[]};let calls=[];
 const args={document:doc,state,getSceneRequest:photoScene,getProject:()=>project,getProjectRevision:()=>rev,refresh:()=>{},invoke:async(cmd,payload)=>{calls.push([cmd,payload]);if(cmd==='editor_dispatch')return photoReceipt(payload.command.payload);if(stale)rev++;return structuredClone(r);}};
 await createPhotometricDiagnosticPanel(args).children[2].events.click();const run=()=>createPhotometricDiagnosticPanel(args).children.find(c=>c.textContent==='RESOLVE UNIFORM MATERIAL EMITTERS').events.click();await run();assert.equal(calls.at(-1)[0],'rw_scene_photometric_stage');assert.equal(calls.at(-1)[1].project,project);assert.equal(state.report.scope,r.scope);stale=true;await run();assert.equal(state.report,null);assert.match(state.error,/STALE_SCENE/);
});

test('S176 direct illuminance receipt validates request, sample partition, geometric policy and physical statistics',()=>{
 const q={...photoRequest(),direct:{receiverMm:[0,0,1000],receiverNormal:[0,0,-2],sampleCount:128,seed:42}};
 const r=photoReceipt(q),stats=(v,se)=>({meanRgbLux:[v,v,v],standardErrorRgbLux:[se,se,se],meanYLux:v,standardErrorYLux:se});
 r.direct={scope:'STAGED_SUBSET_DIRECT_ILLUMINANCE_REFERENCE',visibilityPolicy:'ALL_TRIANGLES_TWO_SIDED_OPAQUE_GEOMETRY_ONLY',request:q.direct,unitReceiverNormal:[0,0,-1],endpointEpsilonMm:0.00001,emitterBackface:0,receiverBackface:0,blocked:64,visible:64,noEmitter:0,occluderTriangles:4,triangleTests:256,unoccluded:stats(10,.2),geometricVisible:stats(5,.5)};
 assert.equal(admitPhotometricReceipt(r,q),r);
 for(const edit of [d=>d.request.seed++,d=>d.unitReceiverNormal=[0,0,1],d=>d.visible++,d=>d.visibilityPolicy='PHYSICAL_OPACITY',d=>d.triangleTests=9000000,d=>d.occluderTriangles++,d=>d.geometricVisible.meanYLux=6,d=>d.geometricVisible.meanRgbLux=[20,20,20],d=>d.noEmitter=128,d=>d.unoccluded.standardErrorYLux=-1]){const bad=structuredClone(r);edit(bad.direct);assert.throws(()=>admitPhotometricReceipt(bad,q),/RW_PHOTO_DIRECT_RECEIPT_INVALID/);}
 assert.throws(()=>admitPhotometricReceipt({...r,direct:null},q),/RW_PHOTO_DIRECT_RECEIPT_INVALID/);
 assert.throws(()=>admitPhotometricReceipt(r,photoRequest()),/RW_PHOTO_DIRECT_RECEIPT_INVALID/);
});
test('S176 bounded geometric direct estimator is opt-in and shares the authorized snapshot',()=>{
 const source=read('engine/rw_kernel_gpu/src/photometric_emitters.rs'),host=read('src-tauri/src/material_composition_host.rs'),editor=read('src-tauri/src/editor_document/material_geometry.rs'),ui=read('ui/photometric_scene_diagnostic.js');
 for(const token of ['MAX_DIRECT_TRIANGLE_TESTS','DIRECT_ENDPOINT_EPSILON_MM','next_uniform','cosine/pdf','clear.push(a)?;visible.push(b)?','blocker.instance==instance&&blocker.triangle==draw.triangle','STAGED_SUBSET_DIRECT_ILLUMINANCE_REFERENCE'])assert.ok(source.includes(token),token);
 assert.match(host,/direct\.map\(\|r\|emitters\.estimate_direct\(r,cancel\)\)/);assert.match(editor,/request\.direct\.map\(\|r\|emitters\.estimate_direct/);assert.match(ui,/state\.direct&&\(reference\|\|resolved\)/);assert.match(ui,/sceneStamp\(\)!==stamp/);
});

test('S176 diagnostic direct mode sends exact receiver/seed, displays both estimators and rejects stale results',async()=>{
 const doc={createElement(tag){return {tag,dataset:{},style:{},children:[],events:{},append(...children){this.children.push(...children)},setAttribute(k,v){this[k]=v},addEventListener(k,v){this.events[k]=v}}}};
 const state=createPhotometricDiagnosticState();let revision=17,stale=false;const calls=[];
 const args={document:doc,state,getSceneRequest:()=>({...photoScene(),expectedRevision:revision}),refresh:()=>{},invoke:async(cmd,payload)=>{const q=payload.command.payload;calls.push(q);const r=photoReceipt(q);if(q.direct){const z={meanRgbLux:[0,0,0],standardErrorRgbLux:[0,0,0],meanYLux:0,standardErrorYLux:0};r.direct={scope:'STAGED_SUBSET_DIRECT_ILLUMINANCE_REFERENCE',visibilityPolicy:'ALL_TRIANGLES_TWO_SIDED_OPAQUE_GEOMETRY_ONLY',request:q.direct,unitReceiverNormal:[0,0,-1],endpointEpsilonMm:0.00001,emitterBackface:q.direct.sampleCount,receiverBackface:0,blocked:0,visible:0,noEmitter:0,occluderTriangles:4,triangleTests:0,unoccluded:z,geometricVisible:z};}if(stale)revision++;return r;}};
 await createPhotometricDiagnosticPanel(args).children[2].events.click();assert.equal(calls[0].direct,undefined);assert.equal(state.direct,false);
 const toggle=createPhotometricDiagnosticPanel(args).children.find(x=>x.children?.[0]?.textContent==='Direct illuminance reference').children[1];toggle.checked=true;toggle.events.change();
 const panel=createPhotometricDiagnosticPanel(args);const seed=panel.children.find(x=>x.children?.[0]?.textContent==='Deterministic seed').children[1];seed.value='123';seed.events.change();assert.equal(state.seed,123);
 const run=()=>createPhotometricDiagnosticPanel(args).children.find(x=>x.textContent==='STAGE & SAMPLE').events.click();await run();assert.deepEqual(calls.at(-1).direct,{receiverMm:[0,0,1000],receiverNormal:[0,0,-1],sampleCount:128,seed:123});assert.equal(state.report.direct.emitterBackface,128);assert.ok(createPhotometricDiagnosticPanel(args).children.some(x=>x.textContent?.startsWith('Opaque geometry ·')));
 stale=true;await run();assert.equal(state.report,null);assert.match(state.error,/STALE_SCENE/);
});

test('S176 optional cosine MIS receipt uses exact proposal policy, independent hit partition and bounded work',()=>{
 const q={...photoRequest(),direct:{receiverMm:[0,0,1000],receiverNormal:[0,0,-1],sampleCount:128,seed:42,compareMis:true}};
 const r=photoReceipt(q),stats=(v,se)=>({meanRgbLux:[v,v,v],standardErrorRgbLux:[se,se,se],meanYLux:v,standardErrorYLux:se});
 r.direct={scope:'STAGED_SUBSET_DIRECT_ILLUMINANCE_REFERENCE',visibilityPolicy:'ALL_TRIANGLES_TWO_SIDED_OPAQUE_GEOMETRY_ONLY',request:q.direct,unitReceiverNormal:[0,0,-1],endpointEpsilonMm:0.00001,emitterBackface:0,receiverBackface:0,blocked:64,visible:64,noEmitter:0,occluderTriangles:4,triangleTests:600,unoccluded:stats(10,.2),geometricVisible:stats(5,.5),mis:{policy:'ONE_LIGHT_ONE_COSINE_POWER_HEURISTIC_BETA2',emitterHits:1,otherHits:1,misses:126,noEmitter:0,statistics:stats(4.9,.45)}};
 assert.equal(admitPhotometricReceipt(r,q),r);
 for(const edit of [d=>d.mis=null,d=>d.mis.policy='BALANCE',d=>d.mis.emitterHits++,d=>d.mis.statistics.meanRgbLux[1]=-1,d=>d.triangleTests=1025,d=>d.request.compareMis=false]){const bad=structuredClone(r);edit(bad.direct);assert.throws(()=>admitPhotometricReceipt(bad,q),/RW_PHOTO_DIRECT_RECEIPT_INVALID/);}
 const source=read('engine/rw_kernel_gpu/src/photometric_emitters.rs');assert.match(source,/binary_search_by_key\(&\(hit.instance,hit.triangle\)/);assert.match(source,/power_weight\(pdf_bsdf,p_light\)/);assert.match(source,/power_weight\(pdf,cosine\/std::f64::consts::PI\)/);
});

import {admitPhotometricSurfaceReceipt} from '../ui/photometric_scene_diagnostic.js';
const surfaceRequest=()=>({expectedRevision:17,materialUid:'user:emit',direct:{receiverMm:[0,0,1000],receiverNormal:[0,0,-1],sampleCount:128,seed:42,compareMis:false}});
function surfaceReceipt(q){const stats={meanRgbLux:[10,10,10],standardErrorRgbLux:[.1,.1,.1],meanYLux:10,standardErrorYLux:.1};return {schema:'rw.photometricSurfaceReference/1',scope:'SELECTED_OWNER_AUTHORED_UV_CPU_REFERENCE',proposal:'WORLD_AREA_ONLY',visibilityPolicy:'ALL_TRIANGLES_TWO_SIDED_OPAQUE_GEOMETRY_ONLY',targetAdmission:'UNQUALIFIED',sceneCalibration:'UNDEFINED',documentRevision:q.expectedRevision,projectSha256:'b'.repeat(64),estimate:{materialUid:q.materialUid,areaM2:.01,request:structuredClone(q.direct),sampleCount:128,visibleCount:128,triangleTests:256,fluxLm:10*Math.PI,fluxStandardErrorLm:.5,unoccluded:structuredClone(stats),geometricVisible:structuredClone(stats),probe:{instanceUid:'a',triangle:1,positionMm:[0,0,0],metricMm:[-25,325],geometricNormal:[0,0,1],barycentric:[.5,.25,.25],triangleProbability:.5,triangleAreaM2:.005,areaPdfM2:100,solidAnglePdf:100,exitCosine:1,receiverCosine:1,visible:true},probeEmitter:{luminanceCdM2:1000,color:[1,1,1],coatWeight:0,coatIor:1.5,coatColor:[1,1,1]},probeExitanceLmM2:1000*Math.PI,probeOutgoingRgbCdM2:[1000,1000,1000]},sources:['emission_luminance','emission_color','coat_weight','coat_color','coat_ior'].map((semantic,i)=>({semantic,entry:{semantic},reference:{route:['PHYSICAL_FIXED_BASE_MIP','PHYSICAL_POST_SAMPLE','NORMALIZED_METRIC_BASE_REFERENCE','UNIFORM','UNIFORM'][i]}}))};}
test('S177 spatial owner receipt separates sampled flux, UV and exact area proposal from GPU admission',()=>{
 const q=surfaceRequest(),r=surfaceReceipt(q),owner={materialUid:q.materialUid,areaM2:.01};assert.equal(admitPhotometricSurfaceReceipt(r,q,owner),r);
 for(const edit of [r=>r.targetAdmission='PASS',r=>r.proposal='FLUX_CDF',r=>r.documentRevision++,r=>r.estimate.materialUid='user:other',r=>r.estimate.areaM2=.02,r=>r.estimate.probe.metricMm=[NaN,0],r=>r.estimate.probe.areaPdfM2=10,r=>r.estimate.probe.solidAnglePdf=99,r=>r.estimate.fluxStandardErrorLm=-1,r=>r.estimate.request.compareMis=true,r=>r.sources.pop(),r=>r.sources[0].entry.semantic='coat_ior']){const bad=structuredClone(r);edit(bad);assert.throws(()=>admitPhotometricSurfaceReceipt(bad,q,owner),/RW_PHOTO_SURFACE_RECEIPT_INVALID/);}
});
test('S177 selected surface action uses authorized project and discards stale results',async()=>{
 const doc={createElement(tag){return {tag,dataset:{},style:{},children:[],events:{},append(...children){this.children.push(...children)},setAttribute(k,v){this[k]=v},addEventListener(k,v){this.events[k]=v}}}};let rev=1,stale=false;const state=createPhotometricDiagnosticState(),project={userMaterials:[],assignments:[]},calls=[];
 const args={document:doc,state,getSceneRequest:photoScene,getProject:()=>project,getProjectRevision:()=>rev,refresh:()=>{},invoke:async(cmd,payload)=>{calls.push([cmd,payload]);if(cmd==='editor_dispatch')return photoReceipt(payload.command.payload);if(stale)rev++;return surfaceReceipt(payload);}};
 await createPhotometricDiagnosticPanel(args).children[2].events.click();state.direct=true;state.compareMis=true;const run=()=>createPhotometricDiagnosticPanel(args).children.find(x=>x.textContent==='SAMPLE SELECTED MATERIAL SURFACE').events.click();await run();assert.equal(calls.at(-1)[0],'rw_scene_photometric_surface');assert.equal(calls.at(-1)[1].project,project);assert.deepEqual(calls.at(-1)[1].direct,surfaceRequest().direct);assert.equal(state.surfaceReport.estimate.areaM2,.01);assert.ok(createPhotometricDiagnosticPanel(args).children.some(x=>x.textContent?.startsWith('Estimated flux')));stale=true;await run();assert.equal(state.surfaceReport,null);assert.match(state.error,/STALE_SCENE/);
});
test('S177 uses explicit authored corners, selected material closure and actual physical fixed artifact',()=>{
 const gpu=read('engine/rw_kernel_gpu/src/photometric_emitters.rs'),compiler=read('engine/rw_texture_compiler/src/physical_reference.rs'),planner=read('engine/rw_material_system/src/material_ir/planner.rs'),host=read('src-tauri/src/material_composition_host.rs');
 for(const token of ['RW_PHOTO_AUTHORED_UV_REQUIRED','plan.prepare_context(t.instance,true,false,&[])','context.sample(plan.instances()[instance].mesh_index,draw.triangle,1,0,draw.barycentric)','RW_PHOTO_SURFACE_OWNER_MISMATCH','exitance/p.area_pdf_m2','geometry.triangles.binary_search_by_key'])assert.ok(gpu.includes(token),token);
 assert.match(compiler,/artifact\.sample_metric\(0,mm\)/);assert.match(compiler,/evaluate_metric_points\(plan,root,points,sources/);assert.match(planner,/evaluate_metric_coordinates\(p,root,points.len\(\),points.iter\(\).copied\(\)/);assert.match(host,/readback.roots.retain\(\|k,_\|selected\(k\)\)/);assert.match(host,/RW_PHOTO_SURFACE_SOURCE_UNAVAILABLE/);assert.match(host,/batch.evaluate\(&values,cancel\)/);
});
