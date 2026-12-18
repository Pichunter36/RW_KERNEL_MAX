/** S20F99 production Adaptive Primary-Ray AA source QA; no RTX attestation. */
import {spawnSync} from 'node:child_process';
import {resolve,dirname} from 'node:path';
import {fileURLToPath} from 'node:url';
import {runPortableCppQa} from './portable_cpp_qa.mjs';
const root=resolve(dirname(fileURLToPath(import.meta.url)),'..');
const js=spawnSync(process.execPath,['--test','tests/rw_rt_primary_aa_s20f99.test.mjs'],{cwd:root,stdio:'inherit'});
if(js.error||js.status!==0){console.error('[FAIL] S20F99_PRIMARY_JS_QA');process.exit(1);}
const native=runPortableCppQa({root,
 source:'engine/rw_kernel_gpu/backends/rt_beauty/tests/rt_int2_adaptive_primary_portable.cpp',
 label:'S20F99 AA-2 primary RELAX/REBLUR'});
console.log(`[PASS] S20F99 AA-2 primary route / UI / shader / C++ policy: ${native}; Windows RTX QA OPEN`);
