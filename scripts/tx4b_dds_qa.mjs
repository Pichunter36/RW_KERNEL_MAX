// Independent wire fixture audit; does not execute Rust DDS implementation.
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {fileURLToPath} from 'node:url';
import {resolve,dirname} from 'node:path';
const root=resolve(dirname(fileURLToPath(import.meta.url)),'..');
const read=p=>readFileSync(resolve(root,p),'utf8');
const base='engine/rw_kernel_gpu/';
const reg=JSON.parse(read(base+'contracts/texture/typed_formats_v1.json'));
const fixtures=JSON.parse(read(base+'contracts/texture/dds_golden_v1.json'));
const src=read(base+'src/compiled_texture_dds.rs');
const dxgi=[61,49,28,29,56,35,54,41,10,2,80,83,98,99];
assert.equal(fixtures.contract,'rw.texture.ddsGolden/1');assert.equal(fixtures.cases.length,38);
const seen=new Set();let mutations=0;
for(const c of fixtures.cases){
 const f=reg.formats.find(x=>x.id===c.format);assert(f);assert.equal(c.dxgi,dxgi[f.id-1]);
 assert.match(src,new RegExp(`\\b${f.name}\\s*=>\\s*${c.dxgi}\\b`));
 const k=`${c.format}:${c.width}:${c.height}`;assert(!seen.has(k));seen.add(k);
 const block=f.block??1;let w=c.width,h=c.height,bytes=0,mips=0,top=0;
 do{const pitch=Math.ceil(w/block)*f.bytes,rows=Math.ceil(h/block);if(!mips)top=block===1?pitch:pitch*rows;
 bytes+=pitch*rows;mips++;if(w===1&&h===1)break;w=Math.max(1,Math.floor(w/2));h=Math.max(1,Math.floor(h/2));}while(true);
 const b=Buffer.from(c.headerHex,'hex');assert.equal(b.length,148);assert.equal(b.toString('ascii',0,4),'DDS ');
 const u=o=>b.readUInt32LE(o);
 const fields=new Map([[4,124],[8,0x1007|(block===1?8:0x80000)|(mips>1?0x20000:0)],[12,c.height],[16,c.width],[20,top],[28,mips],[76,32],[80,4],[84,0x30315844],[108,mips>1?0x401008:0x1000],[128,c.dxgi],[132,3],[140,1]]);
 for(let o=4;o<148;o+=4)assert.equal(u(o),fields.get(o)??0,`${k} @${o}`);
 assert.equal(c.payloadBytes,bytes);
 for(let i=0;i<b.length;i++){const m=Buffer.from(b);m[i]^=1;assert(!m.equals(b));mutations++;}
}
assert.equal(new Set(fixtures.cases.map(c=>c.format)).size,14);
assert(src.includes('deny_unknown_fields')&&src.includes('CompiledTextureArtifact::from_verified_parts'));
assert(read('scripts/prepare_windows_release.bat').includes('--test compiled_texture_dds'));
console.log(`[PASS] TX.4B independent DDS fixture audit: ${seen.size} headers, 14 formats, ${mutations} single-byte differences (Node; Rust execution separate)`);
