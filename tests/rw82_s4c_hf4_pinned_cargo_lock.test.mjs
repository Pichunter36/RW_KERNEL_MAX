import {test} from 'node:test';
import assert from 'node:assert/strict';
import {mkdtempSync,mkdirSync,writeFileSync,readFileSync,rmSync} from 'node:fs';
import {tmpdir} from 'node:os';
import {join} from 'node:path';
import {createHash} from 'node:crypto';
import {verifyPinnedCargoLock} from '../scripts/verify_pinned_cargo_lock.mjs';

const root=new URL('../',import.meta.url);
const src=path=>readFileSync(new URL('../'+path,import.meta.url),'utf8');
const sha256=data=>createHash('sha256').update(data).digest('hex');

test('S4C HF4: Cargo.lock exact pin detects mutation without automatic re-pinning',()=>{
 const work=mkdtempSync(join(tmpdir(),'rw82-hf4-lock-'));
 try{
  const original=Buffer.from('version = 4\n[[package]]\nname = "pinned"\n');
  writeFileSync(join(work,'Cargo.lock'),original);
  writeFileSync(join(work,'SOURCE_IDENTITY.json'),JSON.stringify({
   contract:'RW_KERNEL_MAX_SOURCE_IDENTITY_0.1',build:'test',files:{'Cargo.lock':sha256(original)}
  }));
  assert.equal(verifyPinnedCargoLock(work,'before').sha256,sha256(original));
  writeFileSync(join(work,'Cargo.lock'),Buffer.concat([original,Buffer.from('# cargo changed lock\n')]));
  assert.throws(()=>verifyPinnedCargoLock(work,'after-sdk-clean'),/CARGO_LOCK_PIN_MISMATCH \(after-sdk-clean\)/);
  assert.equal(src('SOURCE_IDENTITY.json').includes('Cargo.lock'),true);
  writeFileSync(join(work,'Cargo.lock'),original);
  assert.equal(verifyPinnedCargoLock(work,'after-cargo-build').sha256,sha256(original));
 }finally{rmSync(work,{recursive:true,force:true});}
});

test('S4C HF4: every Cargo invocation honors lockfile and the release gates all phases',()=>{
 const release=src('scripts/prepare_windows_release.bat');
 assert.match(release,/cargo clean --profile "%RUST_TARGET_PROFILE%" --locked -p rw_render_contracts -p rw_kernel_gpu -p rw_kernel_max/);
 assert.match(release,/cargo build --release --locked/);
 assert.equal((release.match(/verify_pinned_cargo_lock\.mjs/g)||[]).length,3);
 const clean=release.indexOf('cargo clean --profile');
 const cleanCheck=release.indexOf('--phase=after-sdk-clean');
 const gate=release.indexOf('cargo test --profile');
 const build=release.indexOf('cargo build --release --locked');
 const buildCheck=release.indexOf('--phase=after-cargo-build');
 const dxr=release.indexOf('echo [6/7]');
 const stageCheck=release.indexOf('--phase=after-dxr-staging');
 const publish=release.indexOf('write_pilot_policy.mjs');
 assert.ok(0<clean&&clean<cleanCheck&&cleanCheck<gate&&gate<build&&build<buildCheck&&buildCheck<dxr&&dxr<stageCheck&&stageCheck<publish);
 const preflight=src('scripts/run_source_preflight.mjs');
 assert.match(preflight,/verify_pinned_cargo_lock\.mjs/);
 assert.ok(preflight.indexOf('verify_pinned_cargo_lock.mjs')<preflight.indexOf('run_smoke_js_tests.mjs'));
});
