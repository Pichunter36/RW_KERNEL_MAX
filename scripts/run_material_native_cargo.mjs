/** Diagnostic Cargo runner. A fresh, private target per invocation prevents
 * archive mtimes from reusing a previous RC's Rust library/test executable.
 * Registry downloads and the normal PREPARE target are never removed. */
import {mkdirSync,mkdtempSync,rmSync,writeFileSync,existsSync,statSync} from 'node:fs';
import {join,resolve,dirname,basename} from 'node:path';
import {fileURLToPath} from 'node:url';
import {spawnSync} from 'node:child_process';
const root=resolve(dirname(fileURLToPath(import.meta.url)),'..');
const suites={
 qa:[['rw_texture_engine',['-p','rw_texture_engine']],
     ['texture_compiler_service',['-p','rw_texture_compiler','--test','texture_compiler_service']],
     ['material_ir',['-p','rw_material_system','--test','material_ir']]],
 perf:[['A1.2 cold CPU A/B',['-p','rw_texture_compiler','--test','texture_compiler_service','a12_cold_cpu_ab','--','--ignored','--nocapture','--test-threads=1']]],
};
export function runMaterialCargo(mode,{base=process.env.CARGO_TARGET_DIR,checkout=root,run=spawnSync,log=console.log,probeDir=null}={}){
 if(!Object.hasOwn(suites,mode)||!base)throw Error('MATERIAL_QA_ARGUMENTS');
 const parent=join(resolve(base),'rw-material-native-qa-v1');
 mkdirSync(parent,{recursive:true});
 const target=mkdtempSync(join(parent,'run-'));
 let failed=false;
 try{
  log('[MATERIAL_QA] FRESH_ISOLATED_TARGET '+target);
  const env={...process.env,CARGO_TARGET_DIR:target,CARGO_BUILD_BUILD_DIR:target,CARGO_INCREMENTAL:'0'};
  // Export only from the current verified QA invocation, never an inherited path.
  delete env.RW_MATERIAL_EXECUTION_PROBE_DIR;
  if(mode==='qa'&&probeDir)env.RW_MATERIAL_EXECUTION_PROBE_DIR=probeDir;
  for(const [name,args] of suites[mode]){
   log('[SUITE] '+name);
   const result=run('cargo',['test','--release','--locked','--target-dir',target,'--manifest-path',join(checkout,'Cargo.toml'),...(mode==='qa'?['--no-fail-fast']:[]),...args],{cwd:checkout,env,stdio:'inherit',windowsHide:true});
   if(result.error||result.status!==0){failed=true;log(`[FAIL] ${name}: ${result.error?.message??result.status??result.signal}`);}
   else log('[PASS] '+name);
  }
 }finally{
  // Only the directory returned by mkdtemp in this invocation is removed.
  try{rmSync(target,{recursive:true,force:true,maxRetries:5,retryDelay:200});log('[MATERIAL_QA] PRIVATE_TARGET_REMOVED');}
  catch(e){failed=true;log('[FAIL] MATERIAL_QA_TARGET_CLEANUP '+e.message);}
 }
 return !failed;
}
if(process.argv[1]&&resolve(process.argv[1])===fileURLToPath(import.meta.url)){
 try{
  const mode=process.argv[2];
  if(mode==='qa'){
   const logs=join(root,'logs','material_perf');mkdirSync(logs,{recursive:true});
   const pointer=join(logs,'execution_fixture_path.tmp');rmSync(pointer,{force:true});
   const probeDir=mkdtempSync(join(logs,'execution-fixture-'));
   if(!runMaterialCargo(mode,{probeDir})){process.exitCode=1;}
   else if(!existsSync(join(probeDir,'execution.bin'))){throw Error('MATERIAL_QA_MISSING_EXECUTION_FIXTURE');}
   else if(!existsSync(join(probeDir,'pbr_uniform.bin'))||statSync(join(probeDir,'pbr_uniform.bin')).size!==5376){throw Error('MATERIAL_QA_MISSING_PBR_UNIFORM_FIXTURE');}
   else {writeFileSync(pointer,basename(probeDir)+'\n');console.log('[PASS] A1.5b fresh Rust execution fixture '+probeDir);}
  }else if(!runMaterialCargo(mode))process.exitCode=1;
 }
 catch(e){console.error('[FAIL] '+e.message);process.exitCode=1;}
}
