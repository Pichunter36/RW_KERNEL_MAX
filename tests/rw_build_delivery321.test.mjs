import {test} from 'node:test';
import assert from 'node:assert/strict';
import {mkdtempSync,mkdirSync,readFileSync,writeFileSync,existsSync,rmSync} from 'node:fs';
import {tmpdir} from 'node:os';
import {dirname,join} from 'node:path';
import {buildKey,acquire,settle,canReuse,CONTRACT} from '../scripts/build_incremental_target.mjs';
import {profileArguments} from '../scripts/profile_prepare.mjs';
import {syntaxFiles} from '../scripts/verify_ui_syntax.mjs';
const base=()=>({checkout:'c:\\project',profile:'dev-fast',files:{'Cargo.lock':'l','Cargo.toml':'m','engine/rw_kernel/src/lib.rs':'a','sdk/a.json':'b','vendor/wry/build.rs':'c','ui/app.js':'d','src-tauri/src/main.rs':'e','src-tauri/Cargo.toml':'f','doc/EXAMPLES/test.json':'g','doc/current/HANDOFF.md':'h'},toolchain:{rust:'one',cl:'two'},sourceIdentity:'source-a'});
test('namespace ignores UI/host-only/MD edits but includes core, host manifest, fixtures, SDK and vendor',()=>{
 const s=base(),k=buildKey(s);for(const path of ['ui/app.js','src-tauri/src/main.rs','doc/current/HANDOFF.md']){const x=base();x.files[path]+='changed';x.sourceIdentity='next';assert.equal(buildKey(x),k,path);}
 for(const path of ['Cargo.lock','Cargo.toml','src-tauri/Cargo.toml','engine/rw_kernel/src/lib.rs','sdk/a.json','vendor/wry/build.rs','doc/EXAMPLES/test.json']){const x=base();x.files[path]+='changed';assert.notEqual(buildKey(x),k,path);}
 assert.notEqual(buildKey({...s,checkout:'d:\\project'}),k);assert.notEqual(buildKey({...s,toolchain:{rust:'new'}}),k);assert.throws(()=>buildKey({...s,profile:'release'}),/BD_INPUTS_INVALID/);
});
test('filesystem lease/receipt: cold build, completed warm reuse, abort forces cold, simultaneous request rejected',()=>{
 const folder=mkdtempSync(join(tmpdir(),'bd321-'));let s=base();const clean=[];const opts={snapshotProvider:()=>s,cleaner:(target,profile,reuse)=>{clean.push(reuse);mkdirSync(join(target,profile),{recursive:true});writeFileSync(join(target,profile,'RW_KERNEL_MAX.exe'),'fake exe');}};const finish={snapshotProvider:()=>s,checkout:s.checkout};
 try{let target=acquire(folder,s.profile,opts);assert.deepEqual(clean,[false]);assert.throws(()=>acquire(folder,s.profile,opts),/BD_NAMESPACE_BUSY/);settle(target,s.profile,true,finish);const receipt=join(dirname(target),'complete.json');assert.ok(canReuse(JSON.parse(readFileSync(receipt,'utf8')),buildKey(s)));s={...s,sourceIdentity:'source-b'};assert.equal(acquire(folder,s.profile,opts),target);assert.equal(existsSync(receipt),false);assert.deepEqual(clean,[false,true]);settle(target,s.profile,false,finish);assert.equal(existsSync(receipt),false);assert.equal(acquire(folder,s.profile,opts),target);assert.deepEqual(clean,[false,true,false]);settle(target,s.profile,true,finish);
  writeFileSync(receipt,'{corrupt');acquire(folder,s.profile,opts);assert.equal(clean.at(-1),false);settle(target,s.profile,false,finish);
 }finally{rmSync(folder,{recursive:true,force:true});}
});
test('source mutation during build and clean failure never publish a receipt',()=>{
 const folder=mkdtempSync(join(tmpdir(),'bd321-'));let s=base();const opts={snapshotProvider:()=>s,cleaner:(target)=>mkdirSync(target,{recursive:true})};const finish={snapshotProvider:()=>s,checkout:s.checkout};try{const target=acquire(folder,s.profile,opts);s={...s,sourceIdentity:'unexpected'};assert.throws(()=>settle(target,s.profile,true,finish),/BD_INPUTS_CHANGED_DURING_BUILD/);assert.equal(existsSync(join(dirname(target),'complete.json')),false);assert.equal(existsSync(join(dirname(target),'lease')),false);assert.throws(()=>acquire(folder,s.profile,{...opts,cleaner:()=>{throw Error('fake clean failed')}}),/fake clean failed/);assert.equal(existsSync(join(dirname(target),'lease')),false);}finally{rmSync(folder,{recursive:true,force:true});}
});
test('receipt schema and exact key required; explicit DEV flag is profileable',()=>{
 const k=buildKey(base());assert.equal(canReuse({contract:CONTRACT,key:k,complete:true},k),true);for(const x of [null,{}, {contract:CONTRACT,key:k,complete:false},{contract:CONTRACT,key:'wrong',complete:true}])assert.equal(canReuse(x,k),false);assert.deepEqual(profileArguments(['--build','--incremental-build']),['--build','--incremental-build','--no-pause']);
 const entry=readFileSync(new URL('../PREPARE_FOR_RW_PILOT.bat',import.meta.url),'utf8'),batch=readFileSync(new URL('../scripts/prepare_windows_release.bat',import.meta.url),'utf8');assert.match(entry,/BD_INCREMENTAL_DEV_ONLY/);assert.match(entry,/^set "RW_BD_INCREMENTAL=1"$/m);assert.match(entry,/if \/I "%RW_BUILD_MODE%"=="release" set "RW_BD_INCREMENTAL=0"/);assert.ok(batch.indexOf('build_incremental_target.mjs" select')<batch.indexOf('cargo test --profile'));assert.ok(batch.indexOf('build_incremental_target.mjs" commit')>batch.indexOf('rc18_pilot_verify_entry.mjs'));assert.match(batch,/build_incremental_target.mjs" abort/);
});
test('recursive ESM scanner includes nested workspace modules and build scripts',()=>{const files=syntaxFiles();assert.ok(files.includes('ui/material_editor/components/universal_3d_viewer.js'));assert.ok(files.includes('ui/material_window/host.js'));assert.ok(files.includes('scripts/build_incremental_target.mjs'));assert.equal(files.length,new Set(files).size);});
