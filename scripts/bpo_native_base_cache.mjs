/** Experimental DEV base-native bundle store. The existing build_host.bat is
 * the only producer; release bypasses this wrapper. All selected external
 * include/library/tool directories are hashed, not inferred from timestamps.
 */
import {createHash} from 'node:crypto';
import {readFileSync,readdirSync,lstatSync,existsSync,mkdirSync,rmSync,statSync,realpathSync} from 'node:fs';
import {resolve,join,dirname,isAbsolute} from 'node:path';
import {fileURLToPath} from 'node:url';
import {spawnSync} from 'node:child_process';
import {release,arch} from 'node:os';
import {performance} from 'node:perf_hooks';
import {commonOutputs} from './bpo_common_handoff.mjs';
import {checkSourceIdentity} from './verify_source_identity.mjs';
import {artifactSha,atomicBytes} from './bpo_verified_artifacts.mjs';
import {batchInvocation} from './bpo_run_logged.mjs';
import {compilerBundle,selectedDxc,bundleIdentity} from './rw_build_toolchain.mjs';
import {validateStudioRwib} from './stage_rw08_shader_assets.mjs';
const root=resolve(dirname(fileURLToPath(import.meta.url)),'..');
const raster='engine/rw_kernel_gpu/backends/d3d12_raster/build_raster.bat';
const host='engine/rw_kernel_gpu/adapters/raster_dcomp/build_host.bat';
const CONTRACT='rw.build.nativeBase/2';
const LIMIT=256*1024*1024;
export function baseOutputs(text){return [...commonOutputs(text),'rw_kernel_gpu_runtime.dll','rw_kernel_gpu_runtime.lib','rw_gpu_session_smoke.exe','rw_gpu_dcomp_present.dll','rw_gpu_dcomp_present.lib','rw_gpu_win32_present.dll','rw_gpu_win32_present.lib','rw_gpu_win32_session.dll','rw_gpu_win32_session.lib','rw_gpu_win32_host.exe','rw08_viewport_host.dll','rw08_viewport_host.lib','rw_gpu_dcomp_session.dll','rw_gpu_dcomp_session.lib'];}
export function nativeSourceInputs(files){return Object.entries(files).filter(([p])=>/^(?:engine\/|sdk\/|vendor\/|tests\/native\/|scripts\/|PREPARE_FOR_RW_PILOT\.bat$)/i.test(p)&&!p.endsWith('.md')).sort(([a],[b])=>a<b?-1:a>b?1:0);}
export function nativeKey(snapshot){return artifactSha(JSON.stringify([CONTRACT,snapshot]));}
function readChecked(p,max=LIMIT){const s=lstatSync(p);if(!s.isFile()||s.isSymbolicLink()||s.size<=0||s.size>max)throw Error('BD_NATIVE_INVALID_FILE '+p);const b=readFileSync(p);if(b.length!==s.size)throw Error('BD_NATIVE_SIZE_CHANGED '+p);return b;}
function shape(name,b){if(/\.rwib$/i.test(name)){try{validateStudioRwib(b);return true;}catch{return false;}}if(/\.dxil$/i.test(name))return b.length>=32&&b.subarray(0,4).toString()==='DXBC';if(/\.(dll|exe)$/i.test(name))return b.length>=64&&b.subarray(0,2).toString()==='MZ';if(/\.lib$/i.test(name))return b.subarray(0,8).toString()==='!<arch>\n';return b.length>0;}
function safeSpec(key,names){if(!/^[a-f0-9]{64}$/.test(key)||!names.length||new Set(names).size!==names.length||names.some(n=>!/^[a-zA-Z0-9_]+\.(?:dll|exe|lib|dxil|rwib)$/.test(n)))throw Error('BD_NATIVE_SPEC_INVALID');}
function loadOutputs(dir,names){let total=0;const rows=[];for(const name of names){const bytes=readChecked(join(dir,name),LIMIT-total);total+=bytes.length;if(!shape(name,bytes))throw Error('BD_NATIVE_FORMAT '+name);rows.push({name,bytes,sha256:artifactSha(bytes)});}return rows;}
export function restoreBase({store,key,names,outDir}){
 safeSpec(key,names);const dir=join(store,key);try{
  const r=JSON.parse(readChecked(join(dir,'complete.json'),65536).toString());
  if(r.contract!==CONTRACT||r.key!==key||JSON.stringify(Object.keys(r.files))!==JSON.stringify(names))throw Error('BD_NATIVE_RECEIPT_INVALID');
  const rows=loadOutputs(dir,names);for(const row of rows)if(r.files[row.name]!==row.sha256)throw Error('BD_NATIVE_HASH '+row.name);
  for(const row of rows)atomicBytes(join(outDir,row.name),row.bytes);
  for(const row of rows)if(artifactSha(readChecked(join(outDir,row.name)))!==row.sha256)throw Error('BD_NATIVE_RESTORE_HASH '+row.name);
  return {hit:true,count:rows.length};
 }catch(e){return {hit:false,reason:e.code||e.message};}
}
export function publishBase({store,key,names,outDir}){
 safeSpec(key,names);const dir=join(store,key);try{const rows=loadOutputs(outDir,names);mkdirSync(dir,{recursive:true});
  // Every read validates the complete set; a concurrent/interrupted writer
  // can invalidate a receipt but cannot authorize mixed bytes.
  for(const row of rows)atomicBytes(join(dir,row.name),row.bytes);
  atomicBytes(join(dir,'complete.json'),Buffer.from(JSON.stringify({contract:CONTRACT,key,files:Object.fromEntries(rows.map(r=>[r.name,r.sha256]))})+'\n'));
  return {stored:true,count:rows.length};
 }catch(e){return {stored:false,reason:e.code||e.message};}
}
function locate(name,cwd){const r=spawnSync('where.exe',[name],{cwd,encoding:'utf8',windowsHide:true});const p=r.status===0?r.stdout.split(/\r?\n/).find(Boolean):null;if(!p)throw Error('BD_NATIVE_TOOL_MISSING '+name);return realpathSync(p.trim());}
function environmentSnapshot(outDir){
 const env=process.env;
 if(process.platform!=='win32'||env.RW_BUILD_MODE!=='dev')throw Error('BD_NATIVE_DEV_ONLY');
 if(['CL','_CL_','LINK','_LINK_'].some(k=>env[k]))throw Error('BD_NATIVE_CUSTOM_FLAGS');
 // Candidate outputs include private gas_candidate DXIL not in the ordinary
 // verified base bundle. Never restore or publish them under an ordinary key.
 if(env.RW_GPU_GAS_CANDIDATE_BUILD==='1')throw Error('BD_NATIVE_GAS_CANDIDATE_UNCACHED');
 if(Object.keys(env).some(k=>/^RW_GPU_RT.*(?:BUILD|EXPERIMENTAL)$/i.test(k)&&env[k]&&env[k]!=='0'))throw Error('BD_NATIVE_EXPERIMENTAL_ROUTE');
 const tools={};for(const name of ['cl.exe','link.exe','node.exe','powershell.exe']){const p=locate(name,root);if(p!==locate(name,outDir))throw Error('BD_NATIVE_TOOL_SHADOW '+name);tools[name]=p;}
 const selected=selectedDxc(env);
 tools['dxc.exe']=selected?.exe||locate('dxc.exe',root);
 if(!selected&&tools['dxc.exe']!==locate('dxc.exe',outDir))throw Error('BD_NATIVE_TOOL_SHADOW dxc.exe');
 const dxc=bundleIdentity(tools['dxc.exe']); // completeness before external traversal
 const sdk=env.RW_STREAMLINE_SDK_ROOT;if(!sdk)throw Error('BD_NATIVE_STREAMLINE_MISSING');
 const roots=[dirname(tools['cl.exe']),dirname(tools['link.exe']),join(sdk,'include')];
 for(const name of ['INCLUDE','LIB','LIBPATH']){if(!env[name]&&name!=='LIBPATH')throw Error('BD_NATIVE_ENV_MISSING '+name);for(const p of (env[name]||'').split(';').filter(Boolean)){const path=p.replace(/^"|"$/g,'');if(!isAbsolute(path))throw Error('BD_NATIVE_RELATIVE_SEARCH_PATH '+path);roots.push(path);}}
 const dirs=[...new Set(roots.map(p=>realpathSync(p)))].sort();
 const digest=createHash('sha256');let count=0,total=0;const visitedDirs=new Set(),visitedFiles=new Set();
 function add(p){const s=lstatSync(p);if(!s.isFile()||s.isSymbolicLink())throw Error('BD_NATIVE_EXTERNAL_FILE '+p);const canonical=resolve(p);if(visitedFiles.has(canonical))return;visitedFiles.add(canonical);if(++count>150000||(total+=s.size)>4*1024*1024*1024)throw Error('BD_NATIVE_INPUT_BUDGET');digest.update(JSON.stringify([p,s.size,artifactSha(readFileSync(p))]));}
 function walk(dir){const canonical=resolve(dir);if(visitedDirs.has(canonical))return;visitedDirs.add(canonical);for(const e of readdirSync(dir,{withFileTypes:true}).sort((a,b)=>a.name.localeCompare(b.name,'en'))){const p=join(dir,e.name);if(e.isSymbolicLink())throw Error('BD_NATIVE_EXTERNAL_LINK '+p);if(e.isDirectory())walk(p);else if(e.isFile())add(p);else throw Error('BD_NATIVE_EXTERNAL_TYPE '+p);}}
 for(const dir of dirs){digest.update(JSON.stringify(['dir',dir]));walk(dir);}
 for(const file of [...compilerBundle(tools['dxc.exe']),tools['node.exe'],tools['powershell.exe']])add(file);
 const id=JSON.parse(readFileSync(join(root,'SOURCE_IDENTITY.json'),'utf8'));const errors=checkSourceIdentity(root,id);if(errors.length)throw Error('BD_NATIVE_SOURCE_INVALID '+errors[0]);
 const flags=Object.entries(env).filter(([k])=>/^(?:PATH|INCLUDE|LIB|LIBPATH|VCTools|VCINSTALLDIR|WindowsSDK|WindowsSdkDir|UCRT|UniversalCRTSdkDir|VSCMD|Platform$|SystemRoot$|RW_STREAMLINE|RW_GPU_RT|RW_BPO_|RW_BUILD_MODE)/i.test(k)&&!/^RW_BPO_SESSION$/i.test(k)).sort(([a],[b])=>a.localeCompare(b));
 return {checkout:realpathSync(root),outDir:realpathSync(outDir),os:[release(),arch()],tools,dxc,external:digest.digest('hex'),externalFiles:count,externalBytes:total,flags,sources:nativeSourceInputs(id.files)};
}
function build(outDir,cacheable){
 const invocation=batchInvocation(join(root,host),[outDir]);
 const env={...process.env};if(cacheable){env.RW_BPO_DISABLE_DXC_CACHE='1';env.RW_BPO_SKIP_COMMON='0';}
 const r=spawnSync(invocation.cmd,invocation.args,{cwd:root,env,windowsHide:true,windowsVerbatimArguments:invocation.windowsVerbatimArguments,stdio:'inherit'});
 if(r.status!==0)throw Error('BD_NATIVE_BASE_BUILD_FAILED '+(r.status??r.error?.message));
}
function main(outDir){
 const started=performance.now();const names=baseOutputs(readFileSync(join(root,raster),'utf8'));
 const base=process.env.RW_BD_NATIVE_STORE||(process.env.RW_BUILD_STORE||process.env.LOCALAPPDATA?join(process.env.RW_BUILD_STORE||join(process.env.LOCALAPPDATA,'RW_BUILD'),'artifacts','native','base','v2'):null);
 let snapshot,key;try{if(process.env.RW_BD_DISABLE_NATIVE_CACHE==='1')throw Error('EXPLICITLY_DISABLED');if(!base)throw Error('NO_STORE_ROOT');snapshot=environmentSnapshot(outDir);key=nativeKey(snapshot);console.log(`[BD NATIVE KEY] ${key} inputs=${snapshot.externalFiles} bytes=${snapshot.externalBytes} ms=${Math.round(performance.now()-started)}`);}catch(e){console.warn('[BD NATIVE CACHE DISABLED] '+e.message);build(outDir,false);return;}
 const spec={store:base,key,names,outDir};const restored=restoreBase(spec);
 if(restored.hit){const r=spawnSync(join(outDir,'rw_raster_mesh_snapshot_test.exe'),[],{cwd:outDir,stdio:'inherit',windowsHide:true});if(r.status!==0)throw Error('BD_NATIVE_RESTORED_QA_FAILED');console.log(`[BD NATIVE CACHE HIT] base outputs=${restored.count} ms=${Math.round(performance.now()-started)}`);return;}
 console.log('[BD NATIVE CACHE MISS] '+restored.reason);
 for(const name of names)rmSync(join(outDir,name),{force:true});
 build(outDir,true);
 if(nativeKey(environmentSnapshot(outDir))!==key)throw Error('BD_NATIVE_INPUTS_CHANGED_DURING_BUILD');
 const published=publishBase(spec);console.log(published.stored?`[BD NATIVE CACHE STORED] base outputs=${published.count}`:`[BD NATIVE CACHE WRITE_FAILED] ${published.reason}`);
 console.log(`[BD NATIVE BASE DONE] ms=${Math.round(performance.now()-started)}`);
}
if(process.argv[1]&&resolve(process.argv[1])===fileURLToPath(import.meta.url)){try{if(!process.argv[2])throw Error('BD_NATIVE_OUTPUT_REQUIRED');main(resolve(process.argv[2]));}catch(e){console.error('[FAIL] '+e.message);process.exitCode=1;}}
