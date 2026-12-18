import {test} from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {resolve,dirname,join} from 'node:path';
import {fileURLToPath} from 'node:url';
const root=resolve(dirname(fileURLToPath(import.meta.url)),'..');
const read=p=>readFileSync(join(root,p),'utf8');
test('RC77: official SDK performs Host-authenticated SESSION-0, not spoofed workspace argv',()=>{
 const sdk=read('sdk/rw-pilot-client/src/lib.rs');const bridge=read('src-tauri/src/rw_pilot_session.rs');
 for(const token of ['RW_PILOT_IPC_ENDPOINT','RW_PILOT_LAUNCH_TOKEN','RW_PILOT_SESSION_CONTRACT','WELCOME','SESSION_PING'])assert.ok(sdk.includes(token),token);
 assert.match(bridge,/PilotClient::connect_from_launch_env\("rw_kernel_max",env!\("CARGO_PKG_VERSION"\)\)/);
 assert.match(bridge,/welcome\.workspace\.kind/);
 assert.match(bridge,/PilotClientError::HostRpc\{code,\.\.\}\) if code=="FILE_NOT_FOUND"/);
 assert.match(bridge,/document\.import_authoritative_document\(document_raw\)/);
 assert.match(bridge,/client\.ping\("rw_kernel_max_alive"\)/);
 assert.match(bridge,/client\.put_file\(DOCUMENT_PATH,&bytes,hash_guard\.as_deref\(\)\)/);
 assert.doesNotMatch(bridge,/std::env::var\("RW_PILOT_WORKSPACE_PATH"/);
});
test('RC77: authenticated Pilot launch activates native Wry modes without QA argv',()=>{
 const viewport=read('src-tauri/src/rw_gpu_editor_adapter.rs');
 assert.match(viewport,/crate::rw_pilot_session::authenticated\(\) \|\|/);
 const main=read('src-tauri/src/main.rs');
 assert.ok(main.indexOf('PilotSessionState::bootstrap')<main.indexOf('tauri::Builder::default()'));
 assert.match(main,/\.manage\(pilot_session\)/);
 assert.match(main,/rw_pilot_session::rw_pilot_session_status/);
});
test('RC77: GPU owns NVIDIA discovery while Pilot prep never runs it',()=>{
 const session=read('src-tauri/src/rw_pilot_session.rs');
 for(const flag of ['RW_NVIDIA_STREAMLINE','RW_NVIDIA_DLAA','RW_NVIDIA_DLAA_EXECUTE','RW_VS4_AA1_VELOCITY','RW_VS4_AA1_JITTER'])
  assert.ok(!session.includes(flag));
 assert.match(read('engine/rw_kernel_gpu/backends/d3d12_raster/rw_raster_nvidia_streamline.h'),/runtime_installed\(\)/);
 assert.doesNotMatch(session,/set_var\("RW_NVIDIA_PRESENT_COMMON_VERIFIED"/);
 assert.doesNotMatch(read('PREPARE_FOR_RW_PILOT.bat'),/"%ROOT%\\bin\\RW_KERNEL_MAX.exe" --rw08-native-viewport-review/);
 assert.match(read('STANDALONE_RUN.BAT'),/--rw08-native-viewport-review/);
});
test('RC77: UI shows authenticated workspace and saves only through Host IO',()=>{
 const app=read('ui/app.js');const html=read('ui/index.html');
 assert.match(app,/invoke\('rw_pilot_session_status'\)/);
 assert.match(app,/invoke\('rw_pilot_document_save',\{appearance\}\)/);
 assert.match(app,/pilotContext\.workspace\?\.name/);
 assert.match(app,/stopImmediatePropagation\(\)/);
 assert.match(html,/id="pilot-save"/);
 assert.doesNotMatch(read('ui/lighting_panel.js'),/Switch to Perspective for DLAA/);
});

test('RC77-HF1: Streamline motion vectors are current-to-previous; own TAA sign is unchanged',()=>{
 const shader=read('engine/rw_kernel_gpu/backends/d3d12_raster/raster_velocity.hlsl');
 const sdk=read('engine/rw_kernel_gpu/backends/d3d12_raster/rw_raster_nvidia_streamline.h');
 const policy=read('engine/rw_kernel_gpu/backends/d3d12_raster/rw_raster_nvidia_frame_policy.h');
 assert.match(shader,/currentUnjitteredPx-previousPx/);
 assert.match(sdk,/const auto mv_scale=sdk_motion_scale\(width,height\)/);
 assert.match(sdk,/constants\.mvecScale=\{mv_scale\.x,mv_scale\.y\}/);
 assert.match(policy,/width \? -1\.f \/ float\(width\)/);
 assert.match(policy,/height \? -1\.f \/ float\(height\)/);
 // 4K stationary world point translated +16px screen-right from last frame:
 // Internal TAA stores +16px, NVIDIA must sample 16px to the left.
 const viewport=[3840,2160], internalVelocityPx=[16,-8];
 const sdkScale=viewport.map(v=>-1/v);
 const sdkVelocity=internalVelocityPx.map((v,i)=>v*sdkScale[i]);
 assert.deepEqual(sdkVelocity,[-16/3840,8/2160]);
 const reconstructedPrevious=internalVelocityPx.map((v,i)=>[1900,1000][i]+sdkVelocity[i]*viewport[i]);
 assert.deepEqual(reconstructedPrevious,[1884,1008]);
});
