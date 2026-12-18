/** DLAA-INPUT-1/PROG-SPP-1 targeted source + portable C++ + JS gates. */
import {spawnSync} from 'node:child_process';
import {runPortableCppQa} from './portable_cpp_qa.mjs';
import {readFileSync} from 'node:fs';
import {join,resolve,dirname} from 'node:path';
import {fileURLToPath} from 'node:url';
const root=resolve(dirname(fileURLToPath(import.meta.url)),'..');
const read=p=>readFileSync(join(root,p),'utf8');
const expect=(p,patterns)=>{const s=read(p);for(const pattern of patterns){
 if(!s.includes(pattern))throw Error(`DLAA_SPP_SOURCE_MISSING ${p} ${pattern}`);
}};
expect('engine/rw_kernel_gpu/backends/d3d12_raster/raster_d3d12.cpp',
 ['rt_dlaa_raster_displacement_px=aligned.raster_projection_px','beauty_vp=rw_raster_temporal::jitter_projection(','use_msaa,rtDlaaTest']);
expect('engine/rw_kernel_gpu/backends/d3d12_raster/raster_velocity.hlsl',
 ['rwInvalidVelocity','jitterInfo.z>0.5','Offscreen previous XY is a valid motion']);
expect('engine/rw_kernel_gpu/runtime/dcomp/rw_gpu_dcomp_session.cpp',
 ['rw_gpu_dcomp_session_rt_accumulation_progress_v1','result.state=1u','result.presented_spp=h->rt6_evidence.rt_dispatch_samples']);
expect('ui/renderer/native_managed_viewport_bridge.js',
 ['statsPollBusy=true','stats?.rtProgress??null','perf.rtTelemetry=null']);
expect('ui/modules/rw-rt-quality/panel.js',
 ['createProgressiveProgress','progressiveProgressText','nativeProgress.accept(telemetry)']);
const run=(exe,args)=>{const p=spawnSync(exe,args,{cwd:root,encoding:'utf8'});
 if(p.error||p.status!==0)throw Error(`S95_TEST_FAIL ${exe}: ${p.stderr||p.error}`);
 console.log(p.stdout.trim());};
if(!process.argv.includes('--source-only')){
 run(process.execPath,['--test','tests/rw_prog_spp1_s95.test.mjs']);
 run(process.execPath,['--test','tests/rw_s20f96_portable_cpp_qa.test.mjs']);
}
const cpp=runPortableCppQa({root,
 source:'engine/rw_kernel_gpu/backends/d3d12_raster/tests/rt_dlaa_input_s95_portable.cpp',
 label:'S20F95 DLAA-INPUT-1'});
console.log(`[PASS] S20F95 DLAA-INPUT-1/PROG-SPP-1 source + JS QA; portable C++=${cpp}; native Windows build / RTX pending`);
