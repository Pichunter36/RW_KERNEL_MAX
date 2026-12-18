/** Active execution source/portable QA. Historical receipts are immutable evidence,
 * not a required chain of build IDs or old implementation hashes. --full adds
 * the independent geometry, optical, VM and caller numerical regressions. */
import {resolve,dirname} from 'node:path';
import {fileURLToPath} from 'node:url';
import {readFileSync,existsSync,mkdtempSync,writeFileSync,rmSync} from 'node:fs';
import {tmpdir} from 'node:os';
import assert from 'node:assert/strict';
import {runPortableCppQa} from './portable_cpp_qa.mjs';
const root=resolve(dirname(fileURLToPath(import.meta.url)),'..');
const backend='engine/rw_kernel_gpu/backends/';
const read=p=>readFileSync(resolve(root,backend,p),'utf8');
const full=process.argv.includes('--full');
for(const p of ['shared/validated/rw_property_index_read.hlsli','d3d12_raster/validated/rw_material_normal_frame.hlsli','d3d12_raster/material_execution/validated/rw_material_execution_dynamic.hlsli'])assert(!existsSync(resolve(root,backend,p)),p);
const rt=read('rt_beauty/rw_rt_material_maps.hlsli');
assert.match(rt,/shared\/rw_property_index_read\.hlsli/);
assert.match(rt,/d3d12_raster\/rw_material_normal_frame\.hlsli/);
assert.match(rt,/material_execution\/rw_material_execution_dynamic\.hlsli/);
const raster=read('d3d12_raster/raster.hlsl'),refl=read('d3d12_raster/rw_beauty_reflection_maps.hlsli');
for(const target of [raster,refl]){
 assert.match(target,/shared\/rw_property_index_read\.hlsli/);
 assert.match(target,/#include "rw_material_normal_frame\.hlsli"/);
 assert.match(target,/material_execution\/rw_material_execution_dynamic\.hlsli/);
 assert.match(target,/rwIndexedEvaluatedValid/);assert.match(target,/rwIndexedEncodedNormalValid/);
}
const reader=read('shared/rw_property_index_read.hlsli');
assert.match(reader,/uint4 rwIndexedOwnerAddress\(uint owner\)/);

assert.match(read('d3d12_raster/raster_d3d12.cpp'),/uint32_t zero\[8\]/);
const native=read('rt_beauty/rt1b_shared_device.h');assert.match(native,/exact_mesh_ranges/);assert.match(native,/target_coat_inactive_or_absent/);assert.match(native,/RW_DYNAMIC_EXPECTED_BANK_MISSING/);
const smoke=read('d3d12_raster/raster_smoke.cpp');assert.match(smoke,/max_delta=%u mismatches_gt_1=%zu/);assert.match(smoke,/if\(delta>1u\)/);assert.match(smoke,/if\(mismatchCount\)throw std::runtime_error\("RW_PBR_QA_INDEXED_ORDINARY_PARITY"\)/);

if(full){
const callerMaps=read('rt_beauty/rw_rt_material_maps.hlsli'),callerHit=read('rt_beauty/rt3c2_pathtrace.hlsl'),callerShared=read('shared/rw_property_index_read.hlsli');
const callerPart=callerMaps.slice(callerMaps.indexOf('float rwRtCallerScalar('),callerMaps.indexOf('RW_OpaqueBaseSpec rwRtMaterialBaseSpec(')).replaceAll('inout float3 base','float3& base').replaceAll('inout float metal','float& metal').replaceAll('inout float rough','float& rough').replaceAll('[branch] ','');
const callerWeighted=callerShared.match(/float3 rwIndexedWeightedBase\([^\n]+\{\n[\s\S]*?\n\}/)[0];
const callerGuards=[
 ['coatParams.f0<0.0f||coatAmount<0.0f','bool coatGuard(float f0,float coatAmount)','struct {float f0;} coatParams{f0};'],
 ['!baseSpec.valid||any(emissionBase<0.0f)||any(base<0.0f)||metallic<0.0f||roughness<0.0f','bool baseGuard(bool valid,float3 emissionBase,float3 base,float metallic,float roughness)','struct {bool valid;} baseSpec{valid};'],
 ['any(emissionColor<0.0f)','bool emissionGuard(float3 emissionColor)','']
].map(([condition,signature,preamble])=>{assert.equal(callerHit.split('if('+condition+'){payload.color=').length,2);return signature+'{'+preamble+'return '+condition+';}';});
assert.equal(readFileSync(resolve(root,'tests/native/rw_s225_actual_callers.inc'),'utf8').replaceAll('\r\n','\n'),callerWeighted+'\n'+callerPart+'\n'+callerGuards.join('\n')+'\n');
}
for(const [file,label] of [['rw_property_index_table_portable.cpp','S217 indexed owner/U/F/D/VM'],['rw_s210_hit_context_portable.cpp','S217 geometry/frame arithmetic'],['rw_s217_optical_fixture_portable.cpp','S217 optical fixture equivalence'],['rw_s220_stateless_opaque.cpp','S220 stateless opaque and optical FP64 arithmetic'],['rw_s221_hit_provenance_portable.cpp','S221 native hit provenance'],['rw_s224_dynamic_vm_boundary.cpp','S224 actual VM boundary'],['rw_s225_caller_status.cpp','S225 actual caller status'],['rw_gas_transport_portable.cpp','S236 contextual GAS scene/VM admission'],['rw_s236_ggx_ms_portable.cpp','CLOS-I4 GGX multiple-scatter reference']].filter(([file])=>full||file==='rw_property_index_table_portable.cpp'||file==='rw_s236_ggx_ms_portable.cpp')){
 const source=resolve(root,'tests/native',file);
 if(file!=='rw_s220_stateless_opaque.cpp'){
  runPortableCppQa({root,source,label,checkShadowing:true,optimize:file==='rw_s236_ggx_ms_portable.cpp'});
 }else{
  // S220 predates Fuzz. Adapt only HLSL syntax for the existing C++ oracle,
  // from the actual current header on every run. Do not copy its equations
  // into a second maintained implementation or alter production shader bytes.
  const dir=mkdtempSync(resolve(tmpdir(),'rw-s220-'));
  try{
   const absoluteIncludes=(text,base)=>text.replace(/^(#include\s+")([^"\r\n]+)(")/gm,(_,a,p,b)=>a+resolve(base,p).replaceAll('\\','/')+b);
   const original=read('shared/rw_opaque_lobes.hlsli');
   const hints=original.match(/\[branch\](?=\s+if\b)/g)??[];
   assert.equal(hints.length,2,'S220 portable branch-hint adapter needs review');
   const translated=absoluteIncludes(original.replace(/\[branch\] (if\(p\.fuzzWeight<=0\.f\))(return(?: substrate)?;)/g,'$1{$2}\n ').replace(/\binout float3 (diffuse|specular)\b/g,'float3& $1'),resolve(root,backend,'shared'));
   writeFileSync(resolve(dir,'rw_opaque_lobes_portable.generated.h'),translated);
   const cpp=readFileSync(source,'utf8').replace('#include "rw_opaque_lobes_portable.generated.h"','#include <rw_opaque_lobes_portable.generated.h>');
   const staged=resolve(dir,file);
   writeFileSync(staged,absoluteIncludes(cpp,dirname(source)).replace('#include <rw_opaque_lobes_portable.generated.h>','#include "rw_opaque_lobes_portable.generated.h"'));
   runPortableCppQa({root,source:staged,label,checkShadowing:true});
  }finally{rmSync(dir,{recursive:true,force:true});}
 }
}
assert.match(read('d3d12_raster/raster_d3d12.cpp'),/RW_CLOS221_HIT_BINDINGS_FENCED/);assert.match(native,/packed_routes/);assert.match(smoke,/CLOS221_HIT_BINDINGS_FRAME/);
const host=readFileSync(resolve(root,'src-tauri/src/material_workspace_compiled.rs'),'utf8');
const ump=readFileSync(resolve(root,'engine/rw_texture_compiler/src/owner_preparation.rs'),'utf8');
const wrapper=host.slice(host.indexOf('pub(crate) fn complete_indexed_owners'),host.indexOf('mod standalone_indexed_tests'));
assert.match(wrapper,/rw_texture_compiler::complete_owner_table\(/);assert.match(wrapper,/scene.validate_prepared\(\)\?/);assert.doesNotMatch(wrapper,/resolve_authored|IndexedPropertyTable::new|templates|for \(owner,profile\)/);
assert.match(ump,/resolve_authored\(profile\)/);assert.match(ump,/IndexedPropertyTable::new\(&rows,image_count,programs\)/);assert.match(ump,/all_owners_bound\(\)/);assert.match(ump,/RW_TX_PROPERTY_MASKED_SOURCE/);
assert.match(readFileSync(resolve(root,'scripts/prepare_windows_release.bat'),'utf8'),/-p rw_texture_compiler --lib owner_preparation/);
console.log('[PASS] Common owner preparation and current native projection');
runPortableCppQa({root,source:resolve(root,'engine/rw_kernel_gpu/backends/d3d12_raster/tests/rw_rc305_preview_sample_portable.cpp'),label:'Canonical projection / mixed owners / reduced views',checkShadowing:true});
