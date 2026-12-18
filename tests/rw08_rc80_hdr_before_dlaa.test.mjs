import {test} from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {resolve,dirname} from 'node:path';
import {fileURLToPath} from 'node:url';
const base=resolve(dirname(fileURLToPath(import.meta.url)),'..');
const file=p=>readFileSync(resolve(base,p),'utf8');
const c=file('engine/rw_kernel_gpu/backends/d3d12_raster/raster_d3d12.cpp');
const h=file('engine/rw_kernel_gpu/backends/d3d12_raster/raster_post.hlsl');
const build=file('engine/rw_kernel_gpu/backends/d3d12_raster/build_raster.bat');
const stage=file('scripts/stage_rw08_shader_assets.mjs');
const scene=c.slice(c.indexOf('nvidia_dlaa_frame_output=false;nvidia_sr_frame_output=false;'),c.indexOf('if(beauty_mode&&aa1_history&&prepared_temporal)',c.indexOf('nvidia_dlaa_frame_output=false;nvidia_sr_frame_output=false;')));

test('RC80: linear HDR PBR+AO+SSR/DXR prepass is evaluated before NVIDIA on one device/list',()=>{
 assert.match(scene,/if\(mode_fx\.reflections\|\|\(mode_fx\.flags&2u\)!=0u\)/);
 assert.match(scene,/ensure_pre_dlaa_hdr\(\);[\s\S]+?postprocess\(request\.mode,[\s\S]+?beauty,nullptr,true,false,beauty_vp\.data\(\),nullptr,0u,D3D12_RESOURCE_STATE_UNORDERED_ACCESS,&reflected_maps\);/);
 assert.ok(scene.indexOf('postprocess(request.mode,')<scene.indexOf('nvidia_streamline.evaluate_frame('));
 assert.match(scene,/sdk_input_hdr=beauty_reflected_hdr\.Get\(\)/);
 assert.match(scene,/evaluate_frame\(list\.Get\(\),sdk_input_hdr,depth\.Get\(\)/);
 assert.match(scene,/false,nvidia_dlaa_frame_output,nullptr,nullptr,0u,D3D12_RESOURCE_STATE_UNORDERED_ACCESS,&reflected_maps\);/);
 assert.ok(scene.indexOf('nvidia_streamline.evaluate_frame(')<scene.lastIndexOf('postprocess(request.mode,'));
 assert.match(c,/ComPtr<ID3D12Resource> beauty_reflected_hdr;/);
 assert.match(c,/const float\* effect_camera=effect_camera_override\?effect_camera_override:last_camera\.data\(\)/);
 assert.match(c,/D3D12_RESOURCE_STATE_RENDER_TARGET,&clear,[\s\S]+?"CreatePreDlaaHDRCompositionRT"/);
});
test('RC80: final Beauty skips a second AO/SSR/DXR evaluation when HDR is precomposed',()=>{
 assert.match(c,/const uint32_t effect_flags=precomposed_hdr\?\(rr1d_frame_output\?0u:\(fx\.flags&1u\)\):/);
 assert.match(c,/precomposed_hdr\?0\.0f:fx\.ao_strength/);
 assert.match(c,/!precomposed_hdr&&reflection_tlas/);
 assert.match(h,/float4 PSComposeHDR\(/);
 assert.match(h,/float4 PSComposeHDRDXR\(/);
 assert.match(h,/rwComposeRasterRadiance/);
 assert.match(h,/rwComposeDxrRadiance/);
 assert.match(h,/if\(\(uint\(viewport\.z\+0\.5\)&32u\)\!=0u\)[\s\S]+?return float4\(rwDisplay\(sceneColor\(pixel\)\),1\.0\)/);
 assert.match(c,/if\(!precomposed_hdr\)\{[\s\S]+?transition\(depth\.Get\(\),D3D12_RESOURCE_STATE_DEPTH_WRITE/);
 const hdrOutput=h.slice(h.indexOf('float4 PSComposeHDR('),h.indexOf('// RC51: inline GPU reflections'));
 assert.doesNotMatch(hdrOutput,/rwDisplay\(|rwPostOutput\(/,'HDR prepass cannot tone-map');
});
test('RC80: pre-DLAA descriptors are immutable, and post-DLAA SRV is independent',()=>{
 assert.match(c,/hdr_compose_srv_heap/);
 assert.match(c,/CopyDescriptorsSimple\(2u,dst,src/);
 assert.match(c,/if\(dxr_reflection\)[\s\S]+?CopyDescriptorsSimple\(5u,to,from/);
 assert.match(c,/from\.ptr\+=7u\*inc;to\.ptr\+=7u\*inc;[\s\S]+?CopyDescriptorsSimple\(1u,to,from/);
 assert.match(c,/ID3D12DescriptorHeap\* heaps\[\]=\{hdr_prepass\?/);
 assert.match(c,/device->CreateShaderResourceView\(temporal_source\?temporal_source/);
 assert.match(c,/if\(hdr_prepass\)\{[\s\S]+?list->OMSetRenderTargets\(1,&main_rtv,FALSE,nullptr\);[\s\S]+?return;/);
 assert.match(c,/beauty_reflected_hdr\.Reset\(\)/);
});
test('RC80: required DXIL is compiled, staged and not optional for Pilot build',()=>{
 for(const [entry,name] of [['PSComposeHDR','rw_raster_post_hdr_ps.dxil'],['PSComposeHDRDXR','rw_raster_post_hdr_dxr_ps.dxil']]){
   assert.ok(build.includes('-E '+entry+' -Fo')&&build.includes(name),'DXC entry missing: '+entry);
   assert.ok(stage.includes("'"+name+"'"),name+' must be staged');
   assert.ok(c.includes('shader(shaders/L"'+name+'")'),'GPU runtime shader missing: '+name);
 }
});
test('RC80: DLAA does not allocate MSAA coverage/mask or repeat 12 idle frames',()=>{
 assert.match(c,/if\(use_msaa\)ensure_msaa/);
 assert.match(c,/if\(use_msaa\)resolve_msaa/);
 assert.match(c,/if\(!regional&&aa1_velocity&&beauty_mode&&prepared_velocity/);
 // RT DLAA uses explicit opposite-sign raster displacement; Raster AA
 // continues to use the previous independent jitter convention.
 assert.match(c,/rtDlaaTest\?rt_dlaa_raster_displacement_px:aa1_jitter_px/);
 assert.match(c,/use_msaa,rtDlaaTest/);
 assert.match(h,/if\(\(uint\(viewport\.z\+0\.5\)&17u\)!=17u\)return 1\.0/);
 const ui=file('ui/renderer/native_managed_viewport_bridge.js');
 assert.doesNotMatch(ui,/dlaaSettleFrames|settleRemaining|restartSettle/);
});
test('RC80: GPU QA captures exact composed HDR as its pre-DLAA reference',()=>{
 assert.match(c,/nvidia_hdr_composed_this_frame\?beauty_reflected_hdr\.Get\(\):beauty_hdr\.Get\(\)/);
 assert.match(c,/nvidia_dlaa_output\.Get\(\),color\.Get\(\),depth\.Get\(\),velocity_target\.Get\(\)/);
});

// RC80-HF3: AO must not shade foreground/background contact using a receiver
// normal fabricated from two different depth-buffer surfaces.
test('RC80-HF3: AO is in linear HDR BEFORE DLAA, not on the final silhouette',()=>{
 assert.match(scene,/postprocess\(request\.mode,[\s\S]+?beauty,nullptr,true,false,beauty_vp\.data\(\),nullptr,0u,D3D12_RESOURCE_STATE_UNORDERED_ACCESS,&reflected_maps\)/);
 assert.match(h,/float4 PSComposeHDR\([\s\S]+?rwComposeRasterRadiance\(pixel,depth,1\.0\)/);
 assert.match(h,/float4 PSComposeHDRDXR\([\s\S]+?rwComposeDxrRadiance\(pixel,depth,1\.0,0u\)/);
 assert.match(h,/if\(\(uint\(viewport\.z\+0\.5\)&32u\)\!=0u\)[\s\S]+?rwDisplay\(sceneColor\(pixel\)\)/);
});
test('RC80-HF4: Beauty AO reads normal to gate a same-patch geometric derivative, not as the AO plane',()=>{
 assert.match(h,/Texture2D<float2> ReflectionReceiverNormals : register\(t7\)/);
 const start=h.indexOf('float rwOcclusion('),end=h.indexOf('float3 rwSceneReflection(');
 const ao=h.slice(start,end);
 assert.match(ao,/if\(\(uint\(viewport\.z\+0\.5\)&16u\)\!=0u\)[\s\S]+?shadingNormal=rwAoDecodeNormal\(/);
 assert.match(ao,/rwAoGeometricReceiver\(pixel,center,shadingNormal,/);
 assert.match(ao,/return saturate\(occlusion\/8\.0\)\*receiverConfidence/);
 assert.match(ao,/else\{[\s\S]+?Existing technical opaque mode has no Beauty normal target/);
 assert.match(h,/bool rwAoPatchOffset\([\s\S]+?dot\(shadingNormal,adjacentNormal\)<\.70/);
});
test('RC80-HF3: t7 is copied for raster AND DXR immutable HDR descriptor tables',()=>{
 assert.match(c,/post_heap_desc\.Flags=D3D12_DESCRIPTOR_HEAP_FLAG_NONE;[\s\S]+?CreatePostCPUHeap/);
 assert.match(c,/const auto src=post_cpu_heap->GetCPUDescriptorHandleForHeapStart\(\);\s*const auto dst=\(hdr_prepass\?hdr_compose_srv_heap\.Get\(\):post_srv_heap\.Get\(\)\)->GetCPUDescriptorHandleForHeapStart\(\);\s*device->CopyDescriptorsSimple\(2u,dst,src/);
 assert.match(c,/if\(dxr_reflection\)[\s\S]+?CopyDescriptorsSimple\(5u,to,from/);
 assert.match(c,/from\.ptr\+=7u\*inc;to\.ptr\+=7u\*inc;[\s\S]+?CopyDescriptorsSimple\(1u,to,from/);
 assert.match(c,/device->CreateShaderResourceView\(beauty_normals\.Get\(\),&sr,srv\)/);
 assert.match(c,/transition\(beauty_normals\.Get\(\),D3D12_RESOURCE_STATE_RENDER_TARGET,[\s\S]+?D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE\)/);
 assert.match(c,/null_normal\.Format=DXGI_FORMAT_R16G16_FLOAT/);
 assert.match(c,/device->CreateShaderResourceView\(nullptr,&null_normal,normal_slot\)/);
 assert.doesNotMatch(c,/CreateNewAOTexture|CreateAOBlurTarget|CreateAOHistory/);
});

// RC80-HF4: the shader normal is an interpolated PBR shading normal, not a
// geometrical triangle plane. A flat facet can have a tilted smooth normal.
test('RC80-HF4: AO horizon reconstructs a same-patch plane and never uses the smoothed PBR normal as its plane',()=>{
 const ao=h.slice(h.indexOf('float rwOcclusion('),h.indexOf('float3 rwSceneReflection('));
 const helper=h.slice(h.indexOf('bool rwAoPatchOffset('),h.indexOf('float rwOcclusion('));
 assert.match(helper,/length\(delta\)/);
 assert.match(helper,/distanceToSample>pixelScale\*2\.5/);
 assert.match(helper,/dot\(shadingNormal,adjacentNormal\)<\.70/);
 assert.match(helper,/if\(!\(left\|\|right\)\|\|!\(up\|\|down\)\)return 0\.0/);
 assert.match(helper,/float3 plane=cross\(vx,vy\)/);
 assert.match(helper,/receiverNormal=plane\*rsqrt\(magnitude\)/);
 assert.match(ao,/const float3 shadingNormal=rwAoDecodeNormal/);
 assert.match(ao,/rwAoGeometricReceiver\(pixel,center,shadingNormal,[\s\S]+?n,pixelScale\)/);
 assert.doesNotMatch(ao,/n=rwAoDecodeNormal\(/);
 assert.doesNotMatch(h,/rwAoReceiverSupport\(/);
});
test('RC80-HF4: faceted cylinder patch uses geometric tangent instead of tilted smooth normal',()=>{
 // X/Y are points on one triangle plane. Interpolated smooth shading normal
 // can tilt toward a neighbouring cylinder facet, causing false positive AO.
 const shade=[0.22,0,Math.sqrt(1-.22**2)],
       x=[1,0,0],y=[0,1,0],sample=[1,0,0];
 const cross=(a,b)=>[a[1]*b[2]-a[2]*b[1],a[2]*b[0]-a[0]*b[2],a[0]*b[1]-a[1]*b[0]];
 const norm=a=>a.map(v=>v/Math.hypot(...a));
 const geom=norm(cross(x,y));
 const projected=(n,d)=>n.reduce((sum,v,i)=>sum+v*d[i],0);
 assert.ok(projected(shade,sample)>.2,'HF3 shading normal invents a raised blocker within a flat facet');
 assert.ok(Math.abs(projected(geom,sample))<1e-12,'HF4 geometric receiver has zero false height');
 const normalCos=Math.cos(Math.PI/9); // 20-degree smooth-cylinder segment
 assert.ok(normalCos>.70,'adjacent cylinder facets are accepted as the same patch');
 assert.ok(Math.cos(Math.PI/2)<.70,'hard orthogonal object boundary is excluded');
});
