/** S20F_0A: automatic JSON test + read-only source resource census.
 * Test reporting is pinned to TAP: Node may otherwise select the human-readable
 * "ℹ tests / ℹ pass" reporter on Windows, for which the old '# tests' parser fails.
 * This preflight does not alter D3D12, shaders, or device resource ownership.
 */
import {spawnSync} from 'node:child_process';
import {writeFileSync,mkdirSync} from 'node:fs';
import {smokePaths} from './run_smoke_js_tests.mjs';
import {resolve,dirname} from 'node:path';
import {fileURLToPath} from 'node:url';
import {generateS20F0ACensus} from './s20f0a_resource_census.mjs';
const root=resolve(dirname(fileURLToPath(import.meta.url)),'..');

/** Parse complete Node test summaries, not individual test lines.
 * Supports pinned TAP (# ...) and the Windows/spec (ℹ ...) format for diagnosis.
 * A missing or internally inconsistent summary fails closed; skips are reported,
 * not automatically treated as failing tests.
 */
export function parseNodeTestSummary(output){
 const read=(key)=>{
  const escaped=key.replace(/[.*+?^${}()|[\]\\]/g,'\\$&');
  const matches=[...output.matchAll(new RegExp('(?:^|\\n)(?:#|ℹ)\\s*'+escaped+'\\s+(\\d+)(?=\\s*(?:\\r?\\n|$))','g'))];
  return matches.length ? Number(matches.at(-1)[1]) : null;
 };
 const total=read('tests'),pass=read('pass'),fail=read('fail');
 const skipped=read('skipped')??0,cancelled=read('cancelled')??0,todo=read('todo')??0;
 const countsKnown=Number.isSafeInteger(total)&&Number.isSafeInteger(pass)&&Number.isSafeInteger(fail)&&
  [skipped,cancelled,todo].every(v=>Number.isSafeInteger(v)&&v>=0);
 // Some Node releases count TODO as passed while others report it separately.
 // Both conventions are valid, but an impossible count must never be accepted.
 const counted=pass+fail+skipped+cancelled;
 const valid=countsKnown&&total>0&&pass>=0&&fail>=0&&counted<=total&&counted+todo>=total;
 return {total,pass,fail,skipped,cancelled,todo,summaryValid:valid};
}

/** Launch node:test DIRECTLY and capture that child's actual stdout.
 * Previous nesting (QA -> smoke runner -> node:test, with stdio:inherit in the
 * intermediate process) is not a portable stdout-capture contract on Windows.
 * The smoke suite list is reused verbatim; no test or acceptance is omitted.
 */
export function launchDirectSmokeTests(){
 return spawnSync(process.execPath,['--test','--test-reporter=tap',...smokePaths(root)],{
  cwd:root,encoding:'utf8',maxBuffer:32*1024*1024,stdio:['ignore','pipe','pipe']});
}

/** `executeTests` is dependency injection for fail-closed Windows regressions.
 * The release path always uses the real Node test subprocess.
 */
export function runS20F0AAutomatedQA({outputFile,executeTests=launchDirectSmokeTests}={}){
 const output=resolve(outputFile||process.argv.find(a=>a.startsWith('--out='))?.slice(6)||resolve(root,'build','s20f0a_automated_qa.json'));
 const logFile=resolve(dirname(output),'s20f0a_node_tests.tap.log');
 mkdirSync(dirname(output),{recursive:true});
 let outcome;
 try {outcome=executeTests();}
 catch(error){outcome={status:null,signal:null,stdout:'',stderr:'',error};}
 const stdout=outcome?.stdout||'',stderr=outcome?.stderr||'';
 const testsOutput=stdout+'\n'+stderr;
 writeFileSync(logFile,testsOutput,'utf8');
 const totals=parseNodeTestSummary(testsOutput);
 const reasons=[];
 if(outcome?.error)reasons.push('SMOKE_SPAWN_ERROR: '+outcome.error.message);
 if(outcome?.signal)reasons.push('SMOKE_SIGNAL: '+outcome.signal);
 if(outcome?.status!==0)reasons.push('SMOKE_EXIT_NOT_ZERO: '+String(outcome?.status));
 if(!totals.summaryValid)reasons.push('NODE_TEST_SUMMARY_INVALID');
 if(totals.fail!==0)reasons.push('NODE_TEST_FAILURES: '+String(totals.fail));
 if(totals.cancelled!==0)reasons.push('NODE_TEST_CANCELLED: '+String(totals.cancelled));
 let census;
 try {census=generateS20F0ACensus();}
 catch(error){reasons.push('SOURCE_CENSUS_EXCEPTION: '+error.message);
  census={status:'FAIL',gpuRuntimeMeasured:false,measurementKind:'SOURCE_MODEL_ESTIMATE',error:error.message};}
 if(census.status!=='PASS')reasons.push('SOURCE_CENSUS_FAILED: '+(census.cases||[]).filter(x=>x.status!=='PASS').map(x=>x.id).join(','));
 const report={contract:'RW_GPU_S20F0A_AUTOMATED_QA_0.1',timestamp:new Date().toISOString(),sourceBuild:census.sourceBuild||'UNKNOWN',
  status:reasons.length===0?'PASS':'FAIL',gpuAcceptance:'NOT_RUN',errors:reasons,
  tests:{runner:'node:test',launchPolicy:'DIRECT_CHILD_CAPTURE',requestedReporter:'tap',exitCode:outcome?.status??null,signal:outcome?.signal??null,...totals,
   rawLogPath:logFile,stdoutBytes:Buffer.byteLength(stdout),stderrBytes:Buffer.byteLength(stderr),
   outputTail:stdout.slice(-3000),stderr:stderr.slice(-2000)},census};
 writeFileSync(output,JSON.stringify(report,null,2)+'\n','utf8');
 console.log(`[${report.status}] S20F_0A automated QA → ${output}; tests=${totals.total} pass=${totals.pass} skipped=${totals.skipped} fail=${totals.fail}`);
 if(reasons.length){
  console.error('[FAIL] S20F_0A automated QA reasons: '+reasons.join(' | '));
  console.error('[INFO] Full test log: '+logFile);
  // The standard release entrypoint can swallow or truncate earlier output; repeat the
  // precise diagnostic once here, not a generic RC82 wrapper error.
  const tail=(stderr||stdout).trim().split(/\r?\n/).slice(-16).join('\n');
  if(tail)console.error('[INFO] S20F_0A test output tail:\n'+tail);
 }
 return report;
}
if(process.argv[1]&&resolve(process.argv[1])===fileURLToPath(import.meta.url)){
 try { if(runS20F0AAutomatedQA().status!=='PASS')process.exitCode=1; }
 catch(error){console.error('[FAIL] S20F_0A automated QA unexpected error: '+error.message);process.exitCode=1;}
}
