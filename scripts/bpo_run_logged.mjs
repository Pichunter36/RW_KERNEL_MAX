/** Live stdout+stderr relay with heartbeat and exact child exit code.
 * Works for RT production batch and GPU smoke without weakening acceptance.
 */
import {createWriteStream,mkdirSync} from 'node:fs';
import {dirname,resolve} from 'node:path';
import {spawn} from 'node:child_process';
import {fileURLToPath} from 'node:url';
import {performance} from 'node:perf_hooks';
/** Build cmd.exe batch command without Node's C-runtime quote escaping.
 * cmd.exe does NOT interpret backslash-escaped quotes (\") as C argv quotes.
 * The previous spawn('/d','/s','/c',`call "path"`) generated \" for nested
 * quoting and Windows attempted to execute a literal quoted pathname.
 */
export function batchInvocation(exe,args=[]){
 const quote=value=>{
  if(typeof value!=='string'||/[\r\n"]/.test(value)||value.length===0)
   throw Error('BPO_BATCH_UNSAFE_ARGUMENT');
  return `"${value}"`;
 };
 return {cmd:'cmd.exe',args:['/d','/s','/c',`call ${quote(exe)}${args.map(a=>' '+quote(a)).join('')}`],windowsVerbatimArguments:true};
}
export async function runLogged(cmd,args,logPath,{heartbeatMs=15000,cwd,env,windowsVerbatimArguments=false}={}){
 mkdirSync(dirname(logPath),{recursive:true});
 const log=createWriteStream(logPath,{flags:'w'}),started=performance.now();
 console.log(`[BPO] START ${cmd} ${args.join(' ')}`);
 let child,finished=false;
 const timer=setInterval(()=>{
  if(!finished)console.log(`[BPO] RUNNING ${cmd} elapsed=${((performance.now()-started)/1000).toFixed(0)}s pid=${child?.pid||'?'}`);
 },heartbeatMs);timer.unref();
 const code=await new Promise(resolveCode=>{
  child=spawn(cmd,args,{windowsHide:true,windowsVerbatimArguments,cwd,env:env||process.env,stdio:['ignore','pipe','pipe']});
  for(const [stream,dest] of [[child.stdout,process.stdout],[child.stderr,process.stderr]]){
   stream.on('data',data=>{dest.write(data);log.write(data);});
  }
  child.once('error',error=>{const msg=`[FAIL] BPO_CHILD_START ${error.message}\n`;process.stderr.write(msg);log.write(msg);resolveCode(127);});
  child.once('close',value=>resolveCode(value??127));
 });
 finished=true;clearInterval(timer);
 await new Promise(done=>log.end(done));
 console.log(`[BPO] END ${cmd} exit=${code} elapsed=${((performance.now()-started)/1000).toFixed(1)}s log=${logPath}`);
 return code;
}
if(process.argv[1]&&resolve(process.argv[1])===fileURLToPath(import.meta.url)){
 const [kind,exe,logPath,...args]=process.argv.slice(2);
 if(!exe||!logPath||!['batch','exe'].includes(kind)){
  console.error('usage: bpo_run_logged.mjs batch|exe <path> <log> [args...]');process.exitCode=2;
 }else{
  const invocation=kind==='batch'?batchInvocation(exe,args):{cmd:exe,args,windowsVerbatimArguments:false};
  process.exitCode=await runLogged(invocation.cmd,invocation.args,logPath,{windowsVerbatimArguments:invocation.windowsVerbatimArguments});
 }
}
