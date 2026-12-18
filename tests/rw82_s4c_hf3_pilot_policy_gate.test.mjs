// RC82-S4C HF3: catch Pilot policy-source build grammar failures before MSVC/Cargo.
import {test} from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync,existsSync,writeFileSync,mkdirSync,mkdtempSync,rmSync} from 'node:fs';
import {resolve,dirname,join} from 'node:path';
import {tmpdir} from 'node:os';
import {createSourceIdentity} from '../scripts/verify_source_identity.mjs';
import {fileURLToPath} from 'node:url';
import {spawnSync} from 'node:child_process';
import {isSupportedPilotPolicyBuild,verifyPilotPolicyPublishable,publishPilotPolicy} from '../scripts/write_pilot_policy.mjs';
const root=resolve(dirname(fileURLToPath(import.meta.url)),'..');
const read=p=>readFileSync(join(root,p),'utf8');

test('S4C_2 and S4C_3 must be accepted by Pilot policy and malformed suffixes rejected',()=>{
 for(const v of ['S4C_2','S4C_3','S5A_12'])
  assert.equal(isSupportedPilotPolicyBuild(`0.7.0-dev.17/R8-RC82-${v}`),true,v);
 for(const v of ['S4C_0','S4C_','S4C_2_1','S4C_2-EXTRA','S0','S4C_-1'])
  assert.equal(isSupportedPilotPolicyBuild(`0.7.0-dev.17/R8-RC82-${v}`),false,v);
});

test('source-matched current build passes exactly the same policy as publication',()=>{
 const id=JSON.parse(read('SOURCE_IDENTITY.json'));
 assert.equal(verifyPilotPolicyPublishable(root).build,id.build);
});

test('preflight checks policy in no-write mode before GPU/Cargo compilation',()=>{
 const preflight=read('scripts/run_source_preflight.mjs');
 assert.match(preflight,/"file": "write_pilot_policy\.mjs",\s*"args": \[\s*"--check"\s*\]/);
 const r=spawnSync(process.execPath,[join(root,'scripts/write_pilot_policy.mjs'),'--check'],{
  cwd:root,encoding:'utf8'});
 assert.equal(r.status,0,r.stderr||r.stdout);
 assert.match(r.stdout,/RW_PILOT policy build and source identity publishable/);
 const source=read('scripts/write_pilot_policy.mjs');
 assert.match(source,/checkSourceIdentity\(base,id\)/);
 assert.match(source,/if\(process.argv.includes\('--check'\)\)/);
});

test('deprecated overlayOnly hint is retained in Rust serde input without dead-code lint',()=>{
 const input=read('src-tauri/src/rw_gpu_editor_adapter.rs');
 assert.match(input,/\#\[serde\(rename="overlayOnly",default\)\] _legacy_overlay_only:bool/);
 assert.doesNotMatch(input,/\#\[serde\(default\)\] overlay_only:bool/);
});

test('publish is fail-closed on changed source and emits exact policy only for matching manifest',()=>{
 const base=mkdtempSync(join(tmpdir(),'rw82-s4c-hf3-policy-'));
 const put=(p,v)=>{const path=join(base,p);mkdirSync(dirname(path),{recursive:true});writeFileSync(path,v);};
 try{
  put('src-tauri/Cargo.toml','[package]\nversion = "0.7.0-dev.17"\n');
  put('engine/rw_kernel/src/provider_registry.rs','// test fixture\n');
  put('source.txt','immutable source\n');
  const identity=createSourceIdentity(base,'0.7.0-dev.17/R8-RC82-S4C_3');
  put('SOURCE_IDENTITY.json',JSON.stringify(identity));
  assert.equal(verifyPilotPolicyPublishable(base).build,identity.build);
  put('source.txt','modified source\n');
  assert.throws(()=>publishPilotPolicy(base),/PILOT_POLICY_SOURCE_IDENTITY_INVALID/);
  assert.equal(existsSync(join(base,'bin/RW_KERNEL_MAX.presentation.json')),false,
   'policy must not be written after failed identity');
  put('source.txt','immutable source\n');
  assert.equal(publishPilotPolicy(base),identity.build);
  const policy=JSON.parse(readFileSync(join(base,'bin/RW_KERNEL_MAX.presentation.json'),'utf8'));
  assert.deepEqual(policy,{contract:'RW_KERNEL_MAX_PILOT_PRESENTATION_0.1',
   mode:'wry-native',build:identity.build});
 }finally{rmSync(base,{recursive:true,force:true});}
});
