import {createHash} from 'node:crypto';
import {readFileSync,mkdtempSync,rmSync} from 'node:fs';
import {join,resolve,dirname,basename} from 'node:path';
import {tmpdir} from 'node:os';
import {fileURLToPath} from 'node:url';
import {spawnSync} from 'node:child_process';
import assert from 'node:assert/strict';
import {compilerCandidates} from './portable_cpp_qa.mjs';
const root=resolve(dirname(fileURLToPath(import.meta.url)),'..');
const vendor=join(root,'vendor/mikktspace');
const adapter=join(root,'engine/rw_material_system/native/mikk');
const pin={
 'mikktspace.c':'de87e74107df766ce68108801262bd8d53899414236b59810509a8fc2a51e288',
 'mikktspace.h':'17fc433894f24c73753d548086cc4d8c5c0379f4a6edfb98b5da243e4f0bc3d0',
 'README.md':'295d4e37ac1980e1f811c340f618ffa68fc10bf906b34bc93a64c6960351bdfc'};
for(const [name,digest] of Object.entries(pin))assert.equal(createHash('sha256').update(readFileSync(join(vendor,name))).digest('hex'),digest,`MIKK190_VENDOR_HASH: ${name}`);
const read=p=>readFileSync(join(root,p),'utf8');
assert.match(read('src-tauri/build.rs'),/compile\("rw_mikk_adapter"\)/);
assert.match(read('src-tauri/build.rs'),/compile\("rw_mikktspace_original"\)/);
assert.match(read('src-tauri/src/editor_document/authored_uv.rs'),/unsafe\{rw_mikk_generate_v1\(/);
assert.match(read('src-tauri/src/editor_document/commands.rs'),/Some\(uv::regenerate_mikk\(s,id\)\?\)/);
assert.match(read('scripts/prepare_windows_release.bat'),/--bin RW_KERNEL_MAX uv182_/);
assert.match(read('src-tauri/src/editor_document/authored_uv.rs'),/fn uv182_mikk190_native_generation_transaction/);
console.log('[PASS] S190 original vendor SHA-256 and native authoring source routing');
const dir=mkdtempSync(join(tmpdir(),'rw-mikk190-'));
try{
 let compiled=false;
 for(const c of compilerCandidates()){
  const msvc=c.kind==='msvc';
  // C compilation deliberately separate; the original C source is not C++.
  const cc=msvc?c.command:(process.env.CC?.trim()||(/clang/.test(basename(c.command))?'clang':'gcc'));
  const obj=join(dir,msvc?'mikktspace.obj':'mikktspace.o');
  const command=(program,args,optional=false)=>{
   const r=spawnSync(program,args,{cwd:dir,encoding:'utf8',timeout:60000});
   if(optional&&r.error?.code==='ENOENT')return false;
   if(r.error||r.status!==0)throw Error(`MIKK190 ${program}: ${r.error||r.stderr||r.stdout||r.status}`);
   if(r.stdout?.trim())console.log(r.stdout.trim());return true;
  };
  if(!msvc&&!command(c.command,['--version'],!c.required))continue;
  if(!command(cc,msvc?['/nologo','/TC','/c',join(vendor,'mikktspace.c'),`/Fo${obj}`]:['-std=c99','-O2','-c',join(vendor,'mikktspace.c'),'-o',obj],msvc&&!c.required))continue;
  for(const test of ['rw_mikk189_reference_integration.cpp','rw_mikk190_reference_ffi.cpp']){
   const exe=join(dir,test.replace('.cpp',process.platform==='win32'?'.exe':''));
   const sources=[join(adapter,'rw_mikk_upstream.cpp'),join(adapter,'rw_mikk_ffi.cpp'),join(root,'tests',test),obj];
   command(c.command,msvc?['/nologo','/EHsc','/std:c++17','/W4','/WX',`/I${vendor}`,...sources,`/Fe${exe}`]:['-std=c++17','-Wall','-Wextra','-Werror','-I'+vendor,...sources,'-o',exe]);
   command(exe,[]);
  }
  compiled=true;break;
 }
 if(!compiled)console.log('[UNVERIFIED] S190 portable compiler not present; mandatory Windows Cargo/MSVC linked uv182_ fixture remains required');
}finally{rmSync(dir,{recursive:true,force:true});}
