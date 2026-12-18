/** S20F67 developer build safety contracts. */
import {readFileSync} from 'node:fs';
import {resolve,join,dirname} from 'node:path';
import {fileURLToPath} from 'node:url';
const root=resolve(dirname(fileURLToPath(import.meta.url)),'..');
const read=p=>readFileSync(join(root,p),'utf8');
export function checks(readFile=read){
 const entry=readFile('PREPARE_FOR_RW_PILOT.bat'),base=readFile('scripts/prepare_windows_release.bat');
 const rt=readFile('engine/rw_kernel_gpu/backends/rt_beauty/build_rt3d_shared.bat');
 const stage=readFile('scripts/stage_rt4_native_viewport.mjs');
 const pre=readFile('scripts/run_source_preflight.mjs'),smoke=readFile('scripts/run_smoke_js_tests.mjs');
 const errors=[];const require=(cond,id)=>{if(!cond)errors.push(id);};
 require(/^set "RW_BUILD_MODE=dev"$/m.test(entry),'DEV_DEFAULT');
 require(entry.includes('"--release" set "RW_BUILD_MODE=release"'),'RELEASE_OPT_IN');
 require(base.includes('run_source_preflight.mjs" --fast'),'DEV_FAST_PREFLIGHT');
 require(base.includes('run_source_preflight.mjs" --full'),'RELEASE_FULL_PREFLIGHT');
 require(base.includes('cargo build --profile dev-fast --locked'),'CARGO_DEV_FAST');
 require(base.includes('cargo build --release --locked'),'RELEASE_CARGO_INTACT');
 require(/cargo clean --profile "%RUST_TARGET_PROFILE%" --locked -p rw_render_contracts -p rw_kernel_gpu -p rw_kernel_max/.test(base)&&base.indexOf('cargo clean --profile')<base.indexOf('cargo build --profile dev-fast'),'LOCAL_API_CACHE_REFRESH_BEFORE_BOTH_PROFILES');
 require(/^set "RW_BD_INCREMENTAL=1"$/m.test(entry),'BD_SMART_DEV_DEFAULT');
 require(entry.includes('if /I "%RW_BUILD_MODE%"=="release" set "RW_BD_INCREMENTAL=0"')&&entry.includes('BD_INCREMENTAL_DEV_ONLY'),'BD_RELEASE_ISOLATION');
 require(entry.includes('if "%RW_BD_LEGACY%"=="1" set "RW_BD_INCREMENTAL=0"')&&entry.includes('BD_CONFLICTING_BUILD_ROUTES'),'BD_EXPLICIT_LEGACY_ONLY');
 require(entry.indexOf('if "%VERIFY_ONLY%"=="1" (')<entry.indexOf('\n:build')&&entry.indexOf('\n:build')<entry.indexOf('rw_build_toolchain.mjs" resolve'),'BD_VERIFY_BEFORE_TOOLCHAIN');
 require(entry.includes('if "%RW_BD_PROFILE_CHILD%"=="1" goto :prepare')&&entry.includes('profile_prepare.mjs" %*')&&readFile('scripts/profile_prepare.mjs').includes('env:profileChildEnvironment()'),'BD_AUTO_PROFILE_SINGLE_CHILD');
 const bdSelect=base.indexOf('build_incremental_target.mjs" select'),bdCommit=base.indexOf('build_incremental_target.mjs" commit');
 require(bdSelect>0&&bdSelect<base.indexOf('cargo test --profile')&&bdCommit>base.indexOf('rc18_pilot_verify_entry.mjs')&&base.includes('build_incremental_target.mjs" abort'),'BD_LEASE_BEFORE_CARGO_AFTER_VERIFICATION');
 const apiGate=(pkg,test)=>{
  const line=base.split(/\r?\n/).find(l=>l.startsWith('cargo test --profile "%RUST_TARGET_PROFILE%" --locked ')&&l.endsWith('-p '+pkg+' --test '+test));
  return !!line&&base.indexOf(line)<base.indexOf('echo [3/7]');
 };
 require(apiGate('rw_kernel_gpu','reconstruction_public_api'),'PUBLIC_API_COMPILED_BEFORE_NATIVE_BUILD');
 require(apiGate('rw_material_system','public_api'),'MATERIAL_PUBLIC_API_COMPILED_BEFORE_NATIVE_BUILD');
 for(const file of ['engine/rw_kernel_gpu/src/lib.rs','sdk/rw_render_contracts_0_8/rust/src/lib.rs'])require(/^pub mod reconstruction;$/m.test(readFile(file)),'PUBLIC_RECONSTRUCTION_EXPORT:'+file);
 require(base.includes('RUST_TARGET_PROFILE=dev-fast'),'DEV_BINARY_PROFILE');
 require(entry.includes('binary_provenance.mjs" --write --profile dev-fast'),'DEV_PROVENANCE');
 require(rt.includes('if /I "%RW_BUILD_MODE%"=="dev" goto :bpo_dev_native_build'),'DEV_SKIP_PORTABLE_QA');
 require(rt.includes('hardware')||rt.includes('GPU acceptance NOT_RUN'),'DEV_NONACCEPTANCE');
 require(rt.includes('RC83_RT3D_8_FRAME_TEMPORAL_REPROJECTION_QA'),'RELEASE_GPU_PROOF_INTACT');
 require(stage.includes("hardwareAcceptance:dev?'NOT_RUN':'PASS'"),'RECEIPT_ACCEPTANCE_DISTINCT');
 require(stage.includes('RT4A_RELEASE_GPU_PROOF_REQUIRED'),'RELEASE_REQUIRES_PROOF');
 require(stage.includes('RT4A_DEV_PROOF_MISREPRESENTED'),'DEV_CANNOT_CLAIM_PROOF');
 const rasterSmoke=readFile('engine/rw_kernel_gpu/backends/d3d12_raster/raster_smoke.cpp');
 require(rasterSmoke.indexOf('#include <windows.h>')>=0&&rasterSmoke.indexOf('#include <windows.h>')<rasterSmoke.indexOf('#ifdef RW_GPU_GAS_CANDIDATE_BUILD'),'ORDINARY_RASTER_SMOKE_WINAPI');
 require(entry.includes('call :verify --reuse-probe')&&entry.includes('--match-build-mode --reuse-probe')&&stage.includes("if(variantSwitch)console.log('[REBUILD_REQUIRED] '")&&stage.includes('process.exitCode=1;'),'RT4_REUSE_PROBE_FAIL_CLOSED');
 require(smoke.includes('DEV_SMOKE_TESTS'),'SMOKE_DEV_SMALL_SET');
 require(pre.includes("file==='run_smoke_js_tests.mjs'?[mode==='fast'?'--dev':'--full']"),'FAST_TEST_ROUTE');
 return errors;
}
if(process.argv[1]&&resolve(process.argv[1])===fileURLToPath(import.meta.url)){
 const errors=checks();if(errors.length){errors.forEach(e=>console.error('[FAIL] '+e));process.exitCode=1;}
 else console.log('[PASS] S20F67 DEV build contracts incl. both public API gates');
}
