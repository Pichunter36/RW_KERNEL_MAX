/** Actual staged DLL/shaders, one small fenced scene per execution route.
 * No new runtime deployment, no Pilot launch or publication. */
import {resolve,dirname,join} from 'node:path';
import {fileURLToPath} from 'node:url';
import {mkdirSync,mkdtempSync,copyFileSync,existsSync,readFileSync,writeFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {spawnSync} from 'node:child_process';
import {verifyRT4} from './stage_rt4_native_viewport.mjs';
import {readCurrentFramePolicy} from './verify_source_identity.mjs';
import {compactEvidence} from './run_checkpoint_qa.mjs';
const root=resolve(dirname(fileURLToPath(import.meta.url)),'..');
const bin=join(root,'bin'),built=join(root,'engine/rw_kernel_gpu/backends/rt_beauty/build/rt3d');
if(process.platform!=='win32')throw Error('CLOS_FRAME_WINDOWS_REQUIRED');
const gas=process.argv.includes('--gas');
const targeted=process.argv.includes('--targeted');if(targeted&&!gas)throw Error('TARGETED_REQUIRES_GAS_BUILD');
const verified=verifyRT4({root,exeDir:bin});
if(gas!==Boolean(verified.gasCandidate))throw Error('CLOS_FRAME_GAS_BUILD_MISMATCH');
console.log('[RECOVERY] exact staged runtime '+verified.build+'; assets='+verified.files);
const readerPin=readCurrentFramePolicy(root,verified.build);
const actualRay=createHash('sha256').update(readFileSync(join(bin,'rw08_shaders','rw_raster_rt3c2b_pathtrace.dxil'))).digest('hex');
if(readerPin.frameExpectation==='EXACT_UNCHANGED'){
 if(actualRay!==readerPin.rayDxilSHA256)throw Error('CURRENT_UNCHANGED_RAY_DXIL_MISMATCH expected='+readerPin.rayDxilSHA256+' actual='+actualRay);
 console.log('[PASS] Current unchanged ray DXIL '+actualRay);
}else{if(actualRay===readerPin.rayDxilSHA256)throw Error('CURRENT_CHANGED_RAY_NOT_LINKED');console.log('[PASS] Current source-matched changed ray DXIL '+actualRay+' historical='+readerPin.rayDxilSHA256+'; historical BMP gates remain mandatory');}
const parent=join(root,'logs','checkpoint');mkdirSync(parent,{recursive:true});const qa=mkdtempSync(join(parent,'frame-'));
const src=join(root,'engine/rw_kernel_gpu/backends/d3d12_raster/raster_smoke.cpp');
for(const name of ['rw_kernel_gpu_raster.dll','NRD.dll','NRI.dll','D3D12/D3D12Core.dll']){mkdirSync(dirname(join(qa,name)),{recursive:true});copyFileSync(join(bin,name),join(qa,name));}
if(existsSync(join(bin,'D3D12/d3d12SDKLayers.dll')))copyFileSync(join(bin,'D3D12/d3d12SDKLayers.dll'),join(qa,'D3D12/d3d12SDKLayers.dll'));
const exe=join(qa,'rw_clos_frame_smoke.exe');
const cleanEnv={...process.env};for(const key of Object.keys(cleanEnv))if(/^RW_GPU_(RT|RR|GAS_DXR_QA_PROBE|GAS_QA_DIAGNOSTICS|GAS_REFLECTION_AOV|RAW107_QA_DIAGNOSTICS|OPTICAL_QA_HDR|FINAL_QA_)/i.test(key))delete cleanEnv[key];
function verifyGasResidency(stderr,expected){
 const events=[...stderr.matchAll(/^\[GAS RESIDENCY\] event=(\S+) scene=(\d+) fence=(\d+)\r?$/gm)];
 if(events.length!==expected.length||events.some((e,i)=>e[1]!==expected[i]||BigInt(e[3])===0n||BigInt(e[3])===18446744073709551615n||(i&&BigInt(e[3])<BigInt(events[i-1][3]))))throw Error('GAS_RESIDENCY_RECEIPT_MISMATCH expected='+expected.join(',')+' observed='+events.map(e=>e[1]).join(','));
 console.log('[PASS] GAS_RESIDENCY_FENCE_SEQUENCE; '+events.length+' ordered native receipts');
}
let childSequence=0;
function run(command,args,marker,rt=false,stderrMarkers=[],residencyEvents=[],verifyStderr=null){
 const r=spawnSync(command,args,{cwd:qa,env:{...cleanEnv,...(rt?{RW_GPU_RT3D_EXPERIMENTAL:'1'}:{})},encoding:'utf8',maxBuffer:16*1024*1024,timeout:600000});
 const stdout=r.stdout||'',stderr=r.stderr||'',raw=stdout+'\n'+stderr;
 const failed=r.error||r.status!==0||(marker&&(!stdout.includes(marker)||/^(?:ERROR \(|FATAL \(|D3D12 ERROR:|\[FAIL\])/im.test(raw)));
 // Raw child logs are durable, even when a later independent group fails.
 const path=join(qa,'child-'+String(++childSequence).padStart(3,'0')+'.log');writeFileSync(path,raw);
 console.log('[RAW EVIDENCE] '+path+' bytes='+Buffer.byteLength(raw)+' sha256='+createHash('sha256').update(raw).digest('hex'));
 if(!targeted||failed){console.log(stdout);console.error(stderr);}else console.log(compactEvidence(raw));
 if(failed)throw Error('CLOS_FRAME_FAIL '+command+' '+(r.error||r.status)+' '+(marker||''));
 for(const proof of stderrMarkers)if(!stderr.includes(proof))throw Error('CLOS_FRAME_RECEIPT_MISSING '+proof+' raw='+path);
 if(residencyEvents.length)verifyGasResidency(stderr,residencyEvents);
 if(verifyStderr)verifyStderr(stderr);return stdout;
}
if(gas){
 // Actual matched exports, not an environment-variable or file-name claim.
 for(const [name,symbols] of [
  ['rw_kernel_gpu_raster.dll',['rw_gpu_raster_capture_gas_workbench_v1','rw_gpu_raster_release_gas_workbench_v1','rw_gpu_raster_draw_captured_gas_workbench_v1','rw_gpu_raster_final_captured_gas_workbench_v1','rw_gpu_raster_final_captured_gas_workbench_v2','rw_gpu_raster_draw_gas_workbench_v2','rw_gpu_raster_read_gas_primary_workbench_v1','rw_gpu_raster_read_gas_reflection_workbench_v1','rw_gpu_raster_final_sss_scene_v1','rw_gpu_raster_final_sss_scene_v2']],
  ['rw08_viewport_host.dll',['rw08_host_material_preview_gas_workbench_v1','rw08_host_capture_gas_workbench_v1','rw08_host_release_gas_workbench_v1','rw08_host_prepare_gas_workbench_v1','rw08_host_final_gas_workbench_v1','rw08_host_final_gas_workbench_v2','rw08_host_final_sss_scene_v1','rw08_host_final_sss_scene_v2']],
  ['rw_gpu_dcomp_session.dll',['rw_gpu_dcomp_session_set_scene_gas_workbench_v1']]]){
  const exports=run('dumpbin.exe',['/nologo','/exports',join(bin,name)]);
  for(const symbol of symbols)if(!new RegExp('\\b'+symbol+'\\b').test(exports))throw Error('CLOS_GAS_EXPORT_MISSING '+name+' '+symbol);
 }
 console.log('[PASS] GAS_MATCHED_NATIVE_EXPORTS; raster/host/dcomp');
}
run('cl.exe',['/nologo','/std:c++17','/EHsc','/O2','/W4','/DWIN32_LEAN_AND_MEAN','/DNOMINMAX','/DUNICODE','/D_UNICODE','/DRW_CLOS_FRAME_SMOKE_AGILITY',...(gas?['/DRW_GPU_GAS_CANDIDATE_BUILD']:[]),'/I'+built,src,join(built,'rw_kernel_gpu_raster.lib'),'/Fe:'+exe]);
function exactImages(out,pins,label){for(const [name,expected] of Object.entries(pins)){const actual=createHash('sha256').update(readFileSync(join(out,name))).digest('hex');if(actual!==expected)throw Error('S226_'+label+'_BMP_MISMATCH '+name+' '+actual+' expected='+expected);}console.log('[PASS] S226 '+label+' exact BMP '+Object.keys(pins).length);}
if(Object.keys(readerPin.rtImages).length!==15||Object.keys(readerPin.opticalImages).length!==6)throw Error('S226_IMAGE_PIN_COUNT');
function runFuzzFinal(){
 const out=join(qa,'ordinary-final-fuzz');mkdirSync(out);
 const stdout=run(exe,[join(bin,'rw08_shaders'),out,'--integration-final-fuzz'],'[PASS] RW_FINAL_FUZZ;',true,['[FINAL SHORT STATE READY]','[FINAL LONG STATE READY]','[FINAL GGX MS DISPATCH] depth=5 pipeline=short','[FINAL GGX MS DISPATCH] depth=8 pipeline=long']);
 const fenced=[...stdout.matchAll(/^\[GGX MS FINAL FENCED\] case=(\d+) fence=(\d+)/gm)];
 const numeric=[...stdout.matchAll(/^\[GGX MS GPU FURNACE\] case=(\d+) enabled=1 compiled=1 depth=(\d+)/gm)];
 if(fenced.length!==8||numeric.length!==8||fenced.some((x,i)=>Number(x[1])!==48+i||BigInt(x[2])===0n||BigInt(x[2])===18446744073709551615n||(i&&BigInt(x[2])<=BigInt(fenced[i-1][2])))||numeric.some((x,i)=>Number(x[1])!==48+i||Number(x[2])!==(i===4?8:5)))throw Error('FINAL_FUZZ_RECEIPTS');
 for(const name of ['fuzz-uniform-fixed','fuzz-uniform-dynamic','fuzz-depth5-depth8','fuzz-zero-repeat'])if(!stdout.includes('[GGX MS GPU PARITY] '+name+' '))throw Error('FINAL_FUZZ_PARITY_MISSING '+name);
 if(!stdout.includes('[FINAL FUZZ EDIT] delta='))throw Error('FINAL_FUZZ_EDIT_MISSING');
 console.log('[PASS] CLOS_I4_FINAL_FUZZ; eight actual FINAL jobs, energy oracle, U/F/D and off/restore');
}
function verifyFuzzView(output,target){
 if(target==='RAW107'&&!output.includes('[PASS] CLOS_I4_RAW107_ATLAS_ISOLATION'))throw Error('RAW107_ATLAS_ISOLATION_MISSING');
 const fences=[...output.matchAll(/^\[FUZZ VIEW FENCED\] target=(\S+) case=(\d+) fence=(\d+)\r?$/gm)];
 const edits=[...output.matchAll(/^\[FUZZ VIEW EDIT\] target=(\S+) pixels=(\d+)\r?$/gm)];
 if(fences.length!==5||fences.some((r,i)=>r[1]!==target||Number(r[2])!==i||BigInt(r[3])<=0n||BigInt(r[3])>=18446744073709551615n||(i&&BigInt(r[3])<=BigInt(fences[i-1][3])))||edits.length!==1||edits[0][1]!==target||Number(edits[0][2])<8)throw Error('FUZZ_VIEW_RECEIPT '+target);
}
const earlyFailures=[];
function earlyGroup(name,fn){try{fn();}catch(error){earlyFailures.push(name+':'+String(error));console.error('[RECOVERY FAIL] '+name+' '+String(error));}}
for(const [mode,marker] of [['rt','CLOS_RT_FRAME'],['raster','CLOS_RASTER_FRAME']])earlyGroup(mode,()=>{
 console.log('[RECOVERY START] '+mode+' '+new Date().toISOString());
 const out=join(qa,mode);mkdirSync(out);const output=run(exe,[join(bin,'rw08_shaders'),out,'--integration-'+mode],'[PASS] '+marker,mode!=='raster');
 if(mode==='rt')for(const proof of ['CLOS221_HIT_BINDINGS_FRAME','CLOS224_VM_REBIND_FRAME','CLOS224_VM_TYPED_FRAME','CLOS224_VM_LEGACY_FRAME'])if(!output.includes('[PASS] '+proof+';'))throw Error(proof+'_MISSING');
 if(mode==='rt')exactImages(out,readerPin.rtImages,'RT');
 console.log('[RECOVERY PASS] '+mode);
});
for(const mode of ['raster','rt'])earlyGroup('fuzz-'+mode,()=>{
 const target=mode==='rt'?'RAW107':'Raster',out=join(qa,'fuzz-view-'+mode);mkdirSync(out);
 const stdout=run(exe,[join(bin,'rw08_shaders'),out,'--integration-fuzz-'+mode],'[PASS] CLOS_I4_FUZZ_VIEW; target='+target+';',mode==='rt');verifyFuzzView(stdout,target);
});
if(earlyFailures.length===0){
 earlyGroup('relax',()=>{
  const relax=join(qa,'rw_clos_relax_smoke.exe');
  run('cl.exe',['/nologo','/std:c++17','/EHsc','/O2','/W4','/DWIN32_LEAN_AND_MEAN','/DNOMINMAX','/DUNICODE','/D_UNICODE','/I'+built,join(built,'../../rt3d_smoke.cpp'),join(built,'rw_kernel_gpu_raster.lib'),'/Fe:'+relax,'/link','d3d12.lib']);
  console.log('[RECOVERY START] relax '+new Date().toISOString());run(relax,[join(bin,'rw08_shaders'),qa,'--integration'],'[PASS] CLOS_RELAX_FRAME',true);console.log('[RECOVERY PASS] relax');
 });
 earlyGroup('optical',()=>{
  console.log('[RECOVERY START] optical '+new Date().toISOString());const out=join(qa,'optical');mkdirSync(out);run(exe,[join(bin,'rw08_shaders'),out,'--integration-optical'],'[PASS] CLOS_OPTICAL_FRAME',true);exactImages(out,readerPin.opticalImages,'OPTICAL');console.log('[RECOVERY PASS] optical');
 });
}else console.log('[NOT RUN] optical and RELAX — baseline or active Fuzz view failed');
if(earlyFailures.length){
 // A broken viewport must not mask the changed FINAL lobe. Fresh process only;
 // never retry a lost device/session. Remaining cumulative work is not useful.
 earlyGroup('final-fuzz',runFuzzFinal);
 console.log('[NOT RUN] remaining FINAL and GAS regressions — preceding target failed');
 throw Error('CLOS_EARLY_TARGET_INCOMPLETE '+earlyFailures.join('; '));
}
console.log('[PASS] CLOS fenced native Raster / RAW107 / optical / RELAX scene smoke; not full Pilot presentation qualification');
function verifyFinalMsReceipts(output){
 const fenced=[...output.matchAll(/^\[GGX MS FINAL FENCED\] case=(\d+) fence=(\d+)\r?$/gm)];
 const furnace=[...output.matchAll(/^\[GGX MS GPU FURNACE\] case=(\d+) enabled=(\d+) compiled=(\d+) depth=(\d+) interior=(\d+) sky=(\d+) mean=([^ ]+) reference=([^ ]+) error=(\S+) sky_error=(\S+)\r?$/gm)];
 const parity=[...output.matchAll(/^\[GGX MS GPU PARITY\] (\S+) hdr=(\S+) albedo=(\S+) normal=(\S+) tolerance=(\S+)\r?$/gm)];
 const numeric=(text,limit)=>Number.isFinite(Number(text))&&Number(text)>=0&&Number(text)<=limit;
 if(fenced.length!==8||fenced.some((e,i)=>Number(e[1])!==i+1||BigInt(e[2])===0n||BigInt(e[2])===18446744073709551615n||(i&&BigInt(e[2])<=BigInt(fenced[i-1][2]))))throw Error('FINAL_GGX_MS_FENCE_RECEIPT');
 if(furnace.length!==6||furnace.some((e,i)=>Number(e[1])!==i+1||Number(e[2])!==Number(i>=1&&i<=4)||Number(e[3])!==Number(i===4)||Number(e[4])!==(i===3?8:5)||Number(e[5])<256||Number(e[6])<256||!numeric(e[9],.025)||!numeric(e[10],.0002)))throw Error('FINAL_GGX_MS_FURNACE_RECEIPT');
 const labels=['short-long','depth5-depth8','disabled-repeat','excluded-narrow-aniso-domain'];
 if(parity.length!==4||parity.some((e,i)=>e[1]!==labels[i]||Number(e[5])!==(i<2?.0002:0)||!e.slice(2,5).every(v=>numeric(v,i<2?.0002:0))))throw Error('FINAL_GGX_MS_PARITY_RECEIPT');
}
// Same physical transport fixture and receipt schema as WB35, separate
// process and mandatory gate. No promotion from mere native compilation.
function verifyGeneralSurfaceReceipts(output){
 const fenced=[...output.matchAll(/^\[GGX MS FINAL FENCED\] case=(\d+) fence=(\d+)\r?$/gm)];
 const furnace=[...output.matchAll(/^\[GGX MS GPU FURNACE\] case=(\d+) enabled=(\d+) compiled=(\d+) depth=(\d+) interior=(\d+) sky=(\d+) mean=([^ ]+) reference=([^ ]+) error=(\S+) sky_error=(\S+)\r?$/gm)];
 const parity=[...output.matchAll(/^\[GGX MS GPU PARITY\] (\S+) hdr=(\S+) albedo=(\S+) normal=(\S+) tolerance=(\S+)\r?$/gm)];
 const ab=[...output.matchAll(/^\[GENERAL SURFACE A\/B\] case=(\d+) hdr=(\S+)\r?$/gm)];
 const numeric=(text,limit)=>Number.isFinite(Number(text))&&Number(text)>=0&&Number(text)<=limit;
 const rgb=text=>{const a=text.split(',').map(Number);return a.length===3&&a.every(v=>Number.isFinite(v)&&v>=0&&v<=1.025)?a:null;};
 if(fenced.length!==12||fenced.some((e,i)=>Number(e[1])!==i+9||BigInt(e[2])===0n||BigInt(e[2])===18446744073709551615n||(i&&BigInt(e[2])<=BigInt(fenced[i-1][2]))))throw Error('FINAL_GENERAL_SURFACE_FENCE_RECEIPT');
 if(furnace.length!==12||furnace.some((e,i)=>{const c=i+9,m=rgb(e[7]),r=rgb(e[8]);return Number(e[1])!==c||Number(e[2])!==Number(c<=18)||Number(e[3])!==Number(c>=11)||Number(e[4])!==(c===13?8:5)||Number(e[5])<256||Number(e[6])<256||!m||!r||!numeric(e[9],.025)||!numeric(e[10],.0002)||Math.abs(Math.max(...m.map((v,j)=>Math.abs(v-r[j])))-Number(e[9]))>3e-6;}))throw Error('FINAL_GENERAL_SURFACE_FURNACE_RECEIPT');
 const labels=['general-short-long','general-depth5-depth8'];
 if(parity.length!==2||parity.some((e,i)=>e[1]!==labels[i]||Number(e[5])!==.0002||!e.slice(2,5).every(v=>numeric(v,.0002))))throw Error('FINAL_GENERAL_SURFACE_PARITY_RECEIPT');
 if(ab.length!==2||ab.some((e,i)=>Number(e[1])!==19+i||!Number.isFinite(Number(e[2]))||Number(e[2])<.02))throw Error('FINAL_GENERAL_SURFACE_AB_RECEIPT');
}
function verifyFinalProductionPolicy(stderr){
 const rows=[...stderr.matchAll(/^\[FINAL SURFACE POLICY\] mode=(\S+) adaptive=(\d+) depth=(\d+) scene=(\d+)\r?$/gm)];
 if(rows.length!==7||rows.some((e,i)=>e[1]!=='production'||Number(e[2])!==Number(i===3)||Number(e[3])!==(i===3?8:5)||Number(e[4])!==28+i))throw Error('FINAL_PRODUCTION_SURFACE_POLICY_RECEIPT');
}
function verifyFinalProductionSurfaceReceipts(output){
 const fenced=[...output.matchAll(/^\[GGX MS FINAL FENCED\] case=(\d+) fence=(\d+)\r?$/gm)];
 const furnace=[...output.matchAll(/^\[GGX MS GPU FURNACE\] case=(\d+) enabled=(\d+) compiled=(\d+) depth=(\d+) interior=(\d+) sky=(\d+) mean=([^ ]+) reference=([^ ]+) error=(\S+) sky_error=(\S+)\r?$/gm)];
 const parity=[...output.matchAll(/^\[GGX MS GPU PARITY\] (\S+) hdr=(\S+) albedo=(\S+) normal=(\S+) tolerance=(\S+)\r?$/gm)];
 const samples=[...output.matchAll(/^\[FINAL SURFACE SAMPLES\] case=(\d+) adaptive=(\d+) spp=(\d+) min=(\d+) max=(\d+) total=(\d+) converged=(\d+)\r?$/gm)];
 const edit=[...output.matchAll(/^\[FINAL SURFACE EDIT\] delta=(\S+)\r?$/gm)];
 const numeric=(text,limit)=>Number.isFinite(Number(text))&&Number(text)>=0&&Number(text)<=limit;
 const rgb=text=>{const a=text.split(',').map(Number);return a.length===3&&a.every(v=>Number.isFinite(v)&&v>=0&&v<=1.025)?a:null;};
 if(fenced.length!==7||fenced.some((e,i)=>Number(e[1])!==21+i||BigInt(e[2])===0n||BigInt(e[2])>=18446744073709551615n||(i&&BigInt(e[2])<=BigInt(fenced[i-1][2]))))throw Error('FINAL_PRODUCTION_SURFACE_FENCE_RECEIPT');
 if(furnace.length!==7||furnace.some((e,i)=>{const m=rgb(e[7]),r=rgb(e[8]);return Number(e[1])!==21+i||e[2]!=='1'||e[3]!=='1'||Number(e[4])!==(i===3?8:5)||Number(e[5])<256||Number(e[6])<256||!m||!r||!numeric(e[9],.025)||!numeric(e[10],.0002)||Math.abs(Math.max(...m.map((v,j)=>Math.abs(v-r[j])))-Number(e[9]))>3e-6;}))throw Error('FINAL_PRODUCTION_SURFACE_FURNACE_RECEIPT');
 const labels=['production-uniform-fixed','production-uniform-dynamic','production-unauthorized-off','production-edited-dynamic-uniform'];
 if(parity.length!==4||parity.some((e,i)=>e[1]!==labels[i]||Number(e[5])!==.0002||!e.slice(2,5).every(v=>numeric(v,.0002))))throw Error('FINAL_PRODUCTION_SURFACE_PARITY_RECEIPT');
 if(samples.length!==7||samples.some((e,i)=>{const [c,a,spp,lo,hi,total,conv]=e.slice(1).map(Number),pixels=32768,adaptive=i===3;return c!==21+i||a!==Number(adaptive)||spp!==(adaptive?256:16)||lo>(hi)||hi>spp||lo<(adaptive?224:spp)||total<pixels*lo||total>pixels*hi||(adaptive?conv<1||conv>pixels||total>=pixels*spp:hi!==spp||total!==pixels*spp||conv!==0);} ))throw Error('FINAL_PRODUCTION_SURFACE_SAMPLE_RECEIPT');
 if(edit.length!==1||!Number.isFinite(Number(edit[0][1]))||Number(edit[0][1])<.02)throw Error('FINAL_PRODUCTION_SURFACE_EDIT_RECEIPT');
}
function verifyFinalExtendedPolicy(stderr,longOnly=false){
 const rows=[...stderr.matchAll(/^\[FINAL SURFACE POLICY\] mode=(\S+) adaptive=(\d+) depth=(\d+) scene=(\d+)\r?$/gm)];
 if(rows.length!==8||rows.some((e,i)=>e[1]!=='production'||e[2]!=='0'||Number(e[3])!==((longOnly||i===7)?8:5)||Number(e[4])!==35+i))throw Error('FINAL_EXTENDED_SURFACE_POLICY_RECEIPT');
}
function verifyFinalExtendedSurfaceReceipts(output,longOnly=false){
 const fences=[...output.matchAll(/^\[GGX MS FINAL FENCED\] case=(\d+) fence=(\d+)\r?$/gm)];
 const furnace=[...output.matchAll(/^\[GGX MS GPU FURNACE\] case=(\d+) enabled=(\d+) compiled=(\d+) depth=(\d+) interior=(\d+) sky=(\d+) mean=([^ ]+) reference=([^ ]+) error=(\S+) sky_error=(\S+)\r?$/gm)];
 const samples=[...output.matchAll(/^\[FINAL SURFACE SAMPLES\] case=(\d+) adaptive=(\d+) spp=(\d+) min=(\d+) max=(\d+) total=(\d+) converged=(\d+)\r?$/gm)];
 const parity=[...output.matchAll(/^\[GGX MS GPU PARITY\] (\S+) hdr=(\S+) albedo=(\S+) normal=(\S+) tolerance=(\S+)\r?$/gm)];
 const num=(v,max)=>Number.isFinite(Number(v))&&Number(v)>=0&&Number(v)<=max;
 const rgb=s=>{const a=s.split(',');return a.length===3&&a.every(v=>num(v,1.025))?a.map(Number):null;};
 if(fences.length!==8||fences.some((e,i)=>Number(e[1])!==28+i||BigInt(e[2])===0n||BigInt(e[2])>=18446744073709551615n||(i&&BigInt(e[2])<=BigInt(fences[i-1][2]))))throw Error('FINAL_EXTENDED_SURFACE_FENCE_RECEIPT');
 if(furnace.length!==8||furnace.some((e,i)=>{const a=rgb(e[7]),b=rgb(e[8]);return Number(e[1])!==28+i||e[2]!=='1'||e[3]!=='1'||Number(e[4])!==((longOnly||i===7)?8:5)||Number(e[5])<256||Number(e[6])<256||!a||!b||!num(e[9],.025)||!num(e[10],.0002)||Math.abs(Math.max(...a.map((v,j)=>Math.abs(v-b[j])))-Number(e[9]))>3e-6;}))throw Error('FINAL_EXTENDED_SURFACE_FURNACE_RECEIPT');
 if(samples.length!==8||samples.some((e,i)=>Number(e[1])!==28+i||e.slice(2).join(',')!=='0,16,16,16,524288,0'))throw Error('FINAL_EXTENDED_SURFACE_SAMPLE_RECEIPT');
 if(parity.length!==1||parity[0][1]!== (longOnly?'extended-mixed-long-repeat':'extended-mixed-depth5-depth8')||Number(parity[0][5])!==.0002||!parity[0].slice(2,5).every(v=>num(v,.0002)))throw Error('FINAL_EXTENDED_SURFACE_PARITY_RECEIPT');
}
function verifyFinalWidthPolicy(stderr){
 const rows=[...stderr.matchAll(/^\[FINAL SURFACE POLICY\] mode=(\S+) adaptive=(\d+) depth=(\d+) scene=(\d+)\r?$/gm)];
 if(rows.length!==12||rows.some((e,i)=>e[1]!=='production'||e[2]!=='0'||Number(e[3])!==(i===9?8:5)||Number(e[4])!==43+i))throw Error('FINAL_WIDTH_POLICY_RECEIPT');
}
function verifyFinalWidthReceipts(output){
 const fences=[...output.matchAll(/^\[GGX MS FINAL FENCED\] case=(\d+) fence=(\d+)\r?$/gm)];
 const furnace=[...output.matchAll(/^\[GGX MS GPU FURNACE\] case=(\d+) enabled=(\d+) compiled=(\d+) depth=(\d+) interior=(\d+) sky=(\d+) mean=([^ ]+) reference=([^ ]+) error=(\S+) sky_error=(\S+)\r?$/gm)];
 const samples=[...output.matchAll(/^\[FINAL SURFACE SAMPLES\] case=(\d+) adaptive=(\d+) spp=(\d+) min=(\d+) max=(\d+) total=(\d+) converged=(\d+)\r?$/gm)];
 const parity=[...output.matchAll(/^\[GGX MS GPU PARITY\] (\S+) hdr=(\S+) albedo=(\S+) normal=(\S+) tolerance=(\S+)\r?$/gm)];
 const edit=[...output.matchAll(/^\[FINAL WIDTH TANGENT EDIT\] delta=(\S+)\r?$/gm)];
 const num=(v,max)=>Number.isFinite(Number(v))&&Number(v)>=0&&Number(v)<=max;
 const rgb=s=>{const a=s.split(',');return a.length===3&&a.every(v=>num(v,1.025))?a.map(Number):null;};
 if(fences.length!==12||fences.some((e,i)=>Number(e[1])!==36+i||BigInt(e[2])===0n||BigInt(e[2])>=18446744073709551615n||(i&&BigInt(e[2])<=BigInt(fences[i-1][2]))))throw Error('FINAL_WIDTH_FENCE_RECEIPT');
 if(furnace.length!==12||furnace.some((e,i)=>{const a=rgb(e[7]),b=rgb(e[8]);return Number(e[1])!==36+i||e[2]!=='1'||e[3]!=='1'||Number(e[4])!==(i===9?8:5)||Number(e[5])<256||Number(e[6])<256||!a||!b||!num(e[9],.025)||!num(e[10],.0002)||Math.abs(Math.max(...a.map((v,j)=>Math.abs(v-b[j])))-Number(e[9]))>3e-6;}))throw Error('FINAL_WIDTH_FURNACE_RECEIPT');
 if(samples.length!==12||samples.some((e,i)=>Number(e[1])!==36+i||e.slice(2).join(',')!=='0,16,16,16,524288,0'))throw Error('FINAL_WIDTH_SAMPLE_RECEIPT');
 const labels=['smooth-uniform-fixed','smooth-uniform-dynamic','anisotropic-depth5-depth8'];
 if(parity.length!==3||parity.some((e,i)=>e[1]!==labels[i]||Number(e[5])!==.0002||!e.slice(2,5).every(v=>num(v,.0002))))throw Error('FINAL_WIDTH_PARITY_RECEIPT');
 if(edit.length!==1||!Number.isFinite(Number(edit[0][1]))||Number(edit[0][1])<.002)throw Error('FINAL_WIDTH_TANGENT_RECEIPT');
}
let ordinaryFinalFailure=null;
const finalFailures=[];
for(const mode of ['depth','fresh-6','fresh-8','fresh-12','fresh-compiled1080']){
 const finalOut=join(qa,'ordinary-final-'+mode);mkdirSync(finalOut);
 try{
  const sequence=mode==='depth';
  const output=run(exe,[join(bin,'rw08_shaders'),finalOut,'--integration-final-'+mode],sequence?'[PASS] RW_ORDINARY_FINAL_DEPTH;':'[PASS] RW_ORDINARY_FINAL_FRESH;',true,sequence?['[FINAL SHORT STATE READY]','[FINAL LEAN STATE] route=short','[FINAL LONG STATE READY]','[FINAL LEAN STATE] route=long','[FINAL LONG COMPARE DISPATCH]','[FINAL SAMPLE IDENTITY] mode=legacy-world-bits']:['[FINAL LONG STATE READY]']);
  if(sequence){
   for(const marker of ['[PASS] RW_FINAL_LONG_SAME_DEPTH_PARITY;','[PASS] RW_FINAL_SHORT_REPEAT_PARITY;','[PASS] RW_FINAL_LEGACY_EMISSION_PARITY; case=12','[PASS] RW_FINAL_LEGACY_EMISSION_PARITY; case=13'])
    if(!output.includes(marker))throw Error('FINAL_LONG_PARITY_RECEIPT_MISSING '+marker);
   if((output.match(/\[FINAL EMISSION REFERENCE\]/g)||[]).length!==3)throw Error('FINAL_EMISSION_REFERENCE_RECEIPT_MISSING');
  }
  console.log('[FINAL REGRESSION PASS] '+mode);
 }catch(error){finalFailures.push(mode+':'+String(error));console.error('[FINAL REGRESSION FAIL] '+mode+' '+String(error));}
}
if(finalFailures.length)ordinaryFinalFailure=finalFailures.join('; ');
else console.log('[PASS] ORDINARY_FINAL_DEPTH_REGRESSION; 13 repeated + 4 fresh jobs; common-sample depth 5 HDR/guide parity, short repeat, analytic legacy emission, 6-12 long paths, 1080p compiled and viewport restore');
let msFailure=null;
if(targeted)console.log('[NOT RUN] historical GGX MS 8 jobs — cumulative --gas only');
else try{
 const msOut=join(qa,'ordinary-final-ggx-ms');mkdirSync(msOut);
 const msOutput=run(exe,[join(bin,'rw08_shaders'),msOut,'--integration-final-ggx-ms'],'[PASS] RW_FINAL_GGX_MS_FURNACE;',true,['[FINAL SHORT STATE READY]','[FINAL LONG STATE READY]','[FINAL GGX MS DISPATCH] depth=5 pipeline=short','[FINAL GGX MS DISPATCH] depth=5 pipeline=long','[FINAL GGX MS DISPATCH] depth=8 pipeline=long']);
 verifyFinalMsReceipts(msOutput);
 console.log('[PASS] CLOS_I4_FINAL_GGX_MS_FURNACE; eight actual FINAL jobs, physical HDRI reference, indexed route and same-estimator parity; engineering candidate only');
 }catch(error){msFailure=String(error);console.error('[FINAL GGX MS FAIL] '+msFailure);}
let generalFailure=null;
if(targeted)console.log('[NOT RUN] historical generalized 12 jobs — cumulative --gas only');
else try{
 const generalOut=join(qa,'ordinary-final-general-surface');mkdirSync(generalOut);
 const output=run(exe,[join(bin,'rw08_shaders'),generalOut,'--integration-final-general-surface'],'[PASS] RW_FINAL_GENERAL_SURFACE;',true,['[FINAL SHORT STATE READY]','[FINAL LONG STATE READY]','[FINAL GGX MS DISPATCH] depth=5 pipeline=short','[FINAL GGX MS DISPATCH] depth=5 pipeline=long','[FINAL GGX MS DISPATCH] depth=8 pipeline=long']);
 verifyGeneralSurfaceReceipts(output);
 console.log('[PASS] CLOS_I4_FINAL_GENERAL_SURFACE; twelve actual FINAL jobs, dielectric/mixed/rough colored layer, same-estimator parity and A/B; engineering candidate only');
}catch(error){generalFailure=String(error);console.error('[FINAL GENERAL SURFACE FAIL] '+generalFailure);}
let productionSurfaceFailure=null;
try{
 const out=join(qa,'ordinary-final-production-surface');mkdirSync(out);
 const output=run(exe,[join(bin,'rw08_shaders'),out,'--integration-final-production-surface'],'[PASS] RW_FINAL_PRODUCTION_SURFACE;',true,['[FINAL SHORT STATE READY]','[FINAL LONG STATE READY]','[FINAL GGX MS DISPATCH] depth=5 pipeline=short','[FINAL GGX MS DISPATCH] depth=8 pipeline=long'],[],verifyFinalProductionPolicy);
 verifyFinalProductionSurfaceReceipts(output);
 console.log('[PASS] CLOS_I4_FINAL_PRODUCTION_SURFACE; seven actual FINAL jobs, canonical U/F/D, adaptive and native default policy');
}catch(error){productionSurfaceFailure=String(error);console.error('[FINAL PRODUCTION SURFACE FAIL] '+productionSurfaceFailure);}
let extendedSurfaceFailure=null;
try{
 const out=join(qa,'ordinary-final-extended-surface');mkdirSync(out);
 const output=run(exe,[join(bin,'rw08_shaders'),out,'--integration-final-extended-surface'],'[PASS] RW_FINAL_EXTENDED_SURFACE;',true,['[FINAL SHORT STATE READY]','[FINAL LONG STATE READY]','[FINAL GGX MS DISPATCH] depth=5 pipeline=short','[FINAL GGX MS DISPATCH] depth=8 pipeline=long'],[],verifyFinalExtendedPolicy);
 verifyFinalExtendedSurfaceReceipts(output);
 console.log('[PASS] CLOS_I4_FINAL_EXTENDED_SURFACE; eight actual FINAL jobs, F82, weight, rough diffuse, indexed and native default');
}catch(error){extendedSurfaceFailure=String(error);console.error('[FINAL EXTENDED SURFACE FAIL] '+extendedSurfaceFailure);}
let extendedLongFailure=null;
if(targeted)console.log('[NOT RUN] historical extended Long duplicate 8 jobs — cumulative --gas only');
else try{
 const out=join(qa,'ordinary-final-extended-long');mkdirSync(out);
 const output=run(exe,[join(bin,'rw08_shaders'),out,'--integration-final-extended-long'],'[PASS] RW_FINAL_EXTENDED_LONG;',true,['[FINAL LONG STATE READY]','[FINAL LEAN STATE] route=long','[FINAL GGX MS DISPATCH] depth=8 pipeline=long'],[],stderr=>verifyFinalExtendedPolicy(stderr,true));
 verifyFinalExtendedSurfaceReceipts(output,true);
 console.log('[PASS] CLOS_I4_FINAL_EXTENDED_LONG; eight independent actual native Long depth8 indexed FINAL jobs');
}catch(error){extendedLongFailure=String(error);console.error('[FINAL EXTENDED LONG FAIL] '+extendedLongFailure);}
let widthFailure=null;
try{
 const out=join(qa,'ordinary-final-width');mkdirSync(out);
 const output=run(exe,[join(bin,'rw08_shaders'),out,'--integration-final-width'],'[PASS] RW_FINAL_WIDTH;',true,['[FINAL SHORT STATE READY]','[FINAL LONG STATE READY]','[FINAL GGX MS DISPATCH] depth=5 pipeline=short','[FINAL GGX MS DISPATCH] depth=8 pipeline=long'],[],verifyFinalWidthPolicy);
 verifyFinalWidthReceipts(output);
 console.log('[PASS] CLOS_I4_FINAL_SURFACE_WIDTH; twelve actual native FINAL jobs, smooth/anisotropic base and Coat, U/F/D parity, tangent edit');
}catch(error){widthFailure=String(error);console.error('[FINAL WIDTH FAIL] '+widthFailure);}
let fuzzFailure=null;
try{runFuzzFinal();}catch(error){fuzzFailure=String(error);console.error('[FINAL FUZZ FAIL] '+fuzzFailure);}
let layerFailure=null,sssFailure=null,finalSssFailure=null;
try{
 const out=join(qa,'ordinary-final-layer');mkdirSync(out);
 const stdout=run(exe,[join(bin,'rw08_shaders'),out,'--integration-final-layer'],'[PASS] RW_FINAL_LAYER;',true,['[FINAL SHORT STATE READY]','[FINAL LONG STATE READY]','[FINAL GGX MS DISPATCH] depth=5 pipeline=short','[FINAL GGX MS DISPATCH] depth=8 pipeline=long']);
 const fenced=[...stdout.matchAll(/^\[GGX MS FINAL FENCED\] case=(\d+) fence=(\d+)/gm)],numeric=[...stdout.matchAll(/^\[GGX MS GPU FURNACE\] case=(\d+) enabled=1 compiled=1 depth=(\d+)/gm)];
 if(fenced.length!==6||numeric.length!==6||fenced.some((x,i)=>Number(x[1])!==56+i||BigInt(x[2])===0n||BigInt(x[2])===18446744073709551615n||(i&&BigInt(x[2])<=BigInt(fenced[i-1][2])))||numeric.some((x,i)=>Number(x[1])!==56+i||Number(x[2])!==(i===5?8:5))||!stdout.includes('[GGX MS GPU PARITY] layer-depth5-depth8 '))throw Error('FINAL_LAYER_RECEIPTS');
 console.log('[PASS] CLOS_I4_FINAL_LAYER; six fenced physical FINAL jobs, independent series oracle');
}catch(error){layerFailure=String(error);console.error('[FINAL LAYER FAIL] '+layerFailure);}
function verifyProductionSss(stdout,target,previousFence){
 const first=target==='FINAL'?13:6,count=target==='FINAL'?6:2;
 const rows=[...stdout.matchAll(/^\[PRODUCTION SSS\] target=(\S+) case=(\d+) error=(\S+) delta=(\S+) fence=(\d+)/gm)];
 if(rows.length!==count||!stdout.includes('[PASS] CLOS_I4_PRODUCTION_SSS; target='+target+';'))throw Error('PRODUCTION_SSS_MISSING '+target);
 for(let i=0;i<count;i++){
  const r=rows[i],c=first+i,e=Number(r[3]),d=Number(r[4]),f=BigInt(r[5]);
  if(r[1]!==target||Number(r[2])!==c||!Number.isFinite(e)||e<0||e>.018||!Number.isFinite(d)||d<0||f<=previousFence||f>=18446744073709551615n||(target==='FINAL'&&c===14&&d>2e-4)||((target==='FINAL'?c===16:c===7)&&d<.025)||(target==='FINAL'&&c===18&&d<.0005))throw Error('PRODUCTION_SSS_RECEIPT '+target+' '+c);
  previousFence=f;
 }
}
try{
 const out=join(qa,'raw107-spatial-sss');mkdirSync(out);
 const stdout=run(exe,[join(bin,'rw08_shaders'),out,'--integration-sss'],'[PASS] CLOS_I4_RAW107_SPATIAL_SSS;',true);
 const receipts=[...stdout.matchAll(/^\[SSS HDR\] case=(\d+) radius=\S+ thickness=\S+ mixed=(\d+) scatter=(\d+) mean=\S+ error=(\S+) delta=(\S+) fence=(\d+)/gm)];
 if(receipts.length!==6||receipts.some((x,i)=>Number(x[1])!==i||Number(x[2])!==Number(i>=3)||Number(x[3])!==Number(i===5)||!Number.isFinite(Number(x[4]))||Number(x[4])>.018||!Number.isFinite(Number(x[5]))||(i===5&&Number(x[5])<.02)||BigInt(x[6])===0n||BigInt(x[6])===18446744073709551615n||(i&&BigInt(x[6])<=BigInt(receipts[i-1][6]))))throw Error('RAW107_SPATIAL_SSS_RECEIPTS');
 verifyProductionSss(stdout,'RAW107',BigInt(receipts.at(-1)[6]));
 }catch(error){sssFailure=String(error);console.error('[SSS FAIL] '+sssFailure);}
try{
 const out=join(qa,'final-spatial-sss');mkdirSync(out);
 const stdout=run(exe,[join(bin,'rw08_shaders'),out,'--integration-final-sss'],'[PASS] CLOS_I4_FINAL_SPATIAL_SSS;',true,['[FINAL SSS DISPATCH] depth=5 pipeline=existing-optical-event-loop','[FINAL SSS DISPATCH] depth=12 pipeline=existing-optical-event-loop','[FINAL MIXED ORDINARY] depth=5 route=short','[FINAL MIXED ORDINARY] depth=12 route=long']);
 const receipts=[...stdout.matchAll(/^\[FINAL SSS HDR\] case=(\d+) indexed=(\d+) depth=(\d+) error=(\S+) delta=(\S+) fence=(\d+)/gm)];
 const parity=[...stdout.matchAll(/^\[FINAL SSS PARITY\] case=(\d+) delta=(\S+)/gm)];
 if(receipts.length!==13||receipts.some((x,i)=>Number(x[1])!==i||Number(x[2])!==Number(i!==6)||Number(x[3])!==((i===7||i===9||i===10)?12:5)||!Number.isFinite(Number(x[4]))||Number(x[4])>.018||!Number.isFinite(Number(x[5]))||((i===5||i===9)&&Number(x[5])<.02)||BigInt(x[6])===0n||BigInt(x[6])===18446744073709551615n||(i&&BigInt(x[6])<=BigInt(receipts[i-1][6])))||parity.length!==2||parity.some((x,i)=>Number(x[1])!==6+i||!Number.isFinite(Number(x[2]))||Number(x[2])>2e-4))throw Error('FINAL_SPATIAL_SSS_RECEIPTS');
 const adaptive=[...stdout.matchAll(/^\[FINAL OPTICAL ADAPTIVE\] case=(\d+) min=(\d+) max=(\d+) total=(\d+) converged=(\d+)/gm)];
 const adaptiveParity=[...stdout.matchAll(/^\[FINAL OPTICAL ADAPTIVE PARITY\] max=(\S+) mean=(\S+)/gm)];
 if(adaptiveParity.length!==1||!Number.isFinite(Number(adaptiveParity[0][1]))||!Number.isFinite(Number(adaptiveParity[0][2]))||Number(adaptiveParity[0][1])>.02||Number(adaptiveParity[0][2])>.001)throw Error('FINAL_OPTICAL_ADAPTIVE_PARITY');
 if(adaptive.length!==2||adaptive.some((x,i)=>Number(x[1])!==8+i||Number(x[2])<224||Number(x[3])>256||Number(x[2])>Number(x[3])||Number(x[4])<9216*Number(x[2])||Number(x[4])>=9216*256||Number(x[5])<1||Number(x[5])>9216)||!stdout.includes('[PASS] CLOS_I4_FINAL_MIXED_OPTICAL;'))throw Error('FINAL_MIXED_OPTICAL_RECEIPTS');
 verifyProductionSss(stdout,'FINAL',BigInt(receipts.at(-1)[6]));
}catch(error){finalSssFailure=String(error);console.error('[FINAL SSS FAIL] '+finalSssFailure);}
if(gas){
 // Each consumer is a fresh process/session. Collect all independent results
 // in one matched build even if a fixture fails; aggregate acceptance remains
 // fail-closed and ordinary regression above remains a prerequisite.
 const gasFailures=[];
 for(const mode of ['raster','dxr','reflection','preview','final']){
  const out=join(qa,'gas-'+mode);mkdirSync(out);
  console.log('[GAS START] '+mode);
  try{
   run(exe,[join(bin,'rw08_shaders'),out,'--gas-'+mode+'-workbench'],'[PASS] RW_GAS_'+mode.toUpperCase()+'_WORKBENCH;',mode==='dxr'||mode==='final');
   console.log('[GAS PASS] '+mode);
  }catch(error){gasFailures.push(mode);console.error('[GAS FAIL] '+mode+' '+String(error));}
 }
 if(gasFailures.includes('dxr')||gasFailures.includes('final')){
  // Separate process/device and explicit diagnostic markers. A successful
  // probe never converts a failed consumer into PASS.
  for(const probe of ['traversal','bank','vm','batch','small']){
   const out=join(qa,'gas-dxr-probe-'+probe);mkdirSync(out);
   console.log('[GAS DXR ISOLATION START] '+probe);
   try{run(exe,[join(bin,'rw08_shaders'),out,'--gas-dxr-probe-'+probe],'[PASS] RW_GAS_DXR_ISOLATION;',true);console.log('[GAS DXR ISOLATION PASS] '+probe);}
   catch(error){console.error('[GAS DXR ISOLATION FAIL] '+probe+' '+String(error));}
  }
 }
 const aovFailures=[];
 for(const channel of ['owner-uv','attribute','normal','tangent','bitangent']){
  const out=join(qa,'gas-dxr-aov-'+channel);mkdirSync(out);
  try{run(exe,[join(bin,'rw08_shaders'),out,'--gas-dxr-aov-'+channel],'[PASS] RW_GAS_DXR_NUMERIC_AOV;',true);console.log('[GAS AOV PASS] '+channel);}
  catch(error){aovFailures.push(channel);console.error('[GAS AOV FAIL] '+channel+' '+String(error));}
 }
 const secondaryFailures=[];
 for(const channel of ['owner-uv','attribute','normal','tangent','bitangent','base-normal','coat-normal','base-tangent','coat-tangent']){
  const out=join(qa,'gas-dxr-secondary-'+channel);mkdirSync(out);
  try{run(exe,[join(bin,'rw08_shaders'),out,'--gas-dxr-secondary-'+channel],'[PASS] RW_GAS_DXR_SECONDARY_AOV;',true);console.log('[GAS SECONDARY PASS] '+channel);}
  catch(error){secondaryFailures.push(channel);console.error('[GAS SECONDARY FAIL] '+channel+' '+String(error));}
 }
 const crossFailures=[];
 for(const mode of ['raster','dxr','reflection','preview','final']){
  const out=join(qa,'gas-cross-'+mode);mkdirSync(out);
  try{run(exe,[join(bin,'rw08_shaders'),out,'--gas-'+mode+'-cross'],'[PASS] RW_GAS_CROSS_'+mode.toUpperCase()+';',mode==='dxr'||mode==='final',[],mode==='final'?Array.from({length:4},(_,i)=>[...(i?['retire-replace']:[]),'publish',...Array(15).fill('reuse')]).flat():[]);console.log('[GAS CROSS PASS] '+mode);}
  catch(error){crossFailures.push(mode);console.error('[GAS CROSS FAIL] '+mode+' '+String(error));}
 }
 let residencyFailure=null;
 const residencyOut=join(qa,'gas-residency');mkdirSync(residencyOut);
 try{run(exe,[join(bin,'rw08_shaders'),residencyOut,'--gas-residency-workbench'],'[PASS] RW_GAS_RESIDENCY_WORKBENCH;',true,[],['publish','reuse','retire-replace','publish','retire-replace','publish','retire-replace','publish','retire-ordinary','publish','reuse','reuse','retire-replace','publish','reuse','reuse']);}
 catch(error){residencyFailure=String(error);console.error('[GAS RESIDENCY FAIL] '+residencyFailure);}
 let productionReflectionFailure=null;
 const productionReflectionOut=join(qa,'gas-production-reflection');mkdirSync(productionReflectionOut);
 try{run(exe,[join(bin,'rw08_shaders'),productionReflectionOut,'--gas-reflection-secondary-workbench'],'[PASS] RW_GAS_PRODUCTION_REFLECTION_AOV;',true);}
 catch(error){productionReflectionFailure=String(error);console.error('[GAS PRODUCTION REFLECTION FAIL] '+productionReflectionFailure);}
 if(gasFailures.length)throw Error('GAS_NATIVE_FIVE_CONSUMERS_INCOMPLETE '+(5-gasFailures.length)+'/5 failed='+gasFailures.join(','));
 console.log('[PASS] GAS_NATIVE_FIVE_CONSUMERS; hardware smoke only; managed UI and full AOV qualification remain open');
 if(aovFailures.length)throw Error('GAS_DXR_NUMERIC_AOV_INCOMPLETE '+aovFailures.join(','));
 console.log('[PASS] GAS_DXR_NUMERIC_AOV; 5/5 isolated hit channels; not full cross-target CLOS-4');
 if(crossFailures.length)throw Error('GAS_CROSS_TARGET_INCOMPLETE '+crossFailures.join(','));
 console.log('[PASS] GAS_CROSS_TARGET_DOMAIN_PARITY; 5/5 domain equivalence; primary guide subset; live managed UI remains open');
 if(secondaryFailures.length)throw Error('GAS_DXR_SECONDARY_AOV_INCOMPLETE '+secondaryFailures.join(','));
 console.log('[PASS] GAS_DXR_SECONDARY_AOV; 9/9 actual two-hop diagnostic channels; independent of production Reflection witness');
 if(residencyFailure)throw Error('GAS_RESIDENCY_INCOMPLETE '+residencyFailure);
 console.log('[PASS] GAS_RESIDENCY_LIFECYCLE; twelve native draws (Raster/RAW107/Reflection) and four 16-SPP FINAL captures; bounded exact capture residency and fence retirement');
 if(productionReflectionFailure)throw Error('GAS_PRODUCTION_REFLECTION_INCOMPLETE '+productionReflectionFailure);
 console.log('[PASS] GAS_PRODUCTION_REFLECTION_AOV; actual per-lobe RayQuery sample 0, FP32 owner/UV/frames/properties, edit/old pin and fenced readback; FINAL secondary capture remains open');
}

if(ordinaryFinalFailure)throw Error('ORDINARY_FINAL_DEPTH_REGRESSION_INCOMPLETE '+ordinaryFinalFailure);
if(msFailure)throw Error('CLOS_I4_FINAL_GGX_MS_FURNACE_INCOMPLETE '+msFailure);

if(generalFailure)throw Error('CLOS_I4_FINAL_GENERAL_SURFACE_INCOMPLETE '+generalFailure);

if(productionSurfaceFailure)throw Error('CLOS_I4_FINAL_PRODUCTION_SURFACE_INCOMPLETE '+productionSurfaceFailure);

if(extendedSurfaceFailure)throw Error('CLOS_I4_FINAL_EXTENDED_SURFACE_INCOMPLETE '+extendedSurfaceFailure);
if(extendedLongFailure)throw Error('CLOS_I4_FINAL_EXTENDED_LONG_INCOMPLETE '+extendedLongFailure);

if(widthFailure)throw Error('CLOS_I4_FINAL_SURFACE_WIDTH_INCOMPLETE '+widthFailure);
if(fuzzFailure)throw Error('CLOS_I4_FINAL_FUZZ_INCOMPLETE '+fuzzFailure);

if(layerFailure)throw Error('CLOS_I4_FINAL_LAYER_INCOMPLETE '+layerFailure);
if(sssFailure)throw Error('CLOS_I4_RAW107_SPATIAL_SSS_INCOMPLETE '+sssFailure);

if(finalSssFailure)throw Error('CLOS_I4_FINAL_SPATIAL_SSS_INCOMPLETE '+finalSssFailure);
