import {test} from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {resolve,dirname} from 'node:path';
import {fileURLToPath} from 'node:url';

const root=resolve(dirname(fileURLToPath(import.meta.url)),'..');
const read=p=>readFileSync(resolve(root,p),'utf8');
const cpp=read('engine/rw_kernel_gpu/backends/d3d12_raster/raster_d3d12.cpp');
const post=read('engine/rw_kernel_gpu/backends/d3d12_raster/raster_post.hlsl');
const hdr=read('engine/rw_kernel_gpu/backends/d3d12_raster/rw_raster_nvidia_background.h');
const srgb=x=>x<0.0031308?12.92*x:1.055*x**(1/2.4)-0.055;
const display=x=>srgb(Math.max(0,Math.min(1,(x*(2.51*x+0.03))/(x*(2.43*x+0.59)+0.14))));

test('HF3: NVIDIA input has display-equivalent linear HDR background, ordinary/MSAA uses zero',()=>{
 const values=[...hdr.matchAll(/0\.(?:\d+)f/g)].map(x=>Number(x[0].slice(0,-1)));
 assert.equal(values.length,3);
 const actual=values;
 for(const [i,v] of [.085,.105,.13].entries())
   assert.ok(Math.abs(display(actual[i])-v)<0.00002,
     `HDR background component ${i}: expected ${v}, got ${display(actual[i])}`);
 assert.match(hdr,/clear_hdr\(bool dlaa_input\)/);
 assert.match(hdr,/return dlaa_input \? kDlaaHdr : kZeroHdr/);
 assert.match(cpp,/const bool dlaa_hdr_input = !use_msaa && nvidia_dlaa_execute &&/);
 assert.match(cpp,/mode_fx\.flags & \(RW_RASTER_EFFECT_NVIDIA_DLAA\|RW_RASTER_EFFECT_NVIDIA_DLSS_SR\)/);
 assert.match(cpp,/ClearRenderTargetView\(color_hdr,\s*rw_raster_nvidia_background::clear_hdr\(dlaa_hdr_input\)/);
 assert.match(cpp,/ClearRenderTargetView\(normal_hdr,\s*rw_raster_nvidia_background::kZeroHdr/);
});

test('HF3: NVIDIA output policy only follows a successfully evaluated SDK HDR source',()=>{
 assert.match(cpp,/const bool nvidia_source=beauty_hdr_mode &&\s*\(nvidia_dlaa_frame_output\|\|rr1d_frame_output\) &&\s*source_color==nvidia_dlaa_output\.Get\(\)/);
 assert.match(cpp,/\(nvidia_source\?32u:0u\)/);
 assert.match(cpp,/nvidia_dlaa_frame_output\?nvidia_dlaa_output\.Get\(\)/);
 assert.match(post,/if\(depth>=\.99999&&\(modeFlags&32u\)==0u\)return float3\(\.085,\.105,\.13\)/);
 assert.equal((post.match(/rwPostOutput\((?:color|result),uint\(viewport\.z\+\.5\),depth\)/g)||[]).length,2,
     'both standard and DXR postprocess must obey one background policy');
});

test('HF3: no post-DLAA hard background mask; Spatial retains existing background and coverage',()=>{
 const postDisplay=(hdrRGB,z,flags)=>z>=.99999 && !(flags&32)?[.085,.105,.13]:hdrRGB.map(display);
 const mid=[.22,.15,.12];
 const sdkEdge=postDisplay(mid,1,16|32);
 assert.deepEqual(sdkEdge,mid.map(display),
   'NVIDIA background edge must preserve reconstructed HDR on cleared-depth pixel');
 assert.deepEqual(postDisplay(mid,1,16),[.085,.105,.13],
   'ordinary Beauty keeps previous depth-driven background');
 assert.match(post,/if\(\(uint\(viewport\.z\+0\.5\)&17u\)==17u\)\s*outputColor=lerp\(float3\(\.085,\.105,\.13\),outputColor,coverage\)/);
 assert.match(cpp,/if\(beauty_msaa\)\{/);
});
