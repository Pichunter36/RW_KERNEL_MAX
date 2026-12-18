/** Production integration suite: active renderer/host contracts only. */
import {existsSync,readdirSync} from 'node:fs';
import {resolve,dirname} from 'node:path';
import {fileURLToPath} from 'node:url';
import {spawnSync} from 'node:child_process';
import {jsReleaseSuites,jsDevSuites} from './qa_js_registry.mjs';
const root=resolve(dirname(fileURLToPath(import.meta.url)),'..');
// One canonical registration per active suite; keep public exports for QA callers.
export const SMOKE_TESTS=jsReleaseSuites;
export const DEV_SMOKE_TESTS=jsDevSuites;
export function smokePaths(base=root,{dev=false}={}){

 const files=(dev?DEV_SMOKE_TESTS:SMOKE_TESTS).map(name=>resolve(base,'tests',name));
 for(const path of files)if(!existsSync(path))throw Error('SMOKE_TEST_MISSING: '+path);
 if(new Set(files).size!==files.length)throw Error('DUPLICATE_SMOKE_TEST');
 if(!dev){const discovered=readdirSync(resolve(base,'tests')).filter(x=>x.endsWith('.test.mjs')).sort();
  const registered=[...SMOKE_TESTS].sort();
  if(JSON.stringify(discovered)!==JSON.stringify(registered))throw Error('FULL_SMOKE_REGISTRY_COVERAGE_MISMATCH');
 }
 return files;
}
if(process.argv[1]&&resolve(process.argv[1])===fileURLToPath(import.meta.url)){
 const dev=process.argv.includes('--dev');
 const files=smokePaths(root,{dev});
 const tap=process.argv.includes('--tap');
 // S207: the 52 retired assertions were removed, not skipped at runtime.
 console.log('[SMOKE JS] '+(dev?'DEV essential':'FULL active release')+' suites: '+files.length);
 const res=spawnSync(process.execPath,['--test',...(tap?['--test-reporter=tap']:dev?['--test-reporter=dot']:[]),...files],{cwd:root,stdio:'inherit'});
 if(res.error)throw res.error;
 process.exitCode=res.status??1;
}
