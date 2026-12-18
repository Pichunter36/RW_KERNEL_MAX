import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {fileURLToPath} from 'node:url';
import {resolve,dirname} from 'node:path';
import {RT_QUALITY_DEPTHS,defaultDepth,resolveDepth} from '../ui/modules/rw-rt-quality/policy.js';
const root=resolve(dirname(fileURLToPath(import.meta.url)),'..');
const src=p=>readFileSync(resolve(root,p),'utf8');
test('RT6-2B1: five presets map to bounded real indirect depth',()=>{
 assert.deepEqual(Object.values(RT_QUALITY_DEPTHS),[1,1,2,3,3]);
 assert.equal(defaultDepth('BALANCED'),2);
 assert.equal(resolveDepth('FAST',3),3);
 assert.equal(resolveDepth('FAST',0),1);
 assert.equal(resolveDepth('ULTRA',17),3);
});
test('RT6-2B1: V8 remains compatible with V7 and is deep-copied by DComp',()=>{
 const h=src('engine/rw_kernel_gpu/backends/d3d12_raster/rw_raster_backend_abi.h');
 const rs=src('src-tauri/src/rw_gpu_scene_pod.rs');
 const dc=src('engine/rw_kernel_gpu/runtime/dcomp/rw_gpu_dcomp_session.cpp');
 assert.match(h,/sizeof\(RwRasterBeautyRequestRt6V8\)==256/);
 assert.match(h,/offsetof\(RwRasterBeautyRequestRt6V8,max_indirect_depth\)==248/);
 assert.match(h,/rw_raster_beauty_rt6_v7[\s\S]*RW_RASTER_BEAUTY_RT6_V8/);
 assert.match(rs,/max_indirect_depth:input\.rt_quality_depth/);
 assert.match(dc,/RwRasterBeautyRequestRt6V13 extended\{\};extended\.v12=geo\.beauty;auto& beauty=extended\.v12/);
 assert.match(dc,/g->beauty\.v11\.v10\.v9\.v8\.max_indirect_depth=q8->max_indirect_depth/);
});
test('RT6-2B1: actual HLSL depth and GPU metadata, unchanged NRD resolution',()=>{
 const rt=src('engine/rw_kernel_gpu/backends/rt_beauty/rt1b_shared_device.h');
 const hlsl=src('engine/rw_kernel_gpu/backends/rt_beauty/rt3c2_pathtrace.hlsl');
 assert.match(rt,/lightList\.metadata\[1\]=maxIndirectDepth/);
 assert.match(rt,/add\(&maxIndirectDepth,sizeof\(maxIndirectDepth\)\)/);
 assert.match(hlsl,/uint rwRt6MaxDepth\(\)/);
 assert.match(hlsl,/RW_RT6_LightReserved\.x/);
 assert.match(hlsl,/if\(depth<rwRt6MaxDepth\(\)\)/);
 assert.doesNotMatch(hlsl,/RW_RT2_MAX_DEPTH/);
 assert.match(rt,/ensure_image\(internalW,internalH,draw\.width,draw\.height,\s*nrd_normal_guide_dxgi\(diagnosticView\)\)/);
});
test('RT6-2B1: quality in existing lower slot; remove meaningless LEGACY heading',()=>{
 const ui=src('ui/modules/rw-lighting/panel.js');
 const quality=src('ui/modules/rw-rt-quality/panel.js');
 assert.doesNotMatch(ui,/section\('LEGACY VIEW SETTINGS'\)/);
 assert.match(ui,/const legacy=section\(\)/);
 assert.match(quality,/ADVANCED · SPP \/ PATH DEPTH/);
 assert.match(quality,/getDepth:/);
 const br=src('ui/renderer/native_managed_viewport_bridge.js');
 assert.match(br,/rtQualityDepth:getRtQualityDepth\(\)/);
});
