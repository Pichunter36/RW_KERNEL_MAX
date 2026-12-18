/** S20D native-only DXR: stage signed inputs without NRD/NRI/bridge.
 * The matching Agility 620 D3D12Core.dll is the only external RT runtime.
 * Full build and SOURCE_IDENTITY validation are owned by orchestrator.
 */
import {createHash} from 'node:crypto';
import {copyFileSync,existsSync,mkdirSync,readFileSync,rmSync,writeFileSync} from 'node:fs';
import {dirname,join,resolve} from 'node:path';
import {fileURLToPath} from 'node:url';
const hash=b=>createHash('sha256').update(b).digest('hex');
export const NATIVE_ASSETS=Object.freeze([
 ['rw_kernel_gpu_raster.dll','rw_kernel_gpu_raster.dll'],
 ['rw_raster_rt3c2b_pathtrace.dxil','rw08_shaders/rw_raster_rt3c2b_pathtrace.dxil'],
 ['rw_raster_final_short.dxil','rw08_shaders/rw_raster_final_short.dxil'],
 ['rw_raster_final_long.dxil','rw08_shaders/rw_raster_final_long.dxil'],
 ['rw_raster_rt3c2b_compose.dxil','rw08_shaders/rw_raster_rt3c2b_compose.dxil'],
 ['D3D12/D3D12Core.dll','D3D12/D3D12Core.dll'],
]);
const RECEIPT='rw_rt_native_only_assets.json';
const NO_VENDOR=['NRD.dll','NRI.dll','rw08_shaders/rw_rt3c2b_nrd_bridge.dll',
 'rw08_shaders/rw_raster_rt3c2b_vendor_pack.dxil'];
function read(p){return readFileSync(p);}
function identity(root){
 const d=JSON.parse(read(join(root,'SOURCE_IDENTITY.json')));
 if(d.contract!=='RW_KERNEL_MAX_SOURCE_IDENTITY_0.1'||!d.build)throw Error('S20D_SOURCE_IDENTITY_INVALID');
 return d.build;
}
function assertBinary(name,bytes){
 if(bytes.length<128)throw Error('S20D_BINARY_TOO_SMALL:'+name);
 const magic=bytes.toString('ascii',0,4);
 if(name.endsWith('.dxil')&&magic!=='DXBC')throw Error('S20D_DXIL_MAGIC:'+name);
 if(name.endsWith('.dll')&&!magic.startsWith('MZ'))throw Error('S20D_PE_MAGIC:'+name);
}
function noVendor(bin){
 for(const path of NO_VENDOR){if(existsSync(join(bin,path)))throw Error('S20D_NRD_FREE_DEPLOYMENT_VIOLATION:'+path);}
}
export function stageNative({root,buildDir,binDir}){
 const base=resolve(root),out=resolve(buildDir),bin=resolve(binDir);
 const stamp=identity(base);
 for(const f of ['RW_KERNEL_MAX.exe','rw08_viewport_host.dll','rw_gpu_dcomp_session.dll']){
  if(!existsSync(join(bin,f)))throw Error('S20D_REQUIRED_HOST_ASSET_MISSING:'+f);
 }
 const prepared=NATIVE_ASSETS.map(([src,dst])=>{
  const data=read(join(out,src));assertBinary(src,data);
  return {src,dst,size:data.length,sha256:hash(data)};
 });
 // Prevent an old vendor deployment being misrepresented as a native-only build.
 rmSync(join(bin,RECEIPT),{force:true});
 rmSync(join(bin,'rw_rt4_native_viewport.json'),{force:true});
 for(const name of NO_VENDOR)rmSync(join(bin,name),{force:true});
 for(const a of prepared){
  const destination=join(bin,a.dst);mkdirSync(dirname(destination),{recursive:true});
  copyFileSync(join(out,a.src),destination);
  if(hash(read(destination))!==a.sha256)throw Error('S20D_STAGE_MISMATCH:'+a.dst);
 }
 noVendor(bin);
 const receipt={contract:'RW_KERNEL_GPU_NATIVE_ONLY_ASSETS_0.1',sourceBuild:stamp,
  vendorRuntime:'ABSENT',agilitySdkVersion:620,
  assets:prepared.map(({dst,size,sha256})=>({dest:dst,size,sha256}))};
 writeFileSync(join(bin,RECEIPT),JSON.stringify(receipt,null,2)+'\n');
 return verifyNative({root:base,binDir:bin});
}
export function verifyNative({root,binDir}){
 const base=resolve(root),bin=resolve(binDir),stamp=identity(base);
 const rec=JSON.parse(read(join(bin,RECEIPT)));
 if(rec.contract!=='RW_KERNEL_GPU_NATIVE_ONLY_ASSETS_0.1'||rec.sourceBuild!==stamp||
 rec.agilitySdkVersion!==620||rec.vendorRuntime!=='ABSENT'||
 rec.assets?.length!==NATIVE_ASSETS.length)throw Error('S20D_RECEIPT_INVALID');
 noVendor(bin);
 NATIVE_ASSETS.forEach(([,dest],index)=>{
  const a=rec.assets[index];if(!a||a.dest!==dest||!/^[0-9a-f]{64}$/.test(a.sha256))
   throw Error('S20D_RECEIPT_ENTRY_INVALID:'+dest);
  const data=read(join(bin,dest));assertBinary(dest,data);
  if(data.length!==a.size||hash(data)!==a.sha256)throw Error('S20D_ASSET_HASH_MISMATCH:'+dest);
 });
 return {build:stamp,files:rec.assets.length};
}
const main=process.argv[1]&&resolve(process.argv[1])===fileURLToPath(import.meta.url);
if(main){
 try{
  const [command,root,p1,p2]=process.argv.slice(2);
  const result=command==='stage'?stageNative({root,buildDir:p1,binDir:p2}):
   command==='verify'?verifyNative({root,binDir:p1}):null;
  if(!result)throw Error('S20D_USAGE stage <root> <build> <bin> | verify <root> <bin>');
  console.log(`[PASS] S20D_NATIVE_ONLY_DEPLOYMENT files=${result.files} build=${result.build}`);
 }catch(e){console.error('[FAIL] '+(e?.message||e));process.exitCode=1;}
}
