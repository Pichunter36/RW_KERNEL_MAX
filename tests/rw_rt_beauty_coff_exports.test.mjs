/** Actual COFF/PE check when LLVM tools are available; Windows dumpbin mandatory at build. */
import test from 'node:test';
import assert from 'node:assert/strict';
import {mkdtempSync,writeFileSync,rmSync} from 'node:fs';
import {tmpdir} from 'node:os';
import {join,resolve,dirname} from 'node:path';
import {fileURLToPath} from 'node:url';
import {spawnSync} from 'node:child_process';
const root=resolve(dirname(fileURLToPath(import.meta.url)),'..');
const run=(e,a)=>spawnSync(e,a,{encoding:'utf8',timeout:30000});
const supported=['clang','llvm-ar','lld-link','objdump'].every(e=>!run(e,['--version']).error);
test('host C archive member exports Agility SDK symbols in the linked PE',{skip:!supported},()=>{
 const tmp=mkdtempSync(join(tmpdir(),'rw-prod-coff-'));
 try{
  const obj=join(tmp,'agility.obj'),main=join(tmp,'main.c'),mainObj=join(tmp,'main.obj'),lib=join(tmp,'agility.lib'),exe=join(tmp,'host.exe');
  writeFileSync(main,'extern unsigned int rw_rt4_agility_exports_anchor(void);\nint mainCRTStartup(void){return rw_rt4_agility_exports_anchor()!=620u;}\n');
  let x=run('clang',['--target=x86_64-pc-windows-msvc','-Wall','-Wextra','-Werror','-c',join(root,'src-tauri/agility_exports.c'),'-o',obj]);assert.equal(x.status,0,x.stderr);
  x=run('clang',['--target=x86_64-pc-windows-msvc','-Wall','-Wextra','-Werror','-c',main,'-o',mainObj]);assert.equal(x.status,0,x.stderr);
  x=run('llvm-ar',['rcs',lib,obj]);assert.equal(x.status,0,x.stderr);
  x=run('lld-link',['/nologo','/subsystem:console','/entry:mainCRTStartup','/nodefaultlib',`/out:${exe}`,mainObj,lib]);assert.equal(x.status,0,x.stderr);
  x=run('objdump',['-p',exe]);assert.equal(x.status,0,x.stderr);
  assert.match(x.stdout,/\bD3D12SDKVersion\b/);assert.match(x.stdout,/\bD3D12SDKPath\b/);
 }finally{rmSync(tmp,{recursive:true,force:true});}
});
