import {test} from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {nativePreviewRequest} from '../ui/native_material_preview_service.js';
import {createMaterialPreviewRenderer,supportedPreviewShape} from '../ui/material_preview_renderer.js';
import {DEFAULT_LIGHTING} from '../ui/preview_lighting.js';
const read=p=>readFileSync(new URL('../'+p,import.meta.url),'utf8');
const material={color:'#ffffff',metallic:0,roughness:.5,clearcoat:0};
const input={material,lighting:DEFAULT_LIGHTING};
const tick=()=>new Promise(r=>setImmediate(r));
const frame=i=>({contract:'rw.material-preview/0.1',width:i.width,height:i.height,rgbaBase64:Buffer.alloc(i.width*i.height*4).toString('base64')});
test('RC305 preview mapping is additive and rejects invalid geometry/modes',()=>{
 for(const shape of ['plane','slab','sphere','box','cylinder','relay'])for(const previewMapping of ['single','repeat']){
  assert(supportedPreviewShape(shape));const r=nativePreviewRequest({...input,shape,previewMapping});assert.equal(r.shape,shape);assert.equal(r.previewMapping,previewMapping);assert(!('residentToken' in r));
 }
 assert(!('previewMapping' in nativePreviewRequest(input)));for(const shape of ['plane','slab'])assert.equal(nativePreviewRequest({...input,shape}).shape,shape);assert.throws(()=>nativePreviewRequest({...input,previewMapping:'invalid'}),/INPUT_INVALID/);
});
test('RC305 actual renderer coalesces orbit and rejects prior mapping frame',async()=>{
 const calls=[],paint=[],listeners={};let mapping='single';const previous=globalThis.ImageData;globalThis.ImageData=class{};
 const canvas={clientWidth:768,clientHeight:512,width:0,height:0,getContext:()=>({putImageData(){paint.push(1)}}),addEventListener:(name,fn)=>listeners[name]=fn,setPointerCapture(){}};
 const r=createMaterialPreviewRenderer(canvas,{getLighting:()=>DEFAULT_LIGHTING,getMapping:()=>mapping,invoke:(_,{input})=>new Promise(resolve=>calls.push({input,resolve}))});
 const event={button:0,pointerId:1,clientX:0,clientY:0,stopPropagation(){}};
 try{r.setShape('slab');r.setMaterial(material);assert.equal(calls.length,1);
 mapping='repeat';r.mappingChanged();calls[0].resolve(frame(calls[0].input));await tick();assert.equal(paint.length,0);assert.equal(calls[1].input.previewMapping,'repeat');
 listeners.pointerdown(event);for(let i=1;i<=20;i++)listeners.pointermove({...event,clientX:i});assert.equal(calls.length,2);
 calls[1].resolve(frame(calls[1].input));await tick();assert.equal(paint.length,1);assert.equal(calls.length,3);assert.equal(calls[2].input.width,384);assert.equal(calls[2].input.previewMapping,'repeat');assert.ok(calls[2].input.angle>calls[1].input.angle);
 listeners.pointerup(event);calls[2].resolve(frame(calls[2].input));await tick();assert.equal(calls[3].input.width,768);calls[3].resolve(frame(calls[3].input));await tick();assert.equal(paint.length,3);
 }finally{r.dispose();globalThis.ImageData=previous;}
});
test('RC305 procedural immutable prepared cache and scoped native residency',()=>{
 const rs=read('src-tauri/src/rw08_material_preview.rs'),p=rs.split('pub async fn rw08_material_preview_procedural_frame')[1].split('/// Common texture-viewer')[0];
 assert.match(p,/prepare_resident_source[\s\S]*?transient_recipe_bundle[\s\S]*?prepare_texture_bundle/);assert.match(rs,/if !hit\{[\s\S]*?let material=prepare\(\)\?;[\s\S]*?PreparedDraft/);assert.match(rs,/d.request==cache_request/);assert.match(rs,/a.ptr_eq\(b\)/);assert.match(rs,/new_resident_preview/);assert.match(p,/render_resident_source/);assert.match(p,/material_preview_final_check/);assert.match(rs,/\*PROCEDURAL_DRAFT.lock\(\).*?=None;native::close/);
 const cpp=read('engine/rw_kernel_gpu/backends/d3d12_raster/raster_d3d12.cpp');assert.match(cpp,/same_token=token&&compiled_resident_token==token/);assert.match(cpp,/!verified&&!rw_artifact_stage::d3d12::verify_payload_sha256/);assert.match(cpp,/if\(verified\)continue/);assert.match(cpp,/if\(!resident_token\)\{compiled_resident_token=0;compiled_rt_binding_generation=0;/);assert.match(cpp,/session->compiled_resident_token=0/);assert.match(cpp,/const bool write_table=!verified\|\|heap_changed\|\|records_changed/);assert.match(cpp,/if\(copy_common\|\|write_table\)for/);assert.match(cpp,/if\(!write_table\)continue/);assert.match(cpp,/preview_readback_capacity<total/);assert.match(cpp,/RW_MP_READBACK_FENCE_UNCERTAIN/);
 const host=read('engine/rw_kernel_gpu/adapters/raster_dcomp/rw08_viewport_host.cpp');assert.match(host,/mapped.emplace\(\*compiled,mapping,count\);draw_packet=mapped->get\(\)/);assert.match(host,/rw_gpu_raster_draw_resident_preview_v1/);assert.match(host,/rw08_preview_mapping::tile\(\*compiled\)/);const projection=read('engine/rw_kernel_gpu/adapters/raster_dcomp/rw08_preview_material_mapping.h');assert.match(projection,/cm::project_indexed_owner/);assert.match(projection,/request_\.indexed=bank_\.data\(\)/);assert.match(host,/preview_sample->corner_uv.data\(\)/);
 const ui=read('ui/material_editor/components/texture_pbr_preview.js');assert.match(ui,/initialShape:'slab'/);assert.match(ui,/mapping='single'/);assert.match(ui,/createUniversal3DViewer/);assert.match(ui,/renderer.mappingChanged\(\)/);
});
