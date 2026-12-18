import {readFileSync} from 'node:fs';
import {resolve,dirname} from 'node:path';
import {fileURLToPath} from 'node:url';
import {spawnSync} from 'node:child_process';
import assert from 'node:assert/strict';
import {runPortableCppQa} from './portable_cpp_qa.mjs';
const root=resolve(dirname(fileURLToPath(import.meta.url)),'..'),read=p=>readFileSync(resolve(root,p),'utf8');
runPortableCppQa({root,source:resolve(root,'tests/native/rw_compiled_material_packet_portable.cpp'),label:'TA.2c common typed material packet'});
runPortableCppQa({root,source:resolve(root,'tests/native/rw_material_resources_rc318_portable.cpp'),label:'USS RC318 material resources and sized previews'});
const rust=read('engine/rw_kernel_gpu/src/compiled_material_packet.rs'),native=read('engine/rw_kernel_gpu/contracts/texture/rw_compiled_material_packet_v1.h');
for(const [r,n] of [['0x00030004','0x00030004u'],['size_of::<MaterialImage>()==104','sizeof(Image)==104'],['size_of::<MaterialPacketRequest>()==72','sizeof(Request)==72'],['size_of::<MaterialInstance>()==264','RwRasterMaterialInstanceV8']])assert(rust.includes(r)&&native.includes(n));
for(const n of ['NativeArtifactStage::new','validate_carrier','keys.insert','RW_TX_MATERIAL_TOTAL_BUDGET','RW_TX_MATERIAL_SLOT_SEMANTIC','RW_TX_MATERIAL_UNUSED_IMAGE'])assert(rust.includes(n));
const host=read('src-tauri/src/material_workspace_compiled.rs');for(const n of ['s.allows','s.asset_id','resolve_for_slot','plan_layout','service.compile','material_lane_settings','channel:0','result.packet()?'])assert(host.includes(n));assert(read('engine/rw_texture_compiler/src/material_fields.rs').includes('canonical_normal_positive_y:slot==4'));assert(!host.includes('imported_source_provider')&&host.includes('RW_TEXTURE_SOURCE_ONLY_REQUIRED'));assert(!/publish_resource|put_file|compile_texture_packet\(/.test(host));
const picker=read('ui/material_editor/components/workspace_texture_picker.js');assert(picker.includes("addEventListener('dblclick'")&&picker.includes('assignSelected(selected)')&&picker.includes('()=>assignSelected(s)')&&picker.includes('markCurrent(tile,s)'));
const r=spawnSync(process.execPath,['--test','tests/rw_texture_picker_dblclick.test.mjs'],{cwd:root,stdio:'inherit'});if(r.status!==0)process.exit(1);
assert(read('scripts/prepare_windows_release.bat').includes('--test compiled_material_packet'));
console.log('[PASS] TA.2c explicit candidate packet ABI 0x00030004, legacy map layout unchanged, exact workspace lease, single assignment action');

// S151: the portable numeric oracle is independent of HLSL. Guard actual
// shader consumer coverage as well; DXC/hardware qualification is separate.
const shared='engine/rw_kernel_gpu/backends/shared/',ray=read('engine/rw_kernel_gpu/backends/rt_beauty/rt3c2_pathtrace.hlsl');
const aniso=read(shared+'rw_opaque_anisotropy.hlsli');
for(const x of ['rwAnisoAxes','rwAnisoD','rwAnisoLambda','rwAnisoSample','rwAnisoTangent','rwAnisoGuideRoughness'])assert(aniso.includes(x));
assert.equal([...ray.matchAll(/rwRtOpaqueSample\(n,v,rwCoatAlpha\(coatParams\),coatParams\.anisotropy,coatParams\.tangent,/g)].length,4);
assert.equal([...ray.matchAll(/rwRtOpaqueSample\(n,v,rwOpaqueAlpha\(roughness\),baseSpec\.anisotropy,baseSpec\.tangent,/g)].length,5);
assert(ray.includes('rwRtOpaqueD(n,wh,alpha,baseSpec.anisotropy,baseSpec.tangent)')&&ray.includes('rwRtOpaqueD(n,wh,coatAlpha,coatParams.anisotropy,coatParams.tangent)'));
for(const file of ['d3d12_raster/raster.hlsl','d3d12_raster/rw_beauty_reflection_maps.hlsli','rt_beauty/rt3c2_pathtrace.hlsl']){
 const text=read('engine/rw_kernel_gpu/backends/'+file);assert(text.includes('RW_INDEX_SPECULAR_ANISOTROPY')&&text.includes('RW_INDEX_COAT_ANISOTROPY'));assert(text.includes('rwIndexedDirectionalTangent('));
}
assert(read('engine/rw_kernel_gpu/runtime/dcomp/rw_optical_scene_policy.h').includes('rw_property_index::target_context_admitted('));
console.log('[PASS] Directional GGX same-hit shader consumers, dedicated/mixed VNDF, optical context isolation (source only)');

// S199: the actual scalar arithmetic is compiled in C++ and shared by HLSL.
// The legacy shader branch is deliberately not a replacement for canonical.
const opaque=read(shared+'rw_opaque_lobes.hlsli'),baseSpecSource=read(shared+'rw_opaque_base_specular.hlsli');
assert(baseSpecSource.includes('p.canonical=false;return p;')&&baseSpecSource.includes('p.canonical=true;'));
for(const file of ['d3d12_raster/raster.hlsl','d3d12_raster/raster_reflection_pbr.hlsli','rt_beauty/rt3c2_pathtrace.hlsl']){
 const text=read('engine/rw_kernel_gpu/backends/'+file);
 assert(text.includes('#include "../shared/rw_opaque_lobes.hlsli"'));
 assert.match(text,/if\(baseSpec\.canonical\)\{\s*const RW_OpaqueLobes r=rwOpaqueEvaluate\(/);
}
assert.match(opaque,/rwOpaqueAlpha\(roughness\)/);
assert.match(opaque,/if\(coat>0\.0f\)\{[\s\S]*rwCoatBaseAttenuation\(/);
assert.match(opaque,/rwOpaqueMicrofacetAt\(n,v,l,h,rwCoatAlpha\(coatParams\),coatParams\.anisotropy,coatParams\.tangent\)/);
assert.match(ray,/rwOpaqueMixturePdf\(r\.pdfDiffuse,r\.pdfBase,r\.pdfCoat,rwRt2SpecProbability\(rwBaseF0\(base,metallic,baseSpec\)\),rwRt2bCoatProbability\(coatAmount\)\)/);
assert.match(ray,/if\(baseSpec\.canonical\)return rwOpaqueDedicatedPdf\(/);
assert.match(opaque,/return rwOpaqueSpecularPdf\(baseLobe\.pdf,topPdf,pCoat\)/);
runPortableCppQa({root,source:resolve(root,'tests/native/rw_s199_opaque_microfacet_portable.cpp'),label:'S199 shared canonical opaque microfacet and PDF',checkShadowing:true});
console.log('[PASS] S199 three canonical direct consumers and full/dedicated DXR PDF share the same microfacet arithmetic; legacy/RAW107 not replaced; DXC/GPU OPEN');
// S205: one actual VNDF half-vector arithmetic path; no optical admission change.
const microfacet=read(shared+'rw_opaque_microfacet_core.hlsli');
const optical=read('engine/rw_kernel_gpu/backends/rt_beauty/rw_rt_optical_transport.hlsli');
assert.match(aniso,/float3 rwAnisoVisibleNormal\([^]*?rwOpaqueVisibleNormal\(/);
assert.match(aniso,/float3 rwAnisoSample\([^]*?reflect\(-v,rwAnisoVisibleNormal\(/);
assert.match(ray,/float3 rwRtOpaqueSample\([^]*?return rwOpaqueSpecularDirection\(/);
assert.match(opaque,/float3 rwOpaqueSpecularDirection\([^]*?rwAnisoSample\(n,tangent,v,rwAnisoAxes\(alpha,aniso\),u\)[^]*?rwAnisoSample\(n,rwOpaqueNormalBasis\(n\),v,float2\(alpha,alpha\),u\)/);
assert.match(optical,/float3 rwOpticalVndf\([^]*?return rwAnisoVisibleNormal\(/);
assert.equal([...ray.matchAll(/\brwOpaqueSelectLobe\(choice,[^\n]*?,false\)/g)].length,3);
assert.equal([...ray.matchAll(/\brwOpaqueSelectLobe\([^\n]*?,true\)/g)].length,1);
assert.match(opaque,/int rwOpaqueSelectLobe\([^]*?if\(rwOpaquePickCoat\(choice,pCoat\)\)return 2;[^]*?dedicated\|\|rwOpaquePickSpec\(choice,pSpec,pCoat\)/);
assert(microfacet.includes('blend*(1.0f-u)+blend*(1.0f-blend)*gap*gap'));
console.log('[PASS] S205 common VNDF half-vector and proposal selection; actual C++ sampler covered above; DXC/GPU and owner receipts OPEN');
