/** R4: every shipped UI/build ESM is checked. DEV can reuse exact local
 * syntax receipts; strict and standalone default execute every Node check. */
import {readdirSync,readFileSync,mkdirSync,lstatSync,realpathSync,existsSync} from 'node:fs';
import {resolve,dirname,join} from 'node:path';
import {fileURLToPath} from 'node:url';
import {spawnSync,execFile} from 'node:child_process';
import {availableParallelism} from 'node:os';
import {artifactSha,atomicBytes} from './bpo_verified_artifacts.mjs';
const root=resolve(dirname(fileURLToPath(import.meta.url)),'..');
const CONTRACT='rw.build.esmSyntax/1';
const hash=x=>artifactSha(x);
const digest=x=>hash(JSON.stringify(x));
export function syntaxFiles(base=root) {
 const find=(dir)=>readdirSync(resolve(base,dir),{withFileTypes:true}).flatMap(item=>{
  const path=`${dir}/${item.name}`;
  if(item.isDirectory())return ['node_modules','target','dist','build','logs'].includes(item.name)?[]:find(path);
  return item.isFile()&&/\.(?:js|mjs)$/.test(item.name)?[path]:[];
 });
 const files=[...find('ui'),...find('scripts')].sort();
 if(!files.length)throw new Error('JS_SYNTAX_FILES_EMPTY');
 return files;
}
function packageContext(file){
 // Node's .js format depends on package scope; include even absent ancestors.
 const rows=[];let dir=dirname(file);
 while(true){const p=join(dir,'package.json');
  if(existsSync(p)){const s=lstatSync(p);if(!s.isFile()||s.isSymbolicLink())throw Error('ESM_PACKAGE_CONTEXT_UNSUPPORTED');rows.push([p,hash(readFileSync(p))]);}else rows.push([p,null]);
  const parent=dirname(dir);if(parent===dir)break;dir=parent;
 }return rows;
}
export function syntaxSnapshot(base,context){
 const files=syntaxFiles(base);const rows=Object.fromEntries(files.map(p=>{const file=resolve(base,p);return [p,digest([CONTRACT,context,file,hash(readFileSync(file)),packageContext(file)])];}));
 return rows;
}
// One receipt/session implementation for serial strict QA and bounded DEV checking.
function syntaxSession({base,store,context,report}){
 const files=syntaxFiles(base);let prior={},before=null,receipt=null;
 if(store&&context){try{before=syntaxSnapshot(base,context);receipt=join(store,digest([CONTRACT,realpathSync(base),context])+'.json');
  if(existsSync(receipt)){const s=lstatSync(receipt);if(s.isFile()&&!s.isSymbolicLink()&&s.size<=2*1024*1024){const r=JSON.parse(readFileSync(receipt,'utf8'));if(r.contract===CONTRACT&&r.context===digest(context)&&r.rows&&typeof r.rows==='object'&&!Array.isArray(r.rows)&&r.integrity===digest(r.rows))prior=r.rows;}}
 }catch(e){report('[ESM CACHE MISS] '+e.message);prior={};}}
 const misses=files.filter(file=>!before||!Object.hasOwn(prior,file)||prior[file]!==before[file]);
 return {files,misses,finish(results){
  let failed=0;const good={};
  for(const file of files){
   if(!results.has(file)){if(!before||!Object.hasOwn(prior,file)||prior[file]!==before[file])throw Error('ESM_CHECK_RESULT_MISSING: '+file);good[file]=before[file];continue;}
   const result=results.get(file);
   if(result.error)throw result.error;
   if(result.status!==0){failed++;report(`[ERROR] JS_SYNTAX ${file}\n${result.stderr||result.stdout||''}`);}else if(before)good[file]=before[file];
  }
  if(before&&JSON.stringify(before)!==JSON.stringify(syntaxSnapshot(base,context)))throw Error('ESM_INPUTS_CHANGED_DURING_CHECK');
  if(!failed&&receipt){try{mkdirSync(store,{recursive:true});atomicBytes(receipt,Buffer.from(JSON.stringify({contract:CONTRACT,context:digest(context),rows:good,integrity:digest(good)})+'\n'));}catch(e){report('[ESM CACHE WRITE_FAILED] '+e.message);}}
  return {total:files.length,failed,hits:files.length-misses.length,checked:misses.length};
 }};
}
export function checkSyntax({base=root,store=null,context=null,check=file=>spawnSync(process.execPath,['--check',resolve(base,file)],{cwd:base,encoding:'utf8'}),report=console.error}={}){
 const session=syntaxSession({base,store,context,report}),results=new Map();
 for(const file of session.misses)results.set(file,check(file));
 return session.finish(results);
}
function checkOneAsync(base,file){
 return new Promise(done=>execFile(process.execPath,['--check',resolve(base,file)],{cwd:base,encoding:'utf8',windowsHide:true},(error,stdout,stderr)=>{
  // Numeric child exit means a parser rejection; spawn/signal failures remain fatal.
  done({status:error?(typeof error.code==='number'?error.code:null):0,error:error&&typeof error.code!=='number'?error:null,stdout,stderr});
 }));
}
export async function checkSyntaxParallel({base=root,store=null,context=null,jobs=Math.min(4,availableParallelism()),check=file=>checkOneAsync(base,file),report=console.error}={}){
 if(!Number.isInteger(jobs)||jobs<1||jobs>8)throw Error('ESM_WORKER_COUNT_INVALID');
 const session=syntaxSession({base,store,context,report}),results=new Map();let cursor=0;
 async function worker(){
  while(cursor<session.misses.length){const file=session.misses[cursor++];
   try{results.set(file,await check(file));}catch(error){results.set(file,{error});}
  }
 }
 await Promise.all(Array.from({length:Math.min(jobs,session.misses.length)},worker));
 return session.finish(results);
}
if(process.argv[1]&&resolve(process.argv[1])===fileURLToPath(import.meta.url)){
 try{
  let store=null,context=null;
  if(process.argv.includes('--cache')&&!process.env.NODE_OPTIONS&&!process.env.NODE_PATH&&!process.execArgv.length){
   const base=process.env.RW_BUILD_STORE||(process.env.LOCALAPPDATA?join(process.env.LOCALAPPDATA,'RW_BUILD'):null);
   if(base){try{store=join(base,'qa','esm','v1');context={node:realpathSync(process.execPath),sha256:hash(readFileSync(process.execPath)),version:process.version,platform:process.platform,arch:process.arch,policy:hash(readFileSync(fileURLToPath(import.meta.url)))};}catch(e){console.warn('[ESM CACHE DISABLED] '+e.message);store=null;}}
  }
  const a=process.argv.includes('--cache')?await checkSyntaxParallel({store,context}):checkSyntax({store,context});console.log(`[${a.failed?'FAIL':'PASS'}] UI/build ESM syntax: ${a.total-a.failed}/${a.total} cacheHits=${a.hits} checked=${a.checked}`);process.exitCode=a.failed?1:0;
 }catch(e){console.error('[FAIL] '+e.message);process.exitCode=1;}
}
