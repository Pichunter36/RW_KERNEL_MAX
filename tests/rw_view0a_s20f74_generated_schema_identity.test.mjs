import {test} from 'node:test';
import assert from 'node:assert/strict';
import {spawnSync} from 'node:child_process';
import {resolve,dirname,join} from 'node:path';
import {fileURLToPath} from 'node:url';
const root=resolve(dirname(fileURLToPath(import.meta.url)),'..');
test('Tauri-generated schemas may change during build; authored capabilities stay sealed',()=>{
 const result=spawnSync(process.execPath,[join(root,'scripts/view0a_generated_schema_identity_s74_qa.mjs')],{
  cwd:root,encoding:'utf8'});
 assert.equal(result.status,0,result.stderr||result.stdout);
 assert.match(result.stdout,/Tauri generated schema identity \/ protected capabilities: 17\/17/);
});
