import {test} from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {fileURLToPath} from 'node:url';
import {rustDelimiters,verifyRustDelimiters} from '../scripts/verify_rust_delimiters.mjs';
import {batchIssues,verifyBatchEntrypoints} from '../scripts/verify_batch_entrypoints.mjs';
const root=fileURLToPath(new URL('../',import.meta.url));
const src=p=>readFileSync(new URL('../'+p,import.meta.url),'utf8');

test('S4C-HF2: closed Rw08FrameInput impl BEFORE authoritative scene adapter',()=>{
 const adapter=src('src-tauri/src/rw_gpu_editor_adapter.rs');
 assert.match(adapter,/impl Rw08FrameInput\s*\{[\s\S]+?fn validate\([^)]*\)[\s\S]+?\n\s*\}\s*\n\s*\}\s*\n\s*\/\/ MAX -> public kernel scene/);
 assert.deepEqual(rustDelimiters(adapter),[]);
});

test('S4C-HF2: Rust delimiter gate catches real unclosed braces but masks strings/comments/lifetimes',()=>{
 const bad='impl Demo { fn validate(&self) { if self.ok { return; } }\nfn run() {}\n';
 assert.ok(rustDelimiters(bad).some(e=>e.issue==='UNCLOSED_DELIMITER {'));
 assert.deepEqual(rustDelimiters(String.raw`fn f<'a>(s: &'a str) { let t = r#"{ [ ("#; /* nested { /* [ */ } */ let _ = "("; }`),[]);
 const result=verifyRustDelimiters(root);
 assert.ok(result.files>=80);
 assert.deepEqual(result.errors,[]);
});

test('S4C-HF2: all batch files are CRLF and have resolvable GOTO labels',()=>{
 const result=verifyBatchEntrypoints(root);
 assert.ok(result.files>=13);
 assert.deepEqual(result.errors,[]);
 const main=readFileSync(new URL('../PREPARE_FOR_RW_PILOT.bat',import.meta.url));
 assert.ok(main.includes(Buffer.from('\r\n:failed\r\n')));
});

test('S4C-HF2: batch lint rejects LF and unresolved GOTO',()=>{
 const bad='@echo off\ngoto :failed\n:finish\n';
 const issues=batchIssues(bad);
 assert.ok(issues.some(v=>v.startsWith('INVALID_LINE_ENDINGS')));
 assert.ok(issues.includes('MISSING_GOTO_LABEL: failed'));
 assert.deepEqual(batchIssues('@echo off\r\ngoto :finish\r\n:finish\r\n'),[]);
});

test('S4C-HF2: both new source gates run in mandatory release preflight',()=>{
 const code=src('scripts/run_source_preflight.mjs');
 assert.match(code,/verify_rust_delimiters\.mjs/);
 assert.match(code,/verify_batch_entrypoints\.mjs/);
 assert.ok(code.indexOf('verify_batch_entrypoints.mjs')<code.indexOf('run_smoke_js_tests.mjs'));
});
