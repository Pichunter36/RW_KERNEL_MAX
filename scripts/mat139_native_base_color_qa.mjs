import {readFileSync} from 'node:fs';
import {resolve,dirname} from 'node:path';
import {fileURLToPath} from 'node:url';
import assert from 'node:assert/strict';
import {runPortableCppQa} from './portable_cpp_qa.mjs';
const root=resolve(dirname(fileURLToPath(import.meta.url)),'..');const read=p=>readFileSync(resolve(root,p),'utf8');
const r='engine/rw_kernel_gpu/backends/d3d12_raster/';const cpp=read(r+'raster_d3d12.cpp');const shader=read(r+'raster.hlsl');
assert.match(cpp,/CopyTextureRegion\(&dst,0,0,0,&from,nullptr\)/);
assert.match(cpp,/GetCopyableFootprints/);assert.match(cpp,/submit\(\);base_color_uploads.clear\(\)/);
assert.match(cpp,/D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE/);assert.match(cpp,/constants\[rw_raster_material_records::map_enable_dword\]=1.f/);
assert.match(shader,/rwMaterialSampleGrad\(MaterialBaseColor,/);assert.match(shader,/cameraPosition.w>0.0/);
assert.match(read('src-tauri/src/material_workspace_compiled.rs'),/service\.compile\(&provider/);
assert.match(read('engine/rw_kernel_gpu/runtime/dcomp/rw_gpu_dcomp_session.cpp'),/s->mode==RW_RASTER_MODE_BEAUTY\|\|rw_rt5::progressive\(s->mode\)/);
assert.match(read('engine/rw_kernel_gpu/backends/d3d12_raster/raster_d3d12.cpp'),/rw_gpu_raster_draw_beauty_textured_v1/);
assert.match(cpp,/RW_MAT142_BEAUTY_OR_PROGRESSIVE_ONLY/);assert.match(cpp,/RW_MAT141_MATERIAL_MAPS_GPU_FENCED/);
assert.match(cpp,/beauty_srvs.NumDescriptors=rw_raster_material_records::descriptor_count/);assert.match(cpp,/hd.NumDescriptors=rw_raster_material_records::heap_count\(textures->instance_count\)/);
assert.match(shader,/if\(cameraPosition.w>0.0\)/);assert.match(shader,/PrimaryMaterialMaps : register\(t8\)/);
for(const name of ['Metalness','Roughness','Coat','Normal'])assert.match(shader,new RegExp('rwMaterialSampleGrad\\(Material'+name+','));
assert.match(read('src-tauri/src/material_workspace_compiled.rs'),/prepare_verified/);
assert.match(read('src-tauri/src/material_workspace_compiled.rs'),/TypedMaterialPacket::new/);
assert.match(read('engine/rw_kernel_gpu/adapters/raster_dcomp/rw08_viewport_host.cpp'),/rw_gpu_raster_draw_compiled_scene_v1/);
assert.match(shader,/PrimaryMaterialMaps\[0\].slots\[4\]/);assert.match(cpp,/slot<rw_raster_material_records::texture_slots;\+\+slot/);
assert.match(shader,/MaterialNormal : register\(t6\)/);assert.match(shader,/map.repeatMM<=0.0/);
assert.match(shader,/float3 n=rwBeautyMappedNormal\(input\)/);assert.match(shader,/normalOct=rwOctEncode\(rwBeautyMappedNormal\(input\)\)/);
const frameShader=read(r+'rw_material_normal_frame.hlsli');
const validatedFrame=frameShader; // S223 single validated implementation
assert.match(frameShader,/t-=n\*dot\(n,t\)/);assert.match(frameShader,/dot\(bit,rawB\)/);assert.match(frameShader,/abs\(h\)<1.0e-7/);
assert.match(shader,/rwMaterialApplyMappedNormal\(n,input.worldTangent,input.worldBitangent,m,map.cosRotation,map.sinRotation\)/);
assert.match(read('engine/rw_kernel_gpu/adapters/raster_dcomp/rw08_viewport_host.cpp'),/rw_gpu_raster_draw_compiled_scene_v1/);
runPortableCppQa({root,source:resolve(root,r+'tests/rw_mat139_texture_portable.cpp'),label:'MAT139/140/141 texture packet and UV0'});
console.log('[PASS] MAT139/140/141 native end-to-end source routing (not DXC or GPU execution)');

const rt='engine/rw_kernel_gpu/backends/rt_beauty/';const host=read(rt+'rt1b_shared_device.h'),ray=read(rt+'rt3c2_pathtrace.hlsl'),maps=read(rt+'rw_rt_material_maps.hlsli');
assert.match(host,/RW_MAT144_RT_TEXTURE_SCOPE_INVALID/);assert.match(host,/ranges\[3\]\.OffsetInDescriptorsFromTableStart=rw_rt_material_maps::descriptor_start/);
assert.match(host,/rd.NumParameters=rt3c2_frontend_\?11u/);assert.match(host,/rw_material_repeat_axes::gpu_disabled\(\)/);assert.match(host,/CreateShaderResourceView\(live\?/);
assert.match(maps,/register\(t12\)/);assert.match(maps,/RW_RT_MapImages\[112\] : register\(t13\)/);assert.match(maps,/NonUniformResourceIndex/);assert.match(maps,/SampleLevel/);
assert.match(ray,/uint materialOwner=InstanceID\(\);[\s\S]*?rwRtResolveRegional\(surf,GeometryIndex\(\),PrimitiveIndex\(\),materialOwner\)/);
assert.match(ray,/rwRtMaterialEvaluate\(materialOwner,materialFootprint,base,metallic,roughness\);[\s\S]*?float3 f0=/);
assert.match(cpp,/D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE\|D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE/);
assert.match(read('ui/renderer/native_managed_viewport_bridge.js'),/rtTextureView\(getRtRenderProfile\(\),getRtDiagnosticView\(\),rtIntent\)/);
assert.match(read('engine/rw_kernel_gpu/runtime/dcomp/rw_gpu_dcomp_session.cpp'),/if\(roi\)\{ScopedRoiEnvironment env\(\*roi\);rc=prepare_frame\(\);\}/);
runPortableCppQa({root,source:resolve(root,rt+'tests/rw_mat142_material_maps_portable.cpp'),label:'MAT142 DXR map projection and descriptor layout'});
console.log('[PASS] MAT142 Progressive RT map source/portable gate (DXC/RTX OPEN)');

assert.match(read('engine/rw_kernel_gpu/runtime/dcomp/rw_gpu_dcomp_session.cpp'),/d.mode!=RW_RASTER_MODE_BEAUTY&&!rw_rt5::progressive\(d.mode\)/);

// S143 regression: admission must agree with the artist-facing reconstruction selector.
const selectors=read('ui/renderer/native_base_color_input.js');
assert.match(selectors,/PROGRESSIVE_TEXTURE_VIEWS=Object.freeze\(\[0,105,106,107,158\]\)/);
assert.match(read('src-tauri/src/rw_gpu_editor_adapter.rs'),/matches!\(view,0\|105\|106\|107\|158\)/);
assert.match(host,/!rw_rt_material_maps::rt_view\(interactive,diagnosticView,rr1dActive\)/);
assert.match(read('engine/rw_kernel_gpu/adapters/raster_dcomp/rw08_viewport_host.cpp'),/compiled\?rw_gpu_raster_draw_compiled_material_v1\(preview_raster/);
assert.match(read('ui/material_thumbnail_cache.js'),/fingerprint=key\(\[.*bindings,assets,light,shape,\.\.\.\(textures\?\.generatorSources\?\[textures\.generatorSources\]:\[\]\),\.\.\.\(textures\?\.compositionPreview\?\[textures\.compositionPreview\]:\[\]\)\]\)/);
assert.match(read('ui/material_editor/components/material_preview.js'),/const drafts=getDrafts\(\)/);
assert.match(read('ui/material_editor/components/material_preview.js'),/materialThumbnailJob\(m,drafts,getLighting\(\),viewer\.getShape\(\)\)/);

// S144: the static NRD epoch must include exact uploaded image content, not only slot indices.
assert.match(host,/texture_content_revision_!=draw.scene_revision/);
assert.match(host,/imageHash=mix\(imageHash,image.bytes,size_t\(image.byte_count\)\)/);
assert.match(host,/add\(&texture_content_hash_,sizeof\(texture_content_hash_\)\)/);
// FINAL is now explicitly admitted, but only by its existing canonical RAW gate.
assert.doesNotMatch(host,/finalReference\|\|!rw_rt_material_maps::rt_view/);
assert.match(host,/if\(finalReference && \(interactive\|\|rr1dActive\|\|diagnosticView!=0u\|\|scale!=100u\|\|!rt3d_temporal_\|\|!rt3c2b_enabled_\)\)/);
assert.match(cpp,/RW_MAT144_DXR_MAPS_GPU_FENCED/);
// S145: actual primary-hit material sidecar, separate from NRD signals, sky clear.
const rrPack=read(rt+'rt_rr1b_guide_pack.hlsl'),rrProducer=read(rt+'rt_rr1b_guide_producer.h');
assert.match(ray,/RW_RR_PrimaryMaterial : register\(u26\)/);
assert.match(ray,/if\(rwRt6RayReconstruction\(\)\)RW_RR_PrimaryMaterial\[p\]=0.0f/);
assert.match(ray,/RW_RR_PrimaryMaterial\[pixel\]=float4\(base,metallic\)/);
assert.match(rrPack,/SourcePrimaryMaterial : register\(t7\)/);
assert.match(rrPack,/const float4 evaluated=SourcePrimaryMaterial\[pixel\]/);
assert.doesNotMatch(rrPack,/const float3 base=saturate\(surface.baseMetallic.rgb\)/);
assert.match(host,/ranges\[4\].BaseShaderRegister=26u/);
assert.match(host,/if\(rr1dActive&&!rr_primary_material_\)/);
assert.match(host,/materialBarrier.UAV.pResource=rr_primary_material_.Get\(\);list->ResourceBarrier/);
assert.match(host,/rt3b_aov_\[4\].Get\(\),hdr_.Get\(\),rr_primary_material_.Get\(\)/);
assert.match(rrProducer,/slot=i<rw_rr_guide_binding::kTextureSrvs\?i:rw_rr_guide_binding::kPrimaryMaterialSrv\+\(i-rw_rr_guide_binding::kTextureSrvs\)/);
assert.match(cpp,/sdkCamera.reset=sdkCamera.reset\|\|!nvidia_streamline.status\(\).rr_evaluated\|\|material_reset/);
assert.match(cpp,/submit\(\);[\s\S]*?rr_fenced_material_key=rr_frame_material_key/);
assert.match(cpp,/RW_MAT145_RR_MAPS_GPU_FENCED/);
console.log('[PASS] MAT145 RR same-primary material guides and fenced epoch source gate (DXC/RTX OPEN)');
// S146: normal maps use the same chart and actual per-hit shading normal;
// the physical geometric guide stays separate. Windows DXC/RTX is still open.
assert.match(maps,/RW_MaterialMapV8 slots\[6\]/);
assert.match(maps,/RW_RT_Maps\[instance\]\.slots\[4\]/);
assert.match(maps,/rwMaterialApplyMappedNormal\(n,mul\(objectToWorld,f.tangent\),mul\(objectToWorld,f.bitangent\),m,map.cosRotation,map.sinRotation\)/);
assert.match(frameShader,/dot\(bit,rawB\)/);
assert.match(maps,/dot\(mapped,geomN\)<=1.0e-5f/);
assert.match(ray,/n=rwRtMappedNormal\([\s\S]*?float3 f0=/);
assert.match(ray,/geometryBsdfGate=mappedNormal\|\|/);
assert.match(ray,/RW_RT6_CanonicalShading\[pixel\]=float4\(n,roughness\)/);
assert.match(ray,/RW_RT6_CanonicalGeometry\[pixel\]=float4\(geomN,/);
assert.match(read('engine/rw_material_system/src/project_textures.rs'),/"base_metalness"\|"specular_roughness"\|"coat_weight"/);
console.log('[PASS] MAT146 DXR normal transport and same-hit normal guide source gate (DXC/RTX OPEN)');
// S148: one actual primary footprint feeds all map samples and same-hit guides.
assert.match(ray,/materialFootprint=rwRtMaterialFootprint\(materialOwner,depth,localGeom,corner,bary,materialCone\)/);
assert.match(ray,/rwRtMappedNormal\(materialOwner[^\n]*,materialFootprint\)/);
assert.match(maps,/if\(depth!=0u\)\{/);
assert.match(maps,/DispatchRaysDimensions\(\)\.xy/);
assert.match(maps,/RayTCurrent\(\)\*dot\(worldDir,forward\)\/dot\(forward,forward\)/);
assert.match(maps,/rwMaterialChartDelta\(x-d\*\(dot\(geom,x\)\/denom\),a\.axis,a\.du,a\.dv\)/);
assert.match(maps,/GetDimensions\(0,width,height,levels\)/);
assert.match(maps,/rwMaterialRepeatTexelScale\(float2\(width,height\),m\)/);
assert.match(maps,/const float2 mappedUV=\(rwMaterialRepeatUV\(f\.uvMetric,m\)\+m.offset\)/);
assert.match(host,/materialSampler.Filter=D3D12_FILTER_MIN_MAG_MIP_LINEAR/);
for(const slot of [0,1,2])assert.ok(maps.includes(`rwRtMaterialSample(m.slots[${slot}],f)`));
assert.match(maps,/rwRtMaterialSample\(map,f\)/);
runPortableCppQa({root,source:resolve(root,rt+'tests/rw_mat148_primary_footprint_portable.cpp'),label:'MAT148 primary ray differential and mip oracle'});
console.log('[PASS] MAT148 common primary map LOD source gate (DXC/RTX OPEN, primary unchanged)');
// S149: shared preview session cannot use one constant upload revision.
const previewHost=read('engine/rw_kernel_gpu/adapters/raster_dcomp/rw08_viewport_host.cpp');
assert.match(previewHost,/if\(compiled\)preview_typed_seen=true/);
assert.match(previewHost,/draw.scene_revision=custom_sample\?preview_sample_revision:1/);
assert.match(previewHost,/preview_sample_extent=sample_extent;\+\+preview_sample_revision/);
assert.match(previewHost,/RW_MAT149_PREVIEW_FAILED/);
assert.match(cpp,/actual.MipLevels!=wanted.mip_count/);
assert.match(cpp,/RW_MAT149_FENCE_FAILED/);
runPortableCppQa({root,source:resolve(root,r+'tests/rw_mat149_preview_revision_portable.cpp'),label:'MAT149 preview image revision exact cache identity'});
// S150: exact raster corners, one chart choice, shared RT sample/LOD/TBN.
assert.match(cpp,/rw_material_chart::corner_v2\(v\.uv_metric,smooth\.material_chart_axes\[corner\/3u\],v\.material_frame,/);
assert.match(host,/\(materialMaps\|\|compiled\|\|authoredFrames\|\|gas\)&&\(materialCorners.size\(\)!=xyzNormals.size\(\)\/3u/);
assert.match(host,/if\(materialMaps\|\|compiled\|\|authoredFrames\|\|gas\)add\(&chartHash,sizeof\(chartHash\)\)/);
assert.match(host,/rr_primary_material_key_=mix\(rr_primary_material_key_,&chartHash,sizeof\(chartHash\)\)/);
assert.match(host,/materialView\.Buffer\.NumElements=static_cast<UINT>\(chartCount\);\s*materialView\.Buffer\.StructureByteStride=sizeof\(rw_authored_ray_corner::CornerV3\);\s*if\(!tableHit\|\|cornerChanged\)device_->CreateShaderResourceView\(material_corner_buffer_\.Get\(\),&materialView,handle\)/);
assert.match(maps,/RW_RT_MaterialCorners : register\(t125\)/);
assert.match(maps,/f\.uvMetric=a\.uvMetric\*bary\.x\+b\.uvMetric\*bary\.y\+c\.uvMetric\*bary\.z/);
assert.match(maps,/f\.axis=a\.axis;\s*f\.tangent=a\.tangent;f\.bitangent=a\.bitangent;[^\n]*\s*f\.shadingTangent=[^;]+;\s*f\.authoredSign=a\.authoredSign;\s*const float2 dims/);
assert.match(maps,/rwMaterialChartDelta\(x-d\*\(dot\(geom,x\)\/denom\),a\.axis,a\.du,a\.dv\)/);
// RC358 I-A-F2: skip the footprint only when both fixed maps and dynamic programs are absent.
assert.match(maps,/if\(!rwIndexedOwnerSpatial\(instance,spatial\)\)\{[\s\S]*?rwDynamicOwnerHasPrograms\(instance\);\s*\}\s*if\(!spatial\)\{[\s\S]*?GetDimensions\(count,stride\);\s*if\(count>=3u&&corner<=count-3u\)\{\s*RW_RT_MaterialCorner a=RW_RT_MaterialCorners\[corner\],b=RW_RT_MaterialCorners\[corner\+1u\],c=RW_RT_MaterialCorners\[corner\+2u\];\s*f\.authoredSign=a\.authoredSign;f\.tangent=a\.tangent;f\.bitangent=a\.bitangent;\s*f\.shadingTangent=a\.shadingTangent\*bary\.x\+b\.shadingTangent\*bary\.y\+c\.shadingTangent\*bary\.z;\s*\}\s*return f;\s*\}\s*RW_RT_MaterialCorner a=/);
runPortableCppQa({root,source:resolve(root,rt+'tests/rw_mat150_shared_uv_portable.cpp'),label:'MAT150 actual raster corner UV and chart transport'});
// S151: the same actual derived frame is consumed by both raster and DXR;
// diagnostic centroid/sample paths must also initialize the added semantics.
assert.match(shader,/o\.worldTangent=mul\(\(float3x3\)model,input.tangent\)/);
assert.match(shader,/o\.worldBitangent=mul\(\(float3x3\)model,input.bitangent\)/);
assert.equal(shader.split('p.worldTangent=s.worldTangent;').length,3);
assert.equal(shader.split('p.worldBitangent=s.worldBitangent;').length,3);
assert.match(cpp,/\{"TANGENT",0,DXGI_FORMAT_R32G32B32_FLOAT,0,8\*sizeof\(float\)/);
assert.match(cpp,/\{"BINORMAL",0,DXGI_FORMAT_R32G32B32_FLOAT,0,11\*sizeof\(float\)/);
assert.equal(cpp.split('InputLayout={input,6}').length,5);
assert.match(cpp,/\{"TEXCOORD",1,DXGI_FORMAT_R32_FLOAT,0,14\*sizeof\(float\)/);
assert.match(cpp,/velocity_desc_pso.InputLayout=\{input,2\}/);
assert.match(shader,/#include "rw_material_normal_frame.hlsli"/);
assert.match(maps,/#include "..\/d3d12_raster\/rw_material_normal_frame.hlsli"/);
assert.match(maps,/float2 uvMetric;uint axis;float3 tangent;float3 bitangent;/);
assert.match(maps,/f\.tangent=a\.tangent;f\.bitangent=a\.bitangent/);
runPortableCppQa({root,source:resolve(root,rt+'tests/rw_mat151_shared_frame_portable.cpp'),label:'MAT151 actual shared triangle U/V frame and transform oracle'});

// S152: all radiance child calls carry cone; diagnostic probes unchanged.
assert.match(ray,/rwRtMaterialCone\(depth,payload.color.xy\)/);
for(const [name,rayName] of [['child','nextRay'],['indirect','nextRay'],['reflected','specRay']]){
 assert.ok(ray.includes(`${name}.color=float3(materialCone,0.0f);\n#endif\n`));
 assert.match(ray,new RegExp(`${name}\\.color=float3\\(materialCone,0\\.0f\\);\\s*#endif\\s*#ifdef RW_RT3C2B\\s*if\\(rwRtOpticalEnabled\\(\\)\\)rwRtTraceOptical\\(${rayName},${name}\\);else\\s*#endif\\s*TraceRay\\(Scene,RAY_FLAG_FORCE_OPAQUE,0xff,0,1,0,${rayName},${name}\\);`));
}
assert.match(maps,/incoming.x\+max\(0.0f,RayTCurrent\(\)\)\*incoming.y/);
assert.match(maps,/if\(f.secondary\)/);
assert.match(host,/MaxPayloadSizeInBytes=16/);
runPortableCppQa({root,source:resolve(root,rt+'tests/rw_mat152_secondary_cone_portable.cpp'),label:'MAT152 secondary cone projection and singular-value oracle'});
// S153: same material packet and images for ordinary post and pre-DLAA HDR;
// the RR diagnostic t10 stays fixed and all post-root heaps have equal extent.
const reflected=read(r+'rw_beauty_reflection_maps.hlsli'),reflectionPost=read(r+'raster_post.hlsl');
assert.match(read(r+'rw_beauty_reflection_maps.h'),/map_slot=11,corner_slot=12,image_slot=13,image_count=rw_material_resources::image_limit,dynamic_slot=image_slot\+image_count,property_index_slot=dynamic_slot\+9u,descriptor_count=property_index_slot\+1u/);
for(const name of ['post_range','edge_heap_desc'])assert.ok(cpp.includes(name+'.NumDescriptors=rw_beauty_reflection_maps::descriptor_count'));
assert.ok(cpp.includes("post_heap_desc.NumDescriptors=gas_post_pso?rw_gas_execution::layout::reflection_post_count:rw_beauty_reflection_maps::descriptor_count"));
assert.match(cpp,/post_desc.NumStaticSamplers=3;post_desc.pStaticSamplers=material_samplers/);
assert.match(cpp,/for\(auto\* table:\{post_cpu_heap.Get\(\),post_srv_heap.Get\(\),hdr_compose_srv_heap.Get\(\),beauty_edge_aa_srv_heap.Get\(\)\}\)/);
assert.match(cpp,/if\(collect_material_corners\)\{[\s\S]*?reflection_material_corners.push_back/);
assert.match(cpp,/colors\[size_t\(i\)\*12\+6\]=!regional&&use_reflected_maps&&\(compiled\?\(rw_property_index::has_owner\(compiled->indexed,size_t\(compiled->indexed_size\),i\)\|\|rw_compiled_material::has_maps\(\*compiled,i\)\):rw_beauty_reflection_maps::has_maps/);
assert.match(cpp,/reflected_map_buffer=gas_reflection\?gas_frame->disabled_maps:material_record_buffer;/);
assert.match(cpp,/reflected_corner_buffer=upload\(device.Get\(\),reflected_frame_corners.data\(\)/);
assert.match(cpp,/mapped&&i<base_color_images.size\(\)\?base_color_images\[i\].Get\(\):nullptr/);
assert.match(cpp,/CopyDescriptorsSimple\(\(gas_reflection\?rw_gas_execution::layout::reflection\(\).count:rw_beauty_reflection_maps::descriptor_count\)-rw_beauty_reflection_maps::map_slot/);
assert.match(cpp,/beauty,nullptr,true,false,beauty_vp.data\(\),nullptr,0u,D3D12_RESOURCE_STATE_UNORDERED_ACCESS,&reflected_maps/);
assert.match(cpp,/false,nvidia_dlaa_frame_output,nullptr,nullptr,0u,D3D12_RESOURCE_STATE_UNORDERED_ACCESS,&reflected_maps/);
assert.match(cpp,/if\(reflected_maps.recorded&&!gas_reflection&&\(!reflection_map_logged_active/);
assert.match(reflectionPost,/if\(material.z>0.5f\)\{[\s\S]*?rwReflectionEvaluate\(owner,cornerBase,weights,[\s\S]*?\}\s*if\(!baseSpec.valid\|\|coatParams.f0<0.0f\)return float3\(1,0,1\);\s*float3 hitRadiance=rwHitPbr/);
assert.match(reflectionPost,/return shift\+hitT\*\(reflect\(/);
assert.match(reflected,/ReflectionMaps : register\(t11\)/);
assert.match(reflected,/ReflectionMaterialCorners : register\(t12\)/);
assert.match(reflected,/ReflectionMapImages\[112\] : register\(t13\)/);
assert.match(reflected,/const float2 mappedUV=\(rwMaterialRepeatUV\(uv,m\)\+m.offset\)/);
for(let i=0;i<5;++i)assert.ok(reflected.includes(`if(maps.slots[${i}].repeatMM>0.0f)`));
assert.match(reflected,/rwMaterialApplyMappedNormal\(n,mul\(localToWorld,a.tangent\),mul\(localToWorld,a.bitangent\),m,maps.slots\[4\].cosRotation,maps.slots\[4\].sinRotation\)/);
runPortableCppQa({root,source:resolve(root,r+'tests/rw_mat153_reflection_maps_portable.cpp'),label:'MAT153 Beauty RayQuery reflected maps and planar footprint'});

// S154: independent exact record and geometry cache, transient over-budget fallback.
assert.match(cpp,/retain_reflected_maps=use_reflected_maps&&mesh_cache_valid&&\s*rw_beauty_reflection_cache::within_budget/);
assert.match(cpp,/retain_reflected_maps,mesh_cache_hit,reflection_cached_corner.Get\(\)!=nullptr/);
assert.match(cpp,/material_record_key.matches\(textures->maps,request.instance_count,axes\)/);
assert.match(cpp,/collect_material_corners=collect_rt_corners\|\|collect_reflected_corners/);
assert.match(cpp,/if\(!reflected_corner_hit\)\{reflection_cached_corner.Reset\(\);reflection_cached_corner_count=0;/);
assert.match(cpp,/material_record_buffer.Reset\(\);material_record_key.reset\(\);/);
assert.match(cpp,/reflected_map_hit=use_reflected_maps&&primary_map_hit/);
assert.match(cpp,/if\(reflected_corner_hit\)reflected_corner_buffer=reflection_cached_corner;/);
assert.match(cpp,/submit\(\);[\s\S]*RW_MAT154_REFLECTION_CACHE_FENCED/);
runPortableCppQa({root,source:resolve(root,r+'tests/rw_mat154_reflection_cache_portable.cpp'),label:'MAT154 bounded exact Beauty reflection cache'});

// S159 supersedes staging variants; validated binding coefficients are now
// carried by an additive V4 packet while source uploads stay immutable.
const affineNative=read('src-tauri/src/material_workspace_compiled.rs')+'\n'+read('engine/rw_kernel_gpu/src/compiled_material_packet.rs');
assert.ok(affineNative.includes('receipt.descriptor!=descriptor'));
assert.ok(affineNative.includes('service.compile(&provider'));
assert.ok(affineNative.includes('MaterialMap{image_index:index,repeat_mm:b.repeat_mm as f32,repeat_v_mm:b.repeat_v() as f32,channel:0,factor,bias'));
assert.ok(affineNative.includes('t.coefficients(&b.input)'));
assert.ok(read('engine/rw_material_system/src/project_textures.rs').includes('(-f,(self.factor+self.bias) as f32)'));
assert.ok(affineNative.includes('b.normal_strength.unwrap_or(1.0) as f32'));
assert.doesNotMatch(affineNative,/apply_staged_affine|apply_staged_normal_strength/);
assert.match(affineNative,/RW_TX_MATERIAL_TOTAL_BUDGET/);
// The historical inline image-preview route was removed by TA.1/TA.2.
// Preserve the guard: verified managed source ingress, then typed mapping in
// the existing compiled material route (TA.2d + tx_authoring_ native tests).
const managedImport=read('src-tauri/src/material_texture_storage.rs');
const selectedImport=managedImport.slice(managedImport.indexOf('pub async fn rw_texture_import_selected'),managedImport.indexOf('pub async fn rw_texture_import_selected')+3500);
for(const needle of ['hash(&png)!=expected_sha256','pack_imported_image','configure_bundle','commit_source(p,&compiler,&key,&bytes)'])assert.ok(selectedImport.includes(needle),needle);
assert.match(affineNative,/validate_workspace_mapping/);
assert.match(affineNative,/RW_TX_MATERIAL_SHARED_MAPPING/);
assert.match(read('scripts/prepare_windows_release.bat'),/--bin RW_KERNEL_MAX tx_authoring_/);
assert.match(read('ui/renderer/native_base_color_input.js'),/map\(\(\{mappingSet,\.\.\.resolved\}\)=>resolved\)/);
assert.match(read('engine/rw_material_system/src/project_textures.rs'),/validate_normal_strength\(&self.input,self.normal_strength\)\?/);
assert.match(read('src-tauri/src/rw_pilot_session.rs'),/value\["contract"\]!=APPEARANCE_CONTRACT/);assert.match(read('src-tauri/src/rw_pilot_session.rs'),/validate_project_texture_assets\(&drafts,&valid_users,false\)/);
assert.match(read('engine/rw_material_system/src/prepare.rs'),/v\[0\]\*=s;v\[1\]\*=s;/);
assert.ok(frameShader.includes('uint channel;float factor;float bias;'));
for(const source of [shader,reflected,maps])assert.match(source,/RW_MaterialMapV8 slots\[6\]/);
for(let i=0;i<4;i++){assert.ok(shader.includes(`*maps.slots[${i}].factor+maps.slots[${i}].bias`));assert.ok(reflected.includes(`*maps.slots[${i}].factor+maps.slots[${i}].bias`));}
for(let i=0;i<3;i++)assert.ok(maps.includes(`*m.slots[${i}].factor+m.slots[${i}].bias`));
assert.ok(shader.includes('m.xy*=map.factor;'));assert.ok(reflected.includes('m.xy*=maps.slots[4].factor;'));assert.ok(maps.includes('m.xy*=map.factor;'));
assert.ok(previewHost.includes('rw08_host_material_preview_compiled_v1'));
assert.ok(read('src-tauri/src/rw08_material_preview.rs').includes('rw08_host_material_preview_compiled_v1'));
console.log('[PASS] MAT159 direct GPU affine, strength and immutable resource identity (source; Rust/RTX OPEN)');

// S158: primary SRV record replaces root map constants. Reflection binds
// the same allocation; no changes to native V3 packet or path-tracing math.
const records=read(r+'rw_raster_material_records.h');
assert.match(records,/root_constant_dwords=57u, map_enable_dword=51u/);
assert.match(cpp,/kBeautyRootConstantDwords=rw_raster_material_records::root_constant_dwords/);
assert.match(cpp,/bh.NumDescriptors=rw_raster_material_records::heap_count\(1u\)/);
assert.match(cpp,/record.Buffer.FirstElement=i;record.Buffer.NumElements=1u/);
assert.match(cpp,/record.Buffer.StructureByteStride=sizeof\(RwRasterMaterialInstanceV8\)/);
assert.match(cpp,/CreateShaderResourceView\(material_record_buffer.Get\(\),&record,cpu\)/);
assert.match(cpp,/CreateShaderResourceView\(nullptr,&null_maps,cpu\)/);
// Compiled bindings address a shared table; legacy continues owner indexing.
assert.match(cpp,/descriptor_offset\(compiled\?compiled_table_layout\.owner_to_table\[material_owner\]:i\)\*device->GetDescriptorHandleIncrementSize/);
assert.match(cpp,/hd.NumDescriptors=rw_raster_material_records::heap_count\(table_count\)/);
assert.match(cpp,/const uint32_t i=compiled_table_layout\.representatives\[table\]/);
assert.match(cpp,/descriptor_offset\(table\)\)\*step/);
assert.match(cpp,/if\(!material_record_buffer\|\|!material_record_key.matches\(textures->maps,textures->instance_count,axes\)\)/);
assert.match(cpp,/auto next=upload\(device.Get\(\),gpu_records.data\(\),uint64_t\(gpu_records.size\(\)\)\*sizeof\(RwRasterMaterialInstanceV8\)\)/);
assert.doesNotMatch(cpp,/reflected_map_buffer=upload/);
assert.doesNotMatch(shader,/keyDirection|fillDirection/);
assert.match(shader,/if\(cameraPosition.w<=0.0\)return n/);
for(let i=0;i<4;++i)assert.ok(shader.includes(`if(maps.slots[${i}].repeatMM>0.0)`));
for(let i=1;i<4;++i)assert.ok(shader.includes(`[maps.slots[${i}].channel]`));
assert.match(cpp,/submit\(\);[\s\S]*RW_MAT158_MATERIAL_RECORD_FENCED/);
runPortableCppQa({root,source:resolve(root,r+'tests/rw_mat158_material_records_portable.cpp'),label:'MAT158 primary/reflection shared V6 record layout and cache'});

runPortableCppQa({root,source:resolve(root,r+'tests/rw_mat159_extended_material_records_portable.cpp'),label:'MAT159 extended record validation, immutable image and affine oracle'});

// S160/161: V5 active consumption and authored producer.
assert.match(records,/sizeof\(RwRasterMaterialMapV6\)==40u/);
assert.match(records,/sizeof\(RwRasterMaterialInstanceV7\)==240u/);
assert.match(frameShader,/rwMaterialApplyNormal\(n,c\*t-s\*b,s\*t\+c\*b,m\)/);
assert.match(read(r+'rw_material_chart.h'),/std::sqrt\(t2>v2\?t2:v2\),vl=tl/);
assert.ok(frameShader.includes('float cosRotation;float sinRotation;float2 offset;'));
assert.match(maps,/rwMaterialRotateUV\(f\.dx,m.cosRotation,m.sinRotation\)\*texels/);
assert.match(reflected,/rwMaterialRotateUV\(dx,m.cosRotation,m.sinRotation\)\*scale/);
assert.match(shader,/float2 dx=ddx\(uv\),dy=ddy\(uv\);uv\+=map.offset/);
for(let i=0;i<4;i++)assert.ok(shader.includes(`uv+maps.slots[${i}].offset,ddx(uv),ddy(uv)`));
assert.match(previewHost,/rw08_host_material_preview_compiled_v1/);
assert.match(read(r+'raster_smoke.cpp'),/RW_MAT160_GPU_MAPPING_NORMAL_ROTATION/);
assert.match(read(r+'raster_smoke.cpp'),/RW_MAT160_GPU_MAPPING_OFFSET_CACHE/);
runPortableCppQa({root,source:resolve(root,r+'tests/rw_mat160_mapping_portable.cpp'),label:'MAT160 V5 UV mapping ABI, skew tangent and NPOT gradient oracle'});
// S161: authored V5 producer and preview must agree; preserve legacy upgrades.
assert.match(affineNative,/size_of::<MaterialMap>\(\)==44/);
assert.match(affineNative,/size_of::<MaterialInstance>\(\)==264/);
assert.match(affineNative,/uv\.rotation_deg\.to_radians\(\)\.sin_cos\(\)/);
assert.match(read('src-tauri/src/rw08_material_preview.rs'),/symbol::<CompiledRender>\(handle,b"rw08_host_material_preview_compiled_v1/);
assert.match(read('src-tauri/src/rw_pilot_session.rs'),/value\["contract"\]!=APPEARANCE_CONTRACT/);assert.match(read('src-tauri/src/rw_pilot_session.rs'),/validate_project_texture_assets\(&drafts,&valid_users,false\)/);
assert.match(read('engine/rw_material_system/src/project_textures.rs'),/repeat_m\*\(c\*self.offset_u\+s\*self.offset_v\),repeat_m\*\(-s\*self.offset_u\+c\*self.offset_v\)/);
// S197 replaces explicit APPLY with a guarded live gesture; retain the canonical UV setter gate below.
assert.match(read('ui/material_properties.js'),/live\('Rotation · °'.*op\('setTextureUvTransform'/);
assert.match(read('ui/material_texture_live.js'),/gesture\.finish\('texture',operation\(v\),token\)/);
assert.match(read('ui/material_window/host.js'),/store.setTextureUvTransform\(intent.id,intent.input,intent.transform\)/);
console.log('[PASS] MAT163 authored V6 / Preview symbol / project version / CPU mapping source gate (Rust/RTX OPEN)');

// S162: native V6 addressing. Active transport, all three sampler tables,
// unwrapped gradients and signed mirror normals; S163 authoring uses V6.
for(const source of [shader,reflected,maps]){
 assert.match(frameShader,/float2 offset;uint addressMode;/);
 assert.match(source,/SamplerState [A-Za-z_]+ClampSampler : register\(s1\)/);
 assert.match(source,/SamplerState [A-Za-z_]+MirrorSampler : register\(s2\)/);
 assert.match(source,/m\.xy\*=rwMaterialAddressNormalSign\(/);
}
assert.match(frameShader,/2\.0f\*frac\(0\.5f\*uv\)/);
assert.match(shader,/if\(mode==1u\)return tex.SampleGrad\(MaterialClampSampler,uv,dx,dy\)/);
assert.match(shader,/if\(mode==2u\)return tex.SampleGrad\(MaterialMirrorSampler,uv,dx,dy\)/);
assert.match(shader,/return tex.SampleGrad\(MaterialBaseColorSampler,uv,dx,dy\)/);
for(const [source,prefix] of [[reflected,'Reflection'],[maps,'RW_RT_']]){
 assert.ok(source.includes(`if(m.addressMode==1u)return `));
 assert.ok(source.includes(`SampleLevel(${prefix}ClampSampler,mappedUV,lod)`));
 assert.ok(source.includes(`SampleLevel(${prefix}MirrorSampler,mappedUV,lod)`));
}
for(const source of [cpp,host])for(const mode of ['CLAMP','MIRROR'])assert.ok(source.includes('D3D12_TEXTURE_ADDRESS_MODE_'+mode));
assert.match(cpp,/beauty_desc.NumStaticSamplers=3;/);assert.match(host,/rd.NumStaticSamplers=3u;/);
assert.match(host,/materialSampler\{\},materialSamplers\[3\]\{\};\s*if\(rt3c2b_enabled_\)/);
assert.match(previewHost,/rw08_host_material_preview_compiled_v1/);
assert.match(read(r+'raster_smoke.cpp'),/RW_MAT162_GPU_ADDRESS_MODE_CACHE/);
runPortableCppQa({root,source:resolve(root,r+'tests/rw_mat162_address_modes_portable.cpp'),label:'MAT162 V6 texture address modes, negative tiles, cache and legacy upgrade'});
// S163: authoring binds the existing native V6 samplers, no image variants.
assert.match(affineNative,/offset_v:f32,pub address_mode:u32/);
assert.match(read('src-tauri/src/rw_pilot_session.rs'),/value\["contract"\]!=APPEARANCE_CONTRACT/);assert.match(read('src-tauri/src/rw_pilot_session.rs'),/validate_project_texture_assets\(&drafts,&valid_users,false\)/);
assert.match(read('engine/rw_material_system/src/project_textures.rs'),/value\["sampler"\]=serde_json::json!\(\{"wrapU":mode,"wrapV":mode\}\)/);
assert.match(read('ui/material_window/host.js'),/store.setTextureAddressMode\(intent.id,intent.input,intent.mode\)/);
assert.match(read('ui/material_properties.js'),/changeTexture\('setTextureAddressMode'/);
assert.match(read('engine/rw_material_system/src/prepare.rs'),/m.wrap\[axis\]==AddressMode::Mirror && uv\[axis\].floor\(\).rem_euclid\(2.0\)>=1.0/);
console.log('[PASS] MAT163 V6 address authoring / shared mapping / CPU sampler / version gate (source; Rust/RTX OPEN)');
// S174: explicit beauty-only V12 gate; same signed linear emission for primary and reflected hits.
assert.match(cpp,/const bool rasterEmission=beauty_mode&&!finalReference&&rasterEmissionExt&&\(rasterEmissionExt->reserved_v12&rw_final_material::emission_v1\)!=0u/);
assert.match(cpp,/std::memcpy\(constants\+rw_raster_material_records::emission_dword,&e,sizeof\(e\)\)/);
assert.match(cpp,/colors_srv.Buffer.NumElements=material_count\*3/);
assert.match(cpp,/std::memcpy\(colors.data\(\)\+size_t\(i\)\*12\+8,&e,sizeof\(e\)\)/);
assert.match(shader,/if\(beautyEmission.w!=0.0\)\{[\s\S]*?float3 emissionColor=beautyEmission.w<0.0\?emissionBase:beautyEmission.rgb;[\s\S]*?result\+=emissionColor\*abs\(beautyEmission.w\);\s*\}\s*result\*=beautySurface.w/);
assert.match(reflectionPost,/float4 emission=ReflectionMaterials\[instanceId\*3u\+2u\];[\s\S]*?if\(emission.w!=0.0\)hitRadiance\+=\(emission.w<0.0\?saturate\(albedoMetal.rgb\):emission.rgb\)\*abs\(emission.w\)\*reflectedLightingB.y/);
assert.match(previewHost,/material_preview_impl\(dir,req,rotation,rgba,capacity,out,compiled\)/);
assert.match(previewHost,/material.reserved=extended->emission_strength/);
assert.match(read('src-tauri/src/rw_gpu_scene_pod.rs'),/if matches!\(mode,10\|11\) \{emission_colors.push/);
assert.match(read('engine/rw_kernel_gpu/runtime/dcomp/rw_gpu_dcomp_session.cpp'),/if\(s->mode==RW_RASTER_MODE_BEAUTY\)\{\s*beauty.reserved_v12\|=rw_final_material::emission_v1;[\s\S]*?rawMaterials\[i\].reserved=geo.final_emission\[i\]/);
runPortableCppQa({root,source:resolve(root,r+'tests/rw_mat174_beauty_emission_portable.cpp'),label:'MAT174 raster emission packing / preview V2 / reflection stride'});
// S177 six-slot material execution: transport, every shader consumer, legacy V6 adapter.
assert.match(shader,/MaterialEmission : register\(t7\)/);
assert.match(shader,/PrimaryMaterialMaps\[0\]\.slots\[5\]/);
assert.match(shader,/float4 raw=rwMaterialSampleGrad\(MaterialEmission,[^;]+;if\(!rwHitSampleValid\(raw\)\)return float4\(1,0,1,1\);emissionColor=saturate\(raw.rgb\*m.factor\+m.bias\)/);
assert.match(reflected,/float4 raw=rwReflectionSampleMap\(maps\.slots\[5\][^;]+;\s*if\(!rwHitSampleValid\(raw\)\)\{baseSpec.valid=false;return;\}\s*emission.rgb=saturate\(raw.rgb/);
assert.match(reflectionPost,/hitNormal,albedoMetal,material,emission,coatParams,baseSpec RW_REFLECTION_GAS_ARG\s*#ifdef RW_EXEC_ENABLE_GAS_CONTEXT\s*,evaluatedUv\s*#endif\s*\)/);
assert.match(maps,/RW_RT_Maps\[instance\]\.slots\[5\]/);
assert.match(maps,/float3 rwRtMaterialEmission[\s\S]*?\[branch\] if\(m.repeatMM<=0.0f\)return fallback;\s*return saturate\(rwRtMaterialSample\(m,f\).rgb\*m.factor\+m.bias\);/);
assert.match(ray,/#ifdef RW_RT3C2B\s*#ifdef RW_EXEC_ENABLE_GAS_CONTEXT\s*if\(surf\.roughCoat.z!=0.0f\)\{payload\.color=float3\(1,0,1\);payload\.rayDepth=depth;return;\}\s*#else\s*if\(surf\.roughCoat.z>0.0f\)\{emissionColor=rwRtMaterialEmission\(materialOwner,materialFootprint,emissionColor\);if\(any\(emissionColor<0.0f\)\)\{payload\.color=float3\(1,0,1\);payload\.rayDepth=depth;return;\}\}\s*#endif\s*#endif/);
assert.match(affineNative,/INPUTS:\[&str;6\]/);
runPortableCppQa({root,source:resolve(root,r+'tests/rw_mat177_emission_map_portable.cpp'),label:'S177 V7 append / immutable projection / cache / RGB affine'});

// S178: authored UV preparation is intentionally not admitted by the current
// dominant-axis DXR packet. Verify the actual shared raster builder and the
// authored derivative/identity contract with a portable native fixture.
const authored=read(r+'rw_authored_material_mesh.h');
assert.match(authored,/rw_raster_autosmooth::build\(xyz,vertices,indices,count,degrees\)/);
assert.match(authored,/out\.gradients\.push_back\(derive\(out\.raster\.vertices\.data\(\)\+i,frame\)\)/);
assert.match(authored,/std::fill\(out\.raster\.material_chart_axes\.begin\(\),out\.raster\.material_chart_axes\.end\(\),uint8_t\(3\)\)/);
assert.match(read(r+'rw_material_chart.h'),/if\(axis>2u\|\|/);
assert.match(authored,/std::memcmp\(uv\.data\(\),in\.corner_uv,uv\.size\(\)\*sizeof\(float\)\)/);
assert.doesNotMatch(cpp,/rw_authored_material_mesh::build/); // preparation occurs through validated cache provider
runPortableCppQa({root,source:resolve(root,r+'tests/rw_mat178_authored_uv_portable.cpp'),label:'S178 authored UV preparation, affine gradients, mirror, seam and cache identity'});

// S179 actual managed ingress: copy-owned preparation and explicit execution guard.
const uvCache=read(r+'rw_authored_uv_cache.h');
const uvDcomp=read('engine/rw_kernel_gpu/runtime/dcomp/rw_gpu_dcomp_session.cpp');
assert.match(uvDcomp,/g->authored_uv=rw_authored_uv_cache::prepare\(\*uv,d,input->mesh_uids,/);
assert.doesNotMatch(uvDcomp,/RW_UV180_TECHNICAL_ROUTE_PENDING/);
assert.match(uvDcomp,/if\(uvView.get\(\)\)return rw08_host_final_authored_uv_v1/);
assert.match(uvCache,/old->source.matches\(/);
assert.match(read('src-tauri/src/rw_gpu_managed_viewport.rs'),/session.module.scene_v3\(session.id,&extended\)/);
assert.match(read('src-tauri/src/rw_gpu_scene_pod.rs'),/_geometry:geometry,_meshes:meshes,_instances:instances/);
assert.match(read('src-tauri/src/rw_gpu_scene_pod.rs'),/corner_uv:data.as_ptr\(\)/);
runPortableCppQa({root,source:resolve(root,r+'tests/rw_mat179_authored_uv_ingress_portable.cpp'),label:'S179 authored UV sidecar, immutable preparation cache and rejection'});

// S180: private SRV layout and synchronous authored draw route.
assert.match(cpp,/frame_uv==mesh_cache_uv/);
assert.match(cpp,/const auto& derived=authored\?authored->prepared.raster:smooth/);
assert.match(cpp,/sizeof\(rw_authored_ray_corner::CornerV3\)/);
assert.match(host,/sizeof\(rw_authored_ray_corner::CornerV3\)/);
assert.match(maps,/float3 du;float3 dv;/);
assert.match(validatedFrame,/float3 du;float3 dv;/);assert.match(reflected,/StructuredBuffer<RW_MaterialHitCorner> ReflectionMaterialCorners/);
assert.match(reflected,/rwHitPlaneFootprint\(geom,d,x,y,a,dx,dy,coarse\)/);assert.match(validatedFrame,/rwMaterialChartDelta\(x-d\*\(dot\(geom,x\)\/denom\),a.axis,a.du,a.dv\)/);
assert.match(uvDcomp,/if\(uvView.get\(\)\)return rw08_host_prepare_authored_uv_v1/);
assert.match(previewHost,/rw_gpu_raster_draw_authored_uv_v1\(host->raster,draw,beauty/);
runPortableCppQa({root,source:resolve(root,r+'tests/rw_mat180_authored_uv_draw_portable.cpp'),label:'S180 authored UV draw transport, affine corner V2 and exact cache'});

// S181: actual producer, normal editor command and technical mode admission.
const uvProducer=read('src-tauri/src/render_scene_adapter.rs');
const uvEditor=read('src-tauri/src/rw_gpu_editor_adapter.rs');
assert.match(uvProducer,/mesh\.authored_uv=Some\(uv\)/);
assert.match(uvProducer,/scene\.contract=render::AUTHORED_UV_SCENE\.into\(\)/);
assert.match(uvEditor,/collect_uv_qa_fixtures\(guard\.objects\(\)\)/);
assert.match(uvEditor,/apply_uv_qa_fixtures\(&mut scene,&uv_fixtures\)/);
assert.match(read('src-tauri/src/editor_document/commands.rs'),/object\.uv_qa_a"\|"object\.uv_qa_b"\|"object\.uv_qa_clear/);
assert.match(read('ui/app.js'),/uvQaNativeEnabled=rw08ReviewStatus\?\.review===true/);
assert.match(read('ui/geometry_qa_panel.js'),/UV QA · Chart A/);
assert.match(read('ui/app.js'),/if\(state.inspect==='diagnostics'\)\{\s*if\(uvQaNativeEnabled&&invoke\).*createGeometryQaPanel/);
assert.match(cpp,/rw_authored_uv_route::admits\(request->mode/);
assert.match(previewHost,/rw_authored_uv_route::admits\(draw->mode/);
assert.match(read('scripts/prepare_windows_release.bat'),/--bin RW_KERNEL_MAX uv181_document_command_mixed_scene_roundtrip_and_undo/);
runPortableCppQa({root,source:resolve(root,r+'tests/rw_mat181_authored_uv_route_portable.cpp'),label:'S181 authored UV technical route policy'});
console.log('[PASS] S181 Document-to-wire UI / authored draw technical source gate (Rust/RTX OPEN)');

// S183 explicit shading frames remain isolated until versioned GPU cutover.
const frame183=read(r+'rw_authored_shading_frames.h');
assert.match(frame183,/std::vector<Frame> frames/);
assert.match(frame183,/std::memcmp\(normals.data\(\),in.normals/);
assert.match(frame183,/std::memcmp\(tangents.data\(\),in.tangents/);
assert.doesNotMatch(cpp,/rw_authored_shading_frames/);
assert.doesNotMatch(uvDcomp,/rw_authored_shading_frames/);
assert.match(read(r+'build_raster.bat'),/rw_mat183_authored_frames_portable\.cpp/);
runPortableCppQa({root,source:resolve(root,r+'tests/rw_mat183_authored_frames_portable.cpp'),label:'S183 explicit authored shading frame preparation / interpolation / identity'});
assert.match(read(r+'build_raster.bat'),/rw_mat184_authored_frame_ingress_portable\.cpp/);
runPortableCppQa({root,source:resolve(root,r+'tests/rw_mat184_authored_frame_ingress_portable.cpp'),label:'S184 authored frame ingress / cache / lifetime'});

// S184 native transport and explicit execution admission.
assert.match(uvDcomp,/sizeof\(RwGpuDcompSceneV4\)==72/);
assert.match(uvDcomp,/rw_authored_frame_cache::reserve\(\*frames,\*uv,d,bytes\)/);
assert.match(uvDcomp,/g->authored_frames=rw_authored_frame_cache::prepare/);
assert.match(host,/authoredFrames&&\(!rt3c2b_enabled_\|\|!rw_rt_material_maps::rt_view\(interactive,diagnosticView,rr1dActive\)\)/);
assert.match(uvDcomp,/if\(frameView.get\(\)\)return rw08_host_final_authored_frames_v1/);
assert.match(read('src-tauri/src/rw_gpu_managed_viewport.rs'),/session.module.scene_v4\(session.id,&v4\)/);

// S185: additive raster-only execution, original ray shader and CPU derivative unchanged.
assert.match(cpp,/frame_shading==mesh_cache_frames/);
assert.match(cpp,/mesh_cache_frames=frame_shading/);
assert.match(cpp,/mesh_cache_frames.clear\(\)/);
assert.match(cpp,/rw_authored_raster_frames::admits\(use_rt1b,finalReference\)/);
assert.match(cpp,/rw_authored_raster_frames::pack\(derived,shading\)/);
assert.match(cpp,/gpu.vb.StrideInBytes=sizeof\(rw_authored_raster_frames::Vertex\)/);
assert.match(uvDcomp,/if\(frameView.get\(\)\)return rw08_host_prepare_authored_frames_v1/);
assert.match(previewHost,/frames\?rw_gpu_raster_draw_authored_frames_v1/);
assert.match(shader,/if\(input.authoredSign!=0.0f\)o.worldNormal=orientation/);
assert.match(shader,/rwMaterialApplyAuthoredNormal\(n,ln,input.authoredLocalT,input.authoredSign,\(float3x3\)model,m,map.cosRotation,map.sinRotation\)/);
assert.match(frameShader,/localTangent-localNormal\*dot\(localNormal,localTangent\)/);
assert.match(frameShader,/float3 lb=sign\*cross\(localNormal,lt\)/);
assert.match(frameShader,/m.xy=rwMaterialRotateUV\(m.xy,c,-s\)/);
assert.match(frameShader,/rwMaterialWorldFrame\(n,t,rawB,frame\)/);
assert.match(frameShader,/frame.tangent\*m.x\+frame.bitangent\*m.y\+frame.normal\*m.z/);
assert.equal(shader.split('p.authoredLocalN=s.authoredLocalN;').length,3);
assert.equal(shader.split('p.authoredLocalT=s.authoredLocalT;').length,3);
assert.equal(shader.split('p.authoredSign=s.authoredSign;').length,3);
assert.match(read(r+'build_raster.bat'),/rw_mat185_authored_raster_frames_portable\.cpp/);
runPortableCppQa({root,source:resolve(root,r+'tests/rw_mat185_authored_raster_frames_portable.cpp'),label:'S185 raster authored frame packing / identity / admission'});

// S186/S187: shared ray carrier and independent geometric plane.
assert.match(cpp,/collect_rt_corners=use_rt1b&&\(textures\|\|compiled\|\|frames\|\|gas\)/);
assert.match(cpp,/collect_reflected_corners=use_reflected_maps&&!reflected_corner_hit/);
assert.equal((cpp.match(/StructureByteStride=sizeof\(rw_beauty_reflection_maps::CornerV3\)/g)||[]).length,2);
assert.match(cpp,/reflected_frame_corners.push_back\(rw_beauty_reflection_maps::corner\(uv_corner,frame\?frame->tangent:nullptr\)\)/);
assert.match(cpp,/const auto\* normal=frame\?frame->normal:v.normal/);
assert.match(reflected,/float3 geom=cross\(a.tangent,a.bitangent\)/);
assert.match(reflected,/rwHitInterpolateContext\(a,b,c,weights,uv,interpT\)/);assert.match(validatedFrame,/rwHitInterpolate\(a.shadingTangent.x,b.shadingTangent.x,c.shadingTangent.x,weights.x,weights.y,weights.z\)/);
assert.match(reflected,/rwMaterialApplyAuthoredNormal\(n,localNormal,lt,a.authoredSign,localToWorld,m,maps.slots\[4\].cosRotation,maps.slots\[4\].sinRotation\)/);
assert.match(reflectionPost,/localNormal,hitNormal,albedoMetal,material,emission,coatParams,baseSpec RW_REFLECTION_GAS_ARG\s*#ifdef RW_EXEC_ENABLE_GAS_CONTEXT\s*,evaluatedUv\s*#endif\s*\)/);
assert.match(read(r+'build_raster.bat'),/rw_mat186_reflection_frames_portable\.cpp/);
runPortableCppQa({root,source:resolve(root,r+'tests/rw_mat186_reflection_frames_portable.cpp'),label:'S186 private reflection carrier / barycentric frame / independent derivatives'});

// S187: shared ray carrier and actual typed RT/FINAL route.
assert.match(host,/if\(authoredFrames\)\{[\s\S]*?add\(&normalsContentHash,sizeof\(normalsContentHash\)\)/);
assert.match(host,/StructureByteStride=sizeof\(rw_authored_ray_corner::CornerV3\)/);
assert.match(maps,/f.shadingTangent=a.shadingTangent\*bary.x\+b.shadingTangent\*bary.y\+c.shadingTangent\*bary.z/);
assert.match(maps,/rwMaterialApplyAuthoredNormal\(n,localNormal,f.shadingTangent,f.authoredSign,objectToWorld,m,map.cosRotation,map.sinRotation\)/);
assert.match(maps,/count>=3u&&corner<=count-3u/);
assert.match(ray,/mappedNormal=materialFootprint.authoredSign!=0.0f\|\|any\(n!=originalN\)/);
assert.match(uvDcomp,/const rw_authored_frame_cache::DrawView frameView\(geo.authored_frames,draw.scene_revision\);\s*const rw_owned_compiled_material::View finalCompiled\(geo.compiled_material.get\(\)\);\s*const uint64_t final_token=finalCompiled.get\(\)\?material_projection_token\(\):0;\s*const auto finalSample/);
assert.match(previewHost,/rw_gpu_raster_draw_final_authored_frames_v1\(host->raster,draw,beauty/);
assert.match(read(r+'build_raster.bat'),/rw_mat187_rt_frames_portable\.cpp/);
runPortableCppQa({root,source:resolve(root,r+'tests/rw_mat187_rt_frames_portable.cpp'),label:'S187 shared ray frame carrier / legacy prefix / signed frame / FINAL admission'});

assert.match(cpp,/rr_recording_started\|\|textures\|\|frames\)\(void\)session->discard_abandoned_recording\(\)/);

// S189A callback regression (actual original generator tested in S190 below).
assert.match(read('engine/rw_material_system/native/mikk/rw_mikk_upstream.cpp'),/genTangSpaceDefault\(&context\)/);
runPortableCppQa({root,source:resolve(root,'tests/rw_mikk189_callback_adapter_portable.cpp'),label:'S189A per-corner callback adapter (synthetic outputs; reference tested separately)'});
// S190: actual upstream C generator + FFI and pin verification.
await import('./mikk190_reference_qa.mjs');

// S194: immutable image packet reuse is independent of V7 parameter records.
assert.match(cpp,/base_color_image_key\.matches\(\*textures,finalReference\)/);
assert.match(cpp,/if\(!reuse_images\)\{[\s\S]*?submit\(\);base_color_uploads\.clear\(\);[\s\S]*?base_color_image_key\.capture\(\*textures,finalReference\);[\s\S]*?base_color_ready=true/);
assert.match(cpp,/RW_MAT194_TEXTURE_REUSE/);
assert.match(cpp,/base_color_ready=false;base_color_image_key\.reset\(\)/);
runPortableCppQa({root,source:resolve(root,r+'tests/rw_mat194_image_residency_portable.cpp'),label:'S194 exact image residency independent of V7 records'});

// S195: exact validated drafts / Arc staging bytes, and canonical Wire reuse.
// Source gate only; actual Rust test runs in Windows PREPARE.
assert.match(affineNative,/receipt.descriptor!=descriptor/);
assert.match(affineNative,/binding.png_sha256/);
assert.match(affineNative,/identity_valid/);
assert.match(affineNative,/service.compile\(&provider/);
assert.match(affineNative,/max_total_tight:512\*1024\*1024/);
assert.match(affineNative,/TypedMaterialPacket::new/);
assert.match(affineNative,/prepare_scene/);
const mat195bridge=read('src-tauri/src/rw_gpu_managed_viewport.rs');
assert.match(mat195bridge,/let canonical=input\.preview_geometry\.is_none\(\)&&input\.preview_transforms\.is_empty\(\)/);
assert.match(mat195bridge,/let reuse_wire=!regional_transition&&\(mode==10\|\|mode==11\)&&canonical&&session\.scene_canonical&&\s*session\.scene\.as_ref\(\)\.is_some_and\(\|wire\|wire\.revision==revision\)/);
assert.match(mat195bridge,/if material_only\|\|reuse_wire \{[\s\S]*?viewer\.validate_for_instance_ids\(&visible\)\?;\s*\}else\{\s*let \(scene,mc,ic,_issues\)=assemble_authoritative_wire_scene/);
assert.match(read('scripts/prepare_windows_release.bat'),/--bin RW_KERNEL_MAX mat195_staging_cache_exact_validation_and_arc_reuse/);
console.log('[PASS] S195 exact CPU staging cache / canonical Wire source routing (Rust execution required)');

// S196: immutable ingress storage; full scene ABI and native validation preserved.
const s196pod=read('src-tauri/src/rw_gpu_scene_pod.rs');
const s196payload=read('engine/rw_kernel_gpu/runtime/dcomp/rw_immutable_scene_payload.h');
assert.match(s196payload,/std::shared_ptr<const std::vector<T>> owned_/);
assert.match(s196payload,/std::memcmp\(prior->data\(\),source,bytes\)==0/);
assert.match(uvDcomp,/for\(uint32_t j=0;j<m.index_count;\+\+j\)if\(m.indices\[j\]>=m.vertex_count\)return -1;[\s\S]*?Mesh::capture\(/);
assert.match(uvDcomp,/h->publish\(std::move\(next\)\);lock.unlock\(\);[\s\S]*?RW_MAT196_PAYLOAD_STAGED/);
assert.match(cpp,/unified_rt.commit\(std::move\(reflection_stage->scene\)\);[\s\S]*?RW_MAT196_RTAS_FENCED/);
assert.match(s196pod,/previous.ptr_eq\(&identity\)/);
assert.match(s196pod,/source:Option<Weak<WireSceneSnapshot>>,backing:Option<Arc<GeometryPodBacking>>/);
assert.match(s196pod,/if elements<=256\*1024\*1024\/4/);
assert.match(s196pod,/fn mat196_geometry_pod_arc_identity_and_lifetime/);
assert.match(mat195bridge,/session.regional=None;session.geometry_pod.clear\(\);session.scene=Some\(std::sync::Arc::new\(scene\)\)/);
assert.match(read('scripts/prepare_windows_release.bat'),/--bin RW_KERNEL_MAX mat196_geometry_pod_arc_identity_and_lifetime/);
assert.match(read(r+'build_raster.bat'),/rw_mat196_immutable_payload_portable\.cpp/);
runPortableCppQa({root,source:resolve(root,r+'tests/rw_mat196_immutable_payload_portable.cpp'),label:'S196 exact immutable native payload / pinned FINAL view'});
console.log('[PASS] S196 POD / native ingress ownership and RTAS receipt source routing (Rust and GPU execution OPEN)');

// S200/S202: carrier validation and explicit additive V8 native admission.
const s200axes=read(r+'rw_material_repeat_axes_v8.h');
assert.match(s200axes,/sizeof\(RwRasterMaterialInstanceV8\)==264/);
assert.match(s200axes,/if\(m\.v7\.repeat_mm!=m\.repeat_v_mm\)return false/);
assert.match(cpp,/rw_gpu_raster_draw_textured_v8[\s\S]*?PrefixView prefix\(\*textures,r->instance_count\)/);
assert.match(affineNative,/TypedMaterialPacket::new/);
assert.match(read('engine/rw_material_system/src/project_textures.rs'),/pub fn metric_offset_axes/);
assert.match(read('engine/rw_material_system/tests/public_api.rs'),/fn mat200_axis_repeat_metric_offset_reference/);
assert.match(read(r+'build_raster.bat'),/rw_mat200_repeat_axes_portable\.cpp/);
runPortableCppQa({root,source:resolve(root,r+'tests/rw_mat200_repeat_axes_portable.cpp'),label:'S200 V8 candidate axes / affine / footprint / legacy parity'});
console.log('[PASS] S200 carrier; explicit native V8 ingress added in S202 (Rust reference test pending)');

// S201: exact private GPU V8 record stride and shared affine execution.
assert.match(frameShader,/uint addressMode;float repeatVMM;/);
assert.match(frameShader,/if\(m.repeatMM==m.repeatVMM\)return rwMaterialRotateUV\(metricUV\*\(1000.0f\/m.repeatMM\),m.cosRotation,m.sinRotation\)/);
assert.match(frameShader,/return rwMaterialRotateUV\(metricUV,m.cosRotation,m.sinRotation\)\*\(1000.0f\/float2\(m.repeatMM,m.repeatVMM\)\)/);
assert.match(frameShader,/return dimensions\/float2\(m.repeatMM,m.repeatVMM\)/);
// Legacy per-slot routes plus the shared world projection and normal map.
for(const map of ['worldMap','map','maps.slots[0]','maps.slots[1]','maps.slots[2]','maps.slots[3]','m'])assert.ok(shader.includes(`rwMaterialRepeatUV(input.metricUV,${map})`));
assert.equal((shader.match(/rwMaterialRepeatUV\(input.metricUV,/g)||[]).length,7);
assert.match(cpp,/gpu_records\[i\]=axes\?rw_material_repeat_axes::gpu_record\(axes->maps\[i\]\):rw_material_repeat_axes::gpu_record\(textures->maps\[i\]\)/);
assert.equal((cpp.match(/StructureByteStride=sizeof\(RwRasterMaterialInstanceV8\)/g)||[]).length,5);
assert.match(host,/slots\[i\]=rw_material_repeat_axes::gpu_rt_record\(axes\?rw_material_repeat_axes::gpu_record\(axes->maps\[i\]\):rw_material_repeat_axes::gpu_record\(materialMaps->maps\[i\]\),allowCoat\)/);
assert.match(host,/materialView\.Buffer\.StructureByteStride=sizeof\(RwRasterMaterialInstanceV8\)/);
assert.match(read(r+'build_raster.bat'),/rw_mat201_gpu_record_portable\.cpp/);
runPortableCppQa({root,source:resolve(root,r+'tests/rw_mat201_gpu_record_portable.cpp'),label:'S201 private GPU record packing / route masks / normal axes'});
console.log('[PASS] S201 private V8 GPU shader and packing source routing (DXC / RTX OPEN; legacy V7 ingress preserved)');

// S202: both axes survive native ingress, exact record identity, and immutable job projection.
assert.match(cpp,/draw_beauty_sample\(id,r,b,out,finalReference!=0u,adaptive!=0u,prefix.get\(\),uv,uids,frames,textures\)/);
assert.match(cpp,/material_record_key.capture\(gpu_records.data\(\),gpu_records.size\(\)\)/);
assert.match(host,/if\(axes\)add\(axes->maps,size_t\(axes->instance_count\)\*sizeof\(RwRasterMaterialInstanceV8\)\)/);
assert.match(host,/if\(axes\)rr_primary_material_key_=mix\(rr_primary_material_key_,axes->maps,size_t\(axes->instance_count\)\*sizeof\(RwRasterMaterialInstanceV8\)\)/);
assert.match(previewHost,/material_preview_impl\(dir,req,rotation,rgba,capacity,out,compiled\)/);
assert.match(read(r+'build_raster.bat'),/rw_mat202_native_v8_portable\.cpp/);
runPortableCppQa({root,source:resolve(root,r+'tests/rw_mat202_native_v8_portable.cpp'),label:'S202 explicit V8 native packet / exact record key / immutable FINAL / live projection'});
console.log('[PASS] S202 native V8 ingress and snapshot routing (Rust compilation / DXC / RTX OPEN)');
assert.match(affineNative,/repeat_v_mm:b.repeat_v\(\) as f32/);
assert.match(affineNative,/repeat_v_mm:0.0/);

// RC250: active Host and immutable native scene no longer accept V1–V8 texture packets.
assert.match(uvDcomp,/if\(header\[1\]!=rw_compiled_material::version\)return -1/);
assert.match(uvDcomp,/Snapshot::capture\(packet/);
assert.doesNotMatch(uvDcomp,/OwnedBaseColorImage|material_maps_v8|RW_RASTER_MATERIAL_ABI_V[1-8]/);
assert.match(mat195bridge,/live_generator_runtime::prepare_cached_material_scene/);
assert.match(read('src-tauri/src/live_generator_runtime.rs'),/cache\.get_or_prepare\(key,\|\|\{[\s\S]*?material_workspace_compiled::prepare_project_scene_for_owners\(service,d,&users,&rows,pilot\)/);
assert.doesNotMatch(mat195bridge,/material_native_base_color::prepare\(|texture_staging:/);

assert.match(shader,/const float3 emissionBase=albedo;[\s\S]*?rwIndexedWeightedBase\(albedo,dv\)/);
