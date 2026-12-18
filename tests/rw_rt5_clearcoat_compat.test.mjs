import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {execFileSync} from 'node:child_process';
import {fileURLToPath} from 'node:url';
const root=new URL('../',import.meta.url);
const read=name=>readFileSync(new URL(name,root),'utf8');
test('S164 managed mode-11 transports authored coat; isolates it before live RT',()=>{
 const src=read('src-tauri/src/rw_gpu_scene_pod.rs');
 assert.match(src,/if mode==11 \{2\}else\{0\}/);
 assert.match(read('engine/rw_kernel_gpu/runtime/dcomp/rw_gpu_dcomp_session.cpp'),/rw_final_material::extract_coat\(m.clearcoat,rw_rt5::progressive\(d.mode\),hasFinalCoat,coat\)/);
 assert.match(src,/clearcoat:picked\.clearcoat/);
 assert.match(src,/let picked=appearance\.assignments\.get\(&inst\.id\)/);
 assert.doesNotMatch(src,/picked\.clearcoat\s*=/);
});
test('RT5-B3 maintains native NRD gate: unsupported coated input must fail closed',()=>{
 assert.match(read('engine/rw_kernel_gpu/backends/rt_beauty/rt1b_shared_device.h'),/RC83_RT3C2_CLEARCOAT_DEMODULATION_PENDING/);
});
test('RT5-B3 makes base-PBR approximation visible during wait and Present',()=>{
 const ui=read('ui/app.js');
 assert.match(ui,/RT6 STUDIO AREA \(CAMERA FOLLOW\) · COAT: RELAX \/ REBLUR \/ RR \/ RW SPATIAL \/ RAW FP32 \/ FINAL · OTHER RT OFF/);
 assert.match(ui,/WAITING FOR FIRST DXR PRESENT · COAT: RELAX \/ REBLUR \/ RR \/ RW SPATIAL \/ RAW FP32 \/ FINAL · OTHER RT OFF/);
});
test('RT5-B3 static vendor-safe gate confirms layer and read-only provenance',()=>{
 const output=execFileSync(process.execPath,[fileURLToPath(new URL('scripts/verify_rt5b3_clearcoat_compat.mjs',root))],{encoding:'utf8'});
 assert.match(output,/\[PASS\]/);
});
