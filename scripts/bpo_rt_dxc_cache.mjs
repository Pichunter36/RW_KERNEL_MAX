/** DEV RT DXIL cache v3. Release still uses the original BAT commands.
 * A complete DXC bundle, exact include closure and flags are mandatory for reuse.
 */
import {readFileSync,existsSync,rmSync,realpathSync} from 'node:fs';
import {join,resolve,basename} from 'node:path';
import {spawnSync} from 'node:child_process';
import {fileURLToPath} from 'node:url';
import {performance} from 'node:perf_hooks';
import {release,arch} from 'node:os';
import {parsedDxcCommand} from './bpo_dxc_pool.mjs';
import {compilerBundle,resolveCompilerBundle,selectedDxc} from './rw_build_toolchain.mjs';
import {inputDigest,jobKey} from './rw_build_shader_identity.mjs';
export {inputDigest,jobKey};
export {compilerBundle,resolveCompilerBundle};
import {restoreArtifact,publishArtifact} from './bpo_verified_artifacts.mjs';
const MAX_DXIL=64*1024*1024;
export function vendorJobs(text){
 const a=text.indexOf('set "DXC_STEP=RT3C2BPathTrace"'),b=text.indexOf('rem S20D independent RW Native build.',a);
 if(a<0||b<a)throw Error('RT_DXC_MARKERS');
 const jobs=[...text.slice(a,b).matchAll(/^\s*("%DXC_EXE%"[^\r\n]*-Fo\s+"%OUT%\\([^"\\]+\.dxil)"[^\r\n]*)$/gm)].map(m=>({command:m[1].trim(),output:m[2]}));
 if(jobs.length!==13||new Set(jobs.map(j=>j.output.toLowerCase())).size!==13)throw Error('RT_DXC_JOB_MANIFEST');
 return jobs;
}
/** Hash complete local include trees and compiler bundle. Paths stay in the
 * key (conservative for compiler path-dependent output); -Fo alone is normalized.
 * Missing inputs disable reuse, never compilation. */
function compilerCandidates(exe,env){
 const list=[];if(existsSync(exe))list.push(resolve(exe));
 const r=spawnSync('where.exe',[basename(exe)],{encoding:'utf8',windowsHide:true});
 if(r.status===0)list.push(...r.stdout.split(/\r?\n/).filter(Boolean).map(p=>p.trim()).filter(existsSync).map(p=>resolve(p)));
 if(env.WindowsSdkDir&&env.WindowsSDKVersion){const sdk=join(env.WindowsSdkDir,'bin',env.WindowsSDKVersion,'x64','dxc.exe');if(existsSync(sdk))list.push(resolve(sdk));}
 return [...new Set(list.map(p=>realpathSync(p)))];
}
function valid(bytes){return bytes.length>=32&&bytes.subarray(0,4).toString('ascii')==='DXBC';}
export function runJobs({jobs,outDir,cacheDir,digest,env,launch,verifyInputs=()=>true}){
 let hits=0,compiled=0;const start=performance.now();
 for(const job of jobs){
  const t0=performance.now(),parsed=parsedDxcCommand(job.command,env),dest=join(outDir,job.output);
  const key=jobKey(digest,parsed,job.output);const spec={root:cacheDir,key,ext:'dxil',maxBytes:MAX_DXIL,valid};
  rmSync(dest,{force:true});
  if(digest&&cacheDir){const result=restoreArtifact({...spec,dest});if(result.hit){hits++;console.log(`[RT DXC CACHE HIT] ${job.output} bytes=${result.bytes} ms=${Math.round(performance.now()-t0)}`);continue;}console.log(`[RT DXC CACHE MISS] ${job.output} reason=${result.reason}`);rmSync(dest,{force:true});}
  console.log('[RT DXC] '+job.output);const status=launch(parsed);
  if(status!==0){rmSync(dest,{force:true});throw Error('RT_DXC_FAILED '+job.output+' exit='+status);}
  if(!existsSync(dest)||!valid(readFileSync(dest)))throw Error('RT_DXC_OUTPUT_INVALID '+job.output);
  compiled++;
  if(digest&&cacheDir){if(!verifyInputs())throw Error('RT_DXC_INPUTS_CHANGED_DURING_BUILD');const result=publishArtifact({...spec,source:dest});console.log(result.stored?`[RT DXC CACHE STORED] ${job.output} bytes=${result.bytes}`:`[RT DXC CACHE WRITE_FAILED] ${job.output} reason=${result.reason}`);}
  console.log(`[RT DXC DONE] ${job.output} ms=${Math.round(performance.now()-t0)}`);
 }
 if(digest&&!verifyInputs())throw Error('RT_DXC_INPUTS_CHANGED_DURING_BUILD');
 console.log(`[PASS] RT_DXC ${jobs.length}/${jobs.length} cacheHits=${hits} compiled=${compiled} duration=${((performance.now()-start)/1000).toFixed(1)}s`);return {hits,compiled};
}
if(process.argv[1]&&resolve(process.argv[1])===fileURLToPath(import.meta.url)){
 try{
  const [bat,outDir]=process.argv.slice(2),env={...process.env};if(!bat||!outDir||!env.SRC||!env.RW_NRD_SHADER_DIR)throw Error('RT_DXC_ENV');
  const selected=selectedDxc(env);
  const candidates=selected?[]:compilerCandidates(env.DXC_EXE||'dxc.exe',env);if(!selected&&!candidates.length)throw Error('RT_DXC_COMPILER_NOT_FOUND');
  const selectedSdk=env.WindowsSdkDir&&env.WindowsSDKVersion?join(env.WindowsSdkDir,'bin',env.WindowsSDKVersion,'x64','dxc.exe'):null;
  const bundle=selected||resolveCompilerBundle(candidates[0],candidates,env.RW_BPO_RT_DXC_TOOL_DIR||null,selectedSdk&&existsSync(selectedSdk)?realpathSync(selectedSdk):null);
  console.log(`[RT DXC TOOLCHAIN] ${bundle.reason} exe=${bundle.exe}`);
  for(const p of bundle.files)console.log(`[RT DXC TOOL INPUT] ${existsSync(p)?'FOUND':'MISSING'} ${p}`);
  const roots=[resolve(env.SRC),resolve(env.SRC,'../dxr'),resolve(env.SRC,'../rt_beauty'),resolve(env.RW_NRD_SHADER_DIR,'..'),resolve(outDir)];
  const base=env.RW_BPO_RT_DXC_CACHE_DIR||(env.RW_BUILD_STORE||env.LOCALAPPDATA?join(env.RW_BUILD_STORE||join(env.LOCALAPPDATA,'RW_BUILD'),'artifacts','dxil','rt'):null),cacheDir=base&&join(base,'v3');
  const toolContext={os:release(),arch:arch(),path:env.PATH||env.Path||'',systemRoot:env.SystemRoot||'',sdk:env.WindowsSDKVersion||''};
  const compute=()=>inputDigest({roots,compilerFiles:bundle.files,toolContext,onDisabled:reason=>console.warn('[RT DXC CACHE DISABLED] '+reason)});
  let digest=null;try{if(cacheDir)digest=compute();else console.warn('[RT DXC CACHE DISABLED] NO_CACHE_ROOT');}catch(e){console.warn('[RT DXC CACHE DISABLED] '+e.message);}
  if(digest)console.log(`[RT DXC CACHE ENABLED] digest=${digest} root=${cacheDir}`);
  env.DXC_EXE=bundle.exe;
  runJobs({jobs:vendorJobs(readFileSync(bat,'utf8')),outDir,cacheDir,digest,env,verifyInputs:()=>compute()===digest,launch:({exe,args})=>{
   const r=spawnSync(exe,args,{cwd:outDir,env,stdio:'inherit',windowsHide:true});return r.status??127;
  }});
 }catch(e){console.error('[FAIL] '+e.message);process.exitCode=1;}
}
