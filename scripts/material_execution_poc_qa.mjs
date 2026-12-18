/** A1.5a/b private renderer source boundary and portable layout/oracle gate. */
import {readFileSync} from 'node:fs';
import {resolve,dirname} from 'node:path';
import {fileURLToPath} from 'node:url';
import assert from 'node:assert/strict';
import {runPortableCppQa} from './portable_cpp_qa.mjs';
const root=resolve(dirname(fileURLToPath(import.meta.url)),'..');
const read=p=>readFileSync(resolve(root,p),'utf8');
const base='engine/rw_kernel_gpu/backends/d3d12_raster/material_execution/';
const shader=read(base+'rw_material_execution_poc.hlsli')+read(base+'rw_material_execution_core.hlsli');
const rust=read('engine/rw_material_system/src/material_ir/renderer_poc.rs');
const cpp=read(base+'rw_material_execution_poc.h');
const ids=read(base+'rw_material_execution_ids.h');
const vocabulary=[...ids.matchAll(/^#define RW_A15_(\w+) (\d+)u$/gm)];
assert.equal(vocabulary.length,22);
for(const [,id,n] of vocabulary){
 const value=Number(n);const ty=id.startsWith('MAX_')?'usize':'u32';
 const literal=id==='MAX_OWNERS'?'20_000':String(value);
 assert.match(rust,new RegExp(`const ${id}: ${ty} = ${literal};`));
 assert.ok(cpp.includes('RW_A15_'+id)||shader.includes('RW_A15_'+id),`unused opcode/limit ${id}`);
}
assert.match(cpp,/#include "rw_material_execution_ids.h"/);
assert.match(shader,/#include "rw_material_execution_ids.h"/);
assert.match(rust,/size_of::<Instruction>\(\) == 64/);
assert.match(cpp,/sizeof\(Instruction\)==64/);
assert.match(shader,/uint4 head; uint4 tail; float4 data; float4 mapping;/);
assert.match(shader,/rwMaterialRepeatUV\(uv,m\)/);
assert.match(shader,/SampleLevel\(/);
assert.match(read('scripts/RUN_MATERIAL_QA.bat'),/--material-execution/);
assert.match(read('engine/rw_kernel_gpu/backends/d3d12_raster/typed_texture/run_typed_texture_probe.bat'),/material_execution_probe\.hlsl/);
const binding=read('engine/rw_texture_compiler/src/execution_poc.rs');
// S143A: the unprojected fallback must be a value, not a trailing let statement.
// Targeted source regression only; Cargo compilation remains mandatory.
const settingsFallback=binding.split('let settings=if let Some((_,_,settings))=projection{settings}else{')[1]?.split('let [w,h] = fields.dimensions();')[0];
assert.ok(settingsFallback,'missing typed execution settings fallback');
assert.doesNotMatch(settingsFallback,/\blet\s+settings\s*=\s*CompileSettings\s*\{/);
assert.match(settingsFallback,/\bCompileSettings\s*\{[\s\S]*canonical_normal_positive_y:\s*false\s*\}\s*\}\s*;\s*$/);
for(const term of ['dep.scope','dep.library_uid','dep.resource_uid','dep.revision','dep.generation','dep.output','compile_native_field','RW_TX_EXECUTION_PACKET_BUDGET'])assert.ok(binding.includes(term));
const transport=read(base+'rw_material_execution_transport.h');
assert.match(transport,/RWA15B01/);assert.match(transport,/exact_artifact_slot/);
const gpu=read(base+'material_execution_probe_d3d12.h');assert.match(gpu,/record_artifact_upload/);assert.match(gpu,/verify_payload_sha256/);
// The probe and production routes share the interpreter, never the diagnostic transport.
for(const p of ['raster.hlsl','rw_beauty_reflection_maps.hlsli','../rt_beauty/rw_rt_material_maps.hlsli'])assert.match(read(base+'../'+p),/rw_material_execution_dynamic.hlsli/);
assert.match(read(base+'rw_material_execution_dynamic.hlsli'),/rw_material_execution_core.hlsli/);
for(const p of ['engine/rw_kernel_gpu/backends/d3d12_raster/raster.hlsl','engine/rw_kernel_gpu/backends/rt_beauty/rt3c2_pathtrace.hlsl','engine/rw_kernel_gpu/backends/dxr/dxr_first_frame.hlsl','src-tauri/src/rw_gpu_managed_viewport.rs']) assert.doesNotMatch(read(p),/rw_material_execution_poc|renderer_poc/);
runPortableCppQa({root,source:resolve(root,'tests/native/rw_material_execution_poc_portable.cpp'),label:'III-A1.5a/b material execution candidate'});

runPortableCppQa({root,source:resolve(root,'tests/native/rw_regional_material_plan_portable.cpp'),label:'II.2 regional material owner addressing candidate',checkShadowing:true});

runPortableCppQa({root,source:resolve(root,base+'optical_reference_fixture_portable.cpp'),label:'II.3/II.4 MG02R full-census Uniform transport and analytic oracle'});

// S200: the same arithmetic executes in the RAW107 and MG02R shaders.
runPortableCppQa({root,source:resolve(root,'tests/native/rw_s200_dielectric_portable.cpp'),label:'S200 shared dielectric scalar core',checkShadowing:true});
const diel=read(base+'../../shared/rw_dielectric_core.hlsli');
const opticalTransport=read(base+'../../rt_beauty/rw_rt_optical_transport.hlsli');
const opticalProbe=read(base+'rw_optical_reference_core.hlsli');
assert.match(opticalProbe,/#include "..\/..\/shared\/rw_dielectric_core.hlsli"/);
assert.match(opticalTransport,/#include "..\/shared\/rw_dielectric_core.hlsli"/);
for(const term of ['rwDielInterface','rwDielSheetR','rwDielAbsorption'])assert(opticalProbe.includes(term)&&opticalTransport.includes(term));
for(const term of ['rwDielTransmissionJac','rwDielRadianceEta','rwDielPick','rwDielCoverage'])assert(diel.includes(term)&&opticalTransport.includes(term));
assert.match(opticalTransport,/key=rwHash\(key\^rwHash\(GeometryIndex\(\)\)\)/);
assert.match(opticalTransport,/if\(!rwDielCoverage\(p.roughCoat.y,rwHash\(key\)\)\)\{IgnoreHit\(\);return;\}/);
assert.match(opticalTransport,/s.eventMass=proposal.mass;/);
assert.match(opticalTransport,/rwClosureEventMeasure\(true,s.eventMass,0.0f\)/);
assert.match(opticalTransport,/rwClosureEventMeasure\(false,s.eventMass,conditionalPdf\)/);
assert.match(opticalTransport,/pm\*rwDielTransmissionJac\(ei,et,vh,ct\):rwClosureReflectionPdf\(nv,D,lv\)/);
assert.match(opticalTransport,/!isfinite\(source.uniformValue.x\)\|\|source.uniformValue.x<0.0f\|\|source.uniformValue.x>1.0f/);
assert.match(opticalTransport,/rwClosureBoundaryMatches\(instance,row,boundary\[count-1u\],boundaryRow\[count-1u\]\)/);
assert.match(opticalTransport,/s.direction=rwOpaqueCosineDirection\(n,u\)/);
assert.match(opticalTransport,/rwClosureConductorF82\(metalCos,baseColor,/);
assert.match(opticalTransport,/etaScale\*proposal.correction/);
assert.match(opticalTransport,/weight\*=s.eventCorrection\*diffuseWeight/);
// S201 actual advanced optical arithmetic, not a second renderer.
runPortableCppQa({root,source:resolve(root,'tests/native/rw_s201_advanced_optics_portable.cpp'),label:'S201 shared Airy/HG/volume scalar core',checkShadowing:true});
assert.match(opticalTransport,/#include "..\/shared\/rw_advanced_optics_core.hlsli"/);
for(const term of ['rwAdvFilm','rwAdvHGCos','rwAdvFreeFlight','rwAdvVolumeAttenuation'])assert(opticalTransport.includes(term));
assert.match(opticalTransport,/weight\/=roulette.mass/);
assert.doesNotMatch(opticalTransport,/max\(1.0e-7f,1.0f-u\)/);
// S203: shared closure probabilities, solid-angle mixture and smooth coat series.
runPortableCppQa({root,source:resolve(root,'tests/native/rw_s203_closure_portable.cpp'),label:'S203 shared closure measures and smooth coat',checkShadowing:true});
const closureCore=read(base+'../../shared/rw_closure_core.hlsli');
const opaqueCore=read(base+'../../shared/rw_opaque_microfacet_core.hlsli');
assert.match(opticalTransport,/#include "..\/shared\/rw_closure_core.hlsli"/);
assert.match(opticalTransport,/rwClosurePickSubstrate\(mixRow.baseMetallic.w,t,ss,/);
assert.match(opticalTransport,/mixCorrection=substrate.correction;branchMass=substrate.mass/);
assert.match(opticalTransport,/branchMass\*=p.mass/);
assert.match(opticalTransport,/rwClosureJointMeasure\(s.measure,branchMass\)/);
assert.match(opticalTransport,/if\(substrate.branch==2u\)\{activeRow=mixRow.padding.x;p=BeautySurfaces\[activeRow\];\}/);
assert.match(opticalTransport,/rwClosureLayerEscape\(baseColor.x,escapeT\)/);
assert.match(opticalTransport,/return rwClosureDiffuseAverageT\(ei,et\)/);
assert.match(opaqueCore,/return rwClosureMixScalar\(rwClosureMixScalar\(diffusePdf,basePdf,pSpec\),coatPdf,pCoat\)/);
assert.match(closureCore,/rho\*escape\/\(\(1.0f-rho\)\+rho\*escape\)/);
console.log('[PASS] S203 existing RAW107 substrate/coat and canonical opaque mixture share closure scalar arithmetic; general graph Mix/Layer and GPU parity OPEN');

// Keep the admitted optical route separate from forced-opaque guide/AA passes.
const rawPath=read(base+'../../rt_beauty/rt3c2_pathtrace.hlsl');
const rawHost=read(base+'../../rt_beauty/rt1b_shared_device.h');
assert.match(rawPath,/if\(rwRtOpticalEnabled\(\)\)\{[\s\S]*?rwRtTraceOptical\(ray,payload\);[\s\S]*?return;\s*\}/);
assert.match(rawPath,/if\(rwRtOpticalEnabled\(\)\)\{\s*blocked.rayDepth=RW_OPT_SHADOW;[\s\S]*?RAY_FLAG_FORCE_NON_OPAQUE/);
for(const pair of [['nextRay','child'],['nextRay','indirect'],['specRay','reflected']])assert(rawPath.includes('rwRtTraceOptical('+pair.join(',')+')'));
assert.match(rawHost,/if\(optical_scene_&&\(!rawCoat\|\|beauty.lighting_mode!=0u/);
assert.match(opticalTransport,/TraceRay\(Scene,RAY_FLAG_FORCE_NON_OPAQUE/);
console.log('[PASS] S200 shared RAW107/MG02R arithmetic and existing optical-only traversal gates; spatial coverage / DXC / GPU scene OPEN');


// D27 staging ABI: registry is the authority for numeric semantic ordinals.
const semanticRegistry=read('engine/rw_material_system/src/surface_profile.rs').split('pub const PROPERTIES:')[1].split('];')[0];
const kinds=[...semanticRegistry.matchAll(/p!\("[^"]+","[^"]+",(\w+),|frame!\("[^"]+"/g)].map(m=>({Unit:1,Nonnegative:1,Positive:1,Signed:1,ReflectanceRgb:2,HdrRgb:2,NonnegativeRgb:2,Boolean:3,Direction:4})[m[1]??'Direction']);
assert.equal(kinds.length,41);
const rustIndexed=read('engine/rw_kernel_gpu/src/property_index_table.rs');
const cppIndexed=read('engine/rw_kernel_gpu/backends/shared/rw_property_index_table.h');
assert.deepEqual(rustIndexed.match(/const KINDS:\[u32;PROPERTY_COUNT\]=\[([^\]]+)\]/)[1].split(',').map(Number),[...kinds,5,6]);
assert.deepEqual(cppIndexed.match(/kinds\[count\]=\{([^}]+)\}/)[1].split(',').map(Number),[...kinds,5,6]);
assert.match(rustIndexed,/0x0002_0002/);assert.match(cppIndexed,/0x00020002u/);
runPortableCppQa({root,source:resolve(root,'tests/native/rw_property_index_table_portable.cpp'),label:'II-A D27 indexed property staging ABI',checkShadowing:true});

// The production indexed reader must address the registry's actual ordinals.
const canonicalIds=[...semanticRegistry.matchAll(/(?:p!|frame!)\("([^"]+)"/g)].map(m=>m[1]);
assert.deepEqual([1,2,3,4,5,6,7,8,21,22,23,24,25,26].map(i=>canonicalIds[i]),['base_color','base_metalness','base_diffuse_roughness','specular_weight','specular_color','specular_roughness','specular_roughness_anisotropy','specular_ior','coat_weight','coat_color','coat_roughness','coat_roughness_anisotropy','coat_ior','coat_darkening']);
const indexedShader=read('engine/rw_kernel_gpu/backends/shared/rw_property_index_read.hlsli');
assert.match(indexedShader,/RW_INDEX_ABI=0x00020002u,RW_INDEX_COUNT=43u/);

const rasterIndexed=read('engine/rw_kernel_gpu/backends/d3d12_raster/raster.hlsl');
const rtIndexed=read('engine/rw_kernel_gpu/backends/rt_beauty/rw_rt_property_index.hlsli');
const rtMaps=read('engine/rw_kernel_gpu/backends/rt_beauty/rw_rt_material_maps.hlsli');
assert(rtMaps.indexOf('rw_property_index_read.hlsli')<rtMaps.indexOf('rwRtMaterialFootprint('));
for(const shaderSource of [rasterIndexed,rtMaps])assert.match(shaderSource,/rw_property_index_read\.hlsli/);
assert.match(rasterIndexed,/RW_RasterPropertyIndex : register\(t18\)/);
assert.match(rasterIndexed,/RW_RasterPropertyImages\[112\] : register\(t19\)/);
assert.match(rasterIndexed,/rwMaterialSampleGrad\(RW_RasterPropertyImages\[NonUniformResourceIndex\(m.imageIndex\)\]/);
assert.match(rasterIndexed,/rwMaterialSampleGrad\(RW_RasterPropertyImages\[NonUniformResourceIndex\(map.imageIndex\)\]/);
assert.doesNotMatch(rasterIndexed,/rwRasterIndexedEvaluate\(dynamicRow,[^,]+,Material/);
const expectedIndexedCalls=['1u','2u','6u','21u','RW_INDEX_COAT_ROUGHNESS','RW_INDEX_COAT_IOR','RW_INDEX_COAT_COLOR','RW_INDEX_COAT_DARKENING','RW_INDEX_BASE_WEIGHT','RW_INDEX_DIFFUSE_ROUGHNESS','RW_INDEX_SPECULAR_COLOR','RW_INDEX_SPECULAR_WEIGHT','RW_INDEX_SPECULAR_IOR','RW_INDEX_SPECULAR_ANISOTROPY','RW_INDEX_COAT_ANISOTROPY','RW_INDEX_LEGACY_EMISSION_COLOR'].sort();
assert.deepEqual([...rasterIndexed.matchAll(/rwRasterIndexedEvaluate\(dynamicRow,([^,]+),/g)].map(m=>m[1]).sort(),expectedIndexedCalls);
assert.match(rasterIndexed,/rwRasterIndexedNormal\(dynamicOwner/);

const reflectionIndexed=read('engine/rw_kernel_gpu/backends/d3d12_raster/rw_beauty_reflection_maps.hlsli');
const reflectionHost=read('engine/rw_kernel_gpu/backends/d3d12_raster/raster_d3d12.cpp');
assert.match(reflectionHost,/bind_primary_property_index\(cpu,primary_property_index_buffer.Get\(\),&packet\)/);
assert.match(reflectionHost,/i<rw_raster_material_records::property_image_count/);
assert.match(reflectionHost,/const bool live=buffer&&packet&&i<packet->image_count/);
assert.match(reflectionIndexed,/RW_ReflectionPropertyIndex : register\(t134\)/);
assert.match(reflectionIndexed,/rw_property_index_read\.hlsli/);
assert.deepEqual([...reflectionIndexed.matchAll(/rwReflectionIndexedEvaluate\(instanceId,([^,]+),/g)].map(m=>m[1]).sort(),expectedIndexedCalls);
assert.match(reflectionIndexed,/rwReflectionIndexedNormal\(instanceId,indexedNormal\)/);
assert.match(reflectionHost,/bind_reflection_property_index\(slot,mapped\?reflected_maps->indexed:nullptr\)/);
assert.match(reflectionHost,/rw_property_index::has_owner\(compiled->indexed,size_t\(compiled->indexed_size\),i\)/);

// One executable descriptor selection, with target-specific footprint only.
assert.deepEqual(indexedShader.match(/RW_INDEX_KINDS\[43\]=\{([^}]+)\}/)[1].split(',').map(Number),[...kinds,5,6]);
for(const target of [rasterIndexed,rtIndexed,reflectionIndexed]){
 assert.match(target,/RW_INDEX_EVALUATE\(owner,semantic,/);
 assert.match(target,/return rwIndexedNormalMap\(owner,map\)/);
 assert.doesNotMatch(target,/rwIndexedRecord\(owner,semantic/);
}
assert.match(read('engine/rw_kernel_gpu/backends/rt_beauty/rw_rt_optical_transport.hlsli'),/rwIndexedResolve\(owner,35u,source\)/);

// Generic preparation is not production admission. Existing target gates remain authoritative.
const semanticBank=read('engine/rw_texture_compiler/src/authoring_graph.rs');
for(const term of ['prepare_property_resources','compile_fixed_property','into_resources','PreparedPropertyResources','table.owners()'])assert.ok(semanticBank.includes(term));
assert.match(read('engine/rw_texture_compiler/src/fixed_material.rs'),/prepare_fixed_property_root/);
assert.match(read('engine/rw_texture_compiler/tests/support/native_material_integration.rs'),/universal_property_resource_bank_beyond_v8_slots/);

// The production graph compiler consumes the same semantic resource bank.
const graphEntry=semanticBank.split('pub fn compile_authored_surfaces(')[1].split('fn intern_program')[0];
assert.match(graphEntry,/prepare_property_resources_impl\(owners,&inputs/);
assert.match(graphEntry,/bank\.into_authored_batch/);
assert.doesNotMatch(graphEntry,/compile_fixed_slot|compile_bound_execution_profile/);
assert.match(semanticBank,/table\.legacy_sources\(i\)/);
assert.match(semanticBank,/BoundMaterialPacket::from_resources/);
assert.match(rustIndexed,/pub fn legacy_sources/);
assert.match(rustIndexed,/RW_TX_PROPERTY_TARGET_UNSUPPORTED/);

assert.match(rasterIndexed,/rwIndexedWeightedBase\(/);
assert.match(reflectionIndexed,/rwIndexedWeightedBase\(/);
assert.match(rtMaps,/rwRtMaterialWeightedBase\(/);
