// Independent filesystem protocol smoke, NOT execution of the Rust CAS implementation.
import assert from 'node:assert/strict';
import {mkdtempSync,mkdirSync,writeFileSync,readFileSync,linkSync,existsSync,rmSync,readdirSync,renameSync} from 'node:fs';
import {tmpdir} from 'node:os';
import {join,resolve} from 'node:path';
import {spawn} from 'node:child_process';
import {fileURLToPath} from 'node:url';
const self=fileURLToPath(import.meta.url), root=resolve(self,'../..');
const key='a'.repeat(64), gen=i=>`${key}-00000000-00000000000000000000000000000000-${i.toString(16).padStart(16,'0')}.data`;
if(process.argv[2]==='--writer'){
 const [shard,ix]=process.argv.slice(3),i=Number(ix),name=gen(i),dir=join(shard,name);mkdirSync(dir);
 writeFileSync(join(dir,'texture.dds'),`dds-${i}`);writeFileSync(join(dir,'texture.json'),`json-${i}`);writeFileSync(join(dir,'publish'),name);
 try{linkSync(join(dir,'publish'),join(shard,key+'.commit'));process.exit(0);}catch(e){if(e.code!=='EEXIST')throw e;rmSync(dir,{recursive:true});process.exit(3);}
}
const dir=mkdtempSync(join(tmpdir(),'rw-tx4c-'));
try{
 const shard=join(dir,'aa');mkdirSync(shard);const marker=join(shard,key+'.commit');
 const orphan=join(shard,gen(0));mkdirSync(orphan);writeFileSync(join(orphan,'texture.dds'),'partial');assert(!existsSync(marker));
 assert.equal(gen(1).length,128);
 const codes=await Promise.all(Array.from({length:16},(_,i)=>new Promise((res,rej)=>{const p=spawn(process.execPath,[self,'--writer',shard,String(i+1)],{stdio:'inherit'});p.on('error',rej);p.on('exit',res);})));assert.equal(codes.filter(c=>c===0).length,1);assert.equal(codes.filter(c=>c===3).length,15);
 const name=readFileSync(marker,'utf8'),win=Number.parseInt(name.split('-').at(-1).slice(0,16),16);assert.equal(readFileSync(join(shard,name,'texture.dds'),'utf8'),`dds-${win}`);assert.equal(readFileSync(join(shard,name,'texture.json'),'utf8'),`json-${win}`);assert.equal(readdirSync(shard).length,3);
 const q=join(shard,'quarantine');mkdirSync(q);renameSync(marker,join(q,'commit'));assert(!existsSync(marker));assert(existsSync(join(shard,name,'texture.dds')));assert(existsSync(orphan));
 const s=readFileSync(join(root,'engine/rw_kernel_gpu/src/compiled_texture_cas.rs'),'utf8');for(const token of ['fs::hard_link','f.sync_all()','read_generation(&stage.path','CasError::Conflict','quarantine_offline','MAX_SIDECAR_BYTES','create_new(true)'])assert(s.includes(token),token);
 assert(readFileSync(join(root,'scripts/prepare_windows_release.bat'),'utf8').includes('--test compiled_texture_cas'));
 console.log('[PASS] TX.4C independent filesystem protocol: 16 processes, 1 publication, 15 rejected links; orphan invisible; quarantine retains bytes. Rust API NOT RUN here.');
}finally{rmSync(dir,{recursive:true,force:true});}
