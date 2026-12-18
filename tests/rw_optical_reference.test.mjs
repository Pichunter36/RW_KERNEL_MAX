import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {OPTICAL_DIAGNOSTIC_VARIANTS,createOpticalDiagnosticState,admitOpticalDiagnostic,createOpticalDiagnosticPanel} from '../ui/material_optical_diagnostic.js';
const read=p=>readFileSync(new URL('../'+p,import.meta.url),'utf8');
const ids=[...read('engine/rw_material_system/src/surface_profile.rs').matchAll(/(?:p|frame)!\("([a-z_]+)"/g)].map(m=>m[1]);
const active=['base_color','base_metalness','specular_roughness','coat_weight','geometry_normal','emission_color'];
const pathReceipt=()=>{let weight=[1,1,1];const depths=[0,1,2,1,0],ior=[1,1.5,1.33,1.5,1],attenuation=[[1,1,1],[.5,.8,1],[1,1,1],[.5,.8,1]];const steps=attenuation.map((a,i)=>{const ei=ior[i],et=ior[i+1],f=(ei/et)**2;weight=weight.map((v,k)=>v*a[k]*f);return {kind:'TRANSMIT',delta:true,eventProbability:1-((ei-et)/(ei+et))**2,etaIncident:ei,etaTransmitted:et,radianceEtaFactor:f,segmentAttenuation:a,direction:[0,0,-1],radianceWeight:weight,depthBefore:depths[i],depthAfter:depths[i+1]}});return {scope:'CPU_DELTA_PATH_NOT_SCENE',fixture:'NESTED_MEDIA',finalDepth:0,steps,radianceWeight:[.25,.64,1],expectedRadianceWeight:[.25,.64,1]}};
const receipt=variant=>({propertyTransport:{abi:0x00010001,propertyCount:41,rowBytes:672,owners:1,scope:'UNIFORM_CANDIDATE_NOT_SCENE',packetSha256:'b'.repeat(64),semanticIdentities:['a'.repeat(64)]},pathProof:pathReceipt(),schema:'rw.material.opticalDiagnostic/1',fixture:'MG02',variant,scope:'CPU_REFERENCE_NOT_GPU',status:'PASS',gpuVisualStatus:'NOT_EXECUTED',energyConserved:true,propertyCount:41,bundleIdentity:'a'.repeat(64),descriptors:ids.map(id=>({descriptor:{id,group:'test',kind:'unit',rate:'U'},existingSixSlot:active.includes(id)})),sample:{coverage:1,holePower:0,reflectedPower:.04,transmittedPower:.96,interface:{fresnel:.04},mediumAttenuation:[1,1,1],transmittedAfterPath:[.96,.96,.96],absorbedAfterPath:[0,0,0]},expected:{reflectedPower:.04,holePower:0,mediumAttenuation:[1,1,1]},events:Array.from({length:3},()=>({kind:'TRANSMIT',eventProbability:.96,direction:[0,0,-1],conditionalPower:[1,1,1]}))});
test('all 41 D22 property IDs appear exactly once; production six-slot adapter remains explicitly bounded',()=>{
 const spec=read('doc/standards/RW_PBR_SURFACE_AND_MATERIAL_GRAPH_1_0_RU.md');const table=spec.slice(spec.indexOf('| Base (4)'),spec.indexOf('Canonical property descriptors:'));
 const expected=[...table.matchAll(/`([a-z_]+)`/g)].map(m=>m[1]);assert.equal(expected.length,41);assert.equal(ids.length,41);assert.deepEqual([...ids].sort(),[...expected].sort());
 const p=read('engine/rw_material_system/src/prepare.rs');assert.match(p,/surface_profile::existing_input_semantic\(name\)/);assert.match(p,/m\.inputs\.len\(\)>6/);
});
test('MG02 rejects stale, duplicate, inconsistent and falsely GPU-qualified evidence',()=>{
 const r=receipt('CLEAR');assert.equal(admitOpticalDiagnostic(r,'CLEAR'),r);
 assert.throws(()=>admitOpticalDiagnostic(r,'CUTOUT'),/MG02_RECEIPT_INVALID/);assert.throws(()=>admitOpticalDiagnostic({...r,gpuVisualStatus:'PASS'},'CLEAR'),/MG02_RECEIPT_INVALID/);
 assert.throws(()=>admitOpticalDiagnostic({...r,descriptors:[...r.descriptors.slice(0,40),r.descriptors[0]]},'CLEAR'),/MG02_RECEIPT_INVALID/);
 assert.throws(()=>admitOpticalDiagnostic({...r,sample:{...r.sample,transmittedAfterPath:[.96,.5,.96]}},'CLEAR'),/MG02_RECEIPT_INVALID/);
 assert.throws(()=>admitOpticalDiagnostic({...r,events:[...r.events.slice(0,2),{...r.events[2],kind:'FAKE'}]},'CLEAR'),/MG02_RECEIPT_INVALID/);
});
test('MG02 Diagnostic runs read-only native command, resets stale report and copies exact JSON',async()=>{
 const document={createElement(tag){return {tag,dataset:{},style:{},children:[],events:{},append(...children){this.children.push(...children)},setAttribute(k,v){this[k]=v},addEventListener(k,v){this.events[k]=v}}}};
 const state=createOpticalDiagnosticState(),calls=[],copies=[];let fail=false;
 const args={document,state,invoke:async(cmd,payload)=>{calls.push([cmd,payload]);if(fail)throw Error('native fail');return receipt(payload.command.payload.variant)},refresh:()=>{},clipboard:{writeText:async text=>copies.push(JSON.parse(text))}};
 let panel=createOpticalDiagnosticPanel(args);await panel.children[2].children[1].events.click();assert.deepEqual(calls[0],['editor_dispatch',{command:{id:'scene.material_optical_diagnostic',payload:{variant:'CLEAR'}}}]);assert.equal(state.report.variant,'CLEAR');
 panel=createOpticalDiagnosticPanel(args);await panel.children.at(-1).events.click();assert.deepEqual(copies,[state.report]);const select=panel.children[2].children[0];select.value='TIR';select.events.change();assert.equal(state.report,null);assert.equal(state.variant,'TIR');fail=true;await createOpticalDiagnosticPanel(args).children[2].children[1].events.click();assert.match(state.error,/native fail/);assert.equal(state.report,null);assert.equal(state.busy,false);assert.equal(OPTICAL_DIAGNOSTIC_VARIANTS.length,7);
});
test('MG02 uses existing Diagnostic panel and native pre-mutation dispatch; optics are not GPU admission',()=>{
 const app=read('ui/app.js'),cmd=read('src-tauri/src/editor_document/commands.rs'),core=read('engine/rw_material_system/src/optical_reference.rs');assert.match(app,/createOpticalDiagnosticPanel\(\{document,state:materialOpticalDiagnosticState/);assert.match(cmd,/scene\.material_optical_diagnostic.*optical_reference::diagnostic_report/);assert.ok(cmd.indexOf('scene.material_optical_diagnostic')<cmd.indexOf('let before=s.data.clone()'));assert.match(core,/CPU_REFERENCE_NOT_GPU/);assert.match(core,/gpuVisualStatus":"NOT_EXECUTED/);
});
test('MG02R arithmetic uses existing hardware runner and fenced GPU readback, not a CPU result substitute',()=>{
 const b='engine/rw_kernel_gpu/backends/d3d12_raster/';const h=read(b+'material_execution/optical_reference_probe_d3d12.h');const shader=read(b+'material_execution/optical_reference_probe.hlsl');const probe=read(b+'typed_texture/typed_texture_probe.cpp');const bat=read(b+'typed_texture/run_typed_texture_probe.bat');
 assert.match(probe,/if\(optical\)\{run_optical_reference_probe/);assert.match(h,/list->Dispatch/);assert.match(h,/CopyBufferRegion\(readback/);assert.match(h,/WaitForSingleObject/);assert.match(h,/matches\(actual,cases\[i\]\.expected/);assert.match(shader,/rwOpticalReference\(Queries\[id.x\]\)/);assert.match(bat,/optical_reference_probe\.hlsl/);assert.match(read('scripts/RUN_MATERIAL_QA.bat'),/--optical-reference/);
});

test('MG02 validates exact property transport and nested path evidence',()=>{
 const r=receipt('CLEAR');assert.throws(()=>admitOpticalDiagnostic({...r,propertyTransport:{...r.propertyTransport,rowBytes:48}},'CLEAR'),/MG02_RECEIPT_INVALID/);assert.throws(()=>admitOpticalDiagnostic({...r,propertyTransport:{...r.propertyTransport,semanticIdentities:['c'.repeat(64)]}},'CLEAR'),/MG02_RECEIPT_INVALID/);
 const p=r.pathProof;assert.throws(()=>admitOpticalDiagnostic({...r,pathProof:{...p,finalDepth:1}},'CLEAR'),/MG02_RECEIPT_INVALID/);const steps=p.steps.map((t,i)=>i===1?{...t,radianceEtaFactor:1}:t);assert.throws(()=>admitOpticalDiagnostic({...r,pathProof:{...p,steps}},'CLEAR'),/MG02_RECEIPT_INVALID/);
});
test('Full-census Uniform v1 layout matches Rust, HLSL and private probe; scene ABI unchanged',()=>{
 const base='engine/rw_kernel_gpu/backends/d3d12_raster/material_execution/';const hlsl=read(base+'rw_pbr_uniform_layout.hlsli'),fixture=read(base+'rw_optical_reference_fixture.h'),gpu=read(base+'optical_reference_probe_d3d12.h'),shader=read(base+'optical_reference_probe.hlsl');
 const transport=read('engine/rw_material_system/src/property_transport.rs');assert.match(transport,/ABI:u32=0x0001_0001/);assert.match(transport,/ROW_BYTES:usize=16\+PROPERTY_COUNT\*16/);assert.match(fixture,/sizeof\(UniformRow\)==672/);assert.match(fixture,/sizeof\(WireQuery\)==688/);assert.match(gpu,/sizeof\(WireQuery\)/);assert.match(gpu,/std::memcmp\(row,&cases\[i\]\.query\.material,sizeof\(UniformRow\)\)/);assert.match(gpu,/pbr_uniform\.bin/);assert.match(read('engine/rw_material_system/tests/material_ir.rs'),/fn pbr_uniform_native_gpu_fixture/);assert.match(read('scripts/run_material_native_cargo.mjs'),/MATERIAL_QA_MISSING_PBR_UNIFORM_FIXTURE/);assert.match(shader,/StructuredBuffer<RW_PbrOpticalQuery>/);
 const required=[...hlsl.matchAll(/^#define RW_PBR_([A-Z_]+) (\d+)u$/gm)].filter(m=>m[1]!=='COUNT');assert.equal(required.length,11);for(const [,name,index] of required)assert.equal(ids[Number(index)],name.toLowerCase());
 let lo=0,hi=0;for(const [,,raw] of required){const i=Number(raw);if(i<32)lo|=1<<i;else hi|=1<<(i-32);}assert.equal(lo,0xf75);assert.equal(hi,0x18);assert.match(hlsl,/uint4\(RW_PBR_ABI,0xf75u,0x18u,0u\)/);
 assert.match(transport,/Target::InspectUniform\|Target::SmoothOpticalDiagnostic/);assert.match(read('engine/rw_kernel_gpu/src/compiled_material_packet.rs'),/MATERIAL_PACKET_ABI:u32=0x00030004/);const compiler=read('engine/rw_texture_compiler/src/authoring_graph.rs');assert.match(compiler,/property_pipeline::prepare_surface_with_physical_ranges\(input.profile,input.plan,input.bindings,ranges.get\(id\).unwrap_or\(&no_ranges\)\)/);assert.match(compiler,/property_pipeline::auxiliary_root\(slot,input.plan,slot.id\(\)\)/);const prep=read('engine/rw_material_system/src/property_pipeline.rs');assert.match(prep,/Entry::map_ir\(key,plan,root\)/);assert.match(prep,/sealed_route\(&entry,plan,root\)/);assert.match(compiler,/table\.legacy_sources\(i\)/);
});

// Source gates for the existing DXR execution route, NOT hardware acceptance.
test('S117 exact upstream pin and private RAW107 scene transport stay fail closed',()=>{
 const p=JSON.parse(read('doc/references/openpbr_1_1_2/PIN.json'));
 assert.equal(p.nodeDef.version,'1.1.2');assert.equal(p.inputs.length,41);assert.equal(p.registryNameMatch,true);
 const ray=read('engine/rw_kernel_gpu/backends/rt_beauty/rt3c2_pathtrace.hlsl');
 const opt=read('engine/rw_kernel_gpu/backends/rt_beauty/rw_rt_optical_transport.hlsli');
 const host=read('engine/rw_kernel_gpu/backends/rt_beauty/rt1b_shared_device.h');
 assert.match(ray,/rwRtTraceOptical\(ray,payload\)/);assert.match(ray,/rwRtTraceOptical\(nextRay,indirect\)/);assert.match(ray,/rwRtTraceOptical\(specRay,reflected\)/);
 assert.match(opt,/shader\("anyhit"\)/);assert.match(opt,/IgnoreHit\(\)/);assert.match(opt,/TraceRay\(Scene,RAY_FLAG_FORCE_NON_OPAQUE/);
 assert.match(opt,/boundary\[8\],boundaryRow\[8\],medium\[8\]/);assert.match(opt,/pathMm=max\(0.0f,q.color.x\+skipped\),depthMm=current.roughCoat.z/);assert.match(opt,/rwDielAbsorption\(current.baseMetallic.x,depthMm,pathMm\)/);assert.match(opt,/rwClosureEventMeasure\(false,s.eventMass,conditionalPdf\)/);assert.match(opt,/pm\*rwDielTransmissionJac\(ei,et,vh,ct\):rwClosureReflectionPdf\(nv,D,lv\)/);
 assert.match(host,/hit.AnyHitShaderImport=symbols\[3\]/);assert.match(host,/optical_scene_.*!rawCoat/);assert.match(host,/control\[19\]=56.125f/);
 assert.match(read('engine/rw_kernel_gpu/backends/d3d12_raster/raster_smoke.cpp'),/--optical-scene/);
});

// S203: UI accepts only the native proof with separate event and direction masses.
test('S203 thin sheet closure proof retains both exact IORs and coincident delta directions',()=>{
 const r=receipt('THIN_SHEET'),forward=[0,0,-1],reflected=[0,0,1],p=[[0,2/26,24/26],[.75,.05,.2]],w=[.6,.4],ids=['a'.repeat(64),'c'.repeat(64)],m=p[0].map((x,i)=>w[0]*x+w[1]*p[1][i]);
 r.sample={...r.sample,reflectedPower:p[0][1],transmittedPower:p[0][2],transmittedAfterPath:Array(3).fill(p[0][2])};r.expected.reflectedPower=p[0][1];
 const branches=p.map((q,i)=>({identity:ids[i],weight:w[i],sample:{thinWalled:true,actualPathMm:0,interface:{etaIncident:1,etaTransmitted:[1.5,2][i],cosineIncident:1},holePower:q[0],reflectedPower:q[1],transmittedPower:q[2],mediumAttenuation:[1,1,1],holeDirection:forward,reflectedDirection:reflected,transmittedDirection:forward}}));
 const events=[[0,1],[1,0],[1,2]].map(([j,k])=>({branchIndex:j,branchIdentity:ids[j],kind:['HOLE','REFLECT','TRANSMIT'][k],direction:k===1?reflected:forward,conditionalEventMass:p[j][k],jointEventMass:w[j]*p[j][k],marginalEventMass:m[k],directionMass:k===1?m[1]:m[0]+m[2]}));
 r.closureMixProof={scope:'CPU_DELTA_MIX_NOT_SCENE',mixture:{branches,eventMasses:m,forward,reflected},expectedMasses:m,events};
 assert.equal(admitOpticalDiagnostic(r,'THIN_SHEET'),r);
 for(const mutate of [x=>delete x.closureMixProof,x=>x.closureMixProof.mixture.branches[1].sample.interface.etaTransmitted=1.7,x=>x.closureMixProof.events[2].directionMass=m[2],x=>x.closureMixProof.events[0].branchIdentity=ids[1],x=>x.closureMixProof.events[1].jointEventMass=m[0]+m[2]]){const bad=structuredClone(r);mutate(bad);assert.throws(()=>admitOpticalDiagnostic(bad,'THIN_SHEET'),/MG02_RECEIPT_INVALID/);}
 const native=read('engine/rw_material_system/src/optical_reference.rs');assert.match(native,/ThinSheetMix::evaluate/);assert.match(native,/closureMixProof/);assert.match(native,/Active solid medium requires an independent boundary and medium-stack policy/);
});
