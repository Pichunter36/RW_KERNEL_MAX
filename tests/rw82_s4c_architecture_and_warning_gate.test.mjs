import {test} from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync,existsSync} from 'node:fs';
import {fileURLToPath} from 'node:url';
import {invalidJsonMacroRepeatArrays,invalidRustLeadingDotFloats,invalidRustExponentFloats,invalidRustLeftArrow,checkRustNumericLiterals,rustSourceFiles} from '../scripts/verify_rust_numeric_literals.mjs';
const root=fileURLToPath(new URL('../',import.meta.url));
const src=p=>readFileSync(new URL('../'+p,import.meta.url),'utf8');

test('S4C: no legacy JS or Rust frame owner exists in shipping source',()=>{
 for(const f of ['ui/renderer/native_viewport_host_bridge.js','ui/renderer/native_wry_viewport_provider.js',
   'ui/renderer/renderer_service.js','src-tauri/src/rw08_native_viewport.rs',
   'src-tauri/src/rw08_temporal_identity.rs'])assert.equal(existsSync(root+f),false,f);
 const app=src('ui/app.js'),main=src('src-tauri/src/main.rs');
 assert.match(app,/native_managed_viewport_bridge/);
 assert.doesNotMatch(main,/rw08_native_viewport|rw08_temporal_identity|rw08_viewport_frame|rw08_viewport_ack/);
 assert.doesNotMatch(src('src-tauri/Cargo.toml'),/legacy-frame-gateway/);
});

test('S4C: scene adapter and POD marshalling are separate from native C++ scheduler',()=>{
 const editor=src('src-tauri/src/rw_gpu_editor_adapter.rs');
 const pod=src('src-tauri/src/rw_gpu_scene_pod.rs');
 const managed=src('src-tauri/src/rw_gpu_managed_viewport.rs');
 const main=src('src-tauri/src/main.rs');
 for(const command of ['status','update','stats','benchmark','stop'])
   assert.ok(main.includes('rw_gpu_editor_adapter::managed::rw_gpu_managed_'+command));
 assert.match(editor,/pub\(crate\) mod managed/);
 assert.match(editor,/mod native/);
 assert.match(editor,/fn assemble_authoritative_wire_scene/);
 assert.match(editor,/kernel_to_wire_scene/);
 assert.match(editor,/validate_for_instance_ids/);
 assert.match(pod,/fn scene_to_draw/);
 assert.match(pod,/fn stable_temporal_uid/);
 assert.match(managed,/session\.module\.begin\(session\.id\)/);
 assert.match(managed,/session\.module\.commit\(session\.id\)/);
 for(const forbidden of [/rw08_host_prepare_v1/,/rw08_host_temporal_history_settle_v1/,/rw08_host_publish_v1/])
   assert.doesNotMatch(pod,forbidden);
 assert.doesNotMatch(src('engine/rw_kernel_gpu/runtime/dcomp/rw_gpu_dcomp_session.cpp'),/include.*(?:tauri|wry|rw_kernel_max)/);
});

test('S4C: Rust SDK appearance contract rebuilt before release (stale cached rlib guard)',()=>{
 const batch=src('scripts/prepare_windows_release.bat');
 const clean=batch.indexOf('cargo clean --profile "%RUST_TARGET_PROFILE%" --locked -p rw_render_contracts -p rw_kernel_gpu -p rw_kernel_max');
 const build=batch.indexOf('cargo build --release --locked');
 assert.ok(clean>0 && build>clean);
 assert.match(batch,/verify_pinned_cargo_lock\.mjs" --phase=after-sdk-clean\s*if errorlevel 1 goto :fail[\s\S]*?cargo test --profile "%RUST_TARGET_PROFILE%" --locked/);
 const sdk=src('sdk/rw_render_contracts_0_8/rust/src/legacy_gpu_scene.rs');
 const adapter=src('src-tauri/src/rw_gpu_editor_adapter.rs');
 assert.match(sdk,/pub fn validate_for_instance_ids/);
 assert.match(adapter,/viewer\.validate_for_instance_ids\(&visible\)/);
 assert.match(src('src-tauri/Cargo.toml'),/rw_render_contracts\s*=\s*\{\s*path = "\.\.\/sdk\/rw_render_contracts_0_8\/rust"/);
});

test('S4C: all DXC out variables defined even in unsupported AO receiver branches',()=>{
 const s=src('engine/rw_kernel_gpu/backends/d3d12_raster/raster_post.hlsl');
 const f=s.slice(s.indexOf('float rwAoGeometricReceiver('),s.indexOf('float rwAoGeometricReceiver(')+1400);
 assert.ok(f.indexOf('receiverPixelScale=max(.0001,pixelScale);')>=0);
 assert.ok(f.indexOf('receiverNormal=shadingNormal;')>=0);
 assert.ok(f.indexOf('receiverPixelScale=max(.0001,pixelScale);')<f.indexOf('if(!(left||right)'));
});

test('S4C: MSVC C4996 sscanf is removed without hiding compiler warnings',()=>{
 for(const f of ['engine/rw_kernel_gpu/adapters/raster_dcomp/rw08_viewport_host.cpp',
 'engine/rw_kernel_gpu/runtime/dcomp/rw_gpu_dcomp_session.cpp']){
  const s=src(f);
  assert.doesNotMatch(s,/std::sscanf|_CRT_SECURE_NO_WARNINGS/);
  assert.match(s,/std::strtod/);
  assert.match(s,/#include <cstdlib>/);
 }
 assert.doesNotMatch(src('src-tauri/src/rw_gpu_managed_viewport.rs'),/mod ffi\s*\{\s*use super::\*/);
});

test('S4C: C++ runtime and raw GPU/temporal ABI preserved',()=>{
 const dcomp=src('engine/rw_kernel_gpu/runtime/dcomp/rw_gpu_dcomp_session_v1.h');
 const session=src('engine/rw_kernel_gpu/runtime/rw_gpu_session_v1.h');
 assert.match(dcomp,/rw_gpu_dcomp_session_/);
 assert.match(session,/rw_gpu_session_/);
 assert.match(src('ui/renderer/native_managed_viewport_bridge.js'),/rw_gpu_managed_update/);
 assert.doesNotMatch(src('ui/renderer/native_managed_viewport_bridge.js'),/rw08_viewport_ack|rw08_viewport_frame/);
});


test('S4C HF1: Rust numeric gate includes SDK source and rejects JS-style floats before Cargo',()=>{
 const files=rustSourceFiles(root);
 assert.ok(files.some(f=>f.replaceAll('\\','/').endsWith('sdk/rw_render_contracts_0_8/rust/src/legacy_gpu_scene.rs')));
 assert.ok(files.some(f=>f.replaceAll('\\','/').endsWith('src-tauri/src/main.rs')));
 const invalid=invalidRustLeadingDotFloats('let v=[.5,.3,.1]; let ambient=.4; let x=tuple.0;');
 assert.deepEqual(invalid.map(v=>v.literal),['.5','.3','.1','.4']);
 assert.deepEqual(invalidRustExponentFloats('let a=1.e-5; // 2.e-4\nlet b=1.0e-5;').map(v=>v.literal),['1.e-5']);
 assert.deepEqual(invalidRustLeadingDotFloats('let a=".5"; // .3\nlet b=tuple.0;'),[]);
 const scan=checkRustNumericLiterals(root);
 assert.ok(scan.files>=80);
 assert.deepEqual(scan.errors,[]);
 const preflight=src('scripts/run_source_preflight.mjs');
 assert.match(preflight,/verify_rust_numeric_literals\.mjs/);
 assert.ok(preflight.indexOf('verify_rust_numeric_literals.mjs')<preflight.indexOf('run_smoke_js_tests.mjs'));
});

// S178: owner Cargo --all-targets found invalid serde_json macro fixtures.
test('S178 rejects direct numeric repeat arrays inside json macro',()=>{
 for(const value of ['0.0','1.0','0.25','1000.0'])
  assert.equal(invalidJsonMacroRepeatArrays(`json!([${value};3])`).length,1);
 assert.equal(invalidJsonMacroRepeatArrays('serde_json::json!(\n [ 0.25; 3 ]\n)').length,1);
});
test('S178 repeat-array guard preserves valid Rust and JSON syntax',()=>{
 for(const value of ['let a=[0.0;3];','json!([0.0,0.0,0.0])','json!(([0.0;3]))','json!(a)','// json!([1.0;3])','let s = r#"json!([1.0;3])"#;'])
  assert.equal(invalidJsonMacroRepeatArrays(value).length,0,value);
});

// DEV_48 owner Cargo rejected the adjacent negative comparison in shading_frames.rs.
test('S236 negative comparison token is caught before Cargo',()=>{
 assert.deepEqual(invalidRustLeftArrow('if dot(mapped,n)<-1e-12 {}'),[{line:1,column:17}]);
 for(const source of ['if x < -1.0 {}','if x< -1.0 {}','// x<-1','/* x<-1 */','let s = r#"x<-1"#;','let s="x<-1";'])assert.deepEqual(invalidRustLeftArrow(source),[]);
});
