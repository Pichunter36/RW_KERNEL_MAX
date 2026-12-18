import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {resolve,dirname} from 'node:path';
import {fileURLToPath} from 'node:url';
import {findCommaChainedRustLets,findRustBindingErrors} from '../scripts/verify_rust_let_bindings.mjs';
const root=resolve(dirname(fileURLToPath(import.meta.url)),'..');
const read=p=>readFileSync(resolve(root,p),'utf8');

test('S20F64 regression: reject a comma between two independent let bindings',()=>{
 const original='fn roi(&self,w:u32,h:u32){ let cw=self.size.min(w),ch=self.size.min(h); }';
 assert.equal(findCommaChainedRustLets(original).length,1);
});
test('reject historical question-mark comma chain too',()=>{
 assert.equal(findCommaChainedRustLets('let x=some_fallible()?,y=other();').length,1);
});
test('allow normal sequential let statements',()=>{
 assert.equal(findCommaChainedRustLets('let cw=self.size.min(w); let ch=self.size.min(h);').length,0);
});
test('allow normal multi-argument function calls without a second binding',()=>{
 assert.equal(findCommaChainedRustLets('let value=measure(a,b);').length,0);
});
test('PFC2-C native ROI is two valid sequential Rust let statements',()=>{
 const src=read('src-tauri/src/rc18_wry_composition.rs');
 const roi=src.match(/fn roi\(&self,w:u32,h:u32\)->\(u32,u32,u32,u32\)\{([\s\S]*?)\n    \}/)?.[1];
 assert.ok(roi,'native ROI function must exist');
 assert.match(roi,/let cw\s*=\s*self\.size\.min\(w\);/);
 assert.match(roi,/let ch\s*=\s*self\.size\.min\(h\);/);
 assert.equal(findCommaChainedRustLets(roi).length,0);
 assert.equal(findRustBindingErrors(root).length,0);
});
test('quality preset match has no extraneous parentheses',()=>{
 const src=read('src-tauri/src/rw_gpu_scene_pod.rs');
 assert.ok(src.includes('let quality=match input.rt_quality_preset.as_str(){'));
 assert.ok(!src.includes('let quality=(match input.rt_quality_preset.as_str(){'));
});
