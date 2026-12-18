import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {join,resolve,dirname} from 'node:path';
import {fileURLToPath} from 'node:url';
import {verifyView0D2} from '../scripts/view0d2_hdr_full_s84_source_qa.mjs';
const root=resolve(dirname(fileURLToPath(import.meta.url)),'..');
const read=p=>readFileSync(join(root,p),'utf8');
test('S20F84: actual full HDR DXR producer/consumer and B2 D3D12 range guards',()=>{
 assert.deepEqual(verifyView0D2(),[]);
});
test('S20F84 regression: old unsafe RowPitch*Height Map is rejected',()=>{
 const issues=verifyView0D2(p=>p.endsWith('wry_dcomp_present.cpp')?
  read(p).replace('uint64_t(capture_footprint.Footprint.RowPitch)*(capture_height-1u)+','uint64_t(capture_footprint.Footprint.RowPitch)*capture_height+'):
  read(p));
 assert(issues.includes('B2_EXACT_LAST_SCANLINE_MAP_RANGE'));
});
test('S20F84 regression: HDR source must not be imported from arbitrary path',()=>{
 const issues=verifyView0D2(p=>p==='src-tauri/src/render_viewer/hdr_full.rs'?
  read(p).replaceAll('canonicalize()','to_path_buf()'):read(p));
 assert(issues.includes('D2_SAFE_PATH_OWNER'));
});
test('S20F84 regression: Tauri commands must be declared and registered in their actual module',()=>{
 const issues=verifyView0D2(p=>p==='src-tauri/src/main.rs'?
  read(p).replace('render_viewer::hdr_full::rw_render_viewer_capture_hdr_full','render_viewer::rw_render_viewer_capture_hdr_full'):read(p));
 assert(issues.includes('D2_TAURI_MACRO_rw_render_viewer_capture_hdr_full'));
});
test('S20F84 regression: full HDR must be distinct from window screenshot/SDR',()=>{
 const issues=verifyView0D2(p=>p==='engine/rw_kernel_gpu/backends/rt_beauty/rt1b_shared_device.h'?
  read(p).replace('if(full){x=0u;y=0u;width=w_;height=h_;}','if(full){x=0u;y=0u;width=128;height=128;}'):read(p));
 assert(issues.includes('D2_SINGLE_FULL_PHYSICAL_HDR_CHANNEL'));
});
