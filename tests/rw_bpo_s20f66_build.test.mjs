import test from 'node:test';
import assert from 'node:assert/strict';
import {mkdtempSync,mkdirSync,writeFileSync,readFileSync,existsSync,rmSync} from 'node:fs';
import {tmpdir} from 'node:os';
import {join,resolve,dirname} from 'node:path';
import {fileURLToPath} from 'node:url';
import {commonDxilJobs,parsedDxcCommand,jobLimit,runPool,makeShaderCache} from '../scripts/bpo_dxc_pool.mjs';
import {commonOutputs,mark,reuse,RECEIPT} from '../scripts/bpo_common_handoff.mjs';
import {runLogged,batchInvocation} from '../scripts/bpo_run_logged.mjs';
import {checks} from '../scripts/bpo_build_source_qa.mjs';
const root=resolve(dirname(fileURLToPath(import.meta.url)),'..');
const batch=join(root,'engine/rw_kernel_gpu/backends/d3d12_raster/build_raster.bat');
const source=readFileSync(batch,'utf8');
const newTmp=()=>mkdtempSync(join(tmpdir(),'rw_bpo_s66_'));
const withTmp=fn=>{const d=newTmp();try{return fn(d);}finally{rmSync(d,{recursive:true,force:true});}};
test('BPO common shader manifest matches 45 distinct original DXC invocations',()=>{
 const jobs=commonDxilJobs(source);
 assert.equal(jobs.length,45);assert.equal(commonOutputs(source).length,50);
 assert.ok(jobs.every(x=>x.command.includes('-Fo "%OUT%\\')));
});
test('BPO pool refuses silent shader list drift',()=>{
 assert.throws(()=>commonDxilJobs(source.replace('set "DXC_STEP=VSMain"','set "DXC_STEP=DAMAGED"')));
 assert.throws(()=>commonDxilJobs(source.replace('-Fo "%OUT%\\rw_raster_vs.dxil"','-Fo "%OUT%\\rw_raster_wire.dxil"')));
});
test('BPO direct DXC invocation preserves args and paths containing spaces',()=>{
 const command=commonDxilJobs(source)[0].command;
 const env={DXC_EXE:'C:\\SDK Tools\\dxc.exe',SRC:'C:\\App Files\\raster\\',OUT:'D:\\Build Output',DXC_INCLUDE:'C:\\App Files\\raster\\.'};
 const parsed=parsedDxcCommand(command,env);
 assert.equal(parsed.exe,env.DXC_EXE);
 assert.equal(parsed.args.at(-1),'C:\\App Files\\raster\\raster.hlsl');
 assert.equal(parsed.args[parsed.args.indexOf('-Fo')+1],'D:\\Build Output\\rw_raster_vs.dxil');
 assert.throws(()=>parsedDxcCommand(command,{}),/BPO_DXC_ENV_MISSING/);
});
test('BPO pool job bound 1..4, default 3',()=>{
 assert.equal(jobLimit(undefined),3);assert.equal(jobLimit('4'),4);
 for(const bad of ['0','5','2.5','abc'])assert.throws(()=>jobLimit(bad));
});
test('BPO same-session handoff hashes all 50 outputs and reuses them',()=>withTmp(d=>{
 const src=join(d,'src'),dst=join(d,'dst');mkdirSync(src);
 for(const name of commonOutputs(source))writeFileSync(join(src,name),`file:${name}`);
 const prev=process.env.RW_BPO_SESSION;const prevSdk=process.env.RW_STREAMLINE_SDK_ROOT;
 // Unit fixture has no compiler dependency. The production handoff still requires real MSVC/DXC.
 const fixtureProfile=()=>({contract:'BPO_TEST_COMPILER_PROFILE',compiler:'FAKE_MSVC',shaderCompiler:'FAKE_DXC'});
 const opts={profileProvider:fixtureProfile};
 process.env.RW_BPO_SESSION='FIXTURE_S66';delete process.env.RW_STREAMLINE_SDK_ROOT;
 try{
  mark(src,opts);reuse(src,dst,opts);
  for(const name of commonOutputs(source))assert.equal(readFileSync(join(dst,name),'utf8'),`file:${name}`);
  assert.ok(existsSync(join(dst,'bpo_common_reuse_proof.json')));
  assert.equal(Object.keys(JSON.parse(readFileSync(join(src,RECEIPT),'utf8')).files).length,50);
  // Hash corruption never becomes an accepted reused file.
  writeFileSync(join(src,'rw_raster_vs.dxil'),'CORRUPTED');
  assert.throws(()=>reuse(src,dst,opts),/COMMON_HASH_MISMATCH/);
  process.env.RW_BPO_SESSION='OTHER_SESSION';
  assert.throws(()=>reuse(src,dst,opts),/COMMON_SESSION_MISMATCH/);
 }finally{
  if(prev===undefined)delete process.env.RW_BPO_SESSION;else process.env.RW_BPO_SESSION=prev;
  if(prevSdk===undefined)delete process.env.RW_STREAMLINE_SDK_ROOT;else process.env.RW_STREAMLINE_SDK_ROOT=prevSdk;
 }
}));
test('BPO pool performs all jobs with mock DXC without a Windows compiler',async()=>{
 const d=newTmp();try{
  await runPool({batchPath:batch,outDir:d,limit:3,launch:async job=>{
   writeFileSync(join(d,job.output),Buffer.from([0x44,0x58,0x42,0x43]));return {code:0};
  }});
  assert.equal(commonDxilJobs(source).filter(x=>existsSync(join(d,x.output))).length,45);
 }finally{rmSync(d,{recursive:true,force:true});}
});
test('BPO shader cache detects modifications and corrupted payloads',()=>withTmp(d=>{
 const sourceDir=join(d,'shader'),output=join(d,'out'),cacheDir=join(d,'cache');
 mkdirSync(sourceDir);mkdirSync(output);
 for(let i=0;i<6;i++)writeFileSync(join(sourceDir,`shader${i}.hlsl`),`code ${i}`);
 const compiler=join(d,'dxc.exe');writeFileSync(compiler,'compiler v1');writeFileSync(join(d,'dxcompiler.dll'),'compiler DLL v1');writeFileSync(join(d,'dxil.dll'),'validator v1');
 const job=commonDxilJobs(source)[0];const payload=Buffer.concat([Buffer.from('DXBC'),Buffer.alloc(32,7)]);writeFileSync(join(output,job.output),payload);
 let cache=makeShaderCache({sourceDir,compiler,cacheDir,outDir:output});
 assert.ok(cache);cache.store(job);
 writeFileSync(join(output,job.output),'DIFFERENT_OUTPUT');
 assert.equal(cache.restore(job),true);
 assert.deepEqual(readFileSync(join(output,job.output)),payload);
 writeFileSync(join(sourceDir,'shader1.hlsl'),'changed include dependency');
 cache=makeShaderCache({sourceDir,compiler,cacheDir,outDir:output});
 assert.equal(cache.restore(job),false,'source change must invalidate');
 writeFileSync(join(sourceDir,'shader1.hlsl'),'code 1');
 writeFileSync(compiler,'compiler v2');
 cache=makeShaderCache({sourceDir,compiler,cacheDir,outDir:output});
 assert.equal(cache.restore(job),false,'compiler change must invalidate');
 writeFileSync(compiler,'compiler v1');writeFileSync(join(d,'dxil.dll'),'validator v2');
 cache=makeShaderCache({sourceDir,compiler,cacheDir,outDir:output});assert.equal(cache.restore(job),false,'validator change must invalidate');
}));
test('BPO pool fails on compiler error; no false PASS',async()=>{
 const d=newTmp();try{
  await assert.rejects(runPool({batchPath:batch,outDir:d,limit:2,launch:async job=>{
   if(job.output==='rw_raster_solid.dxil')return {code:3,output:'fixture compile error'};
   writeFileSync(join(d,job.output),'DXBC');return {code:0};
  }}),/BPO_DXC_POOL_FAILED/);
 }finally{rmSync(d,{recursive:true,force:true});}
});
test('BPO live logger preserves child exit and creates proof log',async()=>{
 const d=newTmp();try{
  const log=join(d,'output.log');
  assert.equal(await runLogged(process.execPath,['-e','process.stdout.write("HELLO\\n");process.exit(3)'],log,{heartbeatMs:20000}),3);
  assert.ok(readFileSync(log,'utf8').includes('HELLO'));
 }finally{rmSync(d,{recursive:true,force:true});}
});
test('BPO source gates preserve the RT hardware proof contract',()=>assert.deepEqual(checks(),[]));

// S20F68: Regression for Windows cmd.exe's non-C-runtime quote parsing.
// Prior BPO wrapper produced \" around the nested batch path and failed before MSVC.
test('BPO batch invocation uses cmd.exe verbatim quoting for spaced paths',()=>{
 const exe='D:\\Build Root\\RT Module\\build_rt3d_shared.bat';
 const cmd=batchInvocation(exe);
 assert.equal(cmd.cmd,'cmd.exe');
 assert.equal(cmd.windowsVerbatimArguments,true);
 assert.deepEqual(cmd.args,['/d','/s','/c',`call "${exe}"`]);
 assert.equal(cmd.args[3].includes('\\"'),false,'no C-runtime escape sequences in cmd payload');
 assert.throws(()=>batchInvocation('unsafe\nname.bat'),/BPO_BATCH_UNSAFE_ARGUMENT/);
 assert.throws(()=>batchInvocation('injected".bat'),/BPO_BATCH_UNSAFE_ARGUMENT/);
});
test('BPO Windows batch with spaces executes, relays log and returns real exit code',
 {skip:process.platform!=='win32'},async()=>{
 const d=mkdtempSync(join(tmpdir(),'RW BPO cmd spaces '));
 try{
  const bat=join(d,'native batch test.bat'),log=join(d,'batch-output.log');
  writeFileSync(bat,'@echo off\r\necho BPO_BATCH_EXECUTED\r\nexit /b 7\r\n');
  const cmd=batchInvocation(bat);
  const exit=await runLogged(cmd.cmd,cmd.args,log,{windowsVerbatimArguments:cmd.windowsVerbatimArguments});
  assert.equal(exit,7);
  assert.match(readFileSync(log,'utf8'),/BPO_BATCH_EXECUTED/);
 }finally{rmSync(d,{recursive:true,force:true});}
});

test('S236 same-session GAS handoff hashes nested shaders and rejects ordinary/candidate mixing',()=>withTmp(d=>{
 const src=join(d,'src'),dst=join(d,'dst');mkdirSync(src);
 for(const name of commonOutputs(source))writeFileSync(join(src,name),`file:${name}`);
 const prev=process.env.RW_BPO_SESSION;process.env.RW_BPO_SESSION='GAS_FIXTURE';
 const ordinary={profileProvider:()=>({compiler:'fixture'})},gas={...ordinary,gas:true};
 const privateFiles=['raster.dxil','dxr.dxil','reflection.dxil'];
 try{
  mark(src,ordinary);assert.throws(()=>reuse(src,dst,gas),/COMMON_FILE_MANIFEST_MISMATCH/);
  assert.throws(()=>mark(src,gas),/COMMON_MISSING/);
  mkdirSync(join(src,'gas_candidate'));for(const name of privateFiles)writeFileSync(join(src,'gas_candidate',name),name);
  mark(src,gas);assert.throws(()=>reuse(src,dst,ordinary),/COMMON_FILE_MANIFEST_MISMATCH/);
  reuse(src,dst,gas);assert.equal(Object.keys(JSON.parse(readFileSync(join(src,RECEIPT))).files).length,53);
  for(const name of privateFiles)assert.equal(readFileSync(join(dst,'gas_candidate',name),'utf8'),name);
  writeFileSync(join(src,'gas_candidate','dxr.dxil'),'stale');assert.throws(()=>reuse(src,dst,gas),/COMMON_HASH_MISMATCH/);
 }finally{if(prev===undefined)delete process.env.RW_BPO_SESSION;else process.env.RW_BPO_SESSION=prev;}
}));
