import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {pfc2cPointFromViewport,pfc2cReportHealth,pfc2cKeyChannels} from '../ui/renderer/pfc2c_diagnostic_capture.js';
const read=p=>readFileSync(new URL('../'+p,import.meta.url),'utf8');
const cpp=read('engine/rw_kernel_gpu/backends/rt_beauty/rt1b_shared_device.h');
const wry=read('src-tauri/src/rc18_wry_composition.rs');
const ui=read('ui/app.js');
const bridge=read('ui/native_wry_composition_bridge.js');
test('normalized ROI tracks current viewport dimensions without hardcoded pixel coordinates',()=>{
 assert.deepEqual(pfc2cPointFromViewport({clientX:300,clientY:250},{left:100,top:50,right:500,bottom:450,width:400,height:400}),{u:.5,v:.5});
 assert.throws(()=>pfc2cPointFromViewport({clientX:600,clientY:250},{left:100,top:50,right:500,bottom:450,width:400,height:400}),/POINT_INVALID/);
});
test('background-only ROI yields explicit diagnostic instead of success',()=>{
 const c=name=>({name,max:0,nonfinite:0});
 assert.equal(pfc2cReportHealth({status:'FENCED_CAPTURE',channels:[c('physical_hdr'),c('diffuse_factor'),c('specular_factor'),c('mean_specular')]}),'ROI_BACKGROUND_ONLY');
 assert.equal(pfc2cReportHealth({status:'CAPTURE_MISSING'}),'CAPTURE_INVALID');
});
test('real geometry ROI and nonfinite are distinguishable',()=>{
 const c=(name,max,nonfinite=0)=>({name,max,nonfinite});
 const report={status:'FENCED_CAPTURE',channels:[c('physical_hdr',.3),c('diffuse_factor',0),c('specular_factor',1),c('mean_specular',.12)]};
 assert.equal(pfc2cReportHealth(report),'ROI_VALID');
 report.channels[3].nonfinite=2;
 assert.equal(pfc2cReportHealth(report),'NONFINITE_PRESENT');
 assert.deepEqual(pfc2cKeyChannels({channels:[{name:'physical_hdr'},{name:'mean_specular'}]}).map(x=>x.name),['physical_hdr','mean_specular']);
});
test('capture is routed through real Pilot Wry frame, never standalone or a fake UI result',()=>{
 assert.match(ui,/rw08NativeViewportBridge\.captureHdrRoi/);
 assert.match(ui,/pfc2cPointFromViewport/);
 assert.match(bridge,/args\.captureRequest=/);
 assert.match(bridge,/invoke\('rc18_wry_native_frame',args\)/);
 assert.match(bridge,/result\?\.status==='FENCED_CAPTURE'/);
 assert.doesNotMatch(bridge,/startNativeBeautyRender/);
 assert.match(wry,/capture_request:Option<Pfc2cCaptureRequest>/);
 assert.match(wry,/Pfc2cCaptureEnv::arm/);
});
test('GPU capture can rearm for new Diagnostics click and supports a converged frame',()=>{
 assert.match(cpp,/pfc2_capture_token_/);
 assert.match(cpp,/RW_GPU_PFC2B_CAPTURE_TOKEN/);
 assert.match(cpp,/pfc2_done_=false/);
 assert.match(cpp,/pfc2_record_capture\(stable\.Get\(\),diagnosticView,interactive,true\)/);
 assert.match(cpp,/captureSpp=converged\?samples_:samples_\+1u/);
 assert.match(cpp,/wcscmp\(sampleText,L"NEXT"\)/);
});
test('native command bounds and owns output path, no user supplied file or raw GPU resource pointer',()=>{
 assert.match(wry,/\.app_local_data_dir\(\)/);
 assert.match(wry,/req\.roi\(w,h\)/);
 assert.match(wry,/self\.size!=64 && self\.size!=128 && self\.size!=256/);
 assert.match(wry,/deny_unknown_fields/);
 assert.match(wry,/Pfc2cCaptureEnv.*?\{/s);
 assert.match(wry,/std::env::remove_var\(key\)/);
});
test('capture retains original PFC2B physical FP32 stats and does not alter estimator',()=>{
 assert.match(cpp,/add\("physical_hdr",hdr_\.Get\(\)/);
 assert.match(cpp,/add\("relax_specular",relax_specular_\.Get\(\)/);
 assert.match(cpp,/on_gpu_fence_completed\(\)/);
 assert.match(wry,/drop\(capture_env\)/);
});
