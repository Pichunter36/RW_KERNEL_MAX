import test from 'node:test';
import assert from 'node:assert/strict';
import {sources,checks} from '../scripts/rt_motion0e_source_qa.mjs';
const fixture=sources();
function corrupt(key,oldValue,newValue,id){
 assert.ok(fixture[key].includes(oldValue),'missing fixture '+oldValue);
 const mutated={...fixture,[key]:fixture[key].replace(oldValue,newValue)};
 assert.equal(checks(mutated).find(x=>x.id===id)?.status,'FAIL',id);
}
test('RT_MOTION_0E source contract is complete',()=>{
 assert.equal(checks(fixture).filter(x=>x.status!=='PASS').length,0);
 assert.equal(checks(fixture).length,20);
});
test('cannot replace actual ortho viewZ by perspective clip.w',()=>{
 corrupt('ray','const float delta=previousViewZ-currentViewZ;',
  'const float delta=oldClip.w-currentViewZ;','METRIC_PREV_MINUS_CURRENT');
});
test('cannot drop the appended camera record',()=>{
 corrupt('host','previousObjects.push_back(previousCamera);',
  '/* no previous view */','T6_HAS_SENTINEL_PLUS_ONE');
});
test('cannot hide last sentinel from the t6 descriptor',()=>{
 corrupt('host','previousDesc.Buffer.NumElements=draw.instance_count+1u;',
  'previousDesc.Buffer.NumElements=draw.instance_count;','T6_HAS_SENTINEL_PLUS_ONE');
});
test('cannot read uncommitted camera pose',()=>{
 corrupt('host','prev_world_to_view_.data(),interactiveMotionReady',
  'pending_world_to_view_.data(),interactiveMotionReady','SENTINEL_WRITTEN_ON_EVERY_INTERACTIVE');
});
test('cannot expand bilinear footprint arbitrarily',()=>{
 corrupt('ray','const int2 samplePixel=basePixel+tapOffset;',
  'const int2 samplePixel=basePixel+tapOffset*3;','NO_SEARCH_OUTSIDE_FOOTPRINT');
});
test('cannot accept mismatched instance ID',()=>{
 corrupt('ray','if(candidateId==currentId){','if(candidateId!=0xffffffffu){','NO_FALSE_POSITIVE_ID');
});
test('cannot fabricate valid camera history',()=>{
 corrupt('guide','if(valid && previousView){','if(previousView){','NO_FABRICATED_INVALID_VIEW');
});
test('cannot change legacy root budget',()=>{
 corrupt('host','p[8].Constants.Num32BitValues=rt3c2b_enabled_?24u:20u;',
 'p[8].Constants.Num32BitValues=rt3c2b_enabled_?40u:20u;','ROOT_SIGNATURE_UNCHANGED');
});
// CPU reference model of the exact four nonzero bilinear footprint weights.
// Not a GPU image-quality test; verifies boundary classifications without an
// arbitrary 3x3/5x5 neighborhood expansion.
const bilinearCorrespondence=(px,py,currentId,width,height,idAt)=>{
 const x=px-0.5,y=py-0.5,bx=Math.floor(x),by=Math.floor(y);
 const fx=x-bx,fy=y-by;
 for(let tap=0;tap<4;tap++){
  const dx=tap&1,dy=tap>>1;
  const w=(dx?fx:1-fx)*(dy?fy:1-fy);
  const tx=bx+dx,ty=by+dy;
  if(w>0.0001&&tx>=0&&ty>=0&&tx<width&&ty<height&&idAt(tx,ty)===currentId)
   return true;
 }
 return false;
};
test('reference: exact pixel center has only one effective identity tap',()=>{
 const calls=[];
 assert.equal(bilinearCorrespondence(3.5,4.5,7,10,10,(x,y)=>{calls.push([x,y]);return 7;}),true);
 assert.deepEqual(calls,[[3,4]]);
});
test('reference: fractional reprojection accepts matching bilinear tap, not unrelated ID',()=>{
 const ids=(x,y)=>(x===4&&y===5)?17:1;
 assert.equal(bilinearCorrespondence(4.7,5.2,17,10,10,ids),true);
 assert.equal(bilinearCorrespondence(4.7,5.2,18,10,10,ids),false);
});
test('reference: no invented correspondence beyond 2x2 support / viewport',()=>{
 const ids=(x,y)=>(x===6&&y===7)?12:1;
 assert.equal(bilinearCorrespondence(4.6,5.5,12,20,20,ids),false);
 assert.equal(bilinearCorrespondence(-0.5,-0.5,12,20,20,ids),false);
});
