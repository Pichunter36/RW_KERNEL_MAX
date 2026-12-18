import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {join,dirname,resolve} from 'node:path';
import {fileURLToPath} from 'node:url';
import {verifyView0A} from '../scripts/view0a_native_window_source_qa.mjs';
import {openRenderViewer,bindRenderViewerLauncher} from '../ui/render_viewer/launcher.js';
const base=resolve(dirname(fileURLToPath(import.meta.url)),'..');
const read=p=>readFileSync(join(base,p),'utf8');
test('VIEW0A native singleton, bounded geometry and isolated document pass source gates',()=>{
 assert.deepEqual(verifyView0A(read),[]);
});
test('VIEW0A rejects a non-native host; no browser popup or second RT renderer',async()=>{
 await assert.rejects(openRenderViewer(null),/VIEW0A_NATIVE_HOST_REQUIRED/);
});
test('VIEW0A main launcher calls the fixed IPC once and handles native errors',async()=>{
 const handlers=new Map();const button={disabled:false,title:'',addEventListener:(name,fn)=>handlers.set(name,fn),removeEventListener:name=>handlers.delete(name)};
 let calls=0;const errors=[];
 const unbind=bindRenderViewerLauncher(button,async name=>{calls++;assert.equal(name,'rw_render_viewer_open');throw Error('blocked')},{onError:e=>errors.push(e)});
 await handlers.get('click')();
 assert.equal(calls,1);assert.match(errors[0],/RENDER VIEWER.*blocked/);
 unbind();assert.equal(handlers.size,0);
});
test('VIEW0A browser preview disables launcher and never spawns a fake window',()=>{
 const handlers=new Map();const button={disabled:false,title:'',addEventListener:(name,fn)=>handlers.set(name,fn),removeEventListener:name=>handlers.delete(name)};
 bindRenderViewerLauncher(button,null);
 assert.equal(button.disabled,true);assert.match(button.title,/native/);assert.equal(handlers.size,0);
});
test('VIEW0A rejects mutation removing main-only command guard',()=>{
 assert(verifyView0A(p=>p==='src-tauri/src/render_viewer/window.rs'?read(p).replace('caller.label() != "main"','caller.label() != "something-else"'):read(p)).includes('VIEWER_INVOKE_MAIN_ONLY'));
});
test('VIEW0A rejects removal of shutdown child-destruction behavior',()=>{
 assert(verifyView0A(p=>p==='src-tauri/src/render_viewer/window.rs'?read(p).replace('window.destroy()','window.hide()'):read(p)).includes('VIEWER_MAIN_CLOSED_MUST_DESTROY'));
});
