import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {createProgressiveProgress,progressiveProgressText} from '../ui/modules/rw-rt-quality/progressive_progress.js';
const r=(state,epoch,seq,count,target=128)=>({state,epoch,presentSequence:seq,presentedSpp:count,targetSpp:target});
const format=(p,target=128)=>progressiveProgressText(p.snapshot(),target);

test('Progressive line: single readable state, no driver/debug/random labels',()=>{
 const p=createProgressiveProgress();
 assert.equal(format(p),'0 / 128 SPP · Starting');
 assert.equal(p.accept(r('PENDING',0,0,0)),true);
 assert.equal(format(p),'0 / 128 SPP · Starting');
 assert.equal(p.accept(r('ACCUMULATING',1,10,1)),true);
 assert.equal(format(p),'1 / 128 SPP · Accumulating');
 assert.equal(p.accept(r('ACCUMULATING',1,11,64)),true);
 assert.equal(format(p),'64 / 128 SPP · Accumulating');
 assert.equal(p.accept(r('COMPLETE',1,12,128)),true);
 assert.equal(format(p),'128 / 128 SPP · Complete');
 assert.doesNotMatch(format(p),/GPU|Target|dispatch|waiting|preparing|unavailable|WATT/i);
});

test('missing stats, duplicate present and UI refresh preserve confirmed progress',()=>{
 const p=createProgressiveProgress();
 assert.equal(p.accept(r('ACCUMULATING',4,100,46)),true);
 assert.equal(p.accept(null),false);
 assert.equal(p.accept(undefined),false);
 assert.equal(p.accept({dispatchSamples:500}),false);
 assert.equal(p.accept(r('ACCUMULATING',4,100,46)),true);
 assert.equal(format(p),'46 / 128 SPP · Accumulating');
 assert.equal(p.accept(r('ACCUMULATING',4,99,45)),false);
 assert.equal(p.accept(r('ACCUMULATING',4,101,44)),false);
 assert.equal(format(p),'46 / 128 SPP · Accumulating');
});

test('native scene reset is allowed at same epoch, then new presented epoch starts at one',()=>{
 const p=createProgressiveProgress();
 p.accept(r('COMPLETE',4,100,128));
 // Native DComp may report pending before the next accepted Present increments epoch.
 assert.equal(p.accept(r('PENDING',4,0,0,128)),true);
 assert.equal(format(p),'0 / 128 SPP · Starting');
 // A delayed old receipt must not resurrect the old completed frame.
 assert.equal(p.accept(r('COMPLETE',4,100,128)),false);
 assert.equal(format(p),'0 / 128 SPP · Starting');
 assert.equal(p.accept(r('ACCUMULATING',5,101,1)),true);
 assert.equal(format(p),'1 / 128 SPP · Accumulating');
 assert.equal(p.accept(r('ACCUMULATING',4,105,90)),false);
 assert.equal(format(p),'1 / 128 SPP · Accumulating');
});

test('target change and explicit mode switch do not reuse old scene progress',()=>{
 const p=createProgressiveProgress();
 p.accept(r('COMPLETE',7,700,128));
 p.invalidate();
 assert.equal(format(p,256),'0 / 256 SPP · Starting');
 assert.equal(p.accept(r('PENDING',7,0,0,256)),true);
 assert.equal(format(p,256),'0 / 256 SPP · Starting');
 assert.equal(p.accept(r('ACCUMULATING',8,701,1,256)),true);
 assert.equal(format(p,256),'1 / 256 SPP · Accumulating');
 assert.equal(p.accept(r('FAILED',8,0,0,256)),true);
 assert.equal(format(p,256),'0 / 256 SPP · Render error');
});

test('new UI path only consumes native stats; never synthesizes UI epoch PENDING',()=>{
 const bridge=readFileSync(new URL('../ui/renderer/native_managed_viewport_bridge.js',import.meta.url),'utf8');
 const ui=readFileSync(new URL('../ui/modules/rw-rt-quality/panel.js',import.meta.url),'utf8');
 assert.match(bridge,/stats\?\.rtProgress\?\?null/);
 assert.match(bridge,/Only a fresh stats poll/);
 assert.match(bridge,/perf\.rtTelemetry=null/);
 assert.doesNotMatch(bridge,/statsEpoch===epoch/);
 assert.doesNotMatch(bridge,/\{state:'PENDING',epoch:0,presentSequence:0/);
 assert.match(ui,/nativeProgress\.accept\(telemetry\)/);
 assert.match(ui,/progressiveProgressText\(nativeProgress\.snapshot\(\),effectiveTarget\(\)\)/);
 assert.doesNotMatch(ui,/Target .*GPU progress unavailable/);
});
