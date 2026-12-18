/** Timestamp the existing, authoritative Windows PREPARE route. No build decisions here. */
import {spawn} from 'node:child_process';
import {mkdirSync,createWriteStream,writeFileSync} from 'node:fs';
import {join,resolve,dirname} from 'node:path';
import {fileURLToPath} from 'node:url';
import {performance} from 'node:perf_hooks';
import {TextDecoder} from 'node:util';
import {batchInvocation} from './bpo_run_logged.mjs';
const root=resolve(dirname(fileURLToPath(import.meta.url)),'..');
const permitted=new Set(['--build','--incremental-build','--legacy-build','--release','--dev','--verify-only','--offline','--raster-only','--native-only','--with-oidn','--no-pause']);
export function profileArguments(args){
 const normalized=args.map(a=>a.toLowerCase()); // match the case-insensitive BAT flags
 if(normalized.some(a=>!permitted.has(a)))throw Error('PROFILE_PREPARE_UNKNOWN_ARGUMENT');
 return [...new Set([...normalized,'--no-pause'])];
}
// The BAT delegates to this logger once; the child always executes the same
// authoritative route, with no second pause. No build policy is decided here.
export function profileChildEnvironment(env=process.env){return {...env,RW_BD_PROFILE_CHILD:'1'};}
export function stageLabel(line){
 const s=line.trim();
 if(/^\[\d+\/7\]/.test(s))return s;
 if(/^\[BUILD\] (?:SMART DEV|LEGACY DEV|STRICT RELEASE|EXACT_RUNTIME_REUSE|PREPARING_CURRENT_SOURCE)/.test(s))return s;
 if(/^\[INFO\] (?:BUILD_[12]:|RW_BUILD_TOOLCHAIN |RT_PROD_[1-5]_|RT_PROD_[1-5]:|FINAL_OIDN_)/.test(s))return s;
 if(/^\[RUST\] (?:Refreshing|Checking)/.test(s))return s;
 if(/^\[DEV\] RT_PROD_4_|^\[RELEASE\] RT_PROD_4_/.test(s))return s;
 if(/^\[PASS\] (?:PREPARE_PRODUCTION_RUNTIME_VERIFIED|RW_KERNEL_MAX_PILOT_READY)/.test(s))return s;
 return null;
}
export function timeline(events,totalMs){
 return events.map((e,i)=>({...e,untilNextMs:Math.max(0,Math.round((events[i+1]?.elapsedMs??totalMs)-e.elapsedMs))}));
}
// Preserve native stdout/stderr bytes separately; decode UTF-8 first, then the
// explicitly selected Windows console fallback. This does not claim the actual
// original code page of every external compiler message.
export function decodeBuildLine(bytes,encoding='ibm866'){
 try{return new TextDecoder('utf-8',{fatal:true}).decode(bytes);}catch{return new TextDecoder(encoding).decode(bytes);}
}
export function observeByteLines(stream,onLine){
 let pending=Buffer.alloc(0);
 stream.on('data',data=>{pending=Buffer.concat([pending,data]);let i;while((i=pending.indexOf(10))>=0){let row=pending.subarray(0,i);if(row.at(-1)===13)row=row.subarray(0,-1);onLine(row);pending=pending.subarray(i+1);}});
 stream.on('end',()=>{if(pending.length)onLine(pending);});
}
export function reportedTiming(line){
 const s=line.trim();
 if(/^\[BPO\] END .*elapsed=/.test(s)||/^\[RT DXC (?:DONE|CACHE HIT)\].*ms=/.test(s)||/^\[BD NATIVE (?:KEY|CACHE HIT|BASE DONE)\].*ms=/.test(s)||/^\[PASS\] (?:RT_DXC|BPO_COMMON_DXC).*duration=/.test(s)||/^Finished .*target\(s\) in /.test(s))return s;
 return null;
}
async function profile(args){
 const flags=profileArguments(args);
 if(process.platform!=='win32')throw Error('PROFILE_PREPARE_WINDOWS_REQUIRED');
 const dir=join(root,'logs','build_profile');mkdirSync(dir,{recursive:true});
 const stamp=new Date().toISOString().replace(/[:.]/g,'-')+'-'+process.pid;
 const logPath=join(dir,stamp+'.log'),reportPath=join(dir,stamp+'.json');
 const log=createWriteStream(logPath,{flags:'wx'}),events=[],timings=[],start=performance.now(),startedAt=new Date().toISOString();
 const fallbackEncoding=process.env.RW_BD_CONSOLE_ENCODING||'ibm866';new TextDecoder(fallbackEncoding);
 const raw={stdout:createWriteStream(join(dir,stamp+'.stdout.bin'),{flags:'wx'}),stderr:createWriteStream(join(dir,stamp+'.stderr.bin'),{flags:'wx'})};
 const invocation=batchInvocation(join(root,'PREPARE_FOR_RW_PILOT.bat'),flags);
 // The source route retains all its own checks and exit semantics.
 const child=spawn(invocation.cmd,invocation.args,{cwd:root,env:profileChildEnvironment(),windowsVerbatimArguments:invocation.windowsVerbatimArguments,windowsHide:true,stdio:['ignore','pipe','pipe']});
 let spawnError=null;
 for(const [stream,dest,kind] of [[child.stdout,process.stdout,'stdout'],[child.stderr,process.stderr,'stderr']]){
  stream.on('data',data=>raw[kind].write(data));
  observeByteLines(stream,bytes=>{const line=decodeBuildLine(bytes,fallbackEncoding);const elapsedMs=Math.round(performance.now()-start);dest.write(line+'\n');log.write(`[${elapsedMs} ms ${kind}] ${line}\n`);const label=stageLabel(line);if(label)events.push({elapsedMs,label,stream:kind});const timing=reportedTiming(line);if(timing)timings.push({observedMs:elapsedMs,stream:kind,message:timing});});
 }
 child.on('error',e=>{spawnError=String(e);log.write('[SPAWN ERROR] '+spawnError+'\n');});
 const result=await new Promise(done=>child.once('close',(code,signal)=>done({code,signal})));
 const elapsedMs=Math.round(performance.now()-start),exitCode=result.code??127;
 await Promise.all([log,...Object.values(raw)].map(output=>new Promise(done=>output.end(done))));
 writeFileSync(reportPath,JSON.stringify({contract:'rw.build.profile/2',startedAt,args:flags,exitCode,signal:result.signal,spawnError,elapsedMs,stageMarkers:timeline(events,elapsedMs),reportedTimings:timings,rawStreams:{stdout:stamp+'.stdout.bin',stderr:stamp+'.stderr.bin'},fallbackEncoding,note:'Durations are intervals between visible markers, not exclusive compiler CPU timings. See native logs for nested subprocesses.'},null,2)+'\n');
 console.log(`[PROFILE] exit=${exitCode} elapsed=${elapsedMs} ms\n[PROFILE] ${logPath}\n[PROFILE] ${reportPath}`);
 return exitCode;
}
if(process.argv[1]&&resolve(process.argv[1])===fileURLToPath(import.meta.url)){
 try{process.exitCode=await profile(process.argv.slice(2));}catch(e){console.error('[FAIL] '+e.message);process.exitCode=1;}
}
