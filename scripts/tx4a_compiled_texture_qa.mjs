// Independent canonical byte fixture and version parity. Not Rust execution.
import assert from 'node:assert/strict';
import {createHash} from 'node:crypto';
import {readFileSync} from 'node:fs';
import {resolve,dirname} from 'node:path';
import {fileURLToPath} from 'node:url';
const root=resolve(dirname(fileURLToPath(import.meta.url)),'..');
const read=p=>readFileSync(resolve(root,p),'utf8');
const src=read('engine/rw_kernel_gpu/src/compiled_texture.rs');
const registry=JSON.parse(read('engine/rw_kernel_gpu/contracts/texture/typed_formats_v1.json'));
const literal=(text,name)=>{
 const m=text.match(new RegExp(`pub const ${name}\\s*:\\s*&str\\s*=\\s*"([^"]+)"`));
 assert.ok(m,`missing ${name}`);return m[1];
};
assert.equal(literal(src,'REGISTRY_ID'),registry.contract);
assert.equal(literal(src,'MIP_VERSION'),literal(read('engine/rw_material_system/src/semantic_mips.rs'),'POLICY_VERSION'));
assert.equal(literal(src,'TARGET_ID'),'rw.d3d12.typed-artifact/1');
assert.equal(literal(src,'PROFILE_VERSION'),'rw.texture.quality-profile/1');
assert.equal(literal(src,'PACKER_ID'),'rw.texture.typed.pack/1');
assert.equal(registry.formats.length,14);
const fixture=JSON.parse(read('engine/rw_kernel_gpu/contracts/texture/compiled_key_golden_v1.json'));
const u32=n=>{const b=Buffer.alloc(4);b.writeUInt32LE(n);return b;};
const token=s=>Buffer.concat([u32(Buffer.byteLength(s)),Buffer.from(s,'ascii')]);
const hash=b=>createHash('sha256').update(b).digest('hex');
const build=(deps)=>Buffer.concat([
 Buffer.from('rw.texture.compile/1\0','ascii'),
 ...['rw.d3d12.typed-artifact/1','rw.texture.quality-profile/1','rw.gpu.typedTextureFormats/0.1','rw.texture.mips.area.base/1','rw.texture.typed.pack/1','rw.texture.typed.pack/1'].map(token),
 ...[1,2,3,4,5,6,7].map(x=>Buffer.alloc(32,x)),
 ...[65536,4,4,4,2].map(u32),Buffer.from([2,1,1,0,1,1]),u32(deps.length),
 ...[...deps].sort((a,b)=>Buffer.compare(Buffer.from(a[0]),Buffer.from(b[0]))).flatMap(([role,a,b])=>[token(role),Buffer.alloc(32,a),Buffer.alloc(32,b)]),
]);
const deps=[['z-aux',10,11],['a-aux',8,9]];
const golden=build(deps);
assert.equal(golden.toString('hex'),fixture.canonicalBytesHex);
assert.equal(hash(golden),fixture.sha256);
assert.equal(golden.length,601);
assert.equal(hash(build(deps.slice().reverse())),fixture.sha256);
for(let i=0;i<golden.length;i++){
 const mutated=Buffer.from(golden);mutated[i]^=1;
 assert.notEqual(hash(mutated),fixture.sha256);
}
assert.notEqual(hash(build([['z-aux',10,11],['a-aux',9,8]])),fixture.sha256);
console.log('[PASS] TX.4A independent golden byte fixture, 601 single-byte mutations, dependency order and version parity (Node, not Rust)');
