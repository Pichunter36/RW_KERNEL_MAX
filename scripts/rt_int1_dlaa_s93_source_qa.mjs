import {runPortableCppQa} from './portable_cpp_qa.mjs';
/** S20F93: minimal source/portable proof of the real RT HDR -> NVIDIA Streamline DLAA route. */
import {spawnSync} from 'node:child_process';
import {resolve,dirname} from 'node:path';
import {fileURLToPath} from 'node:url';
const root=resolve(dirname(fileURLToPath(import.meta.url)),'..');
const run=(exe,args)=>spawnSync(exe,args,{cwd:root,stdio:'inherit'});
const js=run(process.execPath,['--test','tests/rw_rt_int1_dlaa_s20f93.test.mjs']);
if(js.error||js.status!==0)process.exit(1);
runPortableCppQa({root,source:'engine/rw_kernel_gpu/backends/rt_beauty/tests/rt_interactive_modes_s90_portable.cpp',label:'S20F93 DLAA route'});
console.log('[PASS] S20F93 source/portable RT DLAA integration; Windows Streamline/RTX runtime OPEN');
