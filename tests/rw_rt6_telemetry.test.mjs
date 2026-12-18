import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
const source=(p)=>readFileSync(new URL('../'+p,import.meta.url),'utf8');
test('RT6-0: accepted GPU Present is the only owner of sample telemetry',()=>{
 const native=source('engine/rw_kernel_gpu/runtime/dcomp/rw_gpu_dcomp_session.cpp');
 const adapter=source('engine/rw_kernel_gpu/adapters/raster_dcomp/rw08_viewport_host.cpp');
 assert.match(adapter,/rw_rt6_telemetry::parse\(drawn\.diagnostic\)/);
 assert.match(native,/const auto data=rw_rt6_telemetry::parse\(h\.pending\.frame\.diagnostic\)/);
 assert.match(native,/h\.rt6_evidence\.presented_frame_sequence=h\.present_count/);
 assert.match(native,/last_presented_mode=~uint32_t\(0\);h->rt6_evidence=\{\}/);
 assert.match(native,/now\.camera_revision==source\.camera_revision/);
 assert.match(native,/rw_rt5::progressive\(h\.last_presented_mode\)\&\&h\.pending\.temporal/);
});
test('RT6-0: no SPP claim and optional native Rust export',()=>{
 const rust=source('src-tauri/src/rw_gpu_managed_viewport.rs');
 const js=source('ui/renderer/native_managed_viewport_bridge.js');
 assert.match(rust,/rw_gpu_dcomp_session_rt_telemetry_v1/);
 assert.match(rust,/rt_dispatch_samples:Option<u32>/);
 // Historical RT6 dispatch telemetry remains unverified SPP; S95 adds an
 // explicitly separate authoritative current-scene progress API.
 assert.match(rust,/rw_gpu_dcomp_session_rt_accumulation_progress_v1/);
 assert.match(js,/stats\?\.rtProgress\?\?null/);
 assert.doesNotMatch(js,/sppVerified:false/);
});
