/**
 * Portable C++ source QA, independent from the Windows production build.
 * RC323 PREPARE runs this preflight AFTER vcvars64.bat. Standalone source QA may lack MSVC; absence of an optional
 * portable compiler must not block the later MANDATORY Windows MSVC build.
 * A compiler that is present but fails compilation/execution is a hard failure.
 */
import {spawnSync} from 'node:child_process';
import {mkdtempSync,rmSync} from 'node:fs';
import {tmpdir} from 'node:os';
import {basename,join} from 'node:path';
import {decodeBuildLine} from './profile_prepare.mjs';

export function compilerCandidates(platform=process.platform,env=process.env){
 const explicit=typeof env.CXX==='string' ? env.CXX.trim() : '';
 const isMsvc=command=> /^(cl|clang-cl)(\.exe)?$/i.test(basename(command.replaceAll('\\','/')));
 if(explicit)return [{command:explicit,kind:isMsvc(explicit)?'msvc':'gnu',required:true}];
 if(platform==='win32')return [{command:'cl.exe',kind:'msvc',required:false}];
 return [{command:'g++',kind:'gnu',required:false},{command:'clang++',kind:'gnu',required:false}];
}

export function runPortableCppQa({root,source,label,platform=process.platform,env=process.env,spawn=spawnSync,checkShadowing=false,optimize=false}){
 const dir=mkdtempSync(join(tmpdir(),'rw-portable-cpp-'));
 const exe=join(dir,'portable-qa'+(platform==='win32'?'.exe':''));
 const obj=join(dir,'portable-qa.obj');
 const decode=value=>Buffer.isBuffer(value)?decodeBuildLine(value,env.RW_BD_CONSOLE_ENCODING||'ibm866'):String(value??'');
 const diagnostics=result=>[decode(result.stdout),decode(result.stderr),result.error?.message].filter(Boolean).join('\n')||'unknown error';
 try{
  for(const compiler of compilerCandidates(platform,env)){
   const args=compiler.kind==='msvc'
    ? ['/nologo','/std:c++17','/EHsc','/W4','/WX','/DNOMINMAX',...(optimize?['/O2']:[]),source,`/Fo${obj}`,`/Fe${exe}`]
    : ['-std=c++17','-Wall','-Wextra',...(checkShadowing?['-Wshadow']:[]),'-Werror',...(optimize?['-O2']:[]),source,'-o',exe];
   const compiled=spawn(compiler.command,args,{cwd:root});
   if(compiled.error?.code==='ENOENT'&&!compiler.required)continue;
   if(compiled.error||compiled.status!==0){
    throw new Error(`${label} CPP_COMPILE_FAIL ${compiler.command}: ${diagnostics(compiled)}`);
   }
   const executed=spawn(exe,[],{cwd:root});
   if(executed.error||executed.status!==0){
    throw new Error(`${label} CPP_EXEC_FAIL: ${diagnostics(executed)}`);
   }
   const output=decode(executed.stdout).trim();
   if(output)console.log(output);
   console.log(`[PASS] ${label}: portable C++ (${compiler.command})`);
   return 'PASS';
  }
  console.log(`[UNVERIFIED] ${label}: portable C++ compiler not in PATH; Windows native MSVC build remains MANDATORY after preflight`);
  return 'UNVERIFIED';
 }finally{
  rmSync(dir,{recursive:true,force:true});
 }
}
