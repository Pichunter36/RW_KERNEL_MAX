/** Self-contained, outside MAX UI and Rust document. */
import {spawnSync} from 'node:child_process';
import {resolve,dirname,join} from 'node:path';
import {fileURLToPath} from 'node:url';
const root=resolve(dirname(fileURLToPath(import.meta.url)),'..');
const sdk=join(root,'sdk/rw_render_contracts_0_8');
export function runIndependentSdkTests(){
 const tests=spawnSync(process.execPath,['--test','tests/standalone.test.mjs'],{cwd:sdk,encoding:'utf8'});
 if(tests.status!==0)throw Error('RW_RENDER_SDK_STANDALONE_TEST_FAILED: '+(tests.stderr||tests.stdout));
 const demo=spawnSync(process.execPath,['examples/basic_mock.mjs'],{cwd:sdk,encoding:'utf8'});
 if(demo.status!==0||!demo.stdout.includes('[PASS]'))throw Error('RW_RENDER_SDK_STANDALONE_DEMO_FAILED: '+(demo.stderr||demo.stdout));
 return {tests:4,demo:demo.stdout.trim()};
}
if(process.argv[1]&&resolve(process.argv[1])===fileURLToPath(import.meta.url)){
 const result=runIndependentSdkTests();
 console.log('[PASS] standalone RW_RENDER_CONTRACTS SDK · '+result.tests+' tests; '+result.demo);
}
