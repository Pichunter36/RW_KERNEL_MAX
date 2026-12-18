/** Local Windows qualification snapshot, NOT a signed distribution or installer.
 * Existing PREPARE verify-only remains the source-side authority. No compiler,
 * SDK installation, Pilot registry write or application launch is performed. */
import {readFileSync,readdirSync,lstatSync,existsSync,mkdirSync,mkdtempSync,renameSync,rmSync,realpathSync,copyFileSync,writeFileSync} from 'node:fs';
import {resolve,dirname,join,relative,isAbsolute} from 'node:path';
import {fileURLToPath} from 'node:url';
import {spawnSync} from 'node:child_process';
import {artifactSha as sha} from './bpo_verified_artifacts.mjs';
import {checkBinaryProvenance} from './binary_provenance.mjs';
import {validatePilotMode} from './rc18_pilot_verify_entry.mjs';
import {RT4_ASSETS,verifyRT4} from './stage_rt4_native_viewport.mjs';
import {RW08_REQUIRED_SHADER_ASSETS,validateStudioRwib} from './stage_rw08_shader_assets.mjs';
const root=resolve(dirname(fileURLToPath(import.meta.url)),'..');
export const CANDIDATE_META='rw-runtime-candidate.json';
const CONTRACT='rw.build.runtimeCandidate/1';
const OIDN_PIN='682d94ba57525ed177d73412e0ed903f576867bd048f830a5c6f63c56b25e8b8';
const NVIDIA=['sl.interposer.dll','sl.common.dll','sl.dlss.dll','nvngx_dlss.dll','sl.dlss_d.dll','nvngx_dlssd.dll'];
export const mandatoryRuntimeFiles=Object.freeze([...new Set([
 'rw_tool.manifest.json','rw_kernel_icon.png','SOURCE_IDENTITY.json',
 ...['RW_KERNEL_MAX.exe','RW_KERNEL_MAX.presentation.json','RW_KERNEL_MAX.build.json','rw_rt4_native_viewport.json','rw08_viewport_host.dll','rw_gpu_dcomp_present.dll','rw_kernel_gpu_raster.dll','rw_kernel_gpu_runtime.dll','rw_gpu_win32_present.dll','rw_gpu_win32_session.dll','rw_gpu_dcomp_session.dll','rw_kernel_gpu_dxr.dll','rw_kernel_gpu_dxr_first_frame.dxil','rw_kernel_gpu_dxr_studio_ibl.rwib'].map(x=>'bin/'+x),
 ...RW08_REQUIRED_SHADER_ASSETS.map(x=>'bin/rw08_shaders/'+x),...RT4_ASSETS.map(([,x])=>'bin/'+x),...NVIDIA.map(x=>'bin/streamline/'+x),
])].sort());
const safe=p=>typeof p==='string'&&p.split('/').every(x=>/^[A-Za-z0-9][A-Za-z0-9._ -]*$/.test(x)&&!x.endsWith('.')&&!x.endsWith(' ')&&!/^(?:CON|PRN|AUX|NUL|COM[1-9]|LPT[1-9])(?:\.|$)/i.test(x));
function regular(base,p){if(!safe(p))throw Error('RUNTIME_PATH_INVALID '+p);let f=base;const parts=p.split('/');for(const [i,name] of parts.entries()){f=join(f,name);const s=lstatSync(f);if(s.isSymbolicLink()||(i===parts.length-1?!s.isFile():!s.isDirectory()))throw Error('RUNTIME_FILE_TYPE '+p);}return f;}
function bytes(base,p){const f=regular(base,p),b=readFileSync(f);if(!b.length)throw Error('RUNTIME_EMPTY '+p);return b;}
function json(base,p){return JSON.parse(bytes(base,p).toString('utf8').replace(/^\uFEFF/,''));}
function row(base,p){const b=bytes(base,p);if(/\.(exe|dll)$/i.test(p)&&(b.length<64||b.toString('ascii',0,2)!=='MZ'))throw Error('RUNTIME_PE_INVALID '+p);if(p.endsWith('.dxil')&&(b.length<32||b.toString('ascii',0,4)!=='DXBC'))throw Error('RUNTIME_DXIL_INVALID '+p);if(p.endsWith('.rwib'))validateStudioRwib(b);return {path:p,size:b.length,sha256:sha(b)};}
function oidnFiles(base){const dir='bin/oidn-2.4.1';if(!existsSync(join(base,dir)))return [];
 const meta=dir+'/rw-oidn-stage.json',r=json(base,meta);if(r.archiveSha256!==OIDN_PIN||!Array.isArray(r.files)||!r.files.some(x=>x.name==='OpenImageDenoise.dll'))throw Error('RUNTIME_OIDN_RECEIPT_INVALID');
 const names=r.files.map(x=>x.name);if(new Set(names.map(x=>String(x).toLowerCase())).size!==names.length||names.some(n=>!safe(n)||n.includes('/')||n==='rw-oidn-stage.json'))throw Error('RUNTIME_OIDN_NAME_INVALID');
 if(JSON.stringify(readdirSync(join(base,dir)).sort())!==JSON.stringify([...names,'rw-oidn-stage.json'].sort()))throw Error('RUNTIME_OIDN_INVENTORY_MISMATCH');
 for(const x of r.files)if(sha(bytes(base,dir+'/'+x.name))!==x.sha256)throw Error('RUNTIME_OIDN_HASH '+x.name);
 return [...names.map(n=>dir+'/'+n),meta];}
export function candidateRows(base){const r=json(base,'bin/rw_rt4_native_viewport.json');const p=json(base,'bin/RW_KERNEL_MAX.build.json');const id=json(base,'SOURCE_IDENTITY.json');const tool=json(base,'rw_tool.manifest.json');
 if(tool.documentType!=='RW_TOOL'||tool.schemaVersion!=='0.4'||tool.toolId!=='rw_kernel_max'||tool.launch?.strategy!=='MANAGED_PROCESS'||tool.launch?.entry!=='bin/RW_KERNEL_MAX.exe'||tool.session?.contractVersion!=='0.1'||!id.build?.startsWith(tool.version+'/')||p.sourceBuild!==id.build||r.sourceBuild!==id.build||r.buildProfile!==p.profile)throw Error('RUNTIME_IDENTITY_MISMATCH');
 if(id.contract!=='RW_KERNEL_MAX_SOURCE_IDENTITY_0.1'||p.contract!=='RW_KERNEL_MAX_BINARY_PROVENANCE_0.1'||!['dev-fast','release'].includes(p.profile))throw Error('RUNTIME_PROFILE_INVALID');
 if(p.sourceIdentitySha256!==sha(bytes(base,'SOURCE_IDENTITY.json'))||p.executableSha256!==sha(bytes(base,'bin/RW_KERNEL_MAX.exe'))||p.executableSize!==bytes(base,'bin/RW_KERNEL_MAX.exe').length)throw Error('RUNTIME_EXE_PROVENANCE_MISMATCH');
 if(r.gasCandidate)throw Error('RUNTIME_GAS_ENGINEERING_NOT_EXPORTABLE');
 validatePilotMode(base);verifyRT4({root:base,exeDir:join(base,'bin')});
 const files=[...mandatoryRuntimeFiles,...(r.debugLayer?['bin/D3D12/d3d12SDKLayers.dll']:[]),...oidnFiles(base)].sort();
 return {sourceBuild:id.build,profile:p.profile,hardwareAcceptance:r.hardwareAcceptance,oidn:files.includes('bin/oidn-2.4.1/rw-oidn-stage.json')?'STAGED':'NOT_STAGED',files:files.map(f=>row(base,f))};}
function walk(base,dir=''){return readdirSync(join(base,dir),{withFileTypes:true}).flatMap(e=>{const p=dir?dir+'/'+e.name:e.name;if(!safe(p)||e.isSymbolicLink())throw Error('RUNTIME_EXTRA_PATH_INVALID '+p);if(e.isDirectory())return walk(base,p);if(!e.isFile())throw Error('RUNTIME_EXTRA_TYPE '+p);return [p];}).sort();}
export function verifyCandidate(base){const r=json(base,CANDIDATE_META);if(r.contract!==CONTRACT||r.status!=='LOCAL_QA_CANDIDATE_NOT_FOR_DISTRIBUTION')throw Error('RUNTIME_CANDIDATE_CONTRACT');const current=candidateRows(base);
 if(JSON.stringify(r.snapshot)!==JSON.stringify(current)||JSON.stringify(walk(base))!==JSON.stringify([...current.files.map(x=>x.path),CANDIDATE_META].sort()))throw Error('RUNTIME_CANDIDATE_MISMATCH');return current;}
export function stageCandidate(base,target){base=realpathSync(base);target=resolve(target);const parent=realpathSync(dirname(target));target=join(parent,target.split(/[\\/]/).at(-1));const rel=relative(base,target);if(!rel||(!rel.startsWith('..'+(process.platform==='win32'?'\\':'/'))&&rel!=='..'&&!isAbsolute(rel))||existsSync(target))throw Error('RUNTIME_TARGET_MUST_BE_NEW_EXTERNAL_DIRECTORY');
 const snapshot=candidateRows(base),stage=mkdtempSync(join(parent,'.rw-runtime-'));try{for(const r of snapshot.files){const dst=join(stage,r.path);mkdirSync(dirname(dst),{recursive:true});copyFileSync(regular(base,r.path),dst);if(JSON.stringify(row(stage,r.path))!==JSON.stringify(r))throw Error('RUNTIME_COPY_HASH '+r.path);}
  if(JSON.stringify(candidateRows(base))!==JSON.stringify(snapshot))throw Error('RUNTIME_INPUTS_CHANGED');writeFileSync(join(stage,CANDIDATE_META),JSON.stringify({contract:CONTRACT,status:'LOCAL_QA_CANDIDATE_NOT_FOR_DISTRIBUTION',snapshot},null,2)+'\n');verifyCandidate(stage);if(existsSync(target))throw Error('RUNTIME_TARGET_EXISTS');renameSync(stage,target);return snapshot;
 }finally{rmSync(stage,{recursive:true,force:true});}}
if(process.argv[1]&&resolve(process.argv[1])===fileURLToPath(import.meta.url)){
 try{const [mode,path]=process.argv.slice(2);if(!path)throw Error('usage: stage_runtime_candidate.mjs --stage-local <new-folder> | --verify <folder>');let r;
  if(mode==='--stage-local'){if(process.platform!=='win32')throw Error('RUNTIME_WINDOWS_REQUIRED');const prep=spawnSync(process.execPath,[join(root,'scripts/profile_prepare.mjs'),'--verify-only'],{cwd:root,stdio:'inherit'});if(prep.status!==0)throw Error('RUNTIME_SOURCE_VERIFY_FAILED');await checkBinaryProvenance(root);r=stageCandidate(root,path);}
  else if(mode==='--verify')r=verifyCandidate(resolve(path));else throw Error('RUNTIME_MODE');console.log(`[PASS] LOCAL_RUNTIME_CANDIDATE ${r.sourceBuild} profile=${r.profile} hardware=${r.hardwareAcceptance} files=${r.files.length} oidn=${r.oidn}; distribution=NOT_QUALIFIED`);
 }catch(e){console.error('[FAIL] '+e.message);process.exitCode=1;}
}
