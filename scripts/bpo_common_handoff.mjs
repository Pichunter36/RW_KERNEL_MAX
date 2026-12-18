/** BPO-2: same-session common raster artifact handoff, fail closed.
 * Receipts only belong to this PREPARE_FOR_RW_PILOT invocation: no cross-build cache.
 */
import {createHash} from 'node:crypto';
import {readFileSync,writeFileSync,existsSync,mkdirSync,copyFileSync,renameSync,unlinkSync,statSync} from 'node:fs';
import {resolve,join,dirname} from 'node:path';
import {fileURLToPath} from 'node:url';
import {spawnSync} from 'node:child_process';
import {selectedDxc,bundleIdentity} from './rw_build_toolchain.mjs';
const root=resolve(dirname(fileURLToPath(import.meta.url)),'..');
const bat=join(root,'engine/rw_kernel_gpu/backends/d3d12_raster/build_raster.bat');
export const RECEIPT='bpo_common_raster_receipt.json';
const GAS_FILES=['gas_candidate/raster.dxil','gas_candidate/dxr.dxil','gas_candidate/reflection.dxil'];
const gasEnabled=()=>process.env.RW_GPU_GAS_CANDIDATE_BUILD==='1';
export function shaderOutputs(text){
 const a=text.indexOf('set "DXC_STEP=VSMain"'),b=text.lastIndexOf(':bpo_rt_shader_begin');
 if(a<0||b<a)throw Error('COMMON_BAT_BOUNDARIES_MISSING');
 const files=[...text.slice(a,b).matchAll(/^\s*"%DXC_EXE%".*?-Fo\s+"%OUT%\\([^"\\]+\.dxil)"/gmi)].map(m=>m[1]);
 if(files.length!==45||new Set(files.map(f=>f.toLowerCase())).size!==45)throw Error('COMMON_SHADER_MANIFEST_COUNT');
 return files;
}
export function commonOutputs(text){return [...shaderOutputs(text),
 'rw_kernel_gpu_raster.dll','rw_kernel_gpu_raster.lib','rw_raster_smoke.exe',
 'rw_raster_mesh_snapshot_test.exe','rw_kernel_gpu_raster_studio_ibl.rwib'];}
const sha=b=>createHash('sha256').update(b).digest('hex');
const fileSha=p=>sha(readFileSync(p));
function whereFirst(cmd){
 if(process.platform!=='win32')return 'NON_WINDOWS_TEST';
 const r=spawnSync('where.exe',[cmd],{encoding:'utf8',windowsHide:true});
 if(r.status!==0)throw Error(`COMPILER_NOT_FOUND ${cmd}`);
 return r.stdout.split(/\r?\n/).find(Boolean)?.toLowerCase()??'';
}
function profile(){
 const sdk=process.env.RW_STREAMLINE_SDK_ROOT||'';
 return {source:fileSha(join(root,'SOURCE_IDENTITY.json')),
  batch:fileSha(bat),cl:whereFirst('cl.exe'),dxc:process.env.RW_BUILD_DXC_EXE?bundleIdentity(selectedDxc().exe):whereFirst('dxc.exe'),
  platform:process.env.VSCMD_ARG_TGT_ARCH||'',sdkPath:sdk.toLowerCase(),
  sdkVersion:process.env.WindowsSDKVersion||'',sdkRoot:(process.env.WindowsSdkDir||'').toLowerCase(),
  sdkHeader:sdk?fileSha(join(sdk,'include','sl.h')):'NO_STREAMLINE',
  sdkDlss:sdk?fileSha(join(sdk,'include','sl_dlss.h')):'NO_STREAMLINE'};
}
export function mark(src,{profileProvider=profile,gas=false}={}){
 const session=process.env.RW_BPO_SESSION;
 if(!session){console.log('[BPO] COMMON_HANDOFF_OFF (standalone command)');return;}
 const files=[...commonOutputs(readFileSync(bat,'utf8')),...(gas?GAS_FILES:[])];
 const hashes={};
 for(const file of files){const p=join(src,file);if(!existsSync(p)||!statSync(p).size)throw Error('COMMON_MISSING '+file);hashes[file]=fileSha(p);}
 const receipt={contract:'RW_BPO_COMMON_HANDOFF_0.1',session,profile:profileProvider(),files:hashes};
 writeFileSync(join(src,RECEIPT),JSON.stringify(receipt,null,2)+'\n');
 console.log(`[PASS] BPO_COMMON_MARK outputs=${files.length}`);
}
export function reuse(src,dst,{profileProvider=profile,gas=false}={}){
 const session=process.env.RW_BPO_SESSION;
 if(!session)throw Error('NO_SAME_SESSION');
 if(resolve(src).toLowerCase()===resolve(dst).toLowerCase())throw Error('INVALID_COMMON_OUTPUT_ALIAS');
 const p=join(src,RECEIPT);
 if(!existsSync(p))throw Error('COMMON_RECEIPT_MISSING');
 const receipt=JSON.parse(readFileSync(p,'utf8'));
 if(receipt.contract!=='RW_BPO_COMMON_HANDOFF_0.1'||receipt.session!==session)throw Error('COMMON_SESSION_MISMATCH');
 if(JSON.stringify(receipt.profile)!==JSON.stringify(profileProvider()))throw Error('COMMON_PROFILE_MISMATCH');
 const expected=[...commonOutputs(readFileSync(bat,'utf8')),...(gas?GAS_FILES:[])];
 if(JSON.stringify(Object.keys(receipt.files))!==JSON.stringify(expected))throw Error('COMMON_FILE_MANIFEST_MISMATCH');
 for(const name of expected){
  const file=join(src,name);
  if(!existsSync(file)||fileSha(file)!==receipt.files[name])throw Error('COMMON_HASH_MISMATCH '+name);
 }
 mkdirSync(dst,{recursive:true});
 for(const name of expected){
  const dest=join(dst,name),tmp=dest+'.bpo-tmp';mkdirSync(dirname(dest),{recursive:true});
  try{copyFileSync(join(src,name),tmp);if(fileSha(tmp)!==receipt.files[name])throw Error('COMMON_COPY_HASH_MISMATCH '+name);
   renameSync(tmp,dest);}finally{if(existsSync(tmp))unlinkSync(tmp);}
 }
 console.log(`[PASS] BPO_COMMON_REUSED files=${expected.length} avoidedDxc=45 avoidedCpp=3`);
 writeFileSync(join(dst,'bpo_common_reuse_proof.json'),JSON.stringify({contract:receipt.contract,
  session,source:src,copied:expected.length,dxcAvoided:45,cppTargetsAvoided:3},null,2)+'\n');
}
if(process.argv[1]&&resolve(process.argv[1])===fileURLToPath(import.meta.url)){
 try{
  const [mode,src,dst]=process.argv.slice(2);
  if(mode==='mark'&&src)mark(src,{gas:gasEnabled()});
  else if(mode==='reuse'&&src&&dst)reuse(src,dst,{gas:gasEnabled()});
  else throw Error('usage: bpo_common_handoff.mjs mark <src> | reuse <src> <dst>');
 }catch(err){console.error('[FAIL] BPO_COMMON_HANDOFF: '+err.message);process.exitCode=1;}
}
