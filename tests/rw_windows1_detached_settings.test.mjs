import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {resolve} from 'node:path';
import {verifyWindows1} from '../scripts/windows1_detached_settings_source_qa.mjs';
import {applyRemoteControl,createViewportSettingsHost,snapshotControls} from '../ui/viewport_settings/host.js';
const base=resolve(import.meta.dirname,'..');
const read=path=>readFileSync(resolve(base,path),'utf8');

test('WINDOWS-1 entire native and DOM transport contract is source-valid',()=>{
 assert.deepEqual(verifyWindows1(read),[]);
});
test('WINDOWS-1 catches missing Tauri command registration',()=>{
 assert.ok(verifyWindows1(p=>p==='src-tauri/src/main.rs'?read(p).replace('viewport_settings::rw_viewport_settings_open,',''):read(p)).includes('WINDOWS1_REGISTERED'));
});
test('WINDOWS-1 rejects second render authority regression',()=>{
 assert.ok(verifyWindows1(p=>p==='ui/viewport_settings/host.js'?read(p)+'\ncreateNativeBeautyWorkspace();':read(p)).includes('WINDOWS1_NO_SECOND_RENDERER'));
});
test('WINDOWS-1 rejects generated stale inputs',()=>{
 assert.ok(verifyWindows1(p=>p==='ui/viewport_settings/host.js'?read(p).replace('e.payload.revision!==revision','false'):read(p)).includes('WINDOWS1_STALE_INPUT_REJECTED'));
});
test('control forwarding accepts only mapped, connected controls',()=>{
 let clicks=0;const btn={tagName:'BUTTON',disabled:false,isConnected:true,click(){clicks++}};
 const map=new Map([['c0',btn]]);
 assert.equal(applyRemoteControl(map,{id:'c0',kind:'click'}),true);assert.equal(clicks,1);
 assert.equal(applyRemoteControl(map,{id:'c17',kind:'click'}),false);
 assert.equal(applyRemoteControl(map,{id:'../../secret',kind:'click'}),false);
 btn.isConnected=false;assert.equal(applyRemoteControl(map,{id:'c0',kind:'click'}),false);
});
test('control forwarding rejects file input and arbitrary command payloads',()=>{
 const file={tagName:'INPUT',type:'file',isConnected:true,disabled:false};
 assert.equal(applyRemoteControl(new Map([['c0',file]]),{id:'c0',kind:'input',value:'secret'}),false);
 assert.equal(applyRemoteControl(new Map([['c0',file]]),{id:'c0',kind:'invoke',value:'anything'}),false);
});
test('the detached transport reuses one main DOM panel and invokes only native open',async()=>{
 const sends=[],listeners=new Map(),commands=[];
 const events={listen:async(k,fn)=>{listeners.set(k,fn);return ()=>listeners.delete(k)},
  emitTo:async(...args)=>{sends.push(args)}};
 const panel={querySelectorAll:()=>[],cloneNode:()=>({querySelectorAll:()=>[],outerHTML:'<div class="main-panel"></div>'})};
 const host=createViewportSettingsHost({panel,events,invoke:async x=>{commands.push(x)}});
 await host.open();
 assert.deepEqual(commands,['rw_viewport_settings_open']);
 assert.ok(sends.some(([dest,event,payload])=>dest==='viewport-settings'&&event==='rw-viewport-settings-state'&&payload.revision===1));
 let docked=0;
 listeners.get('rw-viewport-settings-request')({payload:{kind:'refresh'}});
 await Promise.resolve();
 await host.dispose();
 assert.equal(listeners.size,0);assert.equal(docked,0);
});
test('snapshot assigns synthetic control IDs rather than exposing main selectors',()=>{
 const fake={tagName:'BUTTON',disabled:false};
 const copy={tagName:'BUTTON',dataset:{},disabled:false,getAttribute:()=>null};
 const panel={querySelectorAll:()=>[fake],cloneNode:()=>({querySelectorAll:s=>s==='script'?[]:[copy],outerHTML:'<div></div>'})};
 const s=snapshotControls(panel,19);
 assert.equal(s.controls.get('c0'),fake);assert.equal(copy.dataset.vpsControl,'c0');assert.equal(s.revision,19);
});

test('WINDOWS-1 detects ESM named import/export drift before Windows WebView2 boot',()=>{
 const failures=verifyWindows1(p=>p==='ui/viewport_settings/window.js'?read(p).replace('VIEWPORT_SETTINGS_LABEL} from', 'NONEXISTENT_LABEL} from'):read(p));
 assert.ok(failures.includes('WINDOWS1_NAMED_ESM_MODULE_LINK'));
});
