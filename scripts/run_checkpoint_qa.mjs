/** One cumulative Windows checkpoint. No acceptance promotion or source re-pin.
 * Existing authoritative suite commands remain unchanged. The aggregate log
 * includes every stage's raw output and the separately-written PCS evidence.
 */
import {appendFileSync,readFileSync,writeFileSync,mkdirSync,statSync,existsSync,mkdtempSync,rmSync,openSync,readSync,closeSync} from 'node:fs';
import {resolve,dirname,join} from 'node:path';
import {fileURLToPath} from 'node:url';
import {createHash} from 'node:crypto';
import {runLogged,batchInvocation} from './bpo_run_logged.mjs';
const root=resolve(dirname(fileURLToPath(import.meta.url)),'..');
const node=(id,...args)=>({id,exe:process.execPath,args});
const cargo=(id,args,requireTests=false)=>({id,exe:'cargo',args,requireTests});
const bat=(id,path,extra={})=>({id,batch:path,args:['--no-pause'],...extra});
const fullSteps=()=>[
 node('source_identity','scripts/verify_source_identity.mjs'),
 node('pcs_graph_census','scripts/verify_pcs_graph_census.mjs'),
 node('property_census','scripts/verify_property_capability_census.mjs'),
 node('initial_pinned_lock','scripts/verify_pinned_cargo_lock.mjs','--phase=checkpoint-before'),
 // Early real compiler evidence before expensive source/portable QA.
 cargo('cargo_all_targets',['check','--locked','-p','rw_expression_core','-p','rw_texture_engine','-p','rw_kernel','-p','rw_kernel_gpu','-p','rw_material_system','-p','rw_texture_compiler','-p','rw_kernel_max','--all-targets']),
 cargo('cargo_native_feature',['check','--locked','-p','rw_kernel_max','--all-targets','--features','native-composition-wry']),
 // Full preflight already runs the complete registered JS suite.
 node('full_source_preflight','scripts/run_source_preflight.mjs','--full'),
 cargo('gpu_packet_native',['test','--locked','-p','rw_kernel_gpu','--test','compiled_material_packet'],true),
 cargo('gpu_photometric_native',['test','--locked','-p','rw_kernel_gpu','photometric_emitters'],true),
 bat('pcs_native','scripts\\RUN_PCS_NATIVE_QA.bat',{attachments:['logs/pcs_native/NATIVE_QA.log','logs/pcs_native/NATIVE_QA_SUMMARY.json']}),
 bat('prepare_pilot','PREPARE_FOR_RW_PILOT.bat'),
 node('render_frame_smoke','scripts/run_clos_frame_smoke.mjs'),
 bat('material_native_hardware','scripts\\RUN_MATERIAL_QA.bat'),
 node('final_source_identity','scripts/verify_source_identity.mjs'),
 node('final_pinned_lock','scripts/verify_pinned_cargo_lock.mjs','--phase=checkpoint-after'),
];
// Full retains every historical gate. Integration relies on the actual PREPARE
// build and a narrow hardware scene proof, not duplicate cold Cargo builds.
export const checkpointSteps=(mode='full')=>{
 const all=fullSteps();
 if(mode==='full')return all;
 if(mode!=='integration'&&mode!=='gas'&&mode!=='targeted')throw Error('UNKNOWN_CHECKPOINT_MODE');
 const fast=all.filter(s=>['source_identity','pcs_graph_census','property_census','initial_pinned_lock','prepare_pilot','render_frame_smoke','final_source_identity','final_pinned_lock'].includes(s.id));
 if(mode==='targeted')return fast.map(s=>s.id==='render_frame_smoke'?{...s,args:[...s.args,'--gas','--targeted']}:s);
 if(mode==='gas')return fast.map(s=>s.id==='render_frame_smoke'?{...s,args:[...s.args,'--gas']}:s);
 return fast;
};
function runtimeTail(path){
 let fd;try{fd=openSync(path,'r');const n=statSync(path).size;const b=Buffer.alloc(Math.min(n,16384));readSync(fd,b,0,b.length,n-b.length);return b.toString('utf8');}catch{return '[UNAVAILABLE]';}finally{if(fd!==undefined)closeSync(fd);}
}
export function cargoTestsActuallyRan(raw){
 const results=[...String(raw).matchAll(/^test result: (ok|FAILED)\. (\d+) passed; (\d+) failed; (\d+) ignored;/gm)];
 return results.length>0&&results.every(r=>r[1]==='ok'&&Number(r[3])===0)&&results.some(r=>Number(r[2])>0);
}
// Keep exact evidence in per-stage logs. The owner-facing summary is not a
// replacement for raw failure evidence or a claim that omitted tests ran.
export function compactEvidence(raw){
 const lines=String(raw).split(/\r?\n/);const keep=lines.filter(s=>!/^\[PASS\] RC83_RT3D_SHARED_GPU_DISPATCH;/.test(s)&&(/^(?:\[(?:PASS|FAIL|ERROR|WARN|NOT RUN|SKIP|RECOVERY(?: PASS| FAIL| START)?|GAS(?: PASS| FAIL)|GAS AOV PASS|GAS SECONDARY PASS|GAS CROSS PASS|GGX MS GPU FURNACE|GGX MS GPU PARITY|GGX MS FINAL FENCED|FINAL SURFACE SAMPLES|FINAL FUZZ EDIT|PRODUCTION SSS|FINAL MIXED ORDINARY|SSS HDR|FINAL SSS HDR|FINAL SSS PARITY|FINAL OPTICAL ADAPTIVE(?: PARITY)?|SSS FAIL|FUZZ VIEW EDIT|FUZZ VIEW FENCED|RAW EVIDENCE|GPU DRED|GPU FENCE|FINAL WIDTH TANGENT EDIT|FINAL SURFACE EDIT|GENERAL SURFACE A\/B|REFLECTION (?:ACTUAL AOV|RECEIVER|RAW STATUS)|FINAL .*FAIL)\]|test result:|warning:|error(?:\[|:)|fatal error)/.test(s)));
 return [...new Set(keep)].join('\n')||'[NO SUMMARY MARKERS; see raw stage log]';
}
const fingerprint=p=>{try{const s=statSync(p);return `${s.mtimeMs}:${s.size}:${s.ino}`;}catch{return null;}};
export async function runCheckpoint({base=root,mode='full',steps=checkpointSteps(mode),runner=runLogged,output=console.log,bootstrapLog=null,bootstrapFailed=false,cargoBase=null}={}){
 const identity=JSON.parse(readFileSync(join(base,'SOURCE_IDENTITY.json'),'utf8'));
 const runId=new Date().toISOString().replace(/[:.]/g,'-')+'_'+process.pid;
 const logdir=join(base,'logs','checkpoint',runId);mkdirSync(logdir,{recursive:true});
 const log=join(logdir,'CHECKPOINT.log');
 const append=s=>appendFileSync(log,s+'\n');
 const emit=s=>{append(s);output(s);};
 writeFileSync(log,`RW_KERNEL_MAX CUMULATIVE CHECKPOINT QA\nBUILD ${identity.build}\nMODE ${mode}\nUTC ${new Date().toISOString()}\n`);
 output('Send this single log: '+log);
 if(bootstrapLog){
  append('[BEGIN MSVC BOOTSTRAP]');append(readFileSync(bootstrapLog,'utf8'));append('[END MSVC BOOTSTRAP]');
 }
 if(bootstrapFailed)emit('[FAIL] MSVC bootstrap');
 let failed=bootstrapFailed;
 // A source archive may preserve old mtimes. Cargo's normal target cannot be
 // trusted as compiler evidence after replacing a checkout. Only direct Cargo
 // stages use this private directory; PREPARE and nested QA own their caches.
 let isolated=null;
 try{
 if(!failed&&cargoBase&&steps.some(s=>s.exe==='cargo')){
  const parent=join(resolve(cargoBase),'rw-checkpoint-direct-qa');mkdirSync(parent,{recursive:true});
  isolated=mkdtempSync(join(parent,'run-'));emit('[QA] Fresh isolated direct Cargo target: '+isolated);
 }
 for(const step of steps){
  if(failed){emit('[NOT RUN] '+step.id+' — preceding gate failed');continue;}
  const invocation=step.batch?batchInvocation(step.batch,step.args):{cmd:step.exe,args:step.args,windowsVerbatimArguments:false};
  const direct=isolated&&step.exe==='cargo';
  if(direct)invocation.args=[...invocation.args,'--target-dir',isolated,'--manifest-path',join(base,'Cargo.toml')];
  const stagePath=join(logdir,step.id+'.log');
  const attachments=(step.attachments??[]).map(rel=>({rel,path:join(base,rel),before:fingerprint(join(base,rel))}));
  emit(`\n[START] ${step.id} ${invocation.cmd} ${invocation.args.join(' ')}`);
  const started=Date.now();let code=127;
  try{code=await runner(invocation.cmd,invocation.args,stagePath,{cwd:base,env:{...process.env,RW_GPU_GAS_CANDIDATE_BUILD:(mode==='gas'||mode==='targeted')?'1':'0',...(direct?{CARGO_TARGET_DIR:isolated,CARGO_BUILD_BUILD_DIR:isolated,CARGO_INCREMENTAL:'0'}:{}),...(step.id==='full_source_preflight'&&process.platform==='win32'?{CXX:'cl.exe'}:{}),CARGO_TERM_COLOR:'never',CARGO_TERM_PROGRESS_WHEN:'never'},windowsVerbatimArguments:invocation.windowsVerbatimArguments});}
  catch(e){emit('[ERROR] '+String(e));}
  const raw=existsSync(stagePath)?readFileSync(stagePath,'utf8'):'';
  if(mode==='targeted'){const bytes=existsSync(stagePath)?readFileSync(stagePath):Buffer.alloc(0);append(`[RAW EVIDENCE] ${step.id}.log bytes=${bytes.length} sha256=${createHash('sha256').update(bytes).digest('hex')}`);append(code===0?compactEvidence(raw):(raw||'[NO STAGE OUTPUT]'));}else append(raw||'[NO STAGE OUTPUT]');
  for(const a of attachments){const after=fingerprint(a.path);if(after&&after!==a.before){append(`[BEGIN ${a.rel}]`);append(readFileSync(a.path,'utf8'));append(`[END ${a.rel}]`);}else{emit('[MISSING FRESH EVIDENCE] '+a.rel);if(code===0)code=1;}}
  if(code===0&&step.requireTests&&!cargoTestsActuallyRan(raw)){emit('[ERROR] ZERO_OR_UNVERIFIED_NATIVE_TESTS');code=1;}
  emit(`[${code===0?'PASS':'FAIL'}] ${step.id} exit=${code} elapsed_ms=${Date.now()-started}`);failed=code!==0;
 }
 }catch(e){emit('[FAIL] CHECKPOINT_TARGET '+String(e));failed=true;}finally{
  if(isolated){try{rmSync(isolated,{recursive:true,force:true,maxRetries:5,retryDelay:200});emit('[QA] Private direct Cargo target removed');}catch(e){emit('[FAIL] CHECKPOINT_TARGET_CLEANUP '+String(e));failed=true;}}
 }
 if(mode==='integration'||mode==='gas'||mode==='targeted')for(const step of fullSteps())if(!steps.some(s=>s.id===step.id))emit('[NOT RUN] '+step.id+' — full qualification only');
 if(failed&&process.env.LOCALAPPDATA){for(const file of ['runtime.previous.log','runtime.log']){append('[BEGIN GPU TELEMETRY TAIL '+file+' — may include prior sessions]');append(runtimeTail(join(process.env.LOCALAPPDATA,'RW_KERNEL_GPU','logs',file)));append('[END GPU TELEMETRY TAIL]');}}
 emit(failed?'[FAIL] CHECKPOINT INCOMPLETE':mode==='full'?'[PASS] AUTOMATED CHECKPOINT COMPLETE':mode==='gas'?'[PASS] GAS ENGINEERING CHECKPOINT COMPLETE':mode==='targeted'?'[PASS] TARGETED ENGINEERING CHECKPOINT COMPLETE':'[PASS] INTEGRATION CHECKPOINT COMPLETE');
 emit('Manual ordinary Pilot launch, authoring UI, visual/scene acceptance and final GPU qualification remain separate. No formal case promotion.');
 output('Send this single log: '+log);return {ok:!failed,log};
}
if(process.argv[1]&&resolve(process.argv[1])===fileURLToPath(import.meta.url)){
 const mode=process.argv.includes('--targeted')?'targeted':process.argv.includes('--gas')?'gas':process.argv.includes('--full')?'full':'integration';
 if(['--gas','--targeted','--full'].filter(x=>process.argv.includes(x)).length>1)throw Error('GAS_ENGINEERING_CHECKPOINT_DEV_ONLY');
 if(process.argv.includes('--plan')){console.log(JSON.stringify(checkpointSteps(mode),null,2));}
 else if(process.argv.includes('--bootstrap-failed')){try{await runCheckpoint({mode,bootstrapLog:process.env.RW_CHECKPOINT_BOOTSTRAP_LOG,bootstrapFailed:true});}catch(e){console.error('[FAIL] '+String(e));}process.exitCode=1;}
 else if(process.platform!=='win32'||!process.env.CARGO_TARGET_DIR||process.env.VSCMD_ARG_TGT_ARCH?.toLowerCase()!=='x64'){console.error('[FAIL] Run RUN_CHECKPOINT_QA.bat in a Windows x64 MSVC environment.');process.exitCode=1;}
 else {try{const r=await runCheckpoint({mode,bootstrapLog:process.env.RW_CHECKPOINT_BOOTSTRAP_LOG,cargoBase:process.env.CARGO_TARGET_DIR});if(!r.ok)process.exitCode=1;}catch(e){console.error('[FAIL] '+String(e));process.exitCode=1;}}
}
