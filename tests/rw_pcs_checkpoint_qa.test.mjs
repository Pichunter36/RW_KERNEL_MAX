import {runInNewContext} from 'node:vm';
import test from 'node:test';
import assert from 'node:assert/strict';
import {mkdtempSync,mkdirSync,writeFileSync,readFileSync,rmSync,existsSync} from 'node:fs';
import {tmpdir} from 'node:os';
import {join,dirname} from 'node:path';
import {census} from '../scripts/verify_pcs_graph_census.mjs';
import {checkpointSteps,cargoTestsActuallyRan,runCheckpoint} from '../scripts/run_checkpoint_qa.mjs';
import {readCurrentFramePolicy} from '../scripts/verify_source_identity.mjs';
test('current source census accounts for historical inventory without equating source with acceptance',()=>{
 const c=census();assert.deepEqual(c.counts.generatorRoutes,{DYNAMIC_PINNED:1,REPLACED_AUTHORING:11,RESOURCE_INGRESS_FENCED:4,STATIC_SOURCE_CANDIDATE:162});
 assert.equal(c.counts.staticInputs,522);assert.equal(c.counts.staticUniformInputs,327);assert.equal(c.counts.typedDescriptors,244);assert.equal(c.counts.material,127);assert.equal(c.counts.sharedControls,55);
 assert.equal(c.generator.find(r=>r.id==='maskShape.circle@1').replacement.id,'shape2.circle@1');
 assert.deepEqual(c,JSON.parse(readFileSync(new URL('../doc/references/PCS_GRAPH_SOURCE_CENSUS.json',import.meta.url),'utf8')));
});
test('checkpoint plan uses one full source/JS run and all existing native routes; zero test count fails',()=>{
 const steps=checkpointSteps();assert.equal(new Set(steps.map(s=>s.id)).size,steps.length);
 assert.equal(steps.filter(s=>s.args.includes('scripts/run_source_preflight.mjs')).length,1);
 assert.equal(steps.filter(s=>s.args.includes('scripts/run_smoke_js_tests.mjs')).length,0);
 for(const id of ['cargo_all_targets','cargo_native_feature']){assert(steps.findIndex(s=>s.id===id)<steps.findIndex(s=>s.id==='full_source_preflight'));assert(steps.findIndex(s=>s.id==='initial_pinned_lock')<steps.findIndex(s=>s.id===id));}
 for(const name of ['rw_expression_core','rw_texture_engine','rw_kernel'])assert(steps.find(s=>s.id==='cargo_all_targets').args.includes(name));
 assert.ok(steps.find(s=>s.id==='pcs_native').attachments.length);assert.ok(steps.find(s=>s.id==='material_native_hardware'));
 assert.equal(cargoTestsActuallyRan('test result: ok. 0 passed; 0 failed; 1 ignored;'),false);
 assert.equal(cargoTestsActuallyRan('test result: ok. 1 passed; 0 failed; 0 ignored;'),true);
 assert.equal(cargoTestsActuallyRan('test result: ok. 1 passed; 0 failed; 0 ignored;\ntest result: FAILED. 0 passed; 1 failed; 0 ignored;'),false);
});
test('aggregate log records exact build, output, fresh child evidence and unrun gates on failure',async()=>{
 const base=mkdtempSync(join(tmpdir(),'rw-checkpoint-'));
 try{writeFileSync(join(base,'SOURCE_IDENTITY.json'),JSON.stringify({build:'test-build'}));mkdirSync(join(base,'logs'));const old=join(base,'logs','nested.log');writeFileSync(old,'old');let calls=0;
 const steps=[{id:'one',exe:'mock',args:[],attachments:['logs/nested.log']},{id:'two',exe:'mock',args:[],requireTests:true},{id:'three',exe:'mock',args:[]}];
 const result=await runCheckpoint({base,steps,output:()=>{},runner:async(_exe,_args,path)=>{calls++;writeFileSync(path,calls===1?'first output':'test result: ok. 0 passed; 0 failed; 0 ignored;');if(calls===1)writeFileSync(old,'fresh nested evidence');return 0;}});
 assert.equal(result.ok,false);assert.equal(calls,2);const text=readFileSync(result.log,'utf8');for(const token of ['BUILD test-build','first output','fresh nested evidence','[PASS] one','ZERO_OR_UNVERIFIED_NATIVE_TESTS','[FAIL] two','[NOT RUN] three','CHECKPOINT INCOMPLETE'])assert.ok(text.includes(token),token);
 }finally{rmSync(base,{recursive:true,force:true});}
});

import {summarizePcsNativeLog,requiredCheckpointTests} from '../scripts/run_pcs_native_qa.mjs';
test('native checkpoint requires individually passing named regression receipts in their own suite',()=>{
 const groups=['expression core','Construction regression','Generator native','Material native','Texture compiler native','Generator Editor PCS','Material Host PCS'];
 const targets=[3,1,7,4,3,1,1];
 const receipt=(group,status='ok',duplicate=false)=>['RW_KERNEL_MAX PCS native QA','test-build',...groups.flatMap((name,i)=>['[SUITE] '+name,...(name===group?[`test pcs::required_case ... ${status}`,...(duplicate?['test pcs::required_case ... ok']:[])]:[]),...Array(targets[i]).fill('test result: ok. 1 passed; 0 failed; 0 ignored;'),'[PASS] '+name]),'[PASS] PCS native suite commands completed; inspect test counts'].join('\n');
 const required={'Generator native':['required_case']};
 assert.ok(summarizePcsNativeLog(receipt('Generator native'),'test-build',required).passed);
 for(const log of [receipt('Material native'),receipt('Generator native','ignored'),receipt('Generator native','ok',true),receipt('none')])assert.ok(summarizePcsNativeLog(log,'test-build',required).errors.some(e=>e.startsWith('REQUIRED_NATIVE_TEST_NOT_PASSED')));
 assert.equal(Object.values(requiredCheckpointTests).flat().length,95);
 for(const name of ["pcs_material_s196_ordinary_off_projection_preserves_authored_sources","pcs_material_s196_canonical_owner_completion_preview_scene_parity","pcs_material_s196_uniform_owner_projection_is_atomic"])assert.ok(requiredCheckpointTests["Material Host PCS"].includes(name));
});

import {ROOT_BATCH_ROLES,rootBatchIssues} from '../scripts/verify_batch_entrypoints.mjs';
test('S185 root batch roles retain strict allowlist including only the approved QA entrypoint',()=>{
 const names=Object.keys(ROOT_BATCH_ROLES);assert.deepEqual(rootBatchIssues(names),[]);assert.equal(ROOT_BATCH_ROLES['RUN_CHECKPOINT_QA.bat'],'qualification');
 for(const mutant of [names.filter(n=>n!=='RUN_CHECKPOINT_QA.bat'),[...names,'RUN_RR_PILOT.BAT'],[...names,'unapproved.cmd']])assert.equal(rootBatchIssues(mutant).length,1);
 const bat=readFileSync(new URL('../RUN_CHECKPOINT_QA.bat',import.meta.url),'utf8');
 assert.ok(bat.indexOf('call :msvc')<bat.indexOf('node scripts\\run_checkpoint_qa.mjs'));assert.match(bat,/vcvars64\.bat/);assert.match(bat,/VSCMD_ARG_TGT_ARCH/);assert.match(bat,/where cl\.exe/);
 assert.doesNotMatch(bat,/RW_KERNEL_MAX\.exe|STANDALONE_RUN|--rr-pilot/i);
});

test('S185 bootstrap failure creates one aggregate log without running any gate',async()=>{
 const base=mkdtempSync(join(tmpdir(),'rw-checkpoint-bootstrap-'));
 try{writeFileSync(join(base,'SOURCE_IDENTITY.json'),JSON.stringify({build:'test-build'}));const bootstrapLog=join(base,'bootstrap.log');writeFileSync(bootstrapLog,'missing cl.exe');
 const r=await runCheckpoint({base,bootstrapLog,bootstrapFailed:true,output:()=>{},runner:async()=>{throw Error('must not start');}});const text=readFileSync(r.log,'utf8');assert.equal(r.ok,false);assert.match(text,/missing cl.exe/);assert.match(text,/\[FAIL\] MSVC bootstrap/);assert.equal((text.match(/\[NOT RUN\]/g)||[]).length,checkpointSteps().length);assert.doesNotMatch(text,/\[START\]/);
 }finally{rmSync(base,{recursive:true,force:true});}
});

test('S197 optical owner verification imports its native property types and retains mandatory MAS/SC tests',()=>{
 const host=readFileSync(new URL('../src-tauri/src/material_workspace_compiled.rs',import.meta.url),'utf8');
 assert.match(host,/use rw_material_system::property_pipeline::\{PreparedSource,PreparedSurface\};/);
 assert.ok(requiredCheckpointTests['Construction regression'].includes('s197_four_body_producer_roles_preserve_exact_ranges_and_retessellation'));
 assert.ok(requiredCheckpointTests['Material Host PCS'].includes('pcs_material_s197_staged_context_exact_demand_and_corner_uv'));
});

 test('S198 direct Cargo checks use a fresh private target without touching PREPARE or shared artifacts',async()=>{
 const base=mkdtempSync(join(tmpdir(),'rw-checkpoint-direct-'));
 try{
  writeFileSync(join(base,'SOURCE_IDENTITY.json'),JSON.stringify({build:'test-build'}));
  const cargoBase=join(base,'normal-target');mkdirSync(cargoBase);const sentinel=join(cargoBase,'old-rlib');writeFileSync(sentinel,'stale');
  const steps=[{id:'one',exe:'cargo',args:['check','--locked']},{id:'two',exe:'cargo',args:['test','--locked'],requireTests:true},{id:'three',exe:'mock',args:[]}];
  const targets=[];const run=async(exe,args,path,options)=>{
   if(exe==='cargo'){
    const target=args[args.indexOf('--target-dir')+1];targets.push(target);assert.ok(existsSync(target));assert.notEqual(target,cargoBase);
    assert.equal(options.env.CARGO_TARGET_DIR,target);assert.equal(options.env.CARGO_BUILD_BUILD_DIR,target);assert.equal(options.env.CARGO_INCREMENTAL,'0');assert.equal(args[args.indexOf('--manifest-path')+1],join(base,'Cargo.toml'));
   }else{assert.notEqual(options.env.CARGO_TARGET_DIR,targets.at(-1));assert.ok(!args.includes('--target-dir'));}
   writeFileSync(path,'test result: ok. 1 passed; 0 failed; 0 ignored;');return 0;
  };
  const first=await runCheckpoint({base,steps,cargoBase,runner:run,output:()=>{}});assert.ok(first.ok);assert.equal(targets[0],targets[1]);assert.ok(!existsSync(targets[0]));
  const second=await runCheckpoint({base,steps,cargoBase,runner:run,output:()=>{}});assert.ok(second.ok);assert.notEqual(targets[0],targets[2]);assert.equal(targets[2],targets[3]);assert.ok(!existsSync(targets[2]));
  const failed=await runCheckpoint({base,steps,cargoBase,output:()=>{},runner:async(_exe,args,path)=>{targets.push(args[args.indexOf('--target-dir')+1]);writeFileSync(path,'compiler failure');return 101;}});assert.equal(failed.ok,false);assert.ok(!existsSync(targets.at(-1)));assert.match(readFileSync(failed.log,'utf8'),/\[NOT RUN\] two/);
  assert.equal(readFileSync(sentinel,'utf8'),'stale');assert.match(readFileSync(second.log,'utf8'),/Fresh isolated direct Cargo target/);
 }finally{rmSync(base,{recursive:true,force:true});}
 });
 test('S198 authored frame uses one admitted corner sampler and explicit metric reference',()=>{
 const host=readFileSync(new URL('../src-tauri/src/editor_document/material_geometry.rs',import.meta.url),'utf8');
 const gpu=readFileSync(new URL('../engine/rw_kernel_gpu/src/regional_material.rs',import.meta.url),'utf8');
 assert.match(host,/regional_material::sample_authored_frame/);assert.match(host,/plan.sample_surface_frame/);assert.match(host,/height_normal_from_chart/);assert.match(gpu,/SC_AUTHORED_FRAME_REQUIRED/);assert.match(gpu,/sample_admitted_frame/);
 assert.ok(requiredCheckpointTests['Construction regression'].includes('s198_normal_ts_and_metric_height_reference'));
 assert.ok(requiredCheckpointTests['Material Host PCS'].includes('pcs_material_s198_staged_frame_corner_sign_and_missing'));
 });

test('S213 integration checkpoint does not repeat cold Cargo/full history and requires real frame gate',()=>{
 const fast=checkpointSteps('integration'),full=checkpointSteps('full');
 assert.equal(fast.length,8);assert.equal(full.length,15);
 assert.ok(fast.every(s=>s.exe!=='cargo'&&s.id!=='full_source_preflight'));
 assert.ok(fast.findIndex(s=>s.id==='prepare_pilot')<fast.findIndex(s=>s.id==='render_frame_smoke'));
 for(const id of ['pcs_native','gpu_packet_native','gpu_photometric_native','material_native_hardware'])assert.ok(full.some(s=>s.id===id)&&!fast.some(s=>s.id===id));
 assert.throws(()=>checkpointSteps('unknown'));
});

test('S236 engineering checkpoint retains ordinary linked gate and explicitly requests all contextual consumers',async()=>{
 const plan=checkpointSteps('gas');assert.deepEqual(plan.map(s=>s.id),checkpointSteps('integration').map(s=>s.id));
 assert.ok(plan.find(s=>s.id==='render_frame_smoke').args.includes('--gas'));assert.ok(!checkpointSteps('integration').find(s=>s.id==='render_frame_smoke').args.includes('--gas'));
 const base=mkdtempSync(join(tmpdir(),'rw-checkpoint-gas-'));
 try{writeFileSync(join(base,'SOURCE_IDENTITY.json'),JSON.stringify({build:'test-build'}));
  const steps=[{id:'one',exe:'mock',args:[]}];
  const r=await runCheckpoint({base,mode:'gas',steps,output:()=>{},runner:async(_exe,_args,path,options)=>{assert.equal(options.env.RW_GPU_GAS_CANDIDATE_BUILD,'1');writeFileSync(path,'test fixture');return 0;}});
  assert.ok(r.ok);assert.match(readFileSync(r.log,'utf8'),/GAS ENGINEERING CHECKPOINT COMPLETE/);
  const normal=await runCheckpoint({base,mode:'integration',steps,output:()=>{},runner:async(_exe,_args,path,options)=>{assert.equal(options.env.RW_GPU_GAS_CANDIDATE_BUILD,'0');writeFileSync(path,'ordinary fixture');return 0;}});assert.ok(normal.ok);
 }finally{rmSync(base,{recursive:true,force:true});}
 const smoke=readFileSync(new URL('../scripts/run_clos_frame_smoke.mjs',import.meta.url),'utf8');assert.match(smoke,/\['raster','dxr','reflection','preview','final'\]/);assert.match(smoke,/CLOS_FRAME_GAS_BUILD_MISMATCH/);assert.match(smoke,/GAS_MATCHED_NATIVE_EXPORTS/);assert.match(smoke,/GAS_NATIVE_FIVE_CONSUMERS/);
 // Execute the actual final GAS orchestration block with isolated fake
 // child processes. A failed consumer must not suppress the other receipts,
 // and no aggregate PASS may be emitted unless all five succeeded.
 const block=smoke.slice(smoke.lastIndexOf('if(gas){'));
 for(const failures of [[],['raster','reflection'],['dxr','final'],['cross-final'],['dxr-aov-normal'],['dxr-secondary-coat-normal'],['residency'],['reflection-secondary']]){
  const seen=[],logs=[];
  const env={ordinaryFinalFailure:null,msFailure:null,generalFailure:null,productionSurfaceFailure:null,extendedSurfaceFailure:null,extendedLongFailure:null,widthFailure:null,fuzzFailure:null,layerFailure:null,sssFailure:null,finalSssFailure:null,gas:true,qa:'qa',bin:'bin',exe:'smoke',join:(...a)=>a.join('/'),mkdirSync:()=>{},console:{log:s=>logs.push(s),error:s=>logs.push(s)},run:(_exe,args)=>{const mode=(args[2].startsWith('--gas-dxr-probe-')||args[2].startsWith('--gas-dxr-aov-')||args[2].startsWith('--gas-dxr-secondary-'))?args[2].slice(6):args[2].endsWith('-cross')?'cross-'+args[2].slice(6,-6):args[2].slice(6,-10);seen.push(mode);if(failures.includes(mode))throw Error('fixture rejected');}};
  if(failures[0]==='cross-final')assert.throws(()=>runInNewContext(block,{...env}),/GAS_CROSS_TARGET_INCOMPLETE final/);else if(failures[0]==='dxr-aov-normal')assert.throws(()=>runInNewContext(block,{...env}),/GAS_DXR_NUMERIC_AOV_INCOMPLETE normal/);else if(failures[0]==='dxr-secondary-coat-normal')assert.throws(()=>runInNewContext(block,{...env}),/GAS_DXR_SECONDARY_AOV_INCOMPLETE coat-normal/);else if(failures[0]==='residency')assert.throws(()=>runInNewContext(block,{...env}),/GAS_RESIDENCY_INCOMPLETE/);else if(failures[0]==='reflection-secondary')assert.throws(()=>runInNewContext(block,{...env}),/GAS_PRODUCTION_REFLECTION_INCOMPLETE/);else if(failures.length)assert.throws(()=>runInNewContext(block,{...env}),new RegExp('GAS_NATIVE_FIVE_CONSUMERS_INCOMPLETE 3/5 failed='+failures.join(',')));else runInNewContext(block,{...env});
  assert.deepEqual(seen,['raster','dxr','reflection','preview','final',...(failures.includes('dxr')?['dxr-probe-traversal','dxr-probe-bank','dxr-probe-vm','dxr-probe-batch','dxr-probe-small']:[]),...['owner-uv','attribute','normal','tangent','bitangent'].map(c=>'dxr-aov-'+c),...['owner-uv','attribute','normal','tangent','bitangent','base-normal','coat-normal','base-tangent','coat-tangent'].map(c=>'dxr-secondary-'+c),...['raster','dxr','reflection','preview','final'].map(c=>'cross-'+c),'residency','reflection-secondary']);
  assert.equal(logs.some(s=>s.startsWith('[PASS] GAS_NATIVE_FIVE_CONSUMERS;')),failures.length!==2);
  assert.equal(logs.filter(s=>s.startsWith('[GAS PASS] ')).length,failures.length===2?3:5);
  assert.equal(logs.some(s=>s.startsWith('[PASS] GAS_CROSS_TARGET_DOMAIN_PARITY;')),failures.length===0||failures[0]==='dxr-secondary-coat-normal'||failures[0]==='residency'||failures[0]==='reflection-secondary');
  assert.equal(logs.some(s=>s.startsWith('[PASS] GAS_DXR_SECONDARY_AOV;')),failures.length===0||failures[0]==='residency'||failures[0]==='reflection-secondary');
  assert.equal(logs.some(s=>s.startsWith('[PASS] GAS_RESIDENCY_LIFECYCLE;')),failures.length===0||failures[0]==='reflection-secondary');
  assert.equal(logs.some(s=>s.startsWith('[PASS] GAS_PRODUCTION_REFLECTION_AOV;')),failures.length===0);
 }

});

 test('WB29 current frame policy is checked before compile and again against the linked build',()=>{
 const root=new URL('../',import.meta.url);const read=p=>readFileSync(new URL(p,root),'utf8');
 const id=JSON.parse(read('SOURCE_IDENTITY.json'));const policy=JSON.parse(read('doc/references/CURRENT_FRAME_POLICY.json'));
 const base=mkdtempSync(join(tmpdir(),'rw-frame-policy-'));
 try{const dir=join(base,'doc/references');mkdirSync(dir,{recursive:true});
  const path=join(dir,'CURRENT_FRAME_POLICY.json');writeFileSync(path,JSON.stringify(policy));
  const ref=join(dir,policy.frameReference);writeFileSync(ref,readFileSync(new URL('doc/references/'+policy.frameReference,root)));
  assert.equal(policy.sourceBuild,id.build);assert.equal(readCurrentFramePolicy(base,id.build).rayDxilSHA256.length,64);
  assert.throws(()=>readCurrentFramePolicy(base,id.build+'-stale'),/CURRENT_FRAME_POLICY_MISMATCH/);
  writeFileSync(ref,'changed');assert.throws(()=>readCurrentFramePolicy(base,id.build),/CURRENT_FRAME_REFERENCE_MISMATCH/);
 }finally{rmSync(base,{recursive:true,force:true});}
 assert.match(read('scripts/verify_source_identity.mjs'),/readCurrentFramePolicy\(root,id.build\)/);
 assert.match(read('scripts/run_clos_frame_smoke.mjs'),/readCurrentFramePolicy\(root,verified.build\)/);
 });
 test('WB29 ordinary FINAL long-depth regression is mandatory without skipping GAS receipts',()=>{
 const read=p=>readFileSync(new URL('../'+p,import.meta.url),'utf8');
 const runner=read('scripts/run_clos_frame_smoke.mjs');const native=read('engine/rw_kernel_gpu/backends/d3d12_raster/raster_smoke.cpp');
 const qa=native.split('// Actual ordinary FINAL ABI')[1].split('#endif')[0];
 assert.match(qa,/std::vector<uint32_t>\{1u,5u,5u,6u,8u,12u,8u,8u,1u,5u,5u,5u,5u\}/);assert.match(qa,/rw_gpu_raster_draw_final_sample_v2/);
 assert.match(qa,/info.completed_fence==UINT64_MAX/);assert.match(qa,/rw_gpu_raster_draw_beauty_v1/);assert.match(qa,/ORDINARY_FINAL_HDR_NONFINITE/);
 const worker=read('engine/rw_kernel_gpu/runtime/dcomp/rw_gpu_dcomp_session.cpp').split('void run_final_job_impl(')[1].split('void run_final_job(void*')[0];
 for(const field of ['RW_FINAL_JOB_BEGIN','RW_FINAL_JOB_END','attemptedSample=n','acceptedFence=fence','detail+=";FINAL_RESTORE_RESET_FAILED"'])assert.ok(worker.includes(field),field);
 assert.ok(runner.indexOf('ORDINARY_FINAL_DEPTH_REGRESSION')<runner.lastIndexOf('if(gas){'));
 assert.ok(runner.lastIndexOf('ORDINARY_FINAL_DEPTH_REGRESSION_INCOMPLETE')>runner.lastIndexOf('GAS_DXR_SECONDARY_AOV;'));
 const logs=[];const start=runner.indexOf('let ordinaryFinalFailure=null;');const end=runner.lastIndexOf('if(gas){');
 const block=runner.slice(start,runner.indexOf('let msFailure=null;',start))+runner.slice(runner.lastIndexOf('if(ordinaryFinalFailure)'),runner.lastIndexOf('if(msFailure)'));assert.ok(end>runner.indexOf('let msFailure=null;',start));
 const env={qa:'qa',bin:'bin',exe:'smoke',join:(...a)=>a.join('/'),mkdirSync:()=>{},console:{log:s=>logs.push(s),error:s=>logs.push(s)},run:()=>{throw Error('device removed');}};
 assert.throws(()=>runInNewContext(block,{...env}),/ORDINARY_FINAL_DEPTH_REGRESSION_INCOMPLETE/);assert.ok(!logs.some(s=>s.startsWith('[PASS] ORDINARY_FINAL_DEPTH_REGRESSION')));
 const parityReceipts='[PASS] RW_FINAL_LONG_SAME_DEPTH_PARITY;\n[PASS] RW_FINAL_SHORT_REPEAT_PARITY;\n[PASS] RW_FINAL_LEGACY_EMISSION_PARITY; case=12\n[PASS] RW_FINAL_LEGACY_EMISSION_PARITY; case=13\n'+ '[FINAL EMISSION REFERENCE]\n'.repeat(3);
 const modes=[];logs.length=0;env.run=(_command,args,_marker,_rt,proofs)=>{modes.push(args.at(-1));assert.ok(proofs.includes('[FINAL LONG STATE READY]'));return parityReceipts;};
 runInNewContext(block,{...env});assert.equal(modes.length,5);assert.ok(logs.some(s=>s.startsWith('[PASS] ORDINARY_FINAL_DEPTH_REGRESSION')));
 for(const missing of ['parity','short-repeat','legacy-emission','emission-reference','fresh-compiled1080']){modes.length=0;logs.length=0;env.run=(_command,args)=>{modes.push(args.at(-1));if(missing==='fresh-compiled1080'&&args.at(-1).endsWith(missing))throw Error('device removed');return missing==='parity'?'':missing==='short-repeat'?parityReceipts.replace('[PASS] RW_FINAL_SHORT_REPEAT_PARITY;',''):missing==='legacy-emission'?parityReceipts.replace('[PASS] RW_FINAL_LEGACY_EMISSION_PARITY; case=13',''):missing==='emission-reference'?parityReceipts.replace('[FINAL EMISSION REFERENCE]',''):parityReceipts;};assert.throws(()=>runInNewContext(block,{...env}),/ORDINARY_FINAL_DEPTH_REGRESSION_INCOMPLETE/);assert.equal(modes.length,5);assert.ok(!logs.some(s=>s.startsWith('[PASS] ORDINARY_FINAL_DEPTH_REGRESSION')));}
 assert.match(worker,/!restoreSkipped&&rw08_host_set_rt_progressive_v1/);assert.match(worker,/if\(restoreSkipped\)require_gpu_reopen/);

 });

test('WB31 ordinary FINAL common sample identity has two matched build assets and fenced numeric receipts',()=>{
 const read=p=>readFileSync(new URL('../'+p,import.meta.url),'utf8');
 const rt='engine/rw_kernel_gpu/backends/rt_beauty/';
 const build=read('engine/rw_kernel_gpu/backends/d3d12_raster/build_raster.bat');
 const commands=build.split(/\r?\n/).filter(s=>s.includes('"%DXC_EXE%"')&&s.includes('rw_raster_final_'));
 assert.equal(commands.length,4);
 for(const c of commands){assert.match(c,/-D RW_RT_FINAL_STABLE_SEED=1/);assert.equal(c.includes('-D RW_RT_FINAL_LONG=1'),c.includes('rw_raster_final_long.dxil'));assert.equal(c.includes('-D RW_RT_FINAL_SHORT=1'),c.includes('rw_raster_final_short.dxil'));}
 const shader=read(rt+'rt3c2_pathtrace.hlsl');
 assert.match(shader,/#ifdef RW_RT_FINAL_STABLE_SEED\s*\/\/ Both ordinary FINAL binaries[\s\S]*?return rwFinalPathSeed\(finalPixel.x,finalPixel.y,\(uint\)CameraOrigin.w,depth\);\s*#endif/);
 const native=read(rt+'rt1b_shared_device.h');
 assert.match(native,/if\(compareLong&&legacyFinal\)throw std::runtime_error\("FINAL_QA_SELECTOR_CONFLICT"\)/);
 assert.match(native,/finalReference&&!gas&&\(!opticalFinal\|\|mixedOrdinaryFinal\)&&!finalLongPath&&!legacyFinal/);
 assert.match(native,/if\(finalReference&&!gas\)\{add\(&compareLong,sizeof\(compareLong\)\);add\(&legacyFinal,sizeof\(legacyFinal\)\);\}/);
 assert.match(native,/selectedState=std::move\(state\);selectedSbt=std::move\(table\);/);
 for(const stage of ['stage_rt_native_viewport','stage_rt4_native_viewport'])assert.match(read('scripts/'+stage+'.mjs'),/rw_raster_final_short\.dxil/);
 const runner=read('scripts/run_clos_frame_smoke.mjs');
 for(const marker of ['RW_FINAL_LONG_SAME_DEPTH_PARITY','RW_FINAL_SHORT_REPEAT_PARITY','RW_FINAL_LEGACY_EMISSION_PARITY; case=12','RW_FINAL_LEGACY_EMISSION_PARITY; case=13','FINAL_EMISSION_REFERENCE_RECEIPT_MISSING'])assert.ok(runner.includes(marker),marker);
});

 test('WB32 residency receipts require actual ordered, non-sentinel fences',()=>{
 const runner=readFileSync(new URL('../scripts/run_clos_frame_smoke.mjs',import.meta.url),'utf8');
 const start=runner.indexOf('function verifyGasResidency('),end=runner.indexOf('function run(',start);
 const verify=runInNewContext(runner.slice(start,end)+'\nverifyGasResidency',{console:{log:()=>{}}});
 const line=(event,fence)=>`[GAS RESIDENCY] event=${event} scene=3 fence=${fence}\n`;
 const expected=['publish','reuse','retire-replace','publish'];
 const good=line('publish',2)+line('reuse',4)+line('retire-replace',4)+line('publish',7);
 verify(good,expected);
 for(const bad of [good.replace('reuse','publish'),good.replace('fence=7','fence=3'),good.replace('fence=7','fence=18446744073709551615'),good.replace('fence=7','fence=0'),good+line('reuse',8),good.slice(0,good.lastIndexOf('[GAS'))])assert.throws(()=>verify(bad,expected),/GAS_RESIDENCY_RECEIPT_MISMATCH/);
 });

 test('WB33 actual Reflection capture is private, opt-in and fenced; history and repin enter real UMP',()=>{
 const read=p=>readFileSync(new URL('../'+p,import.meta.url),'utf8');const base='engine/rw_kernel_gpu/backends/d3d12_raster/';
 const shader=read(base+'raster_post.hlsl'),native=read(base+'raster_d3d12.cpp'),smoke=read(base+'raster_smoke.cpp');
 const hit=shader.slice(shader.indexOf('float3 rwDxrReflectionSample('),shader.indexOf('float3 rwDxrSceneReflection('));
 assert.match(hit,/writeAov=rwReflectionAovEnabled\(\)&&sampleIndex==0u/);assert.equal((hit.match(/query.TraceRayInline\(/g)||[]).length,1);
 assert.ok(hit.indexOf('rwReflectionEvaluate(')<hit.indexOf('RW_ReflectionHitAov.Store4(aovAddress+32u'));
 assert.match(native,/draw_fence!=gas_qa_primary_fence[\s\S]*?gas_qa_frame_sequence!=frame_sequence[\s\S]*?fence->GetCompletedValue\(\)==UINT64_MAX/);
 assert.match(native,/SetGraphicsRootUnorderedAccessView\(2,gas_reflection_aov->GetGPUVirtualAddress\(\)\)/);
 assert.match(smoke,/verify_reflection_witness\(words,draw.width,draw.height,edited\)/);
 const ump=read('src-tauri/src/material_composition_host.rs');assert.match(ump,/for \(scene,expected\) in \[\(reopened,[\s\S]*?seal_context_scene\(&doc,scene/);
 assert.match(ump,/edit_material_module_document_with_sources[\s\S]*?seal_context_scene\(&doc2,edited[\s\S]*?seal_context_scene\(&doc3,edited/);
});

 test('WB34 reflection receiver support and bounded GGX compensation reference are cumulative',()=>{
 const read=p=>readFileSync(new URL('../'+p,import.meta.url),'utf8');const base='engine/rw_kernel_gpu/backends/';
 const qa=read(base+'d3d12_raster/tests/rw_gas_raster_qa.h'),smoke=read(base+'d3d12_raster/raster_smoke.cpp');
 assert.ok(qa.indexOf('[REFLECTION RAW STATUS]')<qa.indexOf('reflection_witness_record(data.data()+i'));
 assert.ok(qa.indexOf('[REFLECTION ACTUAL AOV]')<qa.indexOf('RW_GAS_PRODUCTION_REFLECTION_COVERAGE'));
 assert.match(qa,/const double ly=inst\?2\.\*y:y/);assert.match(smoke,/f\.instances\[1\]\.model_column_major\[5\]=\.5f/);
 assert.match(smoke,/rw_gpu_raster_read_gas_primary_workbench_v1\(sid,draw.scene_revision,info.completed_fence,2u,receiverWeights/);
 assert.match(qa,/min_element\(stats.target.begin\(\),stats.target.end\(\)\)<16u/);
 const ref=read(base+'shared/rw_ggx_multiple_scatter_reference.h');assert.match(ref,/rwOpaqueVisibleNormal/);assert.match(ref,/rwMsBrdf/);assert.match(ref,/rwMsPdf/);assert.match(ref,/s\.response=eval\(v,s\.l\)/);
 assert.doesNotMatch(read(base+'shared/rw_opaque_lobes.hlsli'),/rw_ggx_multiple_scatter/);
 assert.match(read('scripts/s217_reintegration_qa.mjs'),/rw_s236_ggx_ms_portable\.cpp/);
 });

 test('WB35 actual FINAL multiple scattering is explicit, bounded and requires eight GPU jobs',()=>{
 const read=p=>readFileSync(new URL('../'+p,import.meta.url),'utf8');const rt='engine/rw_kernel_gpu/backends/rt_beauty/';
 const shader=read(rt+'rt3c2_pathtrace.hlsl'),native=read(rt+'rt1b_shared_device.h');
 assert.match(shader,/#ifdef RW_RT_FINAL_STABLE_SEED\s*#include "\.\.\/shared\/rw_ggx_ms_albedo_fit\.hlsli"/);
 assert.equal((shader.match(/specLobe\+=rwRtMsSupplement\(/g)||[]).length,2);
 assert.match(shader,/rwMsFitEligible\(alpha,metal,coat,bs.anisotropy,rwBaseSpecNeutral\(bs\)\)/);
 assert.match(shader,/RW_RT6_LightReserved.z==0x20000000u/);
 assert.match(native,/msScope=finalReference&&!gas&&!legacyFinal/);assert.match(native,/surface_mode\(msScope,finalAdaptive,msAuthorized,msOverride\)/);
 assert.match(native,/add\(&msCandidate,sizeof\(msCandidate\)\)/);assert.match(native,/if\(msCandidate\)lightList.metadata\[3\]=0x20000000u/);
 const smoke=read('engine/rw_kernel_gpu/backends/d3d12_raster/raster_smoke.cpp');const fixture=smoke.slice(smoke.indexOf('if(msSequence){'),smoke.indexOf('// Actual ordinary FINAL ABI'));
 assert.match(fixture,/rw_gpu_raster_set_environment_asset_v1\(sid,ibl.wstring\(\).c_str\(\)\)/);
 assert.match(fixture,/c<=\(layerSequence\?61u:fuzzSequence\?55u:widthSequence\?47u:extendedSequence\?35u:productionSequence\?27u:generalSequence\?20u:8u\)/);assert.match(fixture,/rw_gpu_raster_draw_resident_final_v1/);assert.match(fixture,/rw_gpu_raster_draw_final_sample_v2/);assert.match(fixture,/info.completed_fence==UINT64_MAX/);
 assert.match(fixture,/rw_final_ggx_ms_qa::reference/);assert.match(fixture,/excluded-narrow-aniso-domain/);
 const runner=read('scripts/run_clos_frame_smoke.mjs');const helper=runner.slice(runner.indexOf('function verifyFinalMsReceipts('),runner.indexOf('function verifyGeneralSurfaceReceipts('));
 const verify=runInNewContext(helper+'\nverifyFinalMsReceipts');
 const receipt=Array.from({length:8},(_,i)=>`[GGX MS FINAL FENCED] case=${i+1} fence=${16*(i+1)}\n`).join('')+Array.from({length:6},(_,i)=>`[GGX MS GPU FURNACE] case=${i+1} enabled=${Number(i>=1&&i<=4)} compiled=${Number(i===4)} depth=${i===3?8:5} interior=2640 sky=29088 mean=1,1,1 reference=1,1,1 error=0 sky_error=0\n`).join('')+['short-long','depth5-depth8','disabled-repeat','excluded-narrow-aniso-domain'].map((label,i)=>`[GGX MS GPU PARITY] ${label} hdr=0 albedo=0 normal=0 tolerance=${i<2?.0002:0}\n`).join('');
 verify(receipt);
 for(const bad of [receipt.replace('fence=16','fence=0'),receipt.replace('error=0','error=0.1'),receipt.replace('hdr=0','hdr=0.1'),receipt.replace('case=8','case=9'),receipt.replace('compiled=1','compiled=0'),receipt.replace('enabled=1','enabled=0'),receipt.replace('sky_error=0','sky_error=0.1'),receipt.replace('interior=2640','interior=0')])assert.throws(()=>verify(bad),/FINAL_GGX_MS_/);
 const block=runner.slice(runner.indexOf('let msFailure=null;'),runner.indexOf('let generalFailure=null;'))+runner.slice(runner.lastIndexOf('if(msFailure)'),runner.lastIndexOf('if(generalFailure)'));
 const logs=[];const env={targeted:false,verifyFinalMsReceipts:verify,qa:'qa',bin:'bin',exe:'smoke',join:(...a)=>a.join('/'),mkdirSync:()=>{},console:{log:s=>logs.push(s),error:s=>logs.push(s)},run:()=>receipt};
 runInNewContext(block,{...env});assert.ok(logs.some(s=>s.startsWith('[PASS] CLOS_I4_FINAL_GGX_MS_FURNACE')));
 logs.length=0;assert.throws(()=>runInNewContext(block,{...env,run:()=>{throw Error('GPU failed');}}),/CLOS_I4_FINAL_GGX_MS_FURNACE_INCOMPLETE/);assert.ok(!logs.some(s=>s.startsWith('[PASS] CLOS_I4_FINAL_GGX_MS_FURNACE')));
 });

 test('WB36 generalized surface uses actual FINAL Eval, existing proposal and requires twelve fenced GPU jobs',()=>{
 const read=p=>readFileSync(new URL('../'+p,import.meta.url),'utf8');const rt='engine/rw_kernel_gpu/backends/rt_beauty/';
 const shader=read(rt+'rt3c2_pathtrace.hlsl');
 assert.match(shader,/if\(rwRtGeneralizedSurface\(n,v,l,base,metallic,roughness,coatAmount,coatParams,baseSpec,pdf,diffLobe,specLobe\)\)return diffLobe\+specLobe/);
 assert.match(shader,/diffuse=\(1.f-metal\)\*base\*rwMsResidualDiffuse/);assert.match(shader,/specular=lerp\(ds\*bs.color,ms,metal\)/);
 assert.match(shader,/rwCoatTransmission\(nv,nl,1.f,cp\)\*\(1.f-cv\)\*\(1.f-cl\)/);assert.match(shader,/rwOpaqueMixturePdf\(nl\/RW_ANISO_PI,bm.pdf,coatPdf/);
 const fit=read('engine/rw_kernel_gpu/backends/shared/rw_ggx_ms_albedo_fit.hlsli');assert.match(fit,/rwMsGrazingRow/);assert.match(fit,/rwMsGeneralCoatEligible/);
 const smoke=read('engine/rw_kernel_gpu/backends/d3d12_raster/raster_smoke.cpp');assert.match(smoke,/general_reference\(mu,general,enabled\)/);assert.match(smoke,/GENERAL SURFACE A\/B/);
 const runner=read('scripts/run_clos_frame_smoke.mjs');const helper=runner.slice(runner.indexOf('function verifyGeneralSurfaceReceipts('),runner.indexOf('let ordinaryFinalFailure=null;'));
 const verify=runInNewContext(helper+'\nverifyGeneralSurfaceReceipts');
 const receipt=Array.from({length:12},(_,i)=>`[GGX MS FINAL FENCED] case=${i+9} fence=${16*(i+1)}\n`).join('')+Array.from({length:12},(_,i)=>`[GGX MS GPU FURNACE] case=${i+9} enabled=${Number(i<10)} compiled=${Number(i>=2)} depth=${i===4?8:5} interior=2640 sky=29088 mean=1,1,1 reference=1,1,1 error=0 sky_error=0\n`).join('')+['general-short-long','general-depth5-depth8'].map(label=>`[GGX MS GPU PARITY] ${label} hdr=0 albedo=0 normal=0 tolerance=0.0002\n`).join('')+'[GENERAL SURFACE A/B] case=19 hdr=0.1\n[GENERAL SURFACE A/B] case=20 hdr=0.1\n';
 verify(receipt);
 for(const bad of [receipt.replace('fence=16','fence=0'),receipt.replace('error=0','error=0.01'),receipt.replace('mean=1,1,1','mean=NaN,1,1'),receipt.replace('enabled=1','enabled=0'),receipt.replace('hdr=0.1','hdr=0'),receipt.replace('case=20','case=21'),receipt.replace('compiled=1','compiled=0'),receipt.replace('hdr=0 albedo','hdr=0.1 albedo')])assert.throws(()=>verify(bad),/FINAL_GENERAL_SURFACE_/);
 const block=runner.slice(runner.indexOf('let generalFailure=null;'),runner.indexOf('let productionSurfaceFailure=null;'))+runner.slice(runner.lastIndexOf('if(generalFailure)'),runner.lastIndexOf('if(productionSurfaceFailure)'));
 const logs=[];const env={targeted:false,verifyGeneralSurfaceReceipts:verify,qa:'qa',bin:'bin',exe:'smoke',join:(...a)=>a.join('/'),mkdirSync:()=>{},console:{log:s=>logs.push(s),error:s=>logs.push(s)},run:()=>receipt};
 runInNewContext(block,{...env});assert.ok(logs.some(s=>s.startsWith('[PASS] CLOS_I4_FINAL_GENERAL_SURFACE')));
 logs.length=0;assert.throws(()=>runInNewContext(block,{...env,run:()=>{throw Error('GPU failed');}}),/CLOS_I4_FINAL_GENERAL_SURFACE_INCOMPLETE/);assert.ok(!logs.some(s=>s.startsWith('[PASS] CLOS_I4_FINAL_GENERAL_SURFACE')));
 });

 test('WB37 native default production surface and ordered GPU U/F/D receipts are mandatory',()=>{
 const read=p=>readFileSync(new URL('../'+p,import.meta.url),'utf8');const runner=read('scripts/run_clos_frame_smoke.mjs');
 const helper=runner.slice(runner.indexOf('function verifyFinalProductionPolicy('),runner.indexOf('let ordinaryFinalFailure=null;'));
 const [policy,verify]=runInNewContext(helper+'\n[verifyFinalProductionPolicy,verifyFinalProductionSurfaceReceipts]');
 const policies=Array.from({length:7},(_,i)=>`[FINAL SURFACE POLICY] mode=production adaptive=${Number(i===3)} depth=${i===3?8:5} scene=${28+i}\n`).join('');
 const receipt=Array.from({length:7},(_,i)=>`[GGX MS FINAL FENCED] case=${21+i} fence=${100*(i+1)}\n[GGX MS GPU FURNACE] case=${21+i} enabled=1 compiled=1 depth=${i===3?8:5} interior=2640 sky=29088 mean=0.5,0.5,0.5 reference=0.5,0.5,0.5 error=0 sky_error=0\n[FINAL SURFACE SAMPLES] case=${21+i} adaptive=${Number(i===3)} spp=${i===3?256:16} min=${i===3?224:16} max=${i===3?256:16} total=${i===3?8000000:524288} converged=${i===3?100:0}\n`).join('')+['production-uniform-fixed','production-uniform-dynamic','production-unauthorized-off','production-edited-dynamic-uniform'].map(label=>`[GGX MS GPU PARITY] ${label} hdr=0 albedo=0 normal=0 tolerance=0.0002\n`).join('')+'[FINAL SURFACE EDIT] delta=0.1\n';
 policy(policies);verify(receipt);
 for(const bad of [policies.replace('mode=production','mode=qa-on'),policies.replace('scene=28','scene=29'),policies.replace('adaptive=1','adaptive=0')])assert.throws(()=>policy(bad),/FINAL_PRODUCTION_SURFACE_POLICY/);
 for(const bad of [receipt.replace('fence=100','fence=0'),receipt.replace('fence=100','fence=18446744073709551615'),receipt.replace('mean=0.5','mean=NaN'),receipt.replace('error=0','error=0.1'),receipt.replace('compiled=1','compiled=0'),receipt.replace('hdr=0','hdr=0.1'),receipt.replace('total=8000000','total=8388608'),receipt.replace('converged=100','converged=0'),receipt.replace('delta=0.1','delta=0')])assert.throws(()=>verify(bad),/FINAL_PRODUCTION_SURFACE_/);
 const block=runner.slice(runner.indexOf('let productionSurfaceFailure=null;'),runner.indexOf('let extendedSurfaceFailure=null;'))+runner.slice(runner.lastIndexOf('if(productionSurfaceFailure)'),runner.lastIndexOf('if(extendedSurfaceFailure)'));
 const logs=[];const env={verifyFinalProductionSurfaceReceipts:verify,verifyFinalProductionPolicy:policy,qa:'qa',bin:'bin',exe:'smoke',join:(...a)=>a.join('/'),mkdirSync:()=>{},console:{log:s=>logs.push(s),error:s=>logs.push(s)},run:(...args)=>{args[6](policies);return receipt;}};
 runInNewContext(block,{...env});assert.ok(logs.some(s=>s.startsWith('[PASS] CLOS_I4_FINAL_PRODUCTION_SURFACE')));
 assert.throws(()=>runInNewContext(block,{...env,run:()=>{throw Error('GPU failed');}}),/CLOS_I4_FINAL_PRODUCTION_SURFACE_INCOMPLETE/);
 });

test('WB38 extended canonical surface receipts are mandatory and fail closed',()=>{
 const runner=readFileSync(new URL('../scripts/run_clos_frame_smoke.mjs',import.meta.url),'utf8');
 const helper=runner.slice(runner.indexOf('function verifyFinalExtendedPolicy('),runner.indexOf('let ordinaryFinalFailure=null;'));
 const [policy,verify]=runInNewContext(helper+'\n[verifyFinalExtendedPolicy,verifyFinalExtendedSurfaceReceipts]');
 const policies=Array.from({length:8},(_,i)=>`[FINAL SURFACE POLICY] mode=production adaptive=0 depth=${i===7?8:5} scene=${35+i}\n`).join('');
 const receipt=Array.from({length:8},(_,i)=>`[GGX MS FINAL FENCED] case=${28+i} fence=${100*(i+1)}\n[GGX MS GPU FURNACE] case=${28+i} enabled=1 compiled=1 depth=${i===7?8:5} interior=2640 sky=29088 mean=0.5,0.5,0.5 reference=0.5,0.5,0.5 error=0 sky_error=0\n[FINAL SURFACE SAMPLES] case=${28+i} adaptive=0 spp=16 min=16 max=16 total=524288 converged=0\n`).join('')+'[GGX MS GPU PARITY] extended-mixed-depth5-depth8 hdr=0 albedo=0 normal=0 tolerance=0.0002\n';
 policy(policies);verify(receipt);
 for(const bad of [policies.replace('mode=production','mode=qa-on'),policies.replace('scene=35','scene=36')])assert.throws(()=>policy(bad),/FINAL_EXTENDED_SURFACE_POLICY/);
 for(const bad of [receipt.replace('fence=100','fence=0'),receipt.replace('mean=0.5','mean=NaN'),receipt.replace('compiled=1','compiled=0'),receipt.replace('hdr=0','hdr=0.1'),receipt.replace('total=524288','total=524287')])assert.throws(()=>verify(bad),/FINAL_EXTENDED_SURFACE_/);
 const block=runner.slice(runner.indexOf('let extendedSurfaceFailure=null;'),runner.indexOf('let extendedLongFailure=null;'))+runner.slice(runner.lastIndexOf('if(extendedSurfaceFailure)'),runner.lastIndexOf('if(extendedLongFailure)'));
 const logs=[];const env={targeted:false,verifyFinalExtendedPolicy:policy,verifyFinalExtendedSurfaceReceipts:verify,qa:'qa',bin:'bin',exe:'smoke',join:(...a)=>a.join('/'),mkdirSync:()=>{},console:{log:s=>logs.push(s),error:s=>logs.push(s)},run:(...args)=>{args[6](policies);return receipt;}};
 runInNewContext(block,{...env});assert.ok(logs.some(s=>s.startsWith('[PASS] CLOS_I4_FINAL_EXTENDED_SURFACE')));
 assert.throws(()=>runInNewContext(block,{...env,run:()=>{throw Error('GPU failed');}}),/CLOS_I4_FINAL_EXTENDED_SURFACE_INCOMPLETE/);
});


test('WB39 lean Short shares production specialization; independent Long gate cannot hide a Short failure',()=>{
 const read=p=>readFileSync(new URL('../'+p,import.meta.url),'utf8');
 const rt='engine/rw_kernel_gpu/backends/rt_beauty/';
 const shader=read(rt+'rt3c2_pathtrace.hlsl'),native=read(rt+'rt1b_shared_device.h'),fit=read('engine/rw_kernel_gpu/backends/shared/rw_ggx_ms_albedo_fit.hlsli');
 assert.equal((shader.match(/#if defined\(RW_RT_FINAL_LONG\) \|\| defined\(RW_RT_FINAL_SHORT\)/g)||[]).length,3);
 assert.match(shader,/#if !defined\(RW_RT_FINAL_LONG\) && !defined\(RW_RT_FINAL_SHORT\)[\s\S]*?pathHitT=rwRt3c2PairedSecondaryHitT/);
 assert.match(shader,/#ifdef RW_RT_FINAL_SHORT[\s\S]*?float rwRt6FinalContinuation\(uint depth\)\{return 1.0f;\}/);
 assert.match(native,/if\(finalShortPath&&maxIndirectDepth>5u\)throw/);
 assert.doesNotMatch(native,/(?:Get(?:Pipeline|Shader)|SetPipeline)StackSize\(/);assert.match(native,/\[FINAL LEAN STATE\] route=%s recursion=%u dxil_bytes=%zu/);
 assert.match(shader,/rwMsF82AverageRgb\(base,bs.color,bs.weight\)/);
 assert.match(fit,/#define RW_MSF_F82_LOOP \[loop\]/);assert.match(fit,/RW_MSF_F82_LOOP for\(int i=0;i<16;\+\+i\)/);
 const runner=read('scripts/run_clos_frame_smoke.mjs');
 const helper=runner.slice(runner.indexOf('function verifyFinalExtendedPolicy('),runner.indexOf('let ordinaryFinalFailure=null;'));
 const [policy,verify]=runInNewContext(helper+'\n[verifyFinalExtendedPolicy,verifyFinalExtendedSurfaceReceipts]');
 const policies=Array.from({length:8},(_,i)=>`[FINAL SURFACE POLICY] mode=production adaptive=0 depth=8 scene=${35+i}\n`).join('');
 const receipt=Array.from({length:8},(_,i)=>`[GGX MS FINAL FENCED] case=${28+i} fence=${100*(i+1)}\n[GGX MS GPU FURNACE] case=${28+i} enabled=1 compiled=1 depth=8 interior=2640 sky=29088 mean=0.5,0.5,0.5 reference=0.5,0.5,0.5 error=0 sky_error=0\n[FINAL SURFACE SAMPLES] case=${28+i} adaptive=0 spp=16 min=16 max=16 total=524288 converged=0\n`).join('')+'[GGX MS GPU PARITY] extended-mixed-long-repeat hdr=0 albedo=0 normal=0 tolerance=0.0002\n';
 policy(policies,true);verify(receipt,true);
 assert.throws(()=>policy(policies.replace('depth=8','depth=5'),true),/FINAL_EXTENDED_SURFACE_POLICY/);
 assert.throws(()=>verify(receipt.replace('extended-mixed-long-repeat','extended-mixed-depth5-depth8'),true),/FINAL_EXTENDED_SURFACE_PARITY/);
 assert.throws(()=>verify(receipt.replace('depth=8','depth=5'),true),/FINAL_EXTENDED_SURFACE_FURNACE/);
 const block=runner.slice(runner.indexOf('let extendedSurfaceFailure=null;'),runner.indexOf('let widthFailure=null;'))+runner.slice(runner.lastIndexOf('if(extendedSurfaceFailure)'),runner.lastIndexOf('if(widthFailure)'));
 const modes=[],logs=[];const env={targeted:false,verifyFinalExtendedPolicy:policy,verifyFinalExtendedSurfaceReceipts:verify,qa:'qa',bin:'bin',exe:'smoke',join:(...a)=>a.join('/'),mkdirSync:()=>{},console:{log:s=>logs.push(s),error:s=>logs.push(s)},run:(...args)=>{const mode=args[1].at(-1);modes.push(mode);if(mode==='--integration-final-extended-surface')throw Error('Short failed');args[6](policies);return receipt;}};
 assert.throws(()=>runInNewContext(block,env),/CLOS_I4_FINAL_EXTENDED_SURFACE_INCOMPLETE/);
 assert.deepEqual(modes,['--integration-final-extended-surface','--integration-final-extended-long']);
 assert.ok(logs.some(s=>s.startsWith('[PASS] CLOS_I4_FINAL_EXTENDED_LONG')));
});

 test('WB40 full isotropic width and bounded anisotropy use existing actual Eval and mandatory ordered FINAL receipts',()=>{
 const read=p=>readFileSync(new URL('../'+p,import.meta.url),'utf8');const rt='engine/rw_kernel_gpu/backends/rt_beauty/';const shader=read(rt+'rt3c2_pathtrace.hlsl');
 assert.match(shader,/rwMsWidthEligible\(alpha,bs.anisotropy\)/);assert.match(shader,/rwOpaqueMicrofacetAt\(n,v,l,h,alpha,bs.anisotropy,bs.tangent\)/);assert.match(shader,/rwOpaqueMicrofacetAt\(n,v,l,h,ca,cp.anisotropy,cp.tangent\)/);assert.match(shader,/rwRtMsAzimuth\(n,cp.tangent,v\)/);
 const fit=read('engine/rw_kernel_gpu/backends/shared/rw_ggx_ms_surface_moments.hlsli');assert.match(fit,/RW_MsmAnisoPacked\[4550\]/);assert.match(fit,/alpha>=.0016f&&alpha<=1.f/);assert.match(fit,/RW_MSM_LOOP for\(int j=0;j<10;/);
 const runner=read('scripts/run_clos_frame_smoke.mjs'),helper=runner.slice(runner.indexOf('function verifyFinalWidthPolicy('),runner.indexOf('let ordinaryFinalFailure=null;'));
 const [policy,verify]=runInNewContext(helper+'\n[verifyFinalWidthPolicy,verifyFinalWidthReceipts]');
 const policies=Array.from({length:12},(_,i)=>`[FINAL SURFACE POLICY] mode=production adaptive=0 depth=${i===9?8:5} scene=${43+i}\n`).join('');
 const receipt=Array.from({length:12},(_,i)=>`[GGX MS FINAL FENCED] case=${36+i} fence=${100*(i+1)}\n[GGX MS GPU FURNACE] case=${36+i} enabled=1 compiled=1 depth=${i===9?8:5} interior=2640 sky=29088 mean=0.5,0.5,0.5 reference=0.5,0.5,0.5 error=0 sky_error=0\n[FINAL SURFACE SAMPLES] case=${36+i} adaptive=0 spp=16 min=16 max=16 total=524288 converged=0\n`).join('')+['smooth-uniform-fixed','smooth-uniform-dynamic','anisotropic-depth5-depth8'].map(label=>`[GGX MS GPU PARITY] ${label} hdr=0 albedo=0 normal=0 tolerance=0.0002\n`).join('')+'[FINAL WIDTH TANGENT EDIT] delta=0.1\n';
 policy(policies);verify(receipt);
 for(const bad of [receipt.replace('fence=100','fence=0'),receipt.replace('depth=8','depth=5'),receipt.replace('delta=0.1','delta=0'),receipt.replace('total=524288','total=524287'),receipt.replace('mean=0.5','mean=NaN')])assert.throws(()=>verify(bad),/FINAL_WIDTH_/);
 assert.throws(()=>policy(policies.replace('mode=production','mode=qa-on')),/FINAL_WIDTH_POLICY/);
 const block=runner.slice(runner.indexOf('let widthFailure=null;'),runner.indexOf('let fuzzFailure=null;'))+runner.slice(runner.lastIndexOf('if(widthFailure)'),runner.lastIndexOf('if(fuzzFailure)'));
 const env={verifyFinalWidthReceipts:verify,verifyFinalWidthPolicy:policy,qa:'qa',bin:'bin',exe:'smoke',join:(...a)=>a.join('/'),mkdirSync:()=>{},console:{log:()=>{},error:()=>{}},run:()=>receipt};runInNewContext(block,env);assert.throws(()=>runInNewContext(block,{...env,run:()=>{throw Error('GPU failed');}}),/CLOS_I4_FINAL_SURFACE_WIDTH_INCOMPLETE/);
 });

test('WB41 targeted checkpoint uses the actual GAS build, preserves raw evidence, and never reports cumulative PASS',async()=>{
 const plan=checkpointSteps('targeted');assert.deepEqual(plan.map(s=>s.id),checkpointSteps('gas').map(s=>s.id));assert.deepEqual(plan.find(s=>s.id==='render_frame_smoke').args.slice(-2),['--gas','--targeted']);
 const base=mkdtempSync(join(tmpdir(),'rw-targeted-'));try{writeFileSync(join(base,'SOURCE_IDENTITY.json'),JSON.stringify({build:'test-build'}));
 const raw='[PASS] TARGET_CASE\n[PASS] RC83_RT3D_SHARED_GPU_DISPATCH; samples=1\n[INFO] RW_PERF_RASTER_COST; detail\n[NOT RUN] historical group\n';
 for(const code of [0,1]){const r=await runCheckpoint({base,mode:'targeted',steps:[{id:'one',exe:'mock',args:[]}],output:()=>{},runner:async(_e,_a,path,options)=>{assert.equal(options.env.RW_GPU_GAS_CANDIDATE_BUILD,'1');writeFileSync(path,raw);return code;}});const summary=readFileSync(r.log,'utf8');assert.equal(r.ok,code===0);assert.equal(readFileSync(join(dirname(r.log),'one.log'),'utf8'),raw);assert.match(summary,/RAW EVIDENCE.*sha256=[a-f0-9]{64}/);assert.match(summary,/TARGET_CASE/);assert.match(summary,/NOT RUN/);if(code===0){assert.doesNotMatch(summary,/RW_PERF_RASTER_COST|SHARED_GPU_DISPATCH|GAS ENGINEERING CHECKPOINT COMPLETE/);assert.match(summary,/TARGETED ENGINEERING CHECKPOINT COMPLETE/);}else{assert.match(summary,/RW_PERF_RASTER_COST/);assert.match(summary,/CHECKPOINT INCOMPLETE/);}}
 }finally{rmSync(base,{recursive:true,force:true});}
});

test('WB42 fresh Fuzz targets and FINAL still report evidence when baseline RAW107 fails',()=>{
 const runner=readFileSync(new URL('../scripts/run_clos_frame_smoke.mjs',import.meta.url),'utf8');
 const block=runner.slice(runner.indexOf('function verifyFuzzView('),runner.indexOf('function verifyFinalMsReceipts('));
 const receipt=target=>Array.from({length:5},(_,i)=>`[FUZZ VIEW FENCED] target=${target} case=${i} fence=${i+1}\n`).join('')+`[FUZZ VIEW EDIT] target=${target} pixels=9\n`+(target==='RAW107'?'[PASS] CLOS_I4_RAW107_ATLAS_ISOLATION\n':'');
 const verify=runInNewContext(block.slice(0,block.indexOf('const earlyFailures=[]'))+'\nverifyFuzzView');verify(receipt('RAW107'),'RAW107');
 for(const bad of [receipt('RAW107').replace('fence=1','fence=0'),receipt('RAW107').replace('pixels=9','pixels=0'),receipt('RAW107').replace('case=3','case=2')])assert.throws(()=>verify(bad,'RAW107'),/FUZZ_VIEW_RECEIPT/);
 const seen=[],logs=[];
 const env={qa:'qa',bin:'bin',exe:'smoke',built:'built',join:(...a)=>a.join('/'),mkdirSync:()=>{},readerPin:{rtImages:{},opticalImages:{}},exactImages:()=>{},console:{log:s=>logs.push(s),error:s=>logs.push(s)},run:(_exe,args)=>{const mode=args[2];seen.push(mode);if(mode==='--integration-rt')throw Error('device removed');if(mode==='--integration-fuzz-raster')return receipt('Raster');if(mode==='--integration-fuzz-rt')return receipt('RAW107');return '';},runFuzzFinal:()=>seen.push('FINAL Fuzz')};
 assert.throws(()=>runInNewContext(block,env),/CLOS_EARLY_TARGET_INCOMPLETE.*device removed/);
 assert.deepEqual(seen,['--integration-rt','--integration-raster','--integration-fuzz-raster','--integration-fuzz-rt','FINAL Fuzz']);
 assert.ok(logs.some(s=>s.includes('remaining FINAL and GAS regressions')));assert.ok(!logs.some(s=>s.startsWith('[PASS] CLOS fenced native')));
});


test('WB46 production SSS requires ordered fences and real weight/normal/ordinary-owner witnesses',()=>{
 const runner=readFileSync(new URL('../scripts/run_clos_frame_smoke.mjs',import.meta.url),'utf8');
 const start=runner.indexOf('function verifyProductionSss('),end=runner.indexOf("try{\n const out=join(qa,'raw107-spatial-sss')",start);
 const verify=runInNewContext(runner.slice(start,end)+'\nverifyProductionSss');
 const make=target=>Array.from({length:target==='FINAL'?6:2},(_,i)=>{const c=(target==='FINAL'?13:6)+i;return `[PRODUCTION SSS] target=${target} case=${c} error=.001 delta=${c===16||c===7?.1:c===18?.003:0} fence=${101+i}\n`;}).join('')+`[PASS] CLOS_I4_PRODUCTION_SSS; target=${target};\n`;
 verify(make('FINAL'),'FINAL',100n);verify(make('RAW107'),'RAW107',100n);
 for(const bad of [make('FINAL').replace('fence=101','fence=100'),make('FINAL').replace('delta=0.1','delta=0'),make('FINAL').replace('delta=0.003','delta=0'),make('FINAL').replace('error=.001','error=.1'),make('FINAL').replace('case=14','case=13')])assert.throws(()=>verify(bad,'FINAL',100n),/PRODUCTION_SSS_RECEIPT/);
 const rt=readFileSync(new URL('../engine/rw_kernel_gpu/backends/rt_beauty/rt1b_shared_device.h',import.meta.url),'utf8');
 assert.match(rt,/GetEnvironmentVariableW\(L"RW_GPU_RAW107_QA_DIAGNOSTICS",atlasQa,2\)==1u&&atlasQa\[0\]==L'1'&&\s*GetEnvironmentVariableW\(L"RW_GPU_RT_COAT_COMPARE"/);
});
