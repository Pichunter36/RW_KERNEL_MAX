/** Read-only inventory of derived stores; never removes data or claims GC safety. */
import {readdirSync,lstatSync,existsSync} from 'node:fs';
import {join,resolve} from 'node:path';
import {fileURLToPath} from 'node:url';
export function inventory(root,{limit=500000}={}){
 const result={root,files:0,bytes:0,linksSkipped:0,leases:[],completeReceipts:0,truncated:false,errors:[]};let seen=0;
 function walk(dir){if(result.truncated)return;let entries;try{entries=readdirSync(dir,{withFileTypes:true});}catch(e){result.errors.push({path:dir,code:e.code});return;}
  for(const entry of entries){if(++seen>limit){result.truncated=true;return;}const p=join(dir,entry.name);try{const s=lstatSync(p);if(s.isSymbolicLink()){result.linksSkipped++;continue;}if(s.isDirectory()){if(entry.name==='lease')result.leases.push(p);walk(p);}else if(s.isFile()){result.files++;result.bytes+=s.size;if(entry.name==='complete.json')result.completeReceipts++;}}catch(e){result.errors.push({path:p,code:e.code});}}
 }if(existsSync(root)){const s=lstatSync(root);if(s.isSymbolicLink()||!s.isDirectory())throw Error('CACHE_INVENTORY_ROOT_TYPE');walk(root);}else result.missing=true;return result;
}
if(process.argv[1]&&resolve(process.argv[1])===fileURLToPath(import.meta.url)){
 const local=process.env.LOCALAPPDATA;const store=process.env.RW_BUILD_STORE||(local?join(local,'RW_BUILD'):null),cargo=process.env.CARGO_TARGET_DIR||(local?join(local,'RW_KERNEL_MAX','cargo-target'):null);
 if(!store||!cargo){console.error('[FAIL] CACHE_INVENTORY_ROOTS_REQUIRED');process.exitCode=1;}
 else {const roots=[join(store,'toolchains'),join(store,'artifacts'),join(store,'qa'),join(cargo,'rw-bd-v1')];for(const k of ['RW_BD_NATIVE_STORE','RW_BPO_RT_DXC_CACHE_DIR','RW_BPO_DXC_CACHE_DIR'])if(process.env[k])roots.push(process.env[k]);const stores=[...new Set(roots.map(p=>resolve(p)))].map(p=>inventory(p));console.log(JSON.stringify({contract:'rw.build.cacheInventory/1',readOnly:true,stores},null,2));if(stores.some(s=>s.truncated||s.errors.length))process.exitCode=1;}
}
