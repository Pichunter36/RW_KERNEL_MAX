/** RC83-RT4A: fail-closed deployment of *accepted* RT3D into native Wry viewport.
 * No SDK downloads or installation. The GPU proof + release build happen in
 * PREPARE_FOR_RW_PILOT.bat; this module only validates/copies/rehashes local outputs.
 * Receipt is written LAST. Source/vendor caches are NEVER modified.
 */
import {createHash} from 'node:crypto';
import {copyFileSync,existsSync,mkdirSync,readFileSync,readdirSync,rmSync,statSync,writeFileSync} from 'node:fs';
import {dirname,join,resolve} from 'node:path';
import {fileURLToPath} from 'node:url';

export const RT4_AGILITY_VERSION=620;
export const RT4_ASSETS=Object.freeze([
 ['rw_kernel_gpu_raster.dll','rw_kernel_gpu_raster.dll'],
 ['rw_raster_rt3c2b_pathtrace.dxil','rw08_shaders/rw_raster_rt3c2b_pathtrace.dxil'],
 ['rw_raster_final_short.dxil','rw08_shaders/rw_raster_final_short.dxil'],
 ['rw_raster_final_long.dxil','rw08_shaders/rw_raster_final_long.dxil'],
 ['rw_raster_rt3c2b_compose.dxil','rw08_shaders/rw_raster_rt3c2b_compose.dxil'],
 ['rw_raster_rr1b_guide_pack.dxil','rw08_shaders/rw_raster_rr1b_guide_pack.dxil'],
 ['rw_raster_rt_aa33_coverage_compose.dxil','rw08_shaders/rw_raster_rt_aa33_coverage_compose.dxil'],
 ['rw_raster_rt_interactive_edge_aa.dxil','rw08_shaders/rw_raster_rt_interactive_edge_aa.dxil'],
 ['rw_raster_rt_interactive_coverage_aa.dxil','rw08_shaders/rw_raster_rt_interactive_coverage_aa.dxil'],
 ['rw_raster_rt_motion0f4b2_history_confidence.dxil','rw08_shaders/rw_raster_rt_motion0f4b2_history_confidence.dxil'],
 ['rw_raster_rt_temporal_aa0e1.dxil','rw08_shaders/rw_raster_rt_temporal_aa0e1.dxil'],
 ['rw_raster_rt_aa0e2_hdr_export.dxil','rw08_shaders/rw_raster_rt_aa0e2_hdr_export.dxil'],
 ['rw_raster_viewer_hdr_beauty.dxil','rw08_shaders/rw_raster_viewer_hdr_beauty.dxil'],
 ['rw_raster_rt3c2b_vendor_pack.dxil','rw08_shaders/rw_raster_rt3c2b_vendor_pack.dxil'],
 ['rw_rt3c2b_nrd_bridge.dll','rw08_shaders/rw_rt3c2b_nrd_bridge.dll'],
 ['NRD.dll','NRD.dll'],
 ['NRI.dll','NRI.dll'],
 ['D3D12/D3D12Core.dll','D3D12/D3D12Core.dll'],
]);
// Private engineering payload; ordinary RT4 asset inventory stays exactly pinned.
export const GAS_CANDIDATE_ASSETS=Object.freeze(['raster.dxil','dxr.dxil','reflection.dxil'].map(name=>['gas_candidate/'+name,'rw08_shaders/gas_candidate/'+name]));
const GAS_HOSTS=['rw08_viewport_host.dll','rw_gpu_dcomp_session.dll'];
const META='rw_rt4_native_viewport.json';
const minSize=128;
const sha=bytes=>createHash('sha256').update(bytes).digest('hex');
function need(p,msg){if(!existsSync(p))throw Error(msg+': '+p);}
const read=p=>readFileSync(p);
function header(bytes,rel){
 if(bytes.length<minSize)throw Error('RT4A_ASSET_TOO_SMALL:'+rel);
 const prefix=bytes.toString('ascii',0,4);
 if(rel.endsWith('.dxil')){
  if(prefix!=='DXBC')throw Error('RT4A_INVALID_DXIL_MAGIC:'+rel);
 } else if(rel.toLowerCase().endsWith('.dll')){
  if(prefix.slice(0,2)!=='MZ')throw Error('RT4A_INVALID_PE_MAGIC:'+rel);
 }
}
function identity(root){
 const id=JSON.parse(read(join(root,'SOURCE_IDENTITY.json')).toString('utf8'));
 if(id.contract!=='RW_KERNEL_MAX_SOURCE_IDENTITY_0.1'||!id.build)
  throw Error('RT4A_INVALID_SOURCE_IDENTITY');
 return id.build;
}
function proof(qa){
 const log=read(join(qa,'rt3d_vendor_gpu_proof.log')).toString('utf8');
 for(const marker of ['[PASS] RC83_RT3D_8_FRAME_TEMPORAL_REPROJECTION_QA',
                      '[INFO] RC83_RT3D_NATIVE_CANDIDATE; vendorLogGate=PENDING']){
  if(!log.includes(marker))throw Error('RT4A_HARDWARE_PROOF_MARKER_MISSING:'+marker);
 }
 if(/(?:^|\n)(?:ERROR \(|FATAL \(|D3D12 ERROR:|\[FAIL\])/im.test(log))
  throw Error('RT4A_HARDWARE_PROOF_VENDOR_ERROR');
 need(join(qa,'rt3d_quality.csv'),'RT4A_HARDWARE_QA_CSV_MISSING');
 return sha(Buffer.from(log));
}
function version(qa){
 const h=read(join(qa,'rt3c2b_agility_version.h')).toString('utf8');
 const v=Number(h.match(/^#define\s+RW_RT3C2B_AGILITY_VERSION\s+(\d+)u\s*$/m)?.[1]);
 if(v!==RT4_AGILITY_VERSION)throw Error('RT4A_AGILITY_VERSION_PIN_MISMATCH:'+v);
 return v;
}
function assetInfo(qa,manifest=RT4_ASSETS){return manifest.map(([src,dest])=>{
 const bytes=read(join(qa,src));header(bytes,src);
 return {src,dest,bytes,sha256:sha(bytes),size:bytes.length};
});}
export function stageRT4({root,qaDir,exeDir,dev=false,gas=false}){
 if(gas&&!dev)throw Error('RT4A_GAS_ENGINEERING_DEV_ONLY');
 const base=resolve(root),qa=resolve(qaDir),bin=resolve(exeDir);
 // Guard ordering: no mutation of bin until every source/proof has passed.
 const build=identity(base),v=version(qa),proofSha=dev?null:proof(qa),assets=assetInfo(qa);
 const gasAssets=gas?assetInfo(qa,GAS_CANDIDATE_ASSETS):[];
 need(join(bin,'RW_KERNEL_MAX.exe'),'RT4A_EDITOR_EXE_MISSING');
 need(join(bin,'rw08_viewport_host.dll'),'RT4A_NATIVE_VIEWPORT_HOST_MISSING');
 need(join(bin,'rw_gpu_dcomp_session.dll'),'RT4A_NATIVE_GPU_SESSION_MISSING');
 const gasHosts=gas?GAS_HOSTS.map(dest=>{const bytes=read(join(bin,dest));header(bytes,dest);return {dest,size:bytes.length,sha256:sha(bytes)};}):[];
 // SOURCE_IDENTITY + executable proof are checked by the orchestrating BAT.
 // A missing receipt makes an interrupted copy unlaunchable via the RT launcher.
 rmSync(join(bin,META),{force:true});
 // Remove only the reserved private payload; ordinary staging must not retain stale GAS DXIL.
 rmSync(join(bin,'rw08_shaders','gas_candidate'),{recursive:true,force:true});
 for(const {dest,src,bytes,sha256,size} of [...assets,...gasAssets]){
  const target=join(bin,dest);mkdirSync(dirname(target),{recursive:true});
  copyFileSync(join(qa,src),target);
  const actual=read(target);
  if(actual.length!==size||sha(actual)!==sha256)
    throw Error('RT4A_STAGE_COPY_HASH_MISMATCH:'+dest);
 }
 // Optional matching SDK debug layer; never mix incompatible versions.
 const debugSrc=join(qa,'D3D12','d3d12SDKLayers.dll');
 const debugDest=join(bin,'D3D12','d3d12SDKLayers.dll');
 let debug=null;
 if(existsSync(debugSrc)){
  const bytes=read(debugSrc);header(bytes,'D3D12/d3d12SDKLayers.dll');
  copyFileSync(debugSrc,debugDest);
  if(sha(read(debugDest))!==sha(bytes))throw Error('RT4A_DEBUG_LAYER_HASH_MISMATCH');
  debug={dest:'D3D12/d3d12SDKLayers.dll',size:bytes.length,sha256:sha(bytes)};
 }else rmSync(debugDest,{force:true});
 const receipt={contract:'RW_KERNEL_GPU_RT4A_NATIVE_VIEWPORT_ASSETS_0.1',sourceBuild:build,
  buildProfile:dev?'dev-fast':'release',hardwareAcceptance:dev?'NOT_RUN':'PASS',
  agilitySdkVersion:v,hardwareProofLogSha256:proofSha,
  assets:assets.map(({dest,size,sha256})=>({dest,size,sha256})),
  debugLayer:debug,...(gas?{gasCandidate:{hardwareAcceptance:'NOT_RUN',assets:gasAssets.map(({dest,size,sha256})=>({dest,size,sha256})),hosts:gasHosts}}:{})};
 writeFileSync(join(bin,META),JSON.stringify(receipt,null,2)+'\n');
 return verifyRT4({root:base,exeDir:bin,expectedGas:gas});
}
export function verifyRT4({root,exeDir,expectedGas}){
 const base=resolve(root),bin=resolve(exeDir);
 const build=identity(base),r=JSON.parse(read(join(bin,META)).toString('utf8'));
 if(r.contract!=='RW_KERNEL_GPU_RT4A_NATIVE_VIEWPORT_ASSETS_0.1'||
    r.sourceBuild!==build||r.agilitySdkVersion!==RT4_AGILITY_VERSION)
   throw Error('RT4A_STAGE_RECEIPT_INCOMPATIBLE');
 if(r.buildProfile==='release'){
  if(r.hardwareAcceptance!=='PASS'||!/^[a-f0-9]{64}$/.test(r.hardwareProofLogSha256))
   throw Error('RT4A_RELEASE_GPU_PROOF_REQUIRED');
 }else if(r.buildProfile==='dev-fast'){
  if(r.hardwareAcceptance!=='NOT_RUN'||r.hardwareProofLogSha256!==null)
   throw Error('RT4A_DEV_PROOF_MISREPRESENTED');
 }else throw Error('RT4A_BUILD_PROFILE_INVALID');
 if(!Array.isArray(r.assets)||r.assets.length!==RT4_ASSETS.length)
   throw Error('RT4A_STAGE_ASSET_COUNT_INVALID');
 for(let i=0;i<RT4_ASSETS.length;++i){
  const a=r.assets[i],expected=RT4_ASSETS[i][1];
  if(a.dest!==expected||!Number.isInteger(a.size)||a.size<minSize||
     !/^[a-f0-9]{64}$/.test(a.sha256))throw Error('RT4A_STAGE_RECEIPT_ASSET_INVALID:'+expected);
  const bytes=read(join(bin,expected));header(bytes,expected);
  if(bytes.length!==a.size||sha(bytes)!==a.sha256)
   throw Error('RT4A_STAGE_ASSET_MISMATCH:'+expected);
 }
 if(r.gasCandidate!==undefined){
  const g=r.gasCandidate;
  if(r.buildProfile!=='dev-fast'||g?.hardwareAcceptance!=='NOT_RUN'||!Array.isArray(g.assets)||g.assets.length!==GAS_CANDIDATE_ASSETS.length)throw Error('RT4A_GAS_RECEIPT_INVALID');
  if(JSON.stringify(readdirSync(join(bin,'rw08_shaders','gas_candidate')).sort())!==JSON.stringify(['dxr.dxil','raster.dxil','reflection.dxil']))throw Error('RT4A_GAS_DIRECTORY_INVENTORY');
  if(!Array.isArray(g.hosts)||g.hosts.length!==GAS_HOSTS.length)throw Error('RT4A_GAS_HOST_RECEIPT_INVALID');
  for(let i=0;i<GAS_HOSTS.length;++i){const a=g.hosts[i],dest=GAS_HOSTS[i],bytes=read(join(bin,dest));header(bytes,dest);if(a?.dest!==dest||a.size!==bytes.length||a.sha256!==sha(bytes))throw Error('RT4A_GAS_HOST_MISMATCH:'+dest);}
  for(let i=0;i<GAS_CANDIDATE_ASSETS.length;++i){
   const a=g.assets[i],expected=GAS_CANDIDATE_ASSETS[i][1];
   if(a?.dest!==expected||!Number.isInteger(a.size)||a.size<minSize||!/^[a-f0-9]{64}$/.test(a.sha256))throw Error('RT4A_GAS_RECEIPT_ASSET_INVALID:'+expected);
   const bytes=read(join(bin,expected));header(bytes,expected);
   if(bytes.length!==a.size||sha(bytes)!==a.sha256)throw Error('RT4A_GAS_STAGE_ASSET_MISMATCH:'+expected);
  }
 }else if(existsSync(join(bin,'rw08_shaders','gas_candidate')))throw Error('RT4A_GAS_UNRECEIPTED_PAYLOAD');
 if(r.debugLayer){
  if(r.debugLayer.dest!=='D3D12/d3d12SDKLayers.dll'||
    sha(read(join(bin,r.debugLayer.dest)))!==r.debugLayer.sha256)
   throw Error('RT4A_DEBUG_LAYER_MISMATCH');
 }
 need(join(bin,'RW_KERNEL_MAX.exe'),'RT4A_EDITOR_EXE_MISSING');
 // Classify a variant switch only after checking the actual staged payload.
 // A corrupt or unreceipted runtime must not look like a benign cache miss.
 if(expectedGas!==undefined && (typeof expectedGas!=='boolean'||expectedGas!==(r.gasCandidate!==undefined)))
   throw Error('RT4A_RUNTIME_VARIANT_MISMATCH: expected='+ (expectedGas?'gas':'ordinary')+' staged='+(r.gasCandidate!==undefined?'gas':'ordinary'));
 return {build,version:r.agilitySdkVersion,files:r.assets.length+(r.debugLayer?1:0)+(r.gasCandidate?.assets.length??0),...(r.gasCandidate?{gasCandidate:true}:{})};
}
const main=process.argv[1]&&resolve(process.argv[1])===fileURLToPath(import.meta.url);
if(main){
 try{
  const [cmd,root,qaDir,exeDir]=process.argv.slice(2);
  if(cmd==='stage'&&root&&qaDir&&exeDir){
   const dev=process.argv.includes('--dev');
   const a=stageRT4({root,qaDir:qaDir,exeDir:exeDir,dev,gas:process.env.RW_GPU_GAS_CANDIDATE_BUILD==='1'});
   if(a.gasCandidate)console.log('[PASS] RW_GAS_MATCHED_SHADER_PAYLOAD_STAGED 3/3; hardwareAcceptance=NOT_RUN');
   console.log(`[PASS] RC83_RT4A_APPLOCAL_RT3D_DEPLOYED assets=${a.files} sdk=${a.version} build=${a.build} profile=${process.argv.includes('--dev')?'dev-fast':'release'}`);
  }else if(cmd==='verify'&&root&&qaDir){
   const a=verifyRT4({root,exeDir:qaDir,...(process.argv.includes('--match-build-mode')?{expectedGas:process.env.RW_GPU_GAS_CANDIDATE_BUILD==='1'}:{})});
   console.log(`[PASS] RC83_RT4A_RUNTIME_ASSETS_VERIFIED assets=${a.files} sdk=${a.version} build=${a.build}`);
  }else throw Error('RT4A_USAGE: stage <root> <rt3d-build> <bin> | verify <root> <bin> [--match-build-mode]');
 }catch(e){
  const message=e?.message||String(e);
  // Reuse probe is not a launch verification or a successful build.
  const variantSwitch=process.argv[2]==='verify'&&process.argv.includes('--match-build-mode')&&process.argv.includes('--reuse-probe')&&message.startsWith('RT4A_RUNTIME_VARIANT_MISMATCH:');
  if(variantSwitch)console.log('[REBUILD_REQUIRED] '+message);else console.error('[FAIL] '+message);
  process.exitCode=1;
 }
}
