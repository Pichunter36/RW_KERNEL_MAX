import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {resolve,dirname,join} from 'node:path';
import {fileURLToPath} from 'node:url';
import {verifyPreview} from '../scripts/view0d2_hdr_preview_s85_source_qa.mjs';
const root=resolve(dirname(fileURLToPath(import.meta.url)),'..');
const read=p=>readFileSync(join(root,p),'utf8');
test('S20F85 HDR FP32 to bounded SDR preview, toolbar and command integration',()=>assert.deepEqual(verifyPreview(),[]));
test('S20F85 regression: cannot read EXR without checking full header',()=>{
 const problems=verifyPreview(p=>p.endsWith('hdr_preview.rs')?read(p).replace('if found!=header','if found==header'):read(p));
 assert(problems.includes('VALIDATE_EXR_BEFORE_READ'));
});
test('S20F85 regression: preview must use EXR planes, not SDR snapshot',()=>{
 const problems=verifyPreview(p=>p.endsWith('hdr_preview.rs')?read(p).replace('[3usize,2,1]','[0usize,1,2]'):read(p));
 assert(problems.includes('FLOAT_EXR_ABGR_SOURCE_AND_DISPLAY_MAP'));
});
test('S20F85 regression: missing Tauri command is fatal',()=>{
 const problems=verifyPreview(p=>p==='src-tauri/src/main.rs'?read(p).replace('render_viewer::hdr_full::rw_render_viewer_preview_hdr_full','render_viewer::rw_render_viewer_preview_hdr_full'):read(p));
 assert(problems.includes('PREVIEW_TAURI_ORIGIN'));
});
test('S20F85 regression: duplicated inspector control is forbidden',()=>{
 const problems=verifyPreview(p=>p==='ui/render-viewer.html'?read(p).replace('id="rv-history-toggle"','id="rv-inspector-toggle"'):read(p));
 assert(problems.includes('ONE_INSPECTOR_TOGGLE'));
});
test('S20F85 regression: HDR must appear in history and canvas',()=>{
 const problems=verifyPreview(p=>p==='ui/render_viewer/main.js'?read(p).replace('await refreshHistory(report.id)','await refreshHistory(null)'):read(p));
 assert(problems.includes('CAPTURE_OPENS_IMAGE_AND_INSPECTOR'));
});

test('S20F87: HDR selection must not force valid A/B into single mode',()=>{
 const problems=verifyPreview(p=>p==='ui/render_viewer/main.js'?read(p)+"\nif(isHdr(next)&&mode!=='single'){mode='single'":read(p));
 assert(problems.includes('HDR_SELECTION_PRESERVES_AB'));
});
