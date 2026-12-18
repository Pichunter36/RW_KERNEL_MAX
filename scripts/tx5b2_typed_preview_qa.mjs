import {readFileSync} from 'node:fs';
import {resolve,dirname} from 'node:path';
import {fileURLToPath} from 'node:url';
import {runPortableCppQa} from './portable_cpp_qa.mjs';
import assert from 'node:assert/strict';
const root=resolve(dirname(fileURLToPath(import.meta.url)),'..'),read=p=>readFileSync(resolve(root,p),'utf8');
runPortableCppQa({root,source:resolve(root,'tests/native/rw_typed_preview_portable.cpp'),label:'TX.5B.2a typed preview admission'});
const base='engine/rw_kernel_gpu/',r=read(base+'src/compiled_texture_preview.rs'),n=read(base+'contracts/texture/rw_typed_preview_v1.h');
assert(r.includes('size_of::<TypedPreviewRequest>()==24')&&n.includes('sizeof(Request)==24'));
assert(r.includes('Semantic::BaseColor')&&r.includes('AlphaPolicy::None')&&r.includes('NativeArtifactStage::new'));
const cpp=read(base+'backends/d3d12_raster/raster_d3d12.cpp'),host=read(base+'adapters/raster_dcomp/rw08_viewport_host.cpp');
const method=cpp.slice(cpp.indexOf('void prepare_typed_preview('),cpp.indexOf('void draw(const RwRasterDrawRequestV1& request'));
for(const needle of ['record_artifact_upload(device.Get(),list.Get()','submit();','base_color_ready=false','gpu_disabled()','CopyDescriptorsSimple(2','CreateShaderResourceView(material_record_buffer.Get()','!recording_transaction.in_flight()'])assert(method.includes(needle));
assert(method.indexOf('submit();')<method.indexOf('base_color_images.push_back'));
assert(cpp.includes('if(typed){prepare_typed_preview(*typed);}')&&cpp.includes('if(textures||typed||compiled){')&&cpp.includes('(textures||typed||compiled)?base_color_heap.Get()'));
assert(host.includes('compiled?rw_gpu_raster_draw_compiled_material_v1(preview_raster')&&host.includes('return material_preview_impl(dir,req,rotation,rgba,capacity,out,compiled)'));assert(!host.includes('rw08_host_material_preview_typed_v1'));
assert(!method.includes('CreateCommandQueue')&&!method.includes('D3D12CreateDevice'));
console.log('[PASS] TX.5B.2a existing preview draw/descriptor path, explicit ingress; hardware gate remains separate');

const close=cpp.slice(cpp.indexOf('RW_RASTER_API int32_t rw_gpu_raster_try_close_typed_preview_v1'));
assert(close.includes('recording_transaction.in_flight()')&&close.includes('GetCompletedValue()')&&close.includes('observed<session->next_fence-1u'));
assert(close.indexOf('return -2;')<close.indexOf('return rw_gpu_raster_close_v1(id)'));
assert(host.includes('preview_typed_seen?rw_gpu_raster_try_close_typed_preview_v1')&&host.includes('if(rc!=0&&rc!=-3){preview_close_deferred=true;return false;}')&&host.includes('if(preview_close_deferred)return -2;'));
console.log('[PASS] TX.5B.2a typed preview close defers unresolved GPU submission (source guard only)');

// RC253-HF1: isolate the existing material preview session from viewport RT opt-ins.
const preview=host.slice(host.indexOf('static int32_t material_preview_impl('),host.indexOf('RW08_HOST_API int32_t rw08_host_material_preview_close_v1('));
assert(preview.includes('rw_gpu_raster_open_material_preview_v1(shader_directory,&init)'));
assert(!preview.includes('rw_gpu_raster_open_v1(shader_directory,&init)'));
assert(cpp.includes('return open_raster_session(shader_directory,out,true);'));
assert(cpp.includes('return open_raster_session(shader_directory,out,false);'));
assert(cpp.includes('session->init(fs::path(shader_directory),inherit_rt_opt_ins)'));
for(const name of ['RT1B','RT2','RT2B','RT3B','RT3C2','RT3C2B','RT3D']){
 assert(cpp.includes(`inherit_rt_opt_ins?GetEnvironmentVariableW(L"RW_GPU_${name}_EXPERIMENTAL"`),name);
}
assert(!preview.includes('SetEnvironmentVariable'));
console.log('[PASS] RC253-HF1 preview scope isolated (source guard; Windows OPEN)');
