import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {RT_DENOISE_VIEWS,RT_DENOISE_ACTIVE_GROUPS,validDenoiseView} from '../ui/modules/rw-rt-quality/policy.js';
const get=p=>readFileSync(new URL('../'+p,import.meta.url),'utf8');
const base='engine/rw_kernel_gpu/backends/rt_beauty/';

test('S20E13 camera-only A/B selects only private probe 8 and retains full NRD history',()=>{
 const h=get(base+'rt1b_shared_device.h');
 assert.match(h,/diagnosticView==147u\?8u/);
 assert.match(h,/const bool everyDispatchReset=diagnosticView==138u/);
 assert.match(h,/frame\.resetHistory=\(everyDispatchReset\|\|/);
 assert.match(h,/frame\.cameraJitter\[0\]=current_jitter_\[0\]/);
 assert.match(h,/frame\.cameraJitterPrev\[0\]=temporalPlan\.resetNrd\?current_jitter_\[0\]:previous_jitter_\[0\]/);
 assert.match(h,/std::memcpy\(frame\.worldToViewPrev,prev_world_to_view_\.data\(/);
 assert.match(h,/record_vendor_pack\(list\.Get\(\),diagnosticView\)/);
 assert.match(get(base+'rt6_mean_temporal_policy.h'),/diagnostic_view==147u/);
 assert.match(get(base+'rt3c2b_vendor_pack.hlsl'),/DiagnosticQa==147u/);
 assert.match(h,/diagnosticView==145u \|\| diagnosticView==146u \|\| diagnosticView==147u \|\| diagnosticView==149u \|\| diagnosticView==150u\)\?57\.f/);
});

test('S20E13 NRD world-zero motion via existing private probe; no vendor/SDK ABI change',()=>{
 const p=get(base+'rt6_nrd_camera_motion_probe.h');
 const spatial=get(base+'rt6_relax_spatial_probe.h');
 const b=get(base+'rt3c2b_nrd_bridge.cpp');
 assert.match(p,/kCameraOnlyWorldMode=8u/);
 assert.match(p,/s\.motionVectorScale\[0\]=cameraOnly\?0\.0f:1\.0f\/float\(width\)/);
 assert.match(p,/s\.motionVectorScale\[1\]=cameraOnly\?0\.0f:1\.0f\/float\(height\)/);
 assert.match(p,/s\.motionVectorBias\[0\]=0\.0f/);
 assert.match(p,/s\.isMotionVectorInWorldSpace=cameraOnly/);
 assert.match(spatial,/mode<=12u/);
 assert.match(b,/rw_rt6_nrd_camera_motion::apply\(settings,frame->relaxSpatialProbe,frame->width,frame->height\)/);
 assert.match(b,/settings\.cameraJitterPrev\[0\]=frame->cameraJitterPrev\[0\]/);
 assert.match(b,/settings\.accumulationMode=frame->resetHistory\?/);
 assert.match(b,/rw_rt6_relax_spatial_probe::apply\(frame->relaxSpatialProbe,relax\)/);
 assert.match(get(base+'rt3c2b_private_bridge.h'),/constexpr uint32_t kAbi=0x83c2b00cu/);
});
