import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {RT_QUALITY_SCALES,RT_QUALITY_SCALE_VALUES,resolveScale} from '../ui/modules/rw-rt-quality/policy.js';
const source=file=>readFileSync(new URL('../'+file,import.meta.url),'utf8');

test('RT6-2B2: preset scale policy and button-only quality controls',()=>{
 assert.deepEqual(RT_QUALITY_SCALE_VALUES,[50,75,100]);
 assert.deepEqual(Object.values(RT_QUALITY_SCALES),[50,75,100,100,100]);
 assert.equal(resolveScale('FAST',0),50);
 assert.equal(resolveScale('FAST',75),75);
 assert.equal(resolveScale('HIGH',0),100);
 const panel=source('ui/modules/rw-rt-quality/panel.js');
 assert.match(panel,/depthSlider\.max='5'/);
 assert.match(panel,/depthAuto\.addEventListener/);
 assert.match(panel,/\[\[0,'AUTO'\],\[50,'50%'\],\[75,'75%'\],\[100,'100%'\]\]/);
 assert.doesNotMatch(panel,/<select|createElement\(['"]select['"]\)/i);
});

test('RT6-2B2: exact V9 wire and old V8 prefix with session-owned DComp copy',()=>{
 const header=source('engine/rw_kernel_gpu/backends/d3d12_raster/rw_raster_backend_abi.h');
 const rust=source('src-tauri/src/rw_gpu_scene_pod.rs');
 const adapter=source('src-tauri/src/rw_gpu_editor_adapter.rs');
 const dcomp=source('engine/rw_kernel_gpu/runtime/dcomp/rw_gpu_dcomp_session.cpp');
 assert.match(header,/#define RW_RASTER_BEAUTY_RT6_V9 0x00080618u/);
 assert.match(header,/sizeof\(RwRasterBeautyRequestRt6V9\)==264/);
 assert.match(header,/RwRasterBeautyRequestRt6V8 v8;/);
 assert.match(header,/uint32_t render_scale_percent;/);
 assert.match(header,/rw_raster_beauty_rt6_v9\(/);
 assert.match(rust,/size_of::<Beauty>\(\)==304/);
 assert.match(rust,/abi:if !emission_colors\.is_empty\(\)\{0x0008061C\}else if matches!\(mode,10\|11\)\{0x0008061B\}/);
 assert.match(rust,/render_scale_percent:input\.rt_quality_scale_percent/);
 assert.match(adapter,/matches!\(self\.rt_quality_scale_percent,50\|75\|100\)/);
 assert.match(dcomp,/RwRasterBeautyRequestRt6V13 extended\{\};extended\.v12=geo\.beauty;auto& beauty=extended\.v12/);
 assert.match(dcomp,/g->beauty\.v11\.v10\.v9\.render_scale_percent=q9->render_scale_percent/);
});

test('RT6-2B2: internal DXR and NRD dimensions with native DComp composite',()=>{
 const rt=source('engine/rw_kernel_gpu/backends/rt_beauty/rt1b_shared_device.h');
 const hlsl=source('engine/rw_kernel_gpu/backends/rt_beauty/rt3c2b_compose.hlsl');
 assert.match(rt,/rw_rt6_quality::internal_extent\(draw\.width,scale\)/);
 assert.match(rt,/ensure_image\(internalW,internalH,draw\.width,draw\.height,\s*nrd_normal_guide_dxgi\(diagnosticView\)\)/);
 assert.match(rt,/rays\.Width=w_;rays\.Height=h_/);
 assert.match(rt,/frame\.width=w_;frame\.height=h_/);
 assert.match(rt,/image_desc\(presentW,presentH,DXGI_FORMAT_R8G8B8A8_UNORM\)/);
 assert.match(rt,/list->Dispatch\(\(present_w_\+7u\)\/8u,\(present_h_\+7u\)\/8u,1u\)/);
 assert.match(rt,/list->CopyResource\(rasterColor,finalColor\)/);
 assert.match(hlsl,/uint SourceWidth; uint SourceHeight/);
 assert.match(hlsl,/SourceWidth==Width&&SourceHeight==Height/);
 assert.match(hlsl,/OutColor\[p\]=lerp\(a,b,t\.y\)/);
});

test('RT6-2B2: Direct Edit keeps selected Progressive while rendering transient Raster',()=>{
 const br=source('ui/renderer/native_managed_viewport_bridge.js');
 assert.match(br,/const temporaryRaster=\(\)=>mode==='beauty-progressive'&&transientGeometry!==null/);
 assert.doesNotMatch(br,/transientGeometry!==null\|\|transientTransforms\.length>0/);
 assert.match(br,/const renderMode=\(\)=>progressiveRasterFallback\|\|temporaryRaster\(\)\?'beauty':mode/);
 assert.match(br,/const actualMode=renderMode\(\)/);
 assert.match(br,/mode:actualMode/);
 assert.match(br,/resetAfterDirectPreview\(was\)/);
 assert.match(br,/progressiveFrameState='PENDING'/);
 assert.match(br,/directPreviewRaster:temporaryRaster\(\)/);
});
