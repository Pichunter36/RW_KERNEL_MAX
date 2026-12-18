import test from 'node:test';
import assert from 'node:assert/strict';
import {source,checks,run} from '../scripts/rt_motion0f4b2_source_qa.mjs';
const s=source();
function modified(file,a,b){
 assert.ok(s[file].includes(a),`${file}: mutation source absent ${a}`);
 return checks({...s,[file]:s[file].replace(a,b)});
}
const gate=(cases,id)=>cases.find(c=>c.id===id)?.status;
// Independent JS reference for the 3x3 previous-surface filter (not GPU parity).
const code=x=>1+Math.min(65534,Math.round(Math.max(0,Math.min(16,x))*4095.875));
function sample(atlas,x,y,lobe){
 const c=atlas[y]?.[x];if(!c||c.id<0||!Number.isFinite(c.z)||c.z<=0)return 1;
 let value=0,weight=0;
 for(let j=-1;j<=1;j++)for(let i=-1;i<=1;i++){
  const v=atlas[y+j]?.[x+i];if(!v||v.id!==c.id||v.z<=0||
    Math.abs(v.z-c.z)>Math.max(.025,.02*c.z)||v.n.reduce((a,k,t)=>a+k*c.n[t],0)<.9||
    !v[lobe])continue;
  const w=(!i&&!j)?1:(!i||!j)?.5:.25;
  weight+=w;value+=w*(v[lobe]-1)/4095.875;
 }
 return weight?Math.max(.15,Math.min(1,Math.pow(2,-.85*value/weight))):1;
}
test('previous-space filtering: no data means neutral and no cross-ID bleeding',()=>{
 const bg={id:-1,z:0,n:[0,0,1],d:0};
 const A={id:5,z:2,n:[0,0,1],d:code(2)};
 const B={id:6,z:2,n:[0,0,1],d:code(8)};
 const pixels=[[bg,bg,bg],[bg,A,B],[bg,bg,bg]];
 const a=sample(pixels,1,1,'d');
 assert.ok(a>0.15&&a<1);
 assert.equal(sample(pixels,1,1,'s'),1);
 assert.equal(sample(pixels,0,0,'d'),1);
 assert.ok(Math.abs(a-Math.pow(2,-.85*2))<1e-3,'other ID must not influence filtered value');
});
test('previous-space filtering: normal and depth discontinuities reject neighbors',()=>{
 const A={id:5,z:2,n:[0,0,1],d:code(.5)};
 const badZ={id:5,z:3,n:[0,0,1],d:code(10)};
 const badN={id:5,z:2,n:[1,0,0],d:code(10)};
 const a=sample([[A,badZ],[badN,A]],0,0,'d');
 assert.ok(Math.abs(a-Math.pow(2,-.85*.5))<1e-3);
});
