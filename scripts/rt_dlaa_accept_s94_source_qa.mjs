import {runPortableCppQa} from './portable_cpp_qa.mjs';
/** S20F94 accepted NVIDIA DLAA + independent motion-gated TEST. Source/portable gate only. */
import {spawnSync} from 'node:child_process';
import {resolve,dirname} from 'node:path';
import {fileURLToPath} from 'node:url';
const root=resolve(dirname(fileURLToPath(import.meta.url)),'..');
const run=(cmd,args)=>spawnSync(cmd,args,{cwd:root,stdio:'inherit'});
const t=run(process.execPath,['--test','tests/rw_rt_dlaa_accept_s20f94.test.mjs']);
if(t.error||t.status!==0)process.exit(1);
runPortableCppQa({root,source:'engine/rw_kernel_gpu/backends/d3d12_raster/tests/rt_dlaa_stability_s94_portable.cpp',label:'S20F94 DLAA stability'});
console.log('[PASS] S20F94 accepted NVIDIA DLAA / separate TEST policy and Progressive SPP source; GPU RTX NOT RUN');
