/** S20F66 build orchestration source gate, intentionally no Windows binary claim. */
import {readFileSync} from 'node:fs';
import {resolve,join,dirname} from 'node:path';
import {fileURLToPath} from 'node:url';
import {commonDxilJobs} from './bpo_dxc_pool.mjs';
import {commonOutputs} from './bpo_common_handoff.mjs';
const root=resolve(dirname(fileURLToPath(import.meta.url)),'..');
const read=f=>readFileSync(join(root,f),'utf8');
export function checks(){
 const err=[];
 const expect=(ok,msg)=>{if(!ok)err.push(msg);};
 const raster=read('engine/rw_kernel_gpu/backends/d3d12_raster/build_raster.bat');
 const host=read('scripts/prepare_windows_release.bat');
 const rt=read('engine/rw_kernel_gpu/backends/rt_beauty/build_rt3d_shared.bat');
 const rtrel=read('scripts/prepare_rt_beauty_release.bat');
 const entry=read('PREPARE_FOR_RW_PILOT.bat');
 try{expect(commonDxilJobs(raster).length===45,'COMMON_DXC_COUNT');}catch(e){err.push('COMMON_DXC_PARSE: '+e.message);}
 try{expect(commonOutputs(raster).length===50,'COMMON_OUTPUT_COUNT');}catch(e){err.push('COMMON_OUTPUT_PARSE: '+e.message);}
 expect(/if "%RW_BPO_SKIP_COMMON%"=="1"[\s\S]*?goto :bpo_rt_shader_begin/.test(raster),'SKIP_COMMON_SHADERS');
 expect(/if "%RW_BPO_SKIP_COMMON%"=="1" goto :bpo_common_complete/.test(raster),'SKIP_COMMON_CPP');
 expect(raster.includes('bpo_dxc_pool.mjs'),'PARALLEL_POOL_CALL');
 expect(raster.includes('RW_BPO_DISABLE_DXC_POOL'),'SERIAL_FALLBACK');
 expect(host.includes('bpo_common_handoff.mjs" mark'),'BASE_MARK');
 expect(rt.includes('bpo_common_handoff.mjs" reuse'),'RT_RECEIPT_REUSE');
 expect(rt.includes('RW_BPO_SKIP_COMMON=1'),'RT_SKIP_ON_SUCCESS');
 expect(rt.includes('BPO_COMMON_REUSE_UNAVAILABLE'),'RT_FAIL_SAFE_FALLBACK');
 expect(entry.includes('RW_BPO_SESSION=%RANDOM%_'),'FRESH_BUILD_SESSION');
 expect(rtrel.includes('bpo_run_logged.mjs" batch'),'RT_LIVE_LOG');
 const runner=read('scripts/bpo_run_logged.mjs');
 expect(runner.includes('batchInvocation(exe,args)') && runner.includes('windowsVerbatimArguments:true') && runner.includes('windowsVerbatimArguments:invocation.windowsVerbatimArguments'),'BPO_WINDOWS_BATCH_QUOTING_FIX');
 expect(rt.includes('bpo_run_logged.mjs" exe'),'GPU_LIVE_PROOF');
 expect(rt.includes('findstr /I /L /C:"ERROR ("'),'VENDOR_LOG_FAIL_GATE_PRESERVED');
 expect(rt.includes('RC83_RT3D_8_FRAME_TEMPORAL_REPROJECTION_QA'),'GPU_TEMPORAL_PROOF_GATE_PRESERVED');
 expect(read('scripts/run_source_preflight.mjs').includes('bpo_build_source_qa.mjs'),'BPO_GATE_REGISTERED');
 return err;
}
if(process.argv[1]&&resolve(process.argv[1])===fileURLToPath(import.meta.url)){
 const errors=checks();for(const e of errors)console.error('[FAIL] '+e);
 if(errors.length)process.exitCode=1;else console.log('[PASS] S20F66 build orchestration source QA 17/17');
}
