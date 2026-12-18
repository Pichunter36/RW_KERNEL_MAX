import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {createViewportSettingsHost,readProgressText,VIEWPORT_SETTINGS_PROGRESS_EVENT} from '../ui/viewport_settings/host.js';
const load=path=>readFileSync(new URL('../'+path,import.meta.url),'utf8');
function harness(){
 const progress={textContent:'0 / 128 SPP · Starting'};
 const panel={querySelector:selector=>selector==='.rw-rt-quality-progress'?progress:null,
  querySelectorAll:()=>[],cloneNode:()=>({querySelectorAll:()=>[],outerHTML:`<div class="rw-visual-settings"><div class="rw-rt-quality-progress">${progress.textContent}</div></div>`})};
 const sends=[],listeners=new Map(),events={listen:async(k,callback)=>{listeners.set(k,callback);return ()=>listeners.delete(k)},emitTo:async(...args)=>{sends.push(args)}};
 return {progress,panel,sends,listeners,events};
}
test('detached Progressive SPP follows native main-panel updates without full DOM snapshot',async()=>{
 const h=harness();const host=createViewportSettingsHost({panel:h.panel,events:h.events,invoke:async()=>{}});
 await host.open();
 assert.equal(h.sends.filter(x=>x[1]==='rw-viewport-settings-state').length,1);
 assert.equal(readProgressText(h.panel),'0 / 128 SPP · Starting');
 h.progress.textContent='1 / 128 SPP · Accumulating';host.syncProgress();
 h.progress.textContent='64 / 128 SPP · Accumulating';host.syncProgress();
 h.progress.textContent='128 / 128 SPP · Complete';host.syncProgress();
 await Promise.resolve();
 assert.deepEqual(h.sends.filter(x=>x[1]===VIEWPORT_SETTINGS_PROGRESS_EVENT).map(x=>x[2].text),[
  '1 / 128 SPP · Accumulating','64 / 128 SPP · Accumulating','128 / 128 SPP · Complete']);
 assert.equal(h.sends.filter(x=>x[1]==='rw-viewport-settings-state').length,1,'No 4Hz cloning entire control tree');
 host.syncProgress();await Promise.resolve();
 assert.equal(h.sends.filter(x=>x[1]===VIEWPORT_SETTINGS_PROGRESS_EVENT).length,3,'unchanged text deduplicated');
 await host.dispose();
});
test('SPP text updates on detached window are version-scoped and data-only',()=>{
 const remote=load('ui/viewport_settings/window.js');
 assert.match(remote,/VIEWPORT_SETTINGS_PROGRESS_EVENT/);
 assert.match(remote,/payload\.revision<revision/);
 assert.match(remote,/payload\.revision>revision\|\|dragging/);
 assert.match(remote,/line\.textContent=payload\.text/);
 assert.doesNotMatch(remote,/eval\(|new Function|innerHTML=payload\.text/);
});
test('main status routes every GPU stats text change into detached host',()=>{
 const app=load('ui/app.js');const panel=load('ui/modules/rw-rt-quality/panel.js');
 const bridge=load('ui/renderer/native_managed_viewport_bridge.js');
 assert.match(app,/lightingPanel\.updateRtQualityTelemetry\(perf\?\.rtTelemetry,mode\);\s*viewportSettingsHost\?\.syncProgress\(\)/);
 assert.match(panel,/telemetry\?\.targetSpp===effectiveTarget\(\)/);
 assert.match(bridge,/if\(disposed\|\|!enabled\|\|document\.hidden\|\|statsPollBusy\)return/);
 assert.doesNotMatch(bridge,/requestedEpoch!==epoch/);
});
