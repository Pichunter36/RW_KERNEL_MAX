/** S20F91 Windows C2187/C2059 guard for source-extracted C++ compositor. */
import {spawnSync} from 'node:child_process';
import {resolve,dirname} from 'node:path';
import {fileURLToPath} from 'node:url';
const root=resolve(dirname(fileURLToPath(import.meta.url)),'..');
const r=spawnSync(process.execPath,['--test','tests/rw_s20f91_msvc_compose_expression.test.mjs'],
 {cwd:root,stdio:'inherit'});
if(r.error||r.status!==0)process.exit(1);
console.log('[PASS] S20F91 MSVC C2187/C2059 compositor syntax gate; Windows runtime not attested');
