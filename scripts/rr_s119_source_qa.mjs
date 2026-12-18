import {readFileSync} from 'node:fs';
import {resolve} from 'node:path';
import assert from 'node:assert/strict';
import {runPortableCppQa} from './portable_cpp_qa.mjs';
const root=resolve(import.meta.dirname,'..'),b='engine/rw_kernel_gpu/backends/d3d12_raster/';
const s=readFileSync(resolve(root,b+'rw_raster_nvidia_streamline.h'),'utf8');
const rr=s.slice(s.indexOf('bool evaluate_rr_frame('),s.indexOf('bool release_rr_resources()'));
assert.match(rr,/rr_camera_packet\(camera,rrCamera\)/);
for(const [a,c] of [['cameraViewToClip','view_to_clip'],['clipToCameraView','clip_to_view'],['clipToPrevClip','clip_to_prev_clip'],['prevClipToClip','prev_clip_to_clip'],['worldToCameraView','world_to_view'],['cameraViewToWorld','view_to_world']])assert.match(rr,new RegExp(`&(?:constants|options)\\.${a},rrCamera\\.${c}\\.data\\(\\),64u`));
assert.doesNotMatch(rr,/column_to_row|camera\.view_to_clip_row/);
// S121 changes ONLY the RR jitter boundary; S119 camera matrix pins remain.
assert.match(rr,/constants\.jitterOffset=\{sdkJitter.x,sdkJitter.y\}/);
assert.match(rr,/constants\.cameraPinholeOffset=\{0\.0f,0\.0f\}/);
assert.match(s.slice(0,s.indexOf('bool evaluate_rr_frame(')),/camera\.view_to_clip_row\.data\(\)/);
const result=runPortableCppQa({root,source:b+'tests/rr_s119_camera_portable.cpp',label:'RR S119 row-vector camera packet'});
console.log(`[PASS] S20F119 camera packet source binding; portable=${result}; RTX OPEN`);
