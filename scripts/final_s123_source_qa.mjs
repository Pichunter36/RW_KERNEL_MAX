import assert from 'node:assert/strict';
import {createHash} from 'node:crypto';
import {readFileSync} from 'node:fs';
import {resolve} from 'node:path';
import {runPortableCppQa} from './portable_cpp_qa.mjs';
const root=resolve(import.meta.dirname,'..');const read=p=>readFileSync(resolve(root,p),'utf8');
const d=read('engine/rw_kernel_gpu/runtime/dcomp/rw_gpu_dcomp_session.cpp');
const job=d.slice(d.indexOf('void run_final_job_impl('),d.indexOf('void run_final_job(void*'));
assert.match(job,/job\.source/);assert.match(job,/rw_final_job::next_sample/);assert.match(job,/ScopedRoiEnvironment env\(capture\)/);assert.match(job,/physical_hdr\.f32le/);assert.match(job,/render_scale_percent=100u/);assert.doesNotMatch(job,/rw08_host_present|rw08_host_prepare_temporal|rw08_host_publish/);
const hdr=read('src-tauri/src/render_viewer/hdr_full.rs');assert.match(hdr,/FULL_DXR_FINAL_RAW_HDR/);assert.match(hdr,/import_fenced_hdr\(caller,report,false,true\)/);
const ui=read('ui/render_viewer/main.js'),settings=read('ui/modules/rw-rt-quality/final_panel.js');assert.doesNotMatch(ui,/rw_render_viewer_final_render/);assert.match(settings,/rw_render_viewer_final_render/);assert.match(ui,/await refreshHistory\(finalResult.id\)/);assert.match(hdr,/final_settings_only\(&caller\)/);assert.match(hdr,/rw-final-render-complete/);assert.doesNotMatch(read('ui/render-viewer.html'),/rv-final-width|rv-final-start/);
const rt=read('engine/rw_kernel_gpu/backends/rt_beauty/rt1b_shared_device.h');
const ray=read('engine/rw_kernel_gpu/backends/rt_beauty/rt3c2_pathtrace.hlsl');
assert.match(rt,/finalReference&&\(!opticalFinal\|\|mixedOrdinaryFinal\)&&rw_rt6_quality::final_long_path\(maxIndirectDepth\)/);
assert.match(rt,/finalLongPath\?final_long_state_\.Get\(\):finalShortPath\?final_short_state_\.Get\(\):state_\.Get\(\)/);
assert.match(rt,/finalLongPath\?final_long_sbt_\.Get\(\):finalShortPath\?final_short_sbt_\.Get\(\):sbt_\.Get\(\)/);
assert.match(rt,/pipeline\.MaxTraceRecursionDepth=rw_rt6_quality::final_recursion_depth/);
assert.match(ray,/if\(rwRt6FinalReference\(\) && d>0u\)return min\(d,12u\);return d==0u\?3u:min\(d,5u\)/);
assert.match(ray,/if\(survival<1.0f\)energy\/=survival/);
assert.match(ray,/rwRt2Random\(seed\^0xd82b7349u\)<survival/);
const macroResult=runPortableCppQa({root,source:'engine/rw_kernel_gpu/backends/d3d12_raster/tests/rw_s186_win_macro_portable.cpp',label:'S186 Windows macro isolation'});
console.log(`[PASS] S186 macro-safe reusable matrix header; portable=${macroResult}`);
const result=runPortableCppQa({root,source:'engine/rw_kernel_gpu/runtime/dcomp/rw_final_job_portable.cpp',label:'S123 exclusive Final Render worker'});
console.log(`[PASS] S123 final job / viewer EXR source contract; portable=${result}; Windows/RTX OPEN`);
const live=read('ui/render_viewer/main.js'),native=read('src-tauri/src/rw_gpu_managed_viewport.rs');
assert.match(job,/rw_final_preview::due/);assert.match(job,/final_live\.rgba32f/);
assert.match(rt,/rw_final_preview::write\(file,raw\+c\.layout\.Offset/);assert.match(rt,/std::filesystem::rename\(pending,ready\)/);
assert.match(rt,/finalRow\[size_t\(xx\)\*4u\+3u\]=1\.f/);
assert.match(ray,/if\(rwRt6FinalReference\(\)\)\{\n        const uint key=/);
assert.match(ray,/priorM2\+dot\(radiance-previous,luma\)\*dot\(radiance-mean,luma\)/);
assert.match(native,/publish_final_live\(&dir,&status\)/);assert.match(hdr,/samples>accepted_samples\{return Ok\(None\)/);
assert.match(settings,/await showViewer\(\);[\s\S]*const pending=invoke\('rw_render_viewer_final_render'/);
assert.match(live,/rw_render_viewer_final_live/);assert.match(live,/rw_render_viewer_final_cancel/);assert.match(live,/liveView\.setSingle\(surface\)/);assert.match(live,/if\(liveActive\)endLive\(\)/);
const previewResult=runPortableCppQa({root,source:'engine/rw_kernel_gpu/backends/rt_beauty/rw_final_preview_portable.cpp',label:'S126 actual preview writer / variance / CP sampling'});
console.log(`[PASS] S126 live Final Preview source gate; portable=${previewResult}; Windows/RTX OPEN`);

assert.match(job,/rw08_host_final_sample_v2\(h.backend,&draw,&b.base,&info,job.adaptive\?1u:0u\)/);
assert.match(ray,/rwRt6FinalAdaptive\(\) && sampleIndex>0u && RW_RT6_Coverage\[pixel\]\.y==-2.0f\)return;/);
assert.match(ray,/const uint count=\(uint\)state.x\+1u/);
assert.match(ray,/count>=128u && \(count%32u\)==0u/);
assert.match(ray,/if\(streak>=4.0f\)streak=-2.0f/);
assert.match(ray,/RW_RT6_ProgressiveDiffuseMean\[pixel\]=oldA\+\(albedo-oldA\)\/float\(count\)/);
assert.match(ray,/RW_RT6_ProgressiveSpecularMean\[pixel\]=oldN\+\(normal-oldN\)\/float\(count\)/);
assert.match(rt,/add\("final_sample_state",rt6_coverage_\.Get\(\),DXGI_FORMAT_R32G32_FLOAT,2\)/);
assert.match(rt,/FINAL_SAMPLE_STATE_INVALID/);assert.match(hdr,/FINAL_IMPORT_SAMPLING_INVALID/);
assert.match(settings,/UNIFORM.*ADAPTIVE/);assert.match(native,/final_start_v3/);
console.log('[PASS] S127 adaptive sampling, count receipt and accumulated primary guide source gate; Windows/RTX OPEN');

const oidn=read('engine/rw_kernel_gpu/src/final_denoise.rs'),stage=read('scripts/stage_oidn_final.ps1');
assert.match(rt,/add\("final_albedo",rt6_radiance_mean_\[0\].Get\(\),DXGI_FORMAT_R32G32B32A32_FLOAT,4\)/);
assert.match(rt,/add\("final_normal",rt6_radiance_mean_\[1\].Get\(\),DXGI_FORMAT_R32G32B32A32_FLOAT,4\)/);
assert.match(rt,/rw_final_preview::write_guide_rows/);assert.match(rt,/RW_FINAL_PRIMARY_GUIDES_0.1/);
assert.match(hdr,/denoise_final\(&raw,&albedo,&normal,&out,w,h,device\)/);
const publish=hdr.slice(hdr.indexOf('let requested=receipt.final_timing'),hdr.indexOf('let _=std::fs::remove_dir_all(directory)'));
assert.doesNotMatch(publish.slice(0,publish.indexOf('let result=if let Some((d,path))')),/persist_full\(/);
assert.match(publish,/match persist_full\(&target,&path,&d\)\{Ok\(\(\)\)=>d,Err\(e\)=>\{[\s\S]*persist_full\(&target,&raw,&receipt\)\?;[\s\S]*else\{persist_full\(&target,&raw,&receipt\)\?;receipt\}/);
assert.match(publish,/raw_id:None/);
assert.match(hdr,/FINAL_DENOISED_SAVE/);assert.match(hdr,/render_elapsed_ms:live.render_elapsed_ms/);
assert.match(oidn,/new_device\(device\.oidn_type\(\)\)/);assert.match(oidn,/FINAL_OIDN_DEVICE_MISMATCH/);assert.match(oidn,/oidnWriteBuffer/);assert.match(oidn,/oidnSetFilterImage/);assert.match(oidn,/oidnReadBuffer/);assert.match(oidn,/version!=20401/);assert.match(oidn,/cleanAux/);
assert.match(stage,/682d94ba57525ed177d73412e0ed903f576867bd048f830a5c6f63c56b25e8b8/);
assert.match(read('PREPARE_FOR_RW_PILOT.bat'),/stage_oidn_final.ps1/);assert.match(read('src-tauri/src/render_viewer/exr.rs'),/rwRenderMetadata/);
console.log('[PASS] S128 FINAL guide readback / single-result OIDN / RAW fallback / metadata source contract; vendor SDK and Windows OPEN');

// S130: FINAL-only complementary MIS, original NEE/viewport intact.
const actualArea=read('engine/rw_kernel_gpu/backends/rt_beauty/rt6_studio_area.hlsli');
let area=actualArea;
for(const [now,prior] of [["    return rwLightPowerWeight(a,b);", "    if(!isfinite(a))return isfinite(b)?1.0f:0.5f;\n    if(!isfinite(b))return 0.0f;\n    const float scale=max(a,b);\n    if(scale<=0.0f)return 0.0f;\n    const float x=a/scale,y=b/scale;\n    return x*x/(x*x+y*y);"], ["const float pdfLight=rwLightAreaPdf(power/totalPower,distance*distance,area,cosEmitter);", "const float pdfLight=(power/totalPower)*distance*distance/(area*cosEmitter);"], ["out float3 total,out float3 diffuse,out float3 specular,bool finalBsdfCompetes,bool bsdfSideGate){", "out float3 total,out float3 diffuse,out float3 specular,bool finalBsdfCompetes){"], ["const float mis=(finalBsdfCompetes && area>0.0f && rwLightBsdfSupported(pdfBsdf,nl,!bsdfSideGate || dot(geomNormal,l)>1.0e-5f))?\n        rwRt6FinalCardWeight(rwLightAreaPdf(pSelect,dist2,area,cosEmitter),pdfBsdf):1.0f;", "const float mis=(finalBsdfCompetes && pdfBsdf>1.0e-9f && nl>1.0e-5f && area>0.0f)?\n        rwRt6FinalCardWeight(pSelect*dist2/(area*cosEmitter),pdfBsdf):1.0f;"]]){assert.equal(area.split(now).length,2);area=area.replace(now,prior);}
const start130=area.indexOf('// S130 FINAL-only: stable'),end130=area.indexOf('// LIGHT-1A: exactly ONE sampled rectangle',start130);
assert(start130>=0&&end130>start130);
const hash130=x=>createHash('sha256').update(x).digest('hex');
assert.equal(hash130(area.slice(start130,end130)),'d3128d46d9ac5eb595be49e38a8d9f09f89a80e906b67006fc18e7c3e926857f');
let legacyArea=area.slice(0,start130)+area.slice(end130);
// S150: reverse only reviewed Base/Specular propagation.
for(const [now,prior] of [["// There is no BSDF continuation beyond it; virtual cards are NEE-only.\nvoid rwRt6StudioNEE(float3 hit,float3 n,float3 v,float3 base,float metallic,\n    float roughness,float coatAmount,RW_OpaqueCoat coatParams,RW_OpaqueBaseSpec baseSpec,float epsilon,uint seed,\n    float3 shadowNormal,bool noVisibility,float3 geomNormal,bool geometrySideGate,\n    out float3 total,out float3 diffuse,out float3 specular,bool finalBsdfCompetes){\n", "// There is no BSDF continuation beyond it; virtual cards are NEE-only.\nvoid rwRt6StudioNEE(float3 hit,float3 n,float3 v,float3 base,float metallic,\n    float roughness,float coatAmount,RW_OpaqueCoat coatParams,float epsilon,uint seed,\n    float3 shadowNormal,bool noVisibility,float3 geomNormal,bool geometrySideGate,\n    out float3 total,out float3 diffuse,out float3 specular,bool finalBsdfCompetes){\n"], ["    float pdfBsdf=0.0f;\n    float3 df,sf;\n    const float3 f=rwRt2BsdfSplit(n,v,l,base,metallic,roughness,coatAmount,coatParams,baseSpec,pdfBsdf,df,sf);\n    const float area=4.0f*centerHalf.w*tangentHalf.w;\n    const float visibility=noVisibility?1.0f:rwRt6SegmentVisibility(hit,\n", "    float pdfBsdf=0.0f;\n    float3 df,sf;\n    const float3 f=rwRt2BsdfSplit(n,v,l,base,metallic,roughness,coatAmount,coatParams,pdfBsdf,df,sf);\n    const float area=4.0f*centerHalf.w*tangentHalf.w;\n    const float visibility=noVisibility?1.0f:rwRt6SegmentVisibility(hit,\n"], ["// A separate finite shadow ray preserves physical occlusion by geometry.\nfloat3 rwRt6StudioPolishedMirror(float3 hit,float3 n,float3 geomN,float3 v,\n                                 float3 fresnel,float epsilon,bool noVisibility,out float visibleHitT){\n    visibleHitT=0.0f;\n    const uint count=min(RW_RT6_LightCount,RW_RT6_MAX_LIGHTS);\n", "// A separate finite shadow ray preserves physical occlusion by geometry.\nfloat3 rwRt6StudioPolishedMirror(float3 hit,float3 n,float3 geomN,float3 v,\n                                 float3 f0,float epsilon,bool noVisibility,out float visibleHitT){\n    visibleHitT=0.0f;\n    const uint count=min(RW_RT6_LightCount,RW_RT6_MAX_LIGHTS);\n"], ["    const float3 direction=normalize(reflect(-v,n));\n    if(dot(n,direction)<=1.0e-5f || dot(geomN,direction)<=1.0e-5f)return 0.0f;\n    float3 emitted=0.0f;\n    [loop]for(uint i=0u;i<count;++i){\n", "    const float3 direction=normalize(reflect(-v,n));\n    if(dot(n,direction)<=1.0e-5f || dot(geomN,direction)<=1.0e-5f)return 0.0f;\n    const float nv=saturate(dot(n,v));\n    const float3 fresnel=f0+(1.0f-f0)*pow(1.0f-nv,5.0f);\n    float3 emitted=0.0f;\n    [loop]for(uint i=0u;i<count;++i){\n"]]){assert.equal(legacyArea.split(now).length,2);legacyArea=legacyArea.replace(now,prior);}

for(const [now,prior] of [["    out float3 total,out float3 diffuse,out float3 specular,bool finalBsdfCompetes){", "    out float3 total,out float3 diffuse,out float3 specular){"], ["    // S130: only FINAL competes with the explicit BSDF card estimator.\n    const float mis=(finalBsdfCompetes && pdfBsdf>1.0e-9f && nl>1.0e-5f && area>0.0f)?\n        rwRt6FinalCardWeight(pSelect*dist2/(area*cosEmitter),pdfBsdf):1.0f;\n    total=f*radiance;diffuse=df*radiance;specular=sf*radiance;\n    if(finalBsdfCompetes){total*=mis;diffuse*=mis;specular*=mis;}", "    total=f*radiance;diffuse=df*radiance;specular=sf*radiance;"]]){assert.equal(legacyArea.split(now).length,2);legacyArea=legacyArea.replace(now,prior);}
// Optical RAW107 added a separately gated shadow route. Reverse precisely that
// reviewed addition as well; retain the original opaque-area hash unchanged.
const opticalShadow=`#ifdef RW_RT3C2B
    if(rwRtOpticalEnabled()){
        blocked.rayDepth=RW_OPT_SHADOW;
        TraceRay(Scene,RAY_FLAG_ACCEPT_FIRST_HIT_AND_END_SEARCH |
            RAY_FLAG_SKIP_CLOSEST_HIT_SHADER | RAY_FLAG_FORCE_NON_OPAQUE,
            0xff,0,1,0,shadow,blocked);
        return blocked.color.x>=0.0f?1.0f:0.0f;
    }
#endif
`;
assert.equal(legacyArea.split(opticalShadow).length,2);
legacyArea=legacyArea.replace(opticalShadow,'');
// S149: undo only the reviewed Coat argument propagation.
for(const [now,prior] of [["    float roughness,float coatAmount,RW_OpaqueCoat coatParams,float epsilon,uint seed,", "    float roughness,float coatAmount,float epsilon,uint seed,"], ["    const float3 f=rwRt2BsdfSplit(n,v,l,base,metallic,roughness,coatAmount,coatParams,pdfBsdf,df,sf);", "    const float3 f=rwRt2BsdfSplit(n,v,l,base,metallic,roughness,coatAmount,pdfBsdf,df,sf);"]]){assert.equal(legacyArea.split(now).length,2);legacyArea=legacyArea.replace(now,prior);}
assert.equal(hash130(legacyArea),'b0758a4189b1068c7ea5949df85651428907eefe25b5fabdd423787799cb6e3b');
assert.match(area,/rwRt6FinalCardWeight\(pSelect\*dist2\/\(area\*cosEmitter\),pdfBsdf\)/);
assert.match(area,/rwRt6FinalCardWeight\(pdfBsdf,pdfLight\)/);
assert.match(area,/finalBsdfCompetes && pdfBsdf>1\.0e-9f && nl>1\.0e-5f/);
assert.match(area,/const float pdfLight=\(power\/totalPower\)\*distance\*distance\/\(area\*cosEmitter\)/);
assert.match(area,/rwRt6SegmentVisibility\(hit,shadowNormal,direction,epsilon,distance\)/);
assert.match(ray,/cardTotal,cardDiffuse,cardSpecular,rwRt6FinalReference\(\) && depth<rwRt6MaxDepth\(\),geometryBsdfGate\)/);
assert.match(ray,/if\(rwRt6FinalReference\(\) && rwRt6OriginStudio\(\)\)\s*incoming\+=rwRt6FinalStudioBsdf/);
assert.match(ray,/if\(depth==0u && !rwRt6FinalReference\(\) && rwRt6PolishedStudioTest\(\)/);
// S202 actual scalar functions are shared by both production light routes.
assert.match(ray,/#include "..\/shared\/rw_light_measure_core.hlsli"/);
assert.match(ray,/return rwLightPowerWeight\(a,b\)/);
assert.match(actualArea,/return rwLightPowerWeight\(a,b\)/);
assert.match(actualArea,/rwLightAreaPdf\(power\/totalPower,distance\*distance,area,cosEmitter\)/);
assert.match(actualArea,/rwLightAreaPdf\(pSelect,dist2,area,cosEmitter\)/);
assert.match(ray,/bsdfCompetitor=depth<rwRt6MaxDepth\(\) && rwLightBsdfSupported/);
assert.match(ray,/rwLightBsdfSupported\(pdf,nl,geometryBsdfValid\)&&survives/);
assert.match(actualArea,/rwLightBsdfSupported\(pdfBsdf,nl,!bsdfSideGate/);
runPortableCppQa({root,source:resolve(root,'tests/native/rw_s202_light_measure_portable.cpp'),label:'S202 shared light measure and reciprocal MIS',checkShadowing:true});
// Model the two techniques in a common area measure, Lambertian receiver,
// finite one-sided rectangles, including overlapping virtual cards and roulette.
// Not a shader execution or a rendered-image test.
const weight=(a,b)=>{const scale=Math.max(a,b);if(scale<=0)return 0;return (a/scale)**2/((a/scale)**2+(b/scale)**2);};
for(const x of [1e-30,1e-6,1,1e6,1e30])for(const y of [1e-30,1e-6,1,1e6,1e30])assert(Math.abs(weight(x,y)+weight(y,x)-1)<1e-12);
const cards=[{power:2,z:2,w:1,h:1,dx:0},{power:3,z:4,w:1.5,h:0.75,dx:.2}];
let reference=0,nee=0,bsdf=0;
for(const c of cards){const area=4*c.w*c.h,pSelect=c.power/5,N=100;
 for(let i=0;i<N;i++)for(let j=0;j<N;j++){
  const x=c.dx+(2*(i+.5)/N-1)*c.w,y=(2*(j+.5)/N-1)*c.h,d2=x*x+y*y+c.z*c.z,cos=c.z/Math.sqrt(d2),jac=cos/d2;
  const pLight=pSelect/(area*jac),pBsdf=cos/Math.PI;
  const visibility=(x>.55&&y>.1)?0:1;const contribution=c.power*pBsdf*jac*area/(N*N)*visibility;
  reference+=contribution;nee+=contribution*weight(pLight,pBsdf);bsdf+=contribution*weight(pBsdf,pLight)*.8/.8;
 }}
assert(nee>0&&bsdf>0);assert(Math.abs(nee+bsdf-reference)<1e-10);assert(Math.abs(nee-reference)>1e-4);
console.log('[PASS] S130 FINAL card MIS source gate / numerical estimator partition / terminal and roulette policy (model, not DXR execution)');
// S131: the marked material extension is extracted before ordinary rendering.
assert.match(d,/rw_final_material::extract\(m,hasEmission,emission\)/);
assert.match(job,/finalMaterials\[i\]\.reserved=geo\.final_emission\[i\]/);
assert.match(rt,/if\(finalReference\)dst\.roughCoat\[2\]=m\.reserved/);
assert.match(rt,/if\(finalReference\)add\(&m\.reserved,sizeof\(float\)\)/);
assert.match(ray,/if\(rwRt6FinalReference\(\)\)direct\+=emissionColor\*surf\.roughCoat\.z;/);
const emissionPortable=runPortableCppQa({root,source:'engine/rw_kernel_gpu/runtime/dcomp/rw_final_material_portable.cpp',label:'S131 FINAL material extension'});
console.log(`[PASS] S131 emission transport and FINAL-only radiance source gate; portable=${emissionPortable}; Windows/RTX OPEN`);

// S147: actual offscreen path uses the pinned snapshot on EVERY sample,
// including live preview and last capture. No separate shader or renderer.
const raster=read('engine/rw_kernel_gpu/backends/d3d12_raster/raster_d3d12.cpp');
const adapter=read('engine/rw_kernel_gpu/adapters/raster_dcomp/rw08_viewport_host.cpp');
assert.match(job,/ScopedRoiEnvironment env\(capture\);\s*rc=finalSample\(info\);\s*\}else rc=finalSample\(info\)/);
assert.match(adapter,/return rw_gpu_raster_draw_compiled_scene_v1\(host->raster,draw,beauty,out,compiled,uv,uids,frames,1u,adaptive\)/);assert.doesNotMatch(adapter,/RW08_HOST_API int32_t rw08_host_final_textured/);
assert.match(raster,/rw_gpu_raster_draw_compiled_scene_v1[\s\S]*?return draw_beauty_sample\(id,r,b,out,finalReference!=0u,adaptive!=0u,nullptr,uv,uids,frames,nullptr,nullptr,compiled\)/);
assert.match(raster,/if\(textures\)\{if\(!beauty_mode\)throw[\s\S]*?prepare_base_color\(request,textures,fullCoatSnapshot,axes\)/);
assert.match(raster,/submit\(\);[\s\S]*?RW_MAT147_FINAL_MAPS_GPU_FENCED/);
assert.match(rt,/if\(finalReference && \(interactive\|\|rr1dActive\|\|diagnosticView!=0u\|\|scale!=100u/);
assert.match(ray,/rwRtMaterialEvaluate\(materialOwner[\s\S]*?n=rwRtMappedNormal\([\s\S]*?if\(rwRt6FinalReference\(\)\)\{\s*const uint2 pixel=DispatchRaysIndex\(\).xy;\s*RW_RT6_CanonicalInstance\[pixel\]=InstanceID\(\);\s*RW_RT6_SampleDiffuse\[pixel\]=float4\(saturate\(base\),1.0f\);\s*RW_RT6_SampleGuide\[pixel\]=float4\(n,1.0f\)/);
const mat147=runPortableCppQa({root,source:'engine/rw_kernel_gpu/runtime/dcomp/rw_final_texture_packet_portable.cpp',label:'S147 pinned FINAL texture packet'});
console.log(`[PASS] S147 immutable FINAL texture transport and same-hit guide contract; portable=${mat147}; Windows/RTX OPEN`);

// S164: FINAL only; existing vendor reconstruction gates stay closed.
assert.match(d,/rw_final_material::extract_coat\(m.clearcoat,rw_rt5::progressive\(d.mode\),hasFinalCoat,coat\)/);
assert.match(job,/finalMaterials\[i\]\.clearcoat=geo\.final_coat\[i\]/);
assert.match(rt,/if\(!allowCoat&&beauty\.materials\[i\]\.clearcoat>0\.0f\)\s*throw std::runtime_error\("RC83_RT3C2_CLEARCOAT_DEMODULATION_PENDING"\)/);
assert.match(rt,/rw_rt_material_maps::supported\(\*materialMaps,draw.instance_count,allowCoat\)/);
assert.match(rt,/rw_material_repeat_axes::gpu_rt_record\(axes\?rw_material_repeat_axes::gpu_record\(axes->maps\[i\]\):rw_material_repeat_axes::gpu_record\(materialMaps->maps\[i\]\),allowCoat\)/);
assert.match(ray,/if\(rwRt6FinalReference\(\)\|\|rwRt3bQaView\(\)==56u\|\|RW_RT3B_Control\.w==84\.25f\|\|rwRt6ConfidenceLane\(\)\|\|rwRt6RayReconstruction\(\)\)coatAmount=rwRtMaterialCoat\(materialOwner,materialFootprint,coatAmount\);/);
const coatMaps=read('engine/rw_kernel_gpu/backends/rt_beauty/rw_rt_material_maps.hlsli');
assert.match(coatMaps,/if\(!rwIndexedOwnerSpatial\(instance,spatial\)\)[\s\S]*?maps.slots\[3\].repeatMM>0/);assert.match(coatMaps,/rwRtIndexedEvaluate\(instance,21u,f,dv\)/);
assert.match(coatMaps,/const RW_MaterialMapV8 m=RW_RT_Maps\[instance\].slots\[3\];\s*if\(m.repeatMM<=0.0f\)return fallback;\s*return saturate\(rwRtMaterialSample\(m,f\)\[m.channel\]\*m.factor\+m.bias\)/);
assert.match(ray,/float3 attenuation=rwCoatBaseAttenuation\(nv,nl,base,metallic,roughness,f0,baseSpec\.dielectricF0,coat,coatParams\)/);
const layerCoat=read('engine/rw_kernel_gpu/backends/shared/rw_opaque_coat.hlsli');
assert.match(layerCoat,/interfaceTransmission=\(1.0f-coat\*rwCoatFresnel\(nv,p\)\)\*\(1.0f-coat\*rwCoatFresnel\(nl,p\)\)/);
assert.match(layerCoat,/return interfaceTransmission\*rwCoatTransmission\(nv,nl,coat,p\)\*rwCoatDarkening\(/);
assert.match(ray,/pdf=\(1.0f-pCoat\)\*\(pSpec\*pdfSpec\+\(1.0f-pSpec\)\*pdfDiff\)\+pCoat\*pdfCoat/);
assert.match(ray,/float coatProbability=rwRt2bCoatProbability\(coatAmount\)/);
assert.match(read('ui/renderer/native_managed_viewport_bridge.js'),/appearance,FINAL_SNAPSHOT_MAP_INPUTS/);
assert.match(raster,/RW_MAT164_FINAL_COAT_GPU_FENCED/);
assert.match(raster,/base_color_revision!=request.scene_revision\|\|base_color_final_reference!=finalReference/);
// S194: revision changes may reuse byte-identical images only within the same domain.
assert.match(raster,/base_color_image_key\.matches\(\*textures,finalReference\)/);
assert.match(read('engine/rw_kernel_gpu/backends/d3d12_raster/rw_material_image_residency.h'),/final_!=finalReference/);
assert.match(raster,/base_color_revision=request.scene_revision;base_color_final_reference=finalReference;base_color_ready=true/);
assert.match(rt,/texture_content_revision_!=draw.scene_revision\|\|texture_content_final_reference_!=allowCoat/);
assert.match(rt,/texture_content_revision_=draw.scene_revision;texture_content_final_reference_=allowCoat;texture_content_valid_=true/);
console.log('[PASS] S164 FINAL-only coat snapshot / actual hit map / live isolation source gate; DXC/RTX OPEN');
// S165: explicit RAW 107 only. Keep vendor and other raw diagnostic aliases closed.
assert.match(rt,/const bool rawCoat=!finalReference&&rt3c2b_enabled_&&rt3d_temporal_&&\s*rw_rt_material_maps::raw_coat_view\(interactive,diagnosticView,rr1dActive\)/);
assert.match(rt,/const bool allowCoat=finalReference\|\|rawCoat\|\|relaxCoat\|\|reblurCoat\|\|rrCoat\|\|spatialCoat/);
assert.match(rt,/if\(rawCoat&&control\[19\]!=56.f\)throw/);
assert.match(d,/rawMaterials\[i\]\.clearcoat=geo\.final_coat\[i\]/);
assert.match(d,/const bool full=!rw_rt5::progressive\(s->mode\)\|\|rawCoat\|\|nrdCoat\|\|rrCoat\|\|spatialCoat/);
assert.match(d,/const auto& view=full\?geo.compiled_full:geo.compiled_live/);
assert.match(d,/compiled_full=std::make_shared<const rw_owned_compiled_material::View>\(g->compiled_material.get\(\),true\)/);
assert.match(d,/compiled_live=std::make_shared<const rw_owned_compiled_material::View>\(g->compiled_material.get\(\),false\)/);
assert.match(raster,/const bool fullCoatSnapshot=finalReference\|\|rawCoatRoute\|\|nrdCoatRoute\|\|rrCoatRoute\|\|spatialCoatRoute/);
assert.match(raster,/RAW_COAT_UNEXPECTED_NRD_DISPATCH/);
assert.match(raster,/RW_MAT165_RAW_COAT_GPU_FENCED/);
assert.match(ray,/if\(\(rwRt3bQaView\(\)==56u \|\| RW_RT3B_Control\.w==84\.25f \|\| rwRt6ConfidenceLane\(\)\) && coatAmount>0.0f\)\s*rwRtLayeredMaterialFactors/);
assert.match(ray,/RW_RT3C2B_SpecFactor\[pixel\]=float4\(max\(specFactor,0.02f\),1.0f\)/);
assert.match(read('engine/rw_kernel_gpu/backends/rt_beauty/rw_rt_material_factors.hlsli'),/rwCoatGuideAttenuation\(nv,base,metal,roughness,/);
assert.match(layerCoat,/1.0f-coat\*rwCoatMeanFresnel\(p\)/);
assert.match(read('engine/rw_kernel_gpu/backends/shared/rw_opaque_coat.hlsli'),/p.f0\+\(1.0f-p.f0\)\/21.0f/);
runPortableCppQa({root,source:'engine/rw_kernel_gpu/backends/rt_beauty/tests/rw_mat165_layered_factors_portable.cpp',label:'S165 layered material factors numerical oracle'});
console.log('[PASS] S165 explicit Progressive RAW coat path, bounded candidate demodulation, other vendor gates retained; DXC/RTX OPEN');

// S166: one shared OIDN archive across source distributions, not a second download route.
const vendorCache=read('scripts/rw_pilot_vendor_cache.ps1');
assert.match(stage,/Resolve-RwPilotVendorPackage -ProjectRoot \$ProjectRoot -Vendor 'OIDN'/);
assert.match(stage,/-SeedArchive \$legacyZip -Offline:\$Offline/);
assert.doesNotMatch(stage,/Invoke-WebRequest/);
assert.match(vendorCache,/Get-FileHash -Algorithm SHA256 -LiteralPath \$SeedArchive/);
assert.match(vendorCache,/Copy-Item -LiteralPath \$SeedArchive -Destination \$partial/);
assert.match(vendorCache,/Get-FileHash -Algorithm SHA256 -LiteralPath \$partial/);
assert(vendorCache.indexOf('RW_PILOT_VENDOR_SHARED_CACHE_MIGRATED')<vendorCache.indexOf('RW_PILOT_PACKAGE_OFFLINE_CACHE_MISS'));
assert.match(vendorCache,/\[System.IO.File\]::Replace\(\$partial,\$sharedArchive,\$null\)/);
assert.match(read('scripts/test_oidn_shared_cache.ps1'),/clean unpack cache hit failed/);
// Same frame, same integrator: select only display branch in both compositor builds.
assert.match(rt,/if\(!interactive_active_ && diagnosticView==107u&&!optical_scene_\)\{\s*wchar_t coatCompare\[2\]/);
assert.match(rt,/GetEnvironmentVariableW\(L"RW_GPU_RT_COAT_COMPARE",coatCompare,2\)==1u/);
assert.match(rt,/coatCompare\[0\]==L'1'\)composeParams\[7\]\|=8u/);
for(const [file,fn] of [['rt3c2b_compose.hlsl','rwReconstructionLinear'],['rt3c2b_native_compose.hlsl','linearColor']]){
 const comp=read('engine/rw_kernel_gpu/backends/rt_beauty/'+file);
 assert(comp.includes('const float3 reconstructed='+fn+'(q);'));
 assert.match(comp,/const float3 physical=max\(PhysicalMeanHDR.Load\(int3\(q,0\)\).rgb,0.0f\)/);
 assert.match(comp,/if\(DebugView==107u && \(Reserved&8u\)!=0u\)\{OutColor\[p\]=rwMat166Atlas\(p\);return;\}/);
 assert.match(comp,/rwMat166Error\(physical,reconstructed\)/);
}
runPortableCppQa({root,source:'engine/rw_kernel_gpu/backends/rt_beauty/tests/rw_mat166_raw_compare_portable.cpp',label:'S166 same-frame RAW comparison numerical oracle'});
console.log('[PASS] S166 OIDN shared cache source gate + actual RAW107 compositor comparison; PowerShell/DXC/RTX OPEN');

// S167/S168: curated Progressive and Interactive RELAX; actual vendor AOV, not canonical shading.
assert.match(rt,/const bool relaxCoat=!finalReference&&rt3c2b_enabled_&&rt3d_temporal_&&\s*rw_rt_material_maps::relax_coat_view\(interactive,diagnosticView,rr1dActive\)/);
assert.match(rt,/if\(relaxCoat&&control\[19\]!=\(interactive\?86\.f:84\.25f\)\)throw/);
assert.match(d,/if\(rawCoat\|\|nrdCoat\|\|rrCoat\|\|spatialCoat\)\{/);
assert.match(raster,/nrdCoatRoute&&rt1b\.samples\(\)==1u&&rt1b\.nrd_dispatches\(\)>coatNrdBefore/);
assert.match(raster,/RW_MAT167_RELAX_COAT_GPU_FENCED/);
assert.match(ray,/RW_RT6_CanonicalShading\[pixel\]=float4\(n,roughness\)/);
assert.match(ray,/if\(\(RW_RT3B_Control\.w==84\.25f \|\| rwRt6ConfidenceLane\(\)\) && coatAmount>0\.0f\)\s*guideRoughness=rwRtLayeredGuideRoughness\(n,v,base,metallic,baseSpec,roughness,coatAmount,coatParams\)/);
assert.match(ray,/RW_RT6_SampleGuide\[pixel\]=float4\(nrdGuide,guideRoughness\)/);
assert.match(ray,/RW_RT6_SampleSpecular\[pixel\]=float4\(nrdSpecular,specHitT\)/);
const pack167=read('engine/rw_kernel_gpu/backends/rt_beauty/rt3c2b_vendor_pack.hlsl');
assert.match(pack167,/const float4 guide=SampleGuide.Load\(int3\(p,0\)\)/);
assert.match(pack167,/NRD_FrontEnd_PackNormalAndRoughness\(guide.xyz,roughness,0.0f\)/);
const factors167=read('engine/rw_kernel_gpu/backends/rt_beauty/rw_rt_material_factors.hlsli');
assert.match(factors167,/return sqrt\(lerp\(roughness\*roughness,\(coatParams\.anisotropy>0\.0f\?coatGuide\*coatGuide:rwCoatAlpha\(coatParams\)\),saturate\(weight\)\)\)/);
runPortableCppQa({root,source:'engine/rw_kernel_gpu/backends/rt_beauty/tests/rw_mat167_relax_coat_portable.cpp',label:'S167 Progressive RELAX guide numerical oracle'});
console.log('[PASS] S167/S168 curated RELAX Coat candidate; other vendor modes fail closed; DXC/RTX OPEN');

// S168: production Interactive RELAX x AA; no hidden QA mode or new ABI.
const modes168=await import('../ui/modules/rw-rt-quality/interactive_modes.js');
const relax168=['OFF','ADAPTIVE','TEMPORAL','PRIMARY','DLAA'].map(aa=>modes168.resolveInteractiveRequest('NVIDIA_RELAX',aa).qa);
assert.deepEqual(relax168,[154,0,153,164,169]);
assert.match(d,/nrd_coat_view\(s->rt_profile!=0u,beauty.v11.diagnostic_view\)/);
assert.match(raster,/rt1b.requested_render_profile\(\)==rw_rt_interactive::Profile::Interactive/);
assert.match(raster,/nrd_coat_view\(requestedInteractiveCoat,log_view_now\)/);
assert.match(rt,/const auto requestedProfile=requested_render_profile\(\)/);
assert.match(rt,/add\(&m.metallic,sizeof\(float\)\*4u\); \/\/ metallic, roughness, clearcoat, opacity/);
assert.match(rt,/add\(materialMaps->maps,size_t\(materialMaps->instance_count\)\*sizeof\(RwRasterMaterialInstanceV7\)\)/);
assert.match(rt,/nrd_temporal_\.plan\(staticContentHash,/);
assert.match(rt,/if\(interactive\)record_vendor_pack\(list.Get\(\),rw_rt_int2::vendor_pack_qa\(diagnosticView\)\)/);
assert.match(ray,/if\(rwRt3bQaView\(\)!=86u\)return false;\s*const float f=frac\(RW_RT3B_Control.w\);\s*return f==0.125f \|\| f==0.75f \|\| f==0.1875f \|\| f==0.875f \|\| f==0.9375f;/);
assert.match(ray,/specHitT=specularProposalTest\?dedicatedSpecHitT:pathHitT/);
assert.match(raster,/\(!requestedInteractiveCoat\|\|rt1b.nrd_history_reset\(\)!=0u\)/);
assert.match(raster,/RW_MAT168_INTERACTIVE_RELAX_COAT_GPU_FENCED/);
runPortableCppQa({root,source:'engine/rw_kernel_gpu/backends/rt_beauty/tests/rw_mat168_interactive_relax_portable.cpp',label:'S168 Interactive RELAX route / projection / history policy'});
console.log('[PASS] S168 Interactive RELAX current sample, explicit selector, immutable Coat and NRD content reset; Windows/RTX OPEN');

// S169: actual production REBLUR admission and same-guide normalization.
assert.deepEqual(['OFF','ADAPTIVE','TEMPORAL','PRIMARY','DLAA'].map(aa=>modes168.resolveInteractiveRequest('NVIDIA_REBLUR',aa).qa),[166,167,165,168,170]);
assert.match(rt,/const bool reblurCoat=!finalReference&&rt3c2b_enabled_&&rt3d_temporal_&&\s*rw_rt_material_maps::reblur_coat_view\(interactive,diagnosticView,rr1dActive\)/);
assert.match(rt,/if\(reblurCoat&&control\[19\]!=\(interactive\?86\.f:84\.25f\)\)throw/);
assert.match(rt,/if\(!interactive && diagnosticView==105u\)frame.relaxSpatialProbe=9u/);
assert.match(ray,/RW_RT3B_ViewZ\[pixel\]=physicalViewZ\*\(\(rt6Qa==84u \|\| rt6Qa==85u\)\?0.001f:1.0f\)/);
assert.match(pack167,/metricReblur=\(DiagnosticQa==105u \|\| \(DiagnosticQa>=165u && DiagnosticQa<=168u\)/);
assert.match(pack167,/const float dh=REBLUR_FrontEnd_GetNormHitDist\(max\(d.w,0.0f\)\*unit,\s*max\(geometry.w,0.0f\)\*unit,params,roughness\)/);
assert.match(pack167,/const float sh=REBLUR_FrontEnd_GetNormHitDist\(max\(s.w,0.0f\)\*unit,\s*max\(geometry.w,0.0f\)\*unit,params,roughness\)/);
const nrd169=read('engine/rw_kernel_gpu/backends/rt_beauty/rt3c2b_nrd_bridge.cpp');
assert(nrd169.indexOf('frame=&normalizedFrame;')<nrd169.indexOf('const bool metricReblur=reblur && rw_rt6_nrd_metric_space::metric_depth_and_range(frame->relaxSpatialProbe);'));
assert.match(nrd169,/reblurSettings.hitDistanceParameters.A=metricReblur\?\s*rw_rt_reconstruction::kReblurHitA\*0.001f/);
assert.match(raster,/RW_MAT169_REBLUR_COAT_GPU_FENCED/);
runPortableCppQa({root,source:'engine/rw_kernel_gpu/backends/rt_beauty/tests/rw_mat169_reblur_coat_portable.cpp',label:'S169 REBLUR route and metric contract'});
console.log('[PASS] S169 curated REBLUR Coat, metric pack and normalized bridge; RTX OPEN');

// S170: RR-only same-hit Coat resource, independent from NRD factors.
const rr170=read('engine/rw_kernel_gpu/backends/rt_beauty/rt_rr1b_guide_pack.hlsl');
const rrProducer170=read('engine/rw_kernel_gpu/backends/rt_beauty/rt_rr1b_guide_producer.h');
assert.match(d,/if\(rawCoat\|\|nrdCoat\|\|rrCoat\|\|spatialCoat\)/);
assert.match(rt,/rw_rt_material_maps::rr_coat_view\(interactive,diagnosticView,rr1dActive\)/);
assert.match(rt,/if\(rrCoat&&control\[19\]!=86.f\)throw/);
assert.match(rt,/ranges\[4\]\.NumDescriptors=3u;ranges\[4\]\.BaseShaderRegister=26u/);
assert.match(rt,/rr_primary_coat_\.Reset\(\)/);
assert.match(rt,/rr_primary_coat_=create[\s\S]*?DXGI_FORMAT_R32G32B32A32_FLOAT[\s\S]*?CreateUnorderedAccessView\(rr_primary_coat_\.Get\(\)/);
assert.match(rt,/materialBarrier\.UAV\.pResource=rr_primary_coat_\.Get\(\);list->ResourceBarrier/);
assert.match(rt,/rr_primary_material_\.Get\(\),rr_primary_coat_\.Get\(\)/);
assert.match(rt,/rr_primary_material_key_=mix\(rr_primary_material_key_,m\.roughCoat,2u\*sizeof\(float\)\)/);
assert.match(ray,/RW_RR_PrimaryCoat : register\(u27\)/);
assert.match(ray,/if\(rwRt6RayReconstruction\(\)\)RW_RR_PrimaryCoat\[p\]=float4\(0.0f,0.18f,0.04f,0.0f\)/);
assert.match(ray,/RW_RR_PrimaryCoat\[pixel\]=float4\(coatAmount,rwCoatRoughness\(coatParams\),coatParams.f0,0.0f\)/);
assert.match(rr170,/SourcePrimaryCoat : register\(t8\)/);
assert.match(rr170,/coatState=SourcePrimaryCoat\[pixel\]/);
assert.match(rr170,/coat\*rr1bIntegratedSpecular\(coatParams.f0.xxx,rwCoatRoughness\(coatParams\),nv\)/);
assert.match(rr170,/OutNormalRoughness\[pixel\]=float4\(n,guideRoughness\)/);
assert.doesNotMatch(rr170,/RW_RT3C2B_(Diff|Spec)Factor/);
assert.match(rrProducer170,/DXGI_FORMAT_R32G32B32A32_FLOAT\};/);
assert.equal([...ray.matchAll(/rwOpaqueCoatDirection\(n,v,coatParams,/g)].length,4);
assert.match(read('engine/rw_kernel_gpu/backends/shared/rw_opaque_lobes.hlsli'),/float3 rwOpaqueCoatDirection\(/);
assert.match(ray,/rwRt6SpecularProposalPdf\(n,v,lightDir,roughness,coatAmount,coatParams,baseSpec\)/);
assert.match(raster,/RW_MAT170_RR_COAT_GPU_FENCED/);
runPortableCppQa({root,source:'engine/rw_kernel_gpu/backends/rt_beauty/tests/rw_mat170_rr_coat_portable.cpp',label:'S170 RR Coat route, bounded guide blend and descriptor layout'});
console.log('[PASS] S170 RR Coat source and portable gates; Windows/DXC/RTX OPEN');

// S171: admit only штатный Progressive RW Spatial QA106; keep both real
// compositor variants, layered factors and paired raygen unchanged.
assert.match(rt,/const bool spatialCoat=!finalReference&&rt3c2b_enabled_&&rt3d_temporal_&&\s*rw_rt_material_maps::spatial_coat_view\(interactive,diagnosticView,rr1dActive\)/);
assert.match(rt,/if\(spatialCoat&&control\[19\]!=84\.25f\)throw/);
assert.match(rt,/\(diagnosticView==105u \|\| diagnosticView==106u \|\| diagnosticView==157u \|\| diagnosticView==158u \|\| diagnosticView==159u \|\| diagnosticView==160u\)\?84\.25f/);
assert.match(d,/const bool spatialCoat=rw_rt5::progressive\(s->mode\)&&rw_rt_material_maps::spatial_coat_view\(s->rt_profile!=0u,beauty.v11.diagnostic_view\)/);
assert.match(d,/if\(rawCoat\|\|nrdCoat\|\|rrCoat\|\|spatialCoat\)\{[\s\S]*?rawMaterials\[i\]\.clearcoat=geo\.final_coat\[i\]/);
assert.match(raster,/const bool spatialCoatRoute=use_rt1b&&!finalReference&&rw_rt_material_maps::spatial_coat_view\(requestedInteractiveCoat,log_view_now\)/);
assert.match(raster,/if\(rt1b.nrd_dispatches\(\)!=spatialCoatNrdBefore\)throw std::runtime_error\("SPATIAL_COAT_UNEXPECTED_NRD_DISPATCH"\)/);
assert.match(raster,/RW_MAT171_SPATIAL_COAT_GPU_FENCED/);
assert.match(rt,/if\(!finalReference && !rr1dActive && rw_rt_reconstruction::external\(rtBackend\)\)/);
const spatial171=read('engine/rw_kernel_gpu/backends/rt_beauty/rt3c2b_compose.hlsl');
const native171=read('engine/rw_kernel_gpu/backends/rt_beauty/rt3c2b_native_compose.hlsl');
for(const compose of [spatial171,native171])assert.match(compose,/const bool filter=\(?(?:DebugView==106u)\)?;/);
assert.match(spatial171,/if\(length\(mat-centerMat\)>0\.12f\*max\(length\(centerMat\),0\.1f\)\)continue/);
assert.match(native171,/if\(length\(f-fq\)>0\.12f\*max\(length\(f\),0\.1f\)\)continue/);
runPortableCppQa({root,source:'engine/rw_kernel_gpu/backends/rt_beauty/tests/rw_mat171_spatial_coat_portable.cpp',label:'S171 Spatial Coat admission / immutable V6 / independent reconstruction'});
console.log('[PASS] S171 Spatial Coat source and portable gates; Windows/DXC/RTX OPEN');

// S172/S175: authored-strength transport into curated RAW107/RR; existing
// FINAL equation and NRD/Spatial isolation remain protected.
const raw172=read('engine/rw_kernel_gpu/runtime/dcomp/rw_final_material_policy.h');
assert.match(raw172,/return canonical&&marked&&!interactive&&!rr&&view==107u;/);
assert.match(d,/if\(rawCoat\|\|rrCoat\|\|nrdCoat\|\|spatialCoat\)\{\s*if\(geo\.final_emission\.size\(\)!=rawMaterials\.size\(\)\)[\s\S]*?rawMaterials\[i\]\.reserved=geo\.final_emission\[i\];\s*beauty\.reserved_v12\|=rw_final_material::emission_v1;/);
assert.match(raster,/rw_final_material::raw_emission_view\(\s*beauty_mode&&rt3d_experimental&&rt3d_selected,/);
assert.match(raster,/!rw_final_material::valid\(m\.reserved,finalReference\|\|rawEmission\|\|rrEmission\|\|reconstructedEmission\|\|rasterEmission\)/);
assert.match(rt,/rw_final_material::raw_emission_view\(rawCoat,[\s\S]*?interactive,diagnosticView,rr1dActive\)/);
assert.match(rt,/!rw_final_material::valid\(beauty\.materials\[i\]\.reserved,finalReference\|\|rawEmission\|\|rrEmission\|\|reconstructedEmission\)/);
assert.match(rt,/else if\(rawEmission\|\|rrEmission\|\|reconstructedEmission\)dst\.roughCoat\[2\]=m\.reserved;/);
assert.match(rt,/else if\(rawEmission\|\|rrEmission\|\|reconstructedEmission\)add\(&m\.reserved,sizeof\(float\)\);/);
assert.match(ray,/else if\(rwRt6PrimaryEmissionLane\(\)\)\{\s*const float3 emitted=emissionColor\*surf\.roughCoat\.z;\s*direct\+=emitted;\s*if\(depth==0u && !aaOnly\)rwRt6StorePrimaryEmission\(DispatchRaysIndex\(\).xy,emitted\);\s*\}/);
assert.doesNotMatch(ray,/diffuse\+=emitted/);
assert.match(ray,/float3 demodDiffuse=categoricalMap\?max\(0\.0f,diffuse\):\s*max\(0\.0f,diffuse\)\/max\(diffFactor,0\.02f\)/);
assert.match(raster,/RW_MAT172_RAW_EMISSION_GPU_FENCED/);
assert.match(raster,/if\(rawCoatRoute&&rt1b\.nrd_dispatches\(\)!=rawCoatNrdBefore\)throw/);
runPortableCppQa({root,source:'engine/rw_kernel_gpu/backends/rt_beauty/tests/rw_mat172_raw_emission_portable.cpp',label:'S172 RAW107 emission / selector / split oracle'});
console.log('[PASS] S172 RAW107 admission remains; S176 separate primary transport; emission maps OPEN; Windows/DXC/RTX OPEN');

// S173: independently authored linear RGB is transported by V13, never by base color.
assert.match(ray,/float3 emissionColor=surf\.roughCoat\.w>0\.5f\?asfloat\(surf\.padding\):emissionBase;/);
assert.match(ray,/const bool cylinderTagged=surf\.roughCoat\.w==0\.0f/);
assert.match(rt,/rw_final_material::pack_color\(dst,ec\);\s*add\(&ec,sizeof\(ec\)\);/);
assert.match(rt,/emissionColors&&\(!\(finalReference\|\|rawEmission\|\|rrEmission\|\|reconstructedEmission\)/);
assert.match(d,/g->emission_colors.assign\(colorExt->emission_colors,colorExt->emission_colors\+colorExt->emission_color_count\)/);
assert.equal((d.match(/extended\.emission_colors=geo\.emission_colors\.data\(\)/g)||[]).length,3);
assert.match(read('src-tauri/src/rw_gpu_scene_pod.rs'),/emission_colors:if emission_colors.is_empty\(\)\{ptr::null\(\)\}else\{emission_colors.as_ptr\(\)\}/);
runPortableCppQa({root,source:'engine/rw_kernel_gpu/backends/rt_beauty/tests/rw_mat173_emission_color_portable.cpp',label:'S173 V13 emission color / prefix / canonical sidecar / snapshot'});

// S175: RR physical HDR only, not a diffuse-albedo modification or a NRD lane.
assert.match(raw172,/return canonical&&marked&&interactive&&rr&&view>=175u&&view<=185u;/);
assert.match(raster,/rw_final_material::rr_emission_view\(\s*beauty_mode&&rt3d_experimental&&rt3d_selected,[\s\S]*?emissionView,rw_rt_modes::rr\(emissionView\)\)/);
assert.match(rt,/rw_final_material::rr_emission_view\(rrCoat,[\s\S]*?interactive,diagnosticView,rr1dActive\)/);
assert.match(ray,/else if\(rwRt6RayReconstruction\(\) && surf\.roughCoat\.z>0\.0f\)\s*direct\+=emissionColor\*surf\.roughCoat\.z;/);
assert.match(ray,/LinearHDRAccum\[pixel\]=float4\(radiance,1\.0f\)/);
assert.match(rt,/f\.noisy_hdr=hdr_\.Get\(\)/);
assert.match(rt,/rr_primary_material_key_=rw_final_material::rr_emission_key\(rr_primary_material_key_,m,mix\)/);
assert.match(raster,/const bool material_reset=rr_frame_material_key!=rr_fenced_material_key/);
assert.match(raster,/RW_MAT175_RR_EMISSION_GPU_FENCED/);
runPortableCppQa({root,source:'engine/rw_kernel_gpu/backends/rt_beauty/tests/rw_mat175_rr_emission_portable.cpp',label:'S175 RR emission admission / history key / HDR oracle'});
console.log('[PASS] S175 RR Emission physical HDR and material history; Windows/DXC/RTX OPEN');

// S176: independent primary emission; compositor and all copied HDR tables use t24.
assert.match(rt,/rw_final_material::reconstructed_emission_view\(relaxCoat\|\|reblurCoat\|\|spatialCoat,/);
assert.match(raster,/rw_final_material::reconstructed_emission_view\(\s*beauty_mode&&rt3d_experimental&&rt3d_selected,/);
assert.match(ray,/RW_RT6_PrimaryEmissionMean : register\(u28\)/);
assert.match(ray,/rwRt6StorePrimaryEmission\(p,0\.0f\)/);
assert.match(ray,/if\(rwRt3bQaView\(\)==86u \|\| index==0u\)RW_RT6_PrimaryEmissionMean\[p\]=float4\(le,1\.0f\)/);
assert.match(ray,/prior\+\(le-prior\)\/float\(index\+1u\)/);
assert.match(rt,/primary_emission_mean_=create[\s\S]*?image_desc\(w_,h_,DXGI_FORMAT_R32G32B32A32_FLOAT\)[\s\S]*?primary_emission_uav[\s\S]*?CreateUnorderedAccessView\(primary_emission_mean_\.Get\(\)/);
assert.match(rt,/barrier\.UAV\.pResource=primary_emission_mean_\.Get\(\);list->ResourceBarrier/);
assert.match(rt,/ranges\[1\]\.NumDescriptors=25;ranges\[1\]\.BaseShaderRegister=0/);
assert.equal((rt.match(/CopyDescriptorsSimple\(25u,/g)||[]).length,3);
assert.equal((rt.match(/rt6_samples_\[1\]\.Get\(\),primary_emission_mean_\.Get\(\)/g)||[]).length,1);
assert.equal((rt.match(/rt6_studio_signal_mean_\[1\]\.Get\(\),primary_emission_mean_\.Get\(\)/g)||[]).length,3);
assert.match(rt,/composeParams\[7\]\|=16u/);
assert.match(rt,/if\(rt3c2b_enabled_&&!finalReference&&!rr1dActive\)ensure_primary_emission_mean\(\)/);
assert.match(rt,/primary_emission_mean_\.Reset\(\);[\s\S]*?CreateUnorderedAccessView\(nullptr,nullptr,&leUav,leHandle\)/);
assert.match(rt,/write_compose_srv\(25u,primary_emission_mean_\.Get\(\),leSrv\)/);
assert.match(rt,/void write_compose_srv\(UINT slot,[\s\S]*?source.ptr\+=SIZE_T\(slot\)\*step;[\s\S]*?dest.ptr\+=SIZE_T\(slot\)\*step;[\s\S]*?CreateShaderResourceView\(resource,&view,source\);[\s\S]*?CopyDescriptorsSimple\(1u,dest,source,/);
for(const file of ['rt3c2b_compose.hlsl','rt3c2b_native_compose.hlsl']){
 const h=read('engine/rw_kernel_gpu/backends/rt_beauty/'+file);
 assert.match(h,/PrimaryEmissionMean : register\(t24\)/);
 assert.match(h,/Reserved&16u/);
 assert.match(h,/PrimaryEmissionMean.Load\(int3\(p,0\)\).rgb/);
 assert.match(h,/return max\(PhysicalMeanHDR.Load\(int3\(p,0\)\).rgb,0.0f\);/);
 assert.match(h,/return max\(d\+s,0.0f\)\+(rwPrimaryEmission\(p\)|le);/);
}
assert.match(read('engine/rw_kernel_gpu/backends/rt_beauty/rt3c2b_compose.hlsl'),/return rwRelaxLinear\(p\)\+rwPrimaryEmission\(p\);/);
runPortableCppQa({root,source:'engine/rw_kernel_gpu/backends/rt_beauty/tests/rw_mat176_primary_emission_portable.cpp',label:'S176 primary Le separation / history / coverage / descriptor oracle'});
console.log('[PASS] S176 independent primary emission in RAW/Spatial/RELAX/REBLUR; GPU acceptance OPEN');

assert.match(job,/View finalCompiled\(geo.compiled_material.get\(\)\)/);
assert.match(job,/rw08_host_final_resident_scene_v1/);
assert.match(job,/const uint64_t final_token=finalCompiled.get\(\)\?material_projection_token\(\):0/);
assert.doesNotMatch(job,/finalMaps|rw08_host_final_textured_v[78]/);

assert.match(ray,/const float3 emissionBase=base;[\s\S]*?base=rwRtMaterialWeightedBase\(/);
