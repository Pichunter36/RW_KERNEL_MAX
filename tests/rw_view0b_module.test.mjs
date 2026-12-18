import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {join,dirname,resolve} from 'node:path';
import {fileURLToPath} from 'node:url';
import {verifyView0B} from '../scripts/view0b_module_source_qa.mjs';
import {isSdrCapture,checkSnapshotMeta,decodeRgbaBase64} from '../ui/render_viewer/codec.js';
const root=resolve(dirname(fileURLToPath(import.meta.url)),'..');
const read=p=>readFileSync(join(root,p),'utf8');
test('VIEW0B module captures bounded visible SDR and owns persistent PNG storage',()=>{
 assert.deepEqual(verifyView0B(read),[]);
});
test('VIEW0B rejects unsigned and non-HDR mistaken capture receipts',()=>{
 const good={contract:'RW_VIEWER_VISIBLE_SDR_0.1',source:'VISIBLE_VIEWPORT_SDR_NOT_GPU_HDR',width:2,height:2,rgbaBase64:'a'.repeat(24)};
 assert(isSdrCapture(good));
 assert(!isSdrCapture({...good,source:'GPU_LINEAR_HDR'}));
 assert(!isSdrCapture({...good,height:5000}));
 assert(!isSdrCapture({...good,width:NaN}));
});
test('VIEW0B RGBA screenshot must have exact pixel payload',()=>{
 assert.deepEqual([...decodeRgbaBase64('AQIDBA==',1,1)], [1,2,3,4]);
 assert.throws(()=>decodeRgbaBase64('AQID',1,1),/BYTE_COUNT/);
});
test('VIEW0B snapshot IDs and dimensions validated',()=>{
 const good={id:'rv-123456789-3',width:128,height:128,createdMs:123456789,source:'IMPORTED_SDR'};
 assert.deepEqual(checkSnapshotMeta(good),good);
 assert.throws(()=>checkSnapshotMeta({...good,id:'../etc'}));
 assert.throws(()=>checkSnapshotMeta({...good,width:10000}));
});
test('VIEW0B mutations of caller-gate or module ownership are caught',()=>{
 assert(verifyView0B(p=>p==='src-tauri/src/render_viewer/screenshot.rs'?read(p).replace('caller.label()!="render-viewer"','caller.label()!="main"'):read(p)).includes('VIEWER_CAPTURE_CALLER_GATES'));
 assert(verifyView0B(p=>p==='src-tauri/src/render_viewer/mod.rs'?read(p).replace('mod snapshots;',''):read(p)).includes('VIEWER_MODULE_OWNERSHIP'));
});
