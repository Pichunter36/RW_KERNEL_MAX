import test from 'node:test';
import assert from 'node:assert/strict';
import {createProgressiveProgress,progressiveProgressText} from '../ui/modules/rw-rt-quality/progressive_progress.js';
const r=(state,epoch,seq,count,target=128)=>({state,epoch,presentSequence:seq,presentedSpp:count,targetSpp:target});
test('only matching presented native receipts are displayed',()=>{
 const p=createProgressiveProgress();
 assert.equal(progressiveProgressText(p.snapshot(),128),'0 / 128 SPP · Starting');
 assert.equal(p.accept({dispatchSamples:99}),false); // no unverifiable counter
 assert.equal(p.accept(r('PENDING',0,0,0)),true);
 assert.equal(progressiveProgressText(p.snapshot(),128),'0 / 128 SPP · Starting');
 assert.equal(p.accept(r('ACCUMULATING',1,10,3)),true);
 assert.equal(progressiveProgressText(p.snapshot(),128),'3 / 128 SPP · Accumulating');
 assert.equal(p.accept(r('ACCUMULATING',1,9,2)),false);
 assert.equal(p.snapshot().presentedSpp,3);
 assert.equal(p.accept(r('COMPLETE',1,135,128)),true);
 assert.equal(progressiveProgressText(p.snapshot(),128),'128 / 128 SPP · Complete');
 assert.equal(p.accept(r('PENDING',1,0,0,64)),true);
 assert.equal(progressiveProgressText(p.snapshot(),128),'0 / 64 SPP · Starting');
 assert.equal(p.accept(r('ACCUMULATING',2,136,1,64)),true);
 assert.equal(progressiveProgressText(p.snapshot(),128),'1 / 64 SPP · Accumulating');
 assert.equal(p.accept(r('ACCUMULATING',1,140,50,128)),false);
 assert.equal(p.snapshot().presentedSpp,1);
 p.invalidate();assert.equal(p.snapshot(),null);
 assert.equal(p.accept(r('FAILED',2,0,0,64)),true);
 assert.equal(progressiveProgressText(p.snapshot(),64),'0 / 64 SPP · Render error');
});
test('malformed and stale counters never imply target reached',()=>{
 const p=createProgressiveProgress();
 for(const x of [r('COMPLETE',0,0,100),r('COMPLETE',1,10,0),
  r('ACCUMULATING',-1,1,3),r('COMPLETE',1,5,3,-1)]){
  assert.equal(p.accept(x),false);
  assert.equal(progressiveProgressText(p.snapshot(),128),'0 / 128 SPP · Starting');
 }
});
