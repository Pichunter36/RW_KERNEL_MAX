/** Portable regression of the diagnostic Cargo isolation and suite routing. */
import assert from 'node:assert/strict';
import {existsSync,mkdtempSync,mkdirSync,readFileSync,rmSync,writeFileSync} from 'node:fs';
import {tmpdir} from 'node:os';
import {join,resolve,dirname} from 'node:path';
import {fileURLToPath} from 'node:url';
import {runMaterialCargo} from './run_material_native_cargo.mjs';
const root=resolve(dirname(fileURLToPath(import.meta.url)),'..');
const read=p=>readFileSync(join(root,p),'utf8');
const base=mkdtempSync(join(tmpdir(),'rw-material-native-qa-'));
try{
 const sentinel=join(base,'release','production-marker');mkdirSync(dirname(sentinel),{recursive:true});writeFileSync(sentinel,'do not touch');
 const targets=[],logs=[],calls=[],probePaths=[];
 const probeDir=join(base,'fresh-fixture');mkdirSync(probeDir);
 const fake=(command,args,options)=>{
  assert.equal(command,'cargo');assert.ok(args.includes('--release'));assert.ok(args.includes('--locked'));
  const target=args[args.indexOf('--target-dir')+1];assert.equal(options.env.CARGO_TARGET_DIR,target);assert.equal(options.env.CARGO_BUILD_BUILD_DIR,target);assert.equal(options.env.CARGO_INCREMENTAL,'0');assert.ok(existsSync(target));
  targets.push(target);calls.push(args);probePaths.push(options.env.RW_MATERIAL_EXECUTION_PROBE_DIR);return {status:calls.length===1?1:0};
 };
 assert.equal(runMaterialCargo('qa',{base,run:fake,log:s=>logs.push(s),probeDir}),false);
 assert.equal(calls.length,3);assert.deepEqual(probePaths,[probeDir,probeDir,probeDir]);assert.ok(calls.every(a=>a.includes('--no-fail-fast')));
 assert.equal(new Set(targets).size,1);assert.equal(existsSync(targets[0]),false);assert.equal(readFileSync(sentinel,'utf8'),'do not touch');
 assert.ok(logs.some(s=>s.startsWith('[FAIL] rw_texture_engine')));assert.ok(logs.some(s=>s==='[PASS] material_ir'));
 assert.equal(runMaterialCargo('perf',{base,run:fake,log:s=>logs.push(s),probeDir}),true);assert.equal(calls.length,4);assert.equal(probePaths[3],undefined);assert.notEqual(targets[0],targets[3]);assert.equal(existsSync(targets[3]),false);
 assert.deepEqual(calls[3].slice(-5),['a12_cold_cpu_ab','--','--ignored','--nocapture','--test-threads=1']);
 assert.throws(()=>runMaterialCargo('unknown',{base,run:fake}));
 assert.throws(()=>runMaterialCargo('qa',{base,run:()=>{throw Error('test exception');},log:s=>logs.push(s)}),/test exception/);
 const last=logs.filter(s=>s.startsWith('[MATERIAL_QA] FRESH_ISOLATED_TARGET ')).at(-1).slice('[MATERIAL_QA] FRESH_ISOLATED_TARGET '.length);assert.equal(existsSync(last),false);
 for(const [file,mode] of [['RUN_MATERIAL_QA.bat','qa'],['RUN_MATERIAL_PERF.bat','perf']]){
  const bat=read('scripts/'+file),call=`node scripts\\run_material_native_cargo.mjs ${mode}`;
  assert.equal(bat.split('node scripts\\verify_source_identity.mjs').length,3);assert.ok(bat.indexOf('verify_source_identity.mjs')<bat.indexOf(call));assert.ok(bat.lastIndexOf('verify_source_identity.mjs')>bat.indexOf(call));assert.doesNotMatch(bat,/^cargo test /m);
 }
 const fixture=read('engine/rw_texture_engine/tests/composite.rs').split('fn expanded_native_node_budget_is_not_reset_per_call()')[1].split('\n}')[0];
 assert.match(fixture,/0\.\.65/);assert.match(fixture,/0\.\.4/);assert.match(fixture,/json!\(\{"value":\{"value":0\.25\}\}\)/);assert.match(fixture,/"PT_BUDGET"/);
 assert.match(read('scripts/RUN_MATERIAL_QA.bat'),/if not defined RW_MATERIAL_EXECUTION_FIXTURE set "FAILED=1"/);
 assert.match(read('scripts/run_material_native_cargo.mjs'),/MATERIAL_QA_MISSING_EXECUTION_FIXTURE/);
 console.log('[PASS] Material diagnostic Cargo isolation, failure collection, cleanup, source checks and budget fixture shape');
}finally{rmSync(base,{recursive:true,force:true});}
