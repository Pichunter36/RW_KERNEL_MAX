import {readFileSync} from 'node:fs';
import {resolve} from 'node:path';
import {runInNewContext} from 'node:vm';
import assert from 'node:assert/strict';
import {runPortableCppQa} from './portable_cpp_qa.mjs';
import {RT_RENDER_PROFILES,rtProfileCanActivate} from '../ui/renderer/rt_render_profiles.js';
import {perspectiveClipPlanes} from '../ui/viewport_projection.js';
const root=resolve(import.meta.dirname,'..');
const read=p=>readFileSync(resolve(root,p),'utf8');
assert.equal(perspectiveClipPlanes(.1).near,.01);
assert.equal(perspectiveClipPlanes(1e9).near,1000);
assert.equal(perspectiveClipPlanes(75).near,.75);
assert.equal(perspectiveClipPlanes(75).far,100000);
const panel=read('ui/lighting_panel.js');
const start=panel.indexOf('function paintProfiles(){'),end=panel.indexOf('\n const lightingHeading=',start);
assert(start>=0&&end>start);
const receiptStart=panel.indexOf('updateRtProfileReceipt:(profile,sequence)=>'),receiptEnd=panel.indexOf(',getRtQualityPreset:',receiptStart);
assert(receiptStart>=0&&receiptEnd>receiptStart);
// Execute the real UI paint function and receipt handler, with a minimal DOM.
const buttons=RT_RENDER_PROFILES.map(p=>({dataset:{rtRenderProfile:p.id},classes:new Set(),attrs:{},disabled:!rtProfileCanActivate(p.id),title:p.reason}));
for(const b of buttons){b.classList={toggle:(c,on)=>on?b.classes.add(c):b.classes.delete(c)};b.setAttribute=(k,v)=>b.attrs[k]=v;}
const ctx={RT_RENDER_PROFILES,profileHost:{querySelectorAll:()=>buttons},requestedProfile:'PROGRESSIVE_RT',appliedProfile:null,profilePending:true};
runInNewContext(panel.slice(start,end)+'\nthis.receipt='+panel.slice(receiptStart,receiptEnd).replace('updateRtProfileReceipt:',''),ctx);
const check=(id,accepted)=>{
 for(const b of buttons){const selected=b.dataset.rtRenderProfile===id;
  assert.equal(b.attrs['aria-pressed'],String(selected));assert.equal(b.classes.has('requested'),selected&&!accepted);
  assert.equal(b.classes.has('active'),selected&&accepted);assert.equal(b.dataset.gpuState,selected?(accepted?'applied':'pending'):'inactive');}
};
ctx.paintProfiles();check('PROGRESSIVE_RT',false);
ctx.receipt('PROGRESSIVE_RT',1);check('PROGRESSIVE_RT',true);
ctx.requestedProfile='INTERACTIVE_RT';ctx.appliedProfile=null;ctx.profilePending=true;ctx.paintProfiles();check('INTERACTIVE_RT',false);
ctx.receipt('PROGRESSIVE_RT',2);check('INTERACTIVE_RT',false);
ctx.receipt('INTERACTIVE_RT',3);check('INTERACTIVE_RT',true);
ctx.requestedProfile='PROGRESSIVE_RT';ctx.appliedProfile=null;ctx.profilePending=true;ctx.paintProfiles();check('PROGRESSIVE_RT',false);
assert.equal(buttons[2].disabled,true);
for(const p of ['ui/styles/50-viewport-appearance.css','ui/shell.css'])assert.match(read(p),/\.rw-rt-profile-option\.requested\{[^}]*background:var\(--rw-hover\)[^}]*dashed[^}]*\}/);
assert.match(panel,/paintProfiles\(\);onQualityChange\(\)/);
const raster=read('engine/rw_kernel_gpu/backends/d3d12_raster/raster_d3d12.cpp');
assert.match(raster,/RW_RR_CAMERA_GATE; reason=/);assert.match(raster,/RW_RR_CAMERA_SIGNATURE;/);
assert.match(read('engine/rw_kernel_gpu/runtime/dcomp/rw_gpu_dcomp_session.cpp'),/previous\.snapshot->camera\.projection\[15\]>.5f/);
const result=runPortableCppQa({root,source:'engine/rw_kernel_gpu/backends/d3d12_raster/tests/rr_s122_projection_portable.cpp',label:'S122 adaptive perspective projection validator'});
console.log(`[PASS] S122 camera / immediate requested-profile paint / independent GPU receipt; portable=${result}; RTX OPEN`);
