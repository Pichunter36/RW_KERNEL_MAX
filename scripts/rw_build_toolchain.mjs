/** RW_BUILD_TOOLCHAIN / 1: DEV-only managed DXC, one exact selection per PREPARE. */
import {readFileSync,lstatSync,existsSync,realpathSync,writeFileSync,mkdirSync} from 'node:fs';
import {join,dirname,resolve,isAbsolute} from 'node:path';
import {fileURLToPath} from 'node:url';
import {spawnSync} from 'node:child_process';
import {createHash} from 'node:crypto';
const sha=b=>createHash('sha256').update(b).digest('hex');
export const DXC_PIN=Object.freeze({version:'v1.8.2505.1',archive:'dxc_2025_07_14.zip',sha256:'9ad895a6b039e3a8f8c22a1009f866800b840a74b50db9218d13319e215ea8a4',url:'https://github.com/microsoft/DirectXShaderCompiler/releases/download/v1.8.2505.1/dxc_2025_07_14.zip'});
export function compilerBundle(exe){return [exe,join(dirname(exe),'dxcompiler.dll'),join(dirname(exe),'dxil.dll')];}
function regular(p){try{const s=lstatSync(p);return s.isFile()&&!s.isSymbolicLink()&&s.size>0;}catch{return false;}}
export function bundleIdentity(exe){
 const files=compilerBundle(resolve(exe));
 for(const p of files)if(!regular(p))throw Error('COMPILER_INPUT_MISSING '+p);
 return {exe:resolve(exe),files:files.map(p=>({path:p,sha256:sha(readFileSync(p))}))};
}
export function resolveCompilerBundle(primary,candidates=[],explicitDir=null,sdkCandidate=null){
 const complete=exe=>compilerBundle(exe).every(regular);
 const result=(exe,reason)=>({exe,files:compilerBundle(exe),reason});
 if(explicitDir){const exe=resolve(explicitDir,'dxc.exe');if(!complete(exe))throw Error('RT_DXC_EXPLICIT_BUNDLE_INCOMPLETE '+explicitDir);return result(exe,'EXPLICIT_BUNDLE');}
 if(complete(primary))return result(primary,'PRIMARY_BUNDLE');
 if(!regular(primary))throw Error('DXC_COMPILER_NOT_FOUND '+primary);
 const hash=sha(readFileSync(primary));
 for(const exe of [...new Set(candidates)])if(exe!==primary&&complete(exe)&&sha(readFileSync(exe))===hash)return result(exe,'EXACT_EXE_COMPLETE_BUNDLE');
 if(sdkCandidate&&complete(sdkCandidate))return result(sdkCandidate,'SELECTED_WINDOWS_SDK_BUNDLE');
 return result(primary,'INCOMPLETE_BUNDLE');
}
export function locateDxc(exe,env=process.env){
 if(isAbsolute(exe)&&regular(exe))return realpathSync(exe);
 if(process.platform!=='win32')return regular(exe)?realpathSync(exe):null;
 const r=spawnSync('where.exe',[exe],{env,encoding:'utf8',windowsHide:true});
 const found=r.status===0?r.stdout.split(/\r?\n/).map(x=>x.trim()).find(regular):null;
 return found?realpathSync(found):null;
}
export function createToolchainReceipt(exe,origin){return {contract:'rw.build.toolchain/1',origin,identity:bundleIdentity(exe)};}
export function validateToolchainReceipt(receipt,exe){
 if(receipt?.contract!=='rw.build.toolchain/1'||!['PINNED_OFFICIAL_ARCHIVE','EXPLICIT_LOCAL'].includes(receipt.origin)||JSON.stringify(receipt.identity)!==JSON.stringify(bundleIdentity(exe)))throw Error('RW_BUILD_TOOLCHAIN_RECEIPT_MISMATCH');
 return receipt.identity;
}
export function selectedDxc(env=process.env){
 if(!env.RW_BUILD_DXC_EXE)return null;
 if(!env.RW_BUILD_TOOLCHAIN_RECEIPT)throw Error('RW_BUILD_TOOLCHAIN_RECEIPT_REQUIRED');
 const exe=env.RW_BUILD_DXC_EXE;
 if(!isAbsolute(exe))throw Error('RW_BUILD_DXC_ABSOLUTE_REQUIRED');
 validateToolchainReceipt(JSON.parse(readFileSync(env.RW_BUILD_TOOLCHAIN_RECEIPT,'utf8')),exe);
 return {exe,files:compilerBundle(exe),reason:'RESOLVED_SESSION_BUNDLE'};
}
function managedExe(env){
 const explicit=env.RW_BUILD_DXC_DIR||env.RW_BPO_RT_DXC_TOOL_DIR;
 if(env.RW_BUILD_DXC_DIR&&env.RW_BPO_RT_DXC_TOOL_DIR&&resolve(env.RW_BUILD_DXC_DIR)!==resolve(env.RW_BPO_RT_DXC_TOOL_DIR))throw Error('RW_BUILD_DXC_CONFLICTING_OVERRIDES');
 if(explicit)return {exe:resolve(explicit,'dxc.exe'),origin:'EXPLICIT_LOCAL'};
 if(!env.LOCALAPPDATA&&!env.RW_BUILD_STORE)throw Error('RW_BUILD_STORE_REQUIRED');
 const store=resolve(env.RW_BUILD_STORE||join(env.LOCALAPPDATA,'RW_BUILD'));
 const script=join(dirname(fileURLToPath(import.meta.url)),'rw_build_install_dxc.ps1');
 const r=spawnSync('powershell.exe',['-NoProfile','-NonInteractive','-ExecutionPolicy','Bypass','-File',script,'-Store',store,'-Version',DXC_PIN.version,'-ArchiveName',DXC_PIN.archive,'-ExpectedSha',DXC_PIN.sha256,'-Url',DXC_PIN.url],{env,encoding:'utf8',windowsHide:true});
 if(r.stderr)process.stderr.write(r.stderr);
 if(r.error||r.status!==0)throw Error('RW_BUILD_DXC_INSTALL_FAILED '+(r.error?.message||r.status));
 const exe=join(store,'toolchains','dxc',DXC_PIN.version,'bin','x64','dxc.exe');
 return {exe,origin:'PINNED_OFFICIAL_ARCHIVE'};
}
if(process.argv[1]&&resolve(process.argv[1])===fileURLToPath(import.meta.url)){
 try{
  const [mode,receiptPath]=process.argv.slice(2);
  if(mode==='verify'){if(!selectedDxc(process.env))throw Error('RW_BUILD_TOOLCHAIN_NOT_SELECTED');console.log('[PASS] RW_BUILD_TOOLCHAIN_SESSION_VERIFIED');}
  else if(mode==='resolve'&&receiptPath&&process.platform==='win32'){
   const {exe,origin}=managedExe(process.env);
   // cmd SET /P reads a single line; reject path characters with unsafe encoding/expansion.
   if(!/^[\x20-\x7e]+$/.test(exe)||/["%!&|<>^]/.test(exe))throw Error('RW_BUILD_DXC_UNSUPPORTED_CMD_PATH');
   const receipt=createToolchainReceipt(exe,origin);mkdirSync(dirname(receiptPath),{recursive:true});writeFileSync(receiptPath,JSON.stringify(receipt,null,2)+'\n');
   console.error(`[RW BUILD TOOLCHAIN] ${origin} ${exe} identity=${sha(JSON.stringify(receipt.identity))}`);console.log(exe);
  }else throw Error('RW_BUILD_TOOLCHAIN_USAGE');
 }catch(e){console.error('[FAIL] '+e.message);process.exitCode=1;}
}
