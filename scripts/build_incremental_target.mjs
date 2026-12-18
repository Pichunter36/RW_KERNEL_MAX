/** RW_BUILD_DELIVERY Stage I: isolated, conservative DEV Cargo reuse.
 * No binary acceptance, no release shortcut, no mutation of the legacy target.
 */
import {createHash} from 'node:crypto';
import {existsSync,readFileSync,writeFileSync,mkdirSync,rmSync,renameSync,realpathSync,statSync} from 'node:fs';
import {resolve,join,dirname,basename} from 'node:path';
import {fileURLToPath} from 'node:url';
import {spawnSync} from 'node:child_process';
import {checkSourceIdentity} from './verify_source_identity.mjs';
import {selectedDxc,bundleIdentity} from './rw_build_toolchain.mjs';
const root=resolve(dirname(fileURLToPath(import.meta.url)),'..');
const sha=x=>createHash('sha256').update(x).digest('hex');
const digest=x=>sha(JSON.stringify(x));
const readJson=p=>JSON.parse(readFileSync(p,'utf8'));
const fileHash=p=>sha(readFileSync(p));
export const CONTRACT='rw.build.cargoNamespace/1';
// Conservative whitelist of host-only paths. All other shipped inputs, including
// fixtures, SDK, vendor patches, build scripts and lockfile, affect core identity.
export function coreInputs(files){
 return Object.entries(files).filter(([p])=>!p.startsWith('ui/')&&(!p.startsWith('src-tauri/')||p==='src-tauri/Cargo.toml'||p==='src-tauri/build.rs')&&p!=='README.md'&&!(p.startsWith('doc/')&&p.endsWith('.md'))).sort(([a],[b])=>a<b?-1:a>b?1:0);
}
export function buildKey({checkout,profile,files,toolchain}){
 if(profile!=='dev-fast'||!checkout||!toolchain||!files?.['Cargo.lock']||!files?.['Cargo.toml'])throw Error('BD_INPUTS_INVALID');
 return digest([CONTRACT,checkout,profile,coreInputs(files),toolchain]);
}
export function canReuse(receipt,key){return receipt?.contract===CONTRACT&&receipt.key===key&&receipt.complete===true;}
function run(cmd,args,env=process.env){
 const result=spawnSync(cmd,args,{cwd:root,env,encoding:'utf8',windowsHide:true,maxBuffer:16*1024*1024});
 if(result.error||result.status!==0)throw Error(`BD_COMMAND_FAILED ${cmd} ${result.error?.message??result.stderr??result.status}`);
 return result.stdout.trim();
}
function toolPath(name){const p=run('where.exe',[name]).split(/\r?\n/).find(Boolean);if(!p)throw Error('BD_TOOL_MISSING '+name);return realpathSync(p);}
function cargoConfig(){
 const paths=new Set();let dir=root;
 while(true){for(const name of ['config','config.toml'])paths.add(join(dir,'.cargo',name));const parent=dirname(dir);if(parent===dir)break;dir=parent;}
 const home=process.env.CARGO_HOME||join(process.env.USERPROFILE||'', '.cargo');
 for(const name of ['config','config.toml'])paths.add(join(home,name));
 // Config can introduce arbitrary paths/wrappers/source overrides. Until their
 // dependency closure is proven, use the normal PREPARE route instead.
 const present=[...paths].filter(existsSync);
 if(present.length)throw Error('BD_CUSTOM_CARGO_CONFIG_UNSUPPORTED '+present.join('; '));
 return [];
}
function toolchain(){
 if(process.platform!=='win32')throw Error('BD_WINDOWS_REQUIRED');
 const env=Object.fromEntries(Object.entries(process.env).filter(([k])=>/^(?:CARGO_|RUST|CC(?:_|$)|CXX(?:_|$)|AR(?:_|$)|CFLAGS|CXXFLAGS|CL$|_CL_$|LINK$|_LINK_$|LIB$|LIBPATH$|INCLUDE$|PATH$|VCTools|VCINSTALLDIR|WindowsSDK|WindowsSdkDir|UCRT|UniversalCRTSdkDir|VSCMD|Platform$|TARGET$|HOST$|TAURI_|DEP_|PKG_CONFIG|CMAKE_|VCPKG)/i.test(k)&&k.toUpperCase()!=='CARGO_TARGET_DIR').sort(([a],[b])=>a.localeCompare(b)));
 // External compiler wrappers/flags can hide untracked dependencies. Fail closed.
 if(Object.keys(env).some(k=>/^(?:RUSTC(?:_|$)|RUSTFLAGS$|CARGO_ENCODED_RUSTFLAGS$|CARGO_BUILD_|CARGO_TARGET_|CARGO_HOME$|CC(?:_|$)|CXX(?:_|$)|AR(?:_|$)|CFLAGS|CXXFLAGS|TAURI_CONFIG|CARGO_PROFILE_|CARGO_SOURCE_|CARGO_REGISTRIES_)/i.test(k)&&!/^CARGO_HOME$/i.test(k)))throw Error('BD_CUSTOM_BUILD_ENV_UNSUPPORTED');
 if(['CL','_CL_','LINK','_LINK_'].some(k=>process.env[k]))throw Error('BD_CUSTOM_NATIVE_FLAGS_UNSUPPORTED');
 const tools={};for(const name of ['cargo.exe','rustc.exe','cl.exe','link.exe']){const p=toolPath(name);tools[name]={path:p,sha256:fileHash(p)};}
 const sysroot=run('rustc.exe',['--print','sysroot']);
 for(const name of ['rustc.exe','cargo.exe']){const p=join(sysroot,'bin',name);if(!existsSync(p))throw Error('BD_TOOLCHAIN_BINARY_MISSING '+p);tools['actual:'+name]={path:p,sha256:fileHash(p)};}
 const dxc=selectedDxc();
 return {tools,dxc:dxc?bundleIdentity(dxc.exe):null,versions:[run('rustc.exe',['-vV']),run('cargo.exe',['-V'])],env,config:cargoConfig(),sysroot};
}
function inputs(profile){const identity=readJson(join(root,'SOURCE_IDENTITY.json'));const errors=checkSourceIdentity(root,identity);if(errors.length)throw Error('BD_SOURCE_INVALID '+errors.slice(0,5).join('; '));return {checkout:realpathSync(root).toLowerCase(),profile,files:identity.files,toolchain:toolchain(),sourceIdentity:fileHash(join(root,'SOURCE_IDENTITY.json'))};}
function writeAtomic(path,data){const tmp=path+'.tmp';writeFileSync(tmp,JSON.stringify(data,null,2)+'\n');renameSync(tmp,path);}
export function selectNamespace(base,key){if(!/^[a-f0-9]{64}$/.test(key))throw Error('BD_KEY_INVALID');return join(resolve(base),'rw-bd-v1',key);}
function hostBinary(target,profile){return join(target,profile,'RW_KERNEL_MAX.exe');}
function hostHash(target,profile){try{const p=hostBinary(target,profile);if(!statSync(p).isFile())return null;return fileHash(p);}catch{return null;}}
export function exactHostReuse(receipt,snapshot,target,profile){
 return receipt?.sourceIdentity===snapshot.sourceIdentity&&/^[a-f0-9]{64}$/.test(receipt?.hostSha256||'')&&hostHash(target,profile)===receipt.hostSha256;
}
function cleanCargo(target,profile,reuse,exactHost=false){
 if(exactHost||!existsSync(target))return;
 const env={...process.env,CARGO_TARGET_DIR:target};
 const clean=['clean','--locked','--manifest-path',join(root,'Cargo.toml')];
 if(reuse)clean.push('--profile',profile,'-p','rw_kernel_max');
 const result=spawnSync('cargo.exe',clean,{cwd:root,env,windowsHide:true,stdio:['ignore',2,2]});
 if(result.error||result.status!==0)throw Error('BD_CARGO_CLEAN_FAILED');
}
export function acquire(base,profile,{snapshotProvider=inputs,cleaner=cleanCargo}={}){
 const snapshot=snapshotProvider(profile),key=buildKey(snapshot),ns=selectNamespace(base,key),target=join(ns,'target'),lock=join(ns,'lease'),receipt=join(ns,'complete.json');
 if(process.platform==='win32'&&/[^\x20-\x7e]|[%!]/.test(target))throw Error('BD_TARGET_PATH_UNSUPPORTED use an ASCII CARGO_TARGET_DIR');
 mkdirSync(ns,{recursive:true});
 try{mkdirSync(lock);}catch{throw Error('BD_NAMESPACE_BUSY '+lock+'; verify no active compiler before removing a stale lease');}
 try{
  let prior;try{prior=readJson(receipt);}catch{}
  const reuse=canReuse(prior,key)&&existsSync(target)&&statSync(target).isDirectory();
  // Invalidate success before touching Cargo. Interrupted/failed runs cannot
  // advertise reuse on the next attempt. Full clean is scoped to this namespace.
  const exactHost=reuse&&exactHostReuse(prior,snapshot,target,profile);
  rmSync(receipt,{force:true});
  console.error(`[BD] CARGO_NAMESPACE ${exactHost?'EXACT_SOURCE_HOST_REUSE':reuse?'CORE_REUSE_HOST_REFRESH':'COLD_ISOLATED'} key=${key} target=${target}`);
  cleaner(target,profile,reuse,exactHost);
  writeAtomic(join(lock,'pending.json'),{contract:CONTRACT,key,sourceIdentity:snapshot.sourceIdentity,checkout:snapshot.checkout,profile});
  return target;
 }catch(e){rmSync(lock,{recursive:true,force:true});throw e;}
}
export function settle(target,profile,success,{snapshotProvider=inputs,checkout=realpathSync(root).toLowerCase()}={}){
 const ns=dirname(resolve(target)),key=basename(ns),lock=join(ns,'lease');
 if(basename(target)!=='target'||basename(dirname(ns))!=='rw-bd-v1'||!(/^[a-f0-9]{64}$/.test(key)))throw Error('BD_TARGET_INVALID');
 const pending=readJson(join(lock,'pending.json'));
 if(pending.contract!==CONTRACT||pending.key!==key||pending.checkout!==checkout||pending.profile!==profile)throw Error('BD_LEASE_MISMATCH');
 try{
  if(success){const snapshot=snapshotProvider(profile);if(buildKey(snapshot)!==key||snapshot.sourceIdentity!==pending.sourceIdentity)throw Error('BD_INPUTS_CHANGED_DURING_BUILD');
   const hostSha256=hostHash(target,profile);
   if(!hostSha256)throw Error('BD_HOST_ARTIFACT_MISSING');
   writeAtomic(join(ns,'complete.json'),{contract:CONTRACT,key,complete:true,sourceIdentity:snapshot.sourceIdentity,hostSha256});console.error('[BD] CARGO_NAMESPACE_COMMITTED '+key);}
 }finally{rmSync(lock,{recursive:true,force:true});}
}
if(process.argv[1]&&resolve(process.argv[1])===fileURLToPath(import.meta.url)){
 try{const [mode,path,profile]=process.argv.slice(2);if(!path||!profile)throw Error('BD_ARGUMENTS');
  if(mode==='select')console.log(acquire(path,profile));else if(mode==='commit'||mode==='abort')settle(path,profile,mode==='commit');else throw Error('BD_MODE');
 }catch(e){console.error('[FAIL] '+e.message);process.exitCode=1;}
}
