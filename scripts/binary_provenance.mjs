/**
 * RW_KERNEL_MAX native artifact provenance. A sidecar is evidence of the exact
 * EXE, Cargo.lock and verified source identity at publication, not a signature.
 * Never use it instead of source tests, Cargo tests or native QA.
 */
import {createHash} from 'node:crypto';
import {createReadStream,readFileSync,writeFileSync,renameSync,existsSync,readdirSync,statSync} from 'node:fs';
import {dirname,resolve,join,relative,basename} from 'node:path';
import {fileURLToPath} from 'node:url';
import {checkSourceIdentity,isIgnoredSourceFile,isIgnoredSourceDirectory} from './verify_source_identity.mjs';

export const PROVENANCE_CONTRACT='RW_KERNEL_MAX_BINARY_PROVENANCE_0.1';
export const PROVENANCE_FILE='bin/RW_KERNEL_MAX.build.json';
export const EXE_FILE='bin/RW_KERNEL_MAX.exe';
const allowedProfiles=new Set(['dev-fast','release']);
const digest=data=>createHash('sha256').update(data).digest('hex');
export async function hashFile(path){
 const hash=createHash('sha256');
 for await(const chunk of createReadStream(path))hash.update(chunk);
 return hash.digest('hex');
}
// Unlike the curated SOURCE_IDENTITY guard, this fingerprints every runtime
// source / asset / build input. It intentionally excludes docs and compiled output.
export const BINARY_SOURCE_PATHS=Object.freeze([
 'PREPARE_FOR_RW_PILOT.bat','STANDALONE_RUN.BAT','Cargo.toml','rw_tool.manifest.json','engine/rw_kernel/Cargo.toml',
 'engine/rw_kernel_gpu/Cargo.toml','engine/rw_kernel_gpu/src','engine/rw_kernel_gpu/backends',
 'engine/rw_kernel_gpu/runtime','engine/rw_kernel_gpu/adapters','engine/rw_kernel_gpu/presentation',
 'sdk/rw-pilot-client','sdk/rw_render_contracts_0_8/rust',
 'src-tauri/Cargo.toml','src-tauri/build.rs','src-tauri/tauri.conf.json',
 'src-tauri/capabilities','src-tauri/icons','src-tauri/src',
 'engine/rw_kernel/src','ui','scripts',
]);
export function binarySourceFiles(root,{strict=true}={}){
 const output=[];
 const visit=p=>{
  if(!existsSync(p)){if(strict)throw Error('BINARY_PROVENANCE_SOURCE_MISSING: '+relative(root,p));return;}
  const st=statSync(p);
  if(st.isDirectory()){
   // Match SOURCE_IDENTITY exclusions so generated native intermediates and
   // temporary build directories cannot invalidate a correctly built binary.
   if(isIgnoredSourceDirectory(basename(p)))return;
   for(const entry of readdirSync(p,{withFileTypes:true}).sort((a,b)=>a.name.localeCompare(b.name,'en'))){
    if(entry.isSymbolicLink())throw Error('BINARY_PROVENANCE_SYMLINK_UNSUPPORTED');
    visit(join(p,entry.name));
   }
  }else if(st.isFile()&&!isIgnoredSourceFile(basename(p)))output.push(relative(root,p).replaceAll('\\','/'));
 };
 for(const entry of BINARY_SOURCE_PATHS)visit(join(root,entry));
 return output.sort();
}
export async function hashSourceTree(root,files){
 const hash=createHash('sha256');
 for(const p of files)hash.update(p+'\0'+await hashFile(join(root,p))+'\n');
 return hash.digest('hex');
}
export async function collectBinaryProvenance(root,{profile='release',exePath=join(root,EXE_FILE),enforceSourceGate=true}={}){
 if(!allowedProfiles.has(profile))throw Error('BINARY_PROFILE_INVALID');
 const identityPath=join(root,'SOURCE_IDENTITY.json'),lockPath=join(root,'Cargo.lock');
 if(!existsSync(lockPath))throw Error('BINARY_PROVENANCE_CARGO_LOCK_REQUIRED');
 const rawIdentity=readFileSync(identityPath);
 let identity;
 try{identity=JSON.parse(rawIdentity.toString('utf8'));}catch{throw Error('BINARY_PROVENANCE_IDENTITY_INVALID');}
 if(identity?.contract!=='RW_KERNEL_MAX_SOURCE_IDENTITY_0.1'||typeof identity.build!=='string')throw Error('BINARY_PROVENANCE_IDENTITY_INVALID');
 if(enforceSourceGate){const errors=checkSourceIdentity(root,identity);if(errors.length)throw Error('BINARY_PROVENANCE_SOURCE_MISMATCH: '+errors[0]);}
 if(!existsSync(exePath))throw Error('BINARY_PROVENANCE_EXE_MISSING');
 const {size}=await import('node:fs/promises').then(fs=>fs.stat(exePath));
 if(size<=0)throw Error('BINARY_PROVENANCE_EXE_EMPTY');
 const sources=binarySourceFiles(root,{strict:enforceSourceGate});
 return {contract:PROVENANCE_CONTRACT,sourceBuild:identity.build,profile,
  executable:EXE_FILE,executableSize:size,executableSha256:await hashFile(exePath),
  sourceIdentitySha256:digest(rawIdentity),cargoLockSha256:await hashFile(lockPath),
  sourceTreeSha256:await hashSourceTree(root,sources),sourceFileCount:sources.length};
}
export async function writeBinaryProvenance(root,opts){
 const record=await collectBinaryProvenance(root,opts);
 const out=join(root,PROVENANCE_FILE),tmp=out+'.tmp';
 writeFileSync(tmp,JSON.stringify(record,null,2)+'\n');renameSync(tmp,out);
 return record;
}
export async function checkBinaryProvenance(root,opts={}){
 const path=join(root,PROVENANCE_FILE);
 if(!existsSync(path))throw Error('BINARY_PROVENANCE_SIDECAR_MISSING');
 let previous;
 try{previous=JSON.parse(readFileSync(path,'utf8'));}catch{throw Error('BINARY_PROVENANCE_SIDECAR_INVALID');}
 if(previous?.contract!==PROVENANCE_CONTRACT||!allowedProfiles.has(previous.profile))throw Error('BINARY_PROVENANCE_SIDECAR_INVALID');
 const current=await collectBinaryProvenance(root,{...opts,profile:previous.profile});
 for(const key of Object.keys(current))if(current[key]!==previous[key])throw Error('BINARY_PROVENANCE_MISMATCH: '+key);
 return current;
}
const invoked=process.argv[1]&&resolve(process.argv[1])===fileURLToPath(import.meta.url);
if(invoked){
 const root=resolve(dirname(fileURLToPath(import.meta.url)),'..');
 const mode=process.argv.includes('--write')?'write':process.argv.includes('--check')?'check':null;
 const i=process.argv.indexOf('--profile');const profile=i<0?'release':process.argv[i+1];
 try{
  if(!mode)throw Error('BINARY_PROVENANCE_USAGE: --write [--profile dev-fast|release] or --check');
  const result=mode==='write'?await writeBinaryProvenance(root,{profile}):await checkBinaryProvenance(root);
  console.log(`[${mode==='write'?'WRITE':'PASS'}] BINARY_PROVENANCE ${result.sourceBuild} · ${result.profile} · EXE ${result.executableSha256.slice(0,16)}...`);
 }catch(e){console.error('[ERROR] '+e.message);process.exitCode=1;}
}
