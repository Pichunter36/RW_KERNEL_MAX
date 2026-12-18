import {runPortableCppQa} from './portable_cpp_qa.mjs';
/** S20F92 Windows-observed Interactive RELAX/REBLUR bugfix source gate. */
import {spawnSync} from 'node:child_process';
import {resolve,dirname} from 'node:path';
import {fileURLToPath} from 'node:url';
const root=resolve(dirname(fileURLToPath(import.meta.url)),'..');
const test=spawnSync(process.execPath,['--test','tests/rw_s20f92_interactive_rt_runtime_fixes.test.mjs'],
 {cwd:root,stdio:'inherit'});
if(test.error||test.status!==0)process.exit(1);
runPortableCppQa({root,source:'engine/rw_kernel_gpu/backends/rt_beauty/tests/rt_interactive_modes_s90_portable.cpp',label:'S20F92 Interactive RT policy'});
console.log('[PASS] S20F92 source-only corrected frame routes; Windows DXC/D3D12 runtime OPEN');
