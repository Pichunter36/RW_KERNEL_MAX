import test from 'node:test';
import assert from 'node:assert/strict';
import {tmpdir} from 'node:os';
import {join} from 'node:path';
import {readFileSync} from 'node:fs';
import {compilerCandidates,runPortableCppQa} from '../scripts/portable_cpp_qa.mjs';

const source='engine/rw_kernel_gpu/backends/d3d12_raster/tests/rt_dlaa_input_s95_portable.cpp';

test('Windows before vcvars uses optional cl.exe, never g++ or /tmp',()=>{
 assert.deepEqual(compilerCandidates('win32',{}),[{command:'cl.exe',kind:'msvc',required:false}]);
 const calls=[];
 const status=runPortableCppQa({root:process.cwd(),source,label:'SIM_WIN_NO_VCVARS',
  platform:'win32',env:{},spawn:(cmd,args)=>{
   calls.push({cmd,args}); return {error:Object.assign(new Error('ENOENT'),{code:'ENOENT'})};
  }});
 assert.equal(status,'UNVERIFIED');
 assert.equal(calls.length,1);
 assert.equal(calls[0].cmd,'cl.exe');
 assert(calls[0].args.some(x=>x.startsWith('/Fe')&&x.endsWith('.exe')));
 assert(calls[0].args.some(x=>x.startsWith('/Fe'+join(tmpdir(),'rw-portable-cpp-'))));
});

test('Windows with MSVC executes portable C++ and failures are fatal',()=>{
 const calls=[];
 const status=runPortableCppQa({root:process.cwd(),source,label:'SIM_WIN_MSVC',
  platform:'win32',env:{},spawn:(cmd,args)=>{
   calls.push({cmd,args});return {status:0,stdout:cmd==='cl.exe'?'':'[PASS] portable executable',stderr:''};
  }});
 assert.equal(status,'PASS');
 assert.equal(calls[0].cmd,'cl.exe');
 assert(calls[0].args.some(x=>x==='/std:c++17'));
 assert(calls[0].args.includes('/W4')&&calls[0].args.includes('/WX'));
 assert(calls[0].args.includes('/DNOMINMAX'));
 assert(calls[0].args.some(x=>x.startsWith('/Fo')));
 assert(calls[1].cmd.endsWith('.exe'));
 assert.throws(()=>runPortableCppQa({root:process.cwd(),source,label:'SIM_COMPILE_ERROR',
  platform:'win32',env:{},spawn:()=>({status:2,stderr:'C2059 syntax error'})}),/CPP_COMPILE_FAIL/);
});

test('explicit CXX is required; Linux can fall back from GCC to Clang',()=>{
 assert.deepEqual(compilerCandidates('win32',{CXX:'clang-cl.exe'}),[{command:'clang-cl.exe',kind:'msvc',required:true}]);
 assert.deepEqual(compilerCandidates('linux',{}).map(x=>x.command),['g++','clang++']);
 assert.throws(()=>runPortableCppQa({root:process.cwd(),source,label:'SIM_EXPLICIT_CXX',
  platform:'win32',env:{CXX:'missing-cxx.exe'},spawn:()=>({error:Object.assign(new Error('ENOENT'),{code:'ENOENT'})})}),/CPP_COMPILE_FAIL/);
 const calls=[];
 assert.equal(runPortableCppQa({root:process.cwd(),source,label:'SIM_LINUX_FALLBACK',
  platform:'linux',env:{},spawn:(cmd,args)=>{
   calls.push(cmd);
   if(cmd==='g++')return {error:Object.assign(new Error('ENOENT'),{code:'ENOENT'})};
   return {status:0,stdout:'',stderr:''};
  }}),'PASS');
 assert.equal(calls[1],'clang++');
});

// CP866 bytes for the Russian word "Ошибка"; the ASCII warning and both streams must survive.
test('MSVC compiler errors retain stdout and decode localized stderr before profiling',()=>{
 const cp866=Buffer.from([0x8e,0xe8,0xa8,0xa1,0xaa,0xa0]);
 assert.throws(()=>runPortableCppQa({root:process.cwd(),source,label:'SIM_LOCALIZED_MSVC',
  platform:'win32',env:{},spawn:()=>({status:2,stdout:Buffer.from('fixture.cpp'),stderr:Buffer.concat([Buffer.from('C4244: '),cp866])})}),
  error=>error.message.includes('fixture.cpp')&&error.message.includes('C4244: Ошибка'));
});

// The regional material gate must detect MSVC C4456-class shadowing on GNU compilers too.
test('regional material portable gate enables strict shadow checking without weakening MSVC',()=>{
 for(const platform of ['linux','win32']){
  const calls=[];
  const status=runPortableCppQa({root:process.cwd(),source,label:'SIM_SHADOW',platform,env:{},checkShadowing:true,spawn:(cmd,args)=>{calls.push({cmd,args});return {status:0,stdout:'',stderr:''};}});
  assert.equal(status,'PASS');
  if(platform==='linux'){assert(calls[0].args.includes('-Wshadow'));assert(calls[0].args.includes('-Werror'));}
  else{assert(calls[0].args.includes('/W4'));assert(calls[0].args.includes('/WX'));}
 }
});

test('S186 protects the Windows scheduler include order and matrix limit under hostile macros',()=>{
 const read=p=>readFileSync(new URL('../'+p,import.meta.url),'utf8');
 const scheduler=read('engine/rw_kernel_gpu/runtime/rw_gpu_session.cpp');
 assert.ok(scheduler.indexOf('#define NOMINMAX')>=0&&scheduler.indexOf('#define NOMINMAX')<scheduler.indexOf('#include <objbase.h>'));
 const matrix=read('engine/rw_kernel_gpu/backends/d3d12_raster/rw_raster_matrix.h');
 assert.match(matrix,/\(std::numeric_limits<float>::max\)\(\)/);
 assert.match(read('scripts/final_s123_source_qa.mjs'),/rw_s186_win_macro_portable\.cpp/);
});

// The quadrature suite is deliberately optimized without disabling asserts.
test('numeric portable gate opts in to optimization without NDEBUG or relaxed warnings',()=>{
 for(const platform of ['linux','win32']){
  const calls=[];assert.equal(runPortableCppQa({root:process.cwd(),source,label:'SIM_NUMERIC',platform,env:{},optimize:true,checkShadowing:true,spawn:(cmd,args)=>{calls.push({cmd,args});return {status:0,stdout:'',stderr:''};}}),'PASS');
  assert(calls[0].args.includes(platform==='linux'?'-O2':'/O2'));assert(calls[0].args.includes(platform==='linux'?'-Werror':'/WX'));assert(!calls[0].args.some(a=>a.includes('NDEBUG')));
 }
});
