import {runPortableCppQa} from './portable_cpp_qa.mjs';
/** Short source-only R-1 gate; Windows/RTX is a separate acceptance. */
import {spawnSync} from 'node:child_process';
import {resolve,dirname} from 'node:path';
import {fileURLToPath} from 'node:url';
const root=resolve(dirname(fileURLToPath(import.meta.url)),'..');
const run=(exe,args)=>spawnSync(exe,args,{cwd:root,stdio:'inherit'});
const js=run(process.execPath,['--test','tests/rw_rt_interactive_reblur_s90.test.mjs']);
if(js.error||js.status!==0)process.exit(1);
runPortableCppQa({root,source:'engine/rw_kernel_gpu/backends/rt_beauty/tests/rt_interactive_modes_s90_portable.cpp',label:'S20F90 Interactive REBLUR'});
console.log('[PASS] S20F90 source-only REBLUR gate; RTX runtime NOT attested');
