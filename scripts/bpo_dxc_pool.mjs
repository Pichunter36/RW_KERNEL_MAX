/** BPO-1: bounded parallel execution of the 45 existing common DXC jobs.
 * Source of truth is build_raster.bat; keep legacy serial commands as fallback.
 */
import {readFileSync,statSync,existsSync,rmSync} from 'node:fs';
import {resolve,join,dirname} from 'node:path';
import {spawn} from 'node:child_process';
import {performance} from 'node:perf_hooks';
export const EXPECTED_COMMON_DXC=45;
export function commonDxilJobs(batchText){
 const start=batchText.indexOf('set "DXC_STEP=VSMain"');
 const end=batchText.lastIndexOf(':bpo_rt_shader_begin');
 if(start<0||end<start)throw Error('BPO_DXC_BAT_MARKERS_MISSING');
 const lines=batchText.slice(start,end).split(/\r?\n/);
 const jobs=[];
 for(const raw of lines){
  const cmd=raw.trim();
  if(!/^"%DXC_EXE%"\s+/i.test(cmd))continue;
  const m=cmd.match(/-Fo\s+"%OUT%\\([^"\\]+\.dxil)"/i);
  if(!m)throw Error('BPO_DXC_UNKNOWN_OUTPUT: '+cmd);
  jobs.push({command:cmd,output:m[1]});
 }
 if(jobs.length!==EXPECTED_COMMON_DXC)throw Error(`BPO_DXC_JOB_COUNT ${jobs.length}!=${EXPECTED_COMMON_DXC}`);
 if(new Set(jobs.map(x=>x.output.toLowerCase())).size!==jobs.length)throw Error('BPO_DXC_DUPLICATE_OUTPUT');
 return jobs;
}
/** Expand only known batch variables, do not let cmd.exe reinterpret shader flags. */
export function parsedDxcCommand(command,env){
 const tokens=command.match(/"[^"\r\n]*"|[^\s"]+/g);
 if(!tokens?.length||tokens[0]!=='"%DXC_EXE%"')throw Error('BPO_DXC_COMMAND_INVALID');
 const result=tokens.map(token=>{
  const unquoted=token.startsWith('"')?token.slice(1,-1):token;
  const expanded=unquoted.replace(/%([A-Za-z_][A-Za-z0-9_]*)%/g,(_whole,key)=>{
   const v=env[key];if(!v)throw Error('BPO_DXC_ENV_MISSING '+key);return v;
  });
  if(/%[A-Za-z_][A-Za-z0-9_]*%/.test(expanded))throw Error('BPO_DXC_ENV_UNEXPANDED');
  return expanded;
 });
 return {exe:result[0],args:result.slice(1)};
}
export function jobLimit(value){
 const n=value===undefined||value===''?3:Number(value);
 if(!Number.isInteger(n)||n<1||n>4)throw Error('RW_BPO_DXC_JOBS_MUST_BE_1_TO_4');
 return n;
}
export async function runPool({batchPath,outDir,limit=3,launch,cache=null,validateOutput=null}){
 const jobs=commonDxilJobs(readFileSync(batchPath,'utf8'));
 const t0=performance.now();let next=0,done=0,failed=false,firstError='',cacheHits=0;
 console.log(`[BPO] COMMON_DXC start jobs=${jobs.length} parallel=${limit}`);
 const pending=[];
 const worker=async()=>{
  while(next<jobs.length&&!failed){
   const job=jobs[next++];const started=performance.now();
   console.log(`[DXC] START ${job.output}`);
   if(cache?.restore(job)){
    done++;cacheHits++;console.log(`[CACHE HIT] ${done}/${jobs.length} ${job.output}`);continue;
   }
   rmSync(resolve(outDir,job.output),{force:true});
   let result;
   try{result=await launch(job);}catch(err){result={code:127,output:String(err)};}
   const elapsed=((performance.now()-started)/1000).toFixed(1);
   if(result.code!==0){failed=true;firstError ||= `${job.output} exit=${result.code}`;
    console.error(`[FAIL] DXC ${job.output} ${elapsed}s exit=${result.code}\n${result.output??''}`);}
   else{
    const file=resolve(outDir,job.output);
    if(!existsSync(file)||statSync(file).size===0||(validateOutput&&!validateOutput(readFileSync(file)))){failed=true;firstError ||= `DXC_OUTPUT_MISSING ${job.output}`;
     console.error(`[FAIL] DXC_OUTPUT_MISSING ${job.output}`);}
    else {done++;if(cache)pending.push(job);console.log(`[DXC] PASS ${done}/${jobs.length} ${job.output} ${elapsed}s`);}
   }
  }
 };
 await Promise.all(Array.from({length:Math.min(limit,jobs.length)},worker));
 if(failed)throw Error('BPO_DXC_POOL_FAILED: '+firstError);
 cache?.verify?.();
 for(const job of pending)cache.store(job);
 cache?.verify?.();
 console.log(`[PASS] BPO_COMMON_DXC ${done}/${jobs.length} cacheHits=${cacheHits} duration=${((performance.now()-t0)/1000).toFixed(1)}s`);
}
import {fileURLToPath} from 'node:url';
/** Common Raster cache v3: full compiler bundle and actual expanded arguments. */
import {compilerBundle,locateDxc,selectedDxc} from './rw_build_toolchain.mjs';
import {inputDigest,jobKey} from './rw_build_shader_identity.mjs';
import {restoreArtifact,publishArtifact} from './bpo_verified_artifacts.mjs';
import {release,arch} from 'node:os';
export function shaderSourceDigest(folder,compiler,{outDir,env=process.env}={}){
 if(!compiler||!existsSync(compiler))return null;
 return inputDigest({roots:[folder,...(outDir?[outDir]:[])],compilerFiles:compilerBundle(compiler),domain:'raster',toolContext:{os:release(),arch:arch(),path:env.PATH||env.Path||'',systemRoot:env.SystemRoot||'',sdk:env.WindowsSDKVersion||''},onDisabled:r=>console.warn('[RASTER DXC CACHE DISABLED] '+r)});
}
const valid=b=>b.length>=32&&b.subarray(0,4).toString('ascii')==='DXBC';
export function makeShaderCache({sourceDir,compiler,cacheDir,outDir,env={...process.env,DXC_EXE:compiler,SRC:sourceDir,DXC_INCLUDE:sourceDir,OUT:outDir}}){
 if(!cacheDir)return null;
 const compute=()=>shaderSourceDigest(sourceDir,compiler,{outDir,env});
 let digest;try{digest=compute();}catch(e){console.warn('[RASTER DXC CACHE DISABLED] '+e.message);return null;}
 if(!digest)return null;
 const spec=job=>({root:cacheDir,key:jobKey(digest,parsedDxcCommand(job.command,env),job.output),ext:'dxil',maxBytes:64*1024*1024,valid});
 const verify=()=>{if(compute()!==digest)throw Error('RASTER_DXC_INPUTS_CHANGED_DURING_BUILD');};
 return {
  restore(job){const result=restoreArtifact({...spec(job),dest:join(outDir,job.output)});if(!result.hit)console.log('[RASTER DXC CACHE MISS] '+job.output+' '+result.reason);return result.hit;},
  store(job){const result=publishArtifact({...spec(job),source:join(outDir,job.output)});if(!result.stored)console.warn('[RASTER DXC CACHE WRITE_FAILED] '+job.output+' '+result.reason);},
  verify
 };
}

if(process.argv[1]&&resolve(process.argv[1])===fileURLToPath(import.meta.url)){
 try{
  const [bat,out]=process.argv.slice(2);
  if(!bat||!out)throw Error('usage: bpo_dxc_pool.mjs <batch> <output-dir>');
  const limit=jobLimit(process.env.RW_BPO_DXC_JOBS);
  const env={...process.env};
  const launch=job=>new Promise(done=>{
   let parsed;
   try{parsed=parsedDxcCommand(job.command,env);}catch(err){done({code:127,output:String(err)});return;}
   const child=spawn(parsed.exe,parsed.args,{env,cwd:out,windowsHide:true,stdio:['ignore','pipe','pipe']});
   let log='';child.stdout.on('data',d=>{log+=d.toString();if(log.length>60000)log=log.slice(-60000);});
   child.stderr.on('data',d=>{log+=d.toString();if(log.length>60000)log=log.slice(-60000);});
   child.once('error',err=>done({code:127,output:String(err)}));
   child.once('close',code=>done({code:code??127,output:log}));
  });
  const selected=selectedDxc(env);
  const compiler=selected?.exe||locateDxc(env.DXC_EXE||'dxc.exe',env);
  if(compiler)env.DXC_EXE=compiler;
  const sourceDir=env.SRC?resolve(env.SRC):null;
  const cacheDir=env.RW_BPO_DXC_CACHE_DIR||
    (env.RW_BUILD_STORE||env.LOCALAPPDATA?join(env.RW_BUILD_STORE||join(env.LOCALAPPDATA,'RW_BUILD'),'artifacts','dxil','raster'):null);
  const cache=(env.RW_BPO_DISABLE_DXC_CACHE==='1'||!sourceDir)?null:
    makeShaderCache({sourceDir,compiler,cacheDir:cacheDir&&join(cacheDir,'v3'),outDir:out,env});
  if(cache)console.log('[BPO] Shared shader content cache enabled');
  await runPool({batchPath:bat,outDir:out,limit,launch,cache,validateOutput:valid});
 }catch(err){console.error('[FAIL] '+err.message);process.exitCode=1;}
}
