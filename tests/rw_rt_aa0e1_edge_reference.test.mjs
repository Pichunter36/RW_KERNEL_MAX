import test from 'node:test';
import assert from 'node:assert/strict';
// Independently executable CPU reference for the S20F45 post-RELAX edge
// resolver. Not HLSL pixel parity, DXC validation or RTX acceptance.
const clamp=(x,a,b)=>Math.max(a,Math.min(b,x));
const lerp=(a,b,t)=>a+(b-a)*t;
const lum=rgb=>0.299*rgb[0]+0.587*rgb[1]+0.114*rgb[2];
function edgeResolve(image,x,y){
 const w=image[0].length,h=image.length;
 const at=(i,j)=>image[clamp(j,0,h-1)][clamp(i,0,w-1)];
 const mix=(a,b,t)=>a.map((v,i)=>lerp(v,b[i],t));
 const bilinear=(i,j)=>{
  i=clamp(i,0,w-1);j=clamp(j,0,h-1);
  const ix=Math.floor(i),iy=Math.floor(j),fx=i-ix,fy=j-iy;
  return mix(mix(at(ix,iy),at(ix+1,iy),fx),mix(at(ix,iy+1),at(ix+1,iy+1),fx),fy);
 };
 const c=at(x,y),n=at(x,y-1),s=at(x,y+1),west=at(x-1,y),east=at(x+1,y);
 const nw=at(x-1,y-1),ne=at(x+1,y-1),sw=at(x-1,y+1),se=at(x+1,y+1);
 const l=[c,n,s,west,east].map(lum),lo=Math.min(...l),hi=Math.max(...l);
 if(hi-lo<Math.max(0.055,hi*0.115))return c;
 const lnw=lum(nw),lne=lum(ne),lsw=lum(sw),lse=lum(se);
 let dx=-((lnw+lne)-(lsw+lse)),dy=(lnw+lsw)-(lne+lse);
 const reduction=Math.max((lnw+lne+lsw+lse)*(0.25*0.03125),1/128);
 const scale=1/(Math.min(Math.abs(dx),Math.abs(dy))+reduction);
 dx=clamp(dx*scale,-2,2);dy=clamp(dy*scale,-2,2);
 if(dx*dx+dy*dy<0.01)return c;
 const A=mix(bilinear(x-dx/6,y-dy/6),bilinear(x+dx/6,y+dy/6),.5);
 const B=mix(A,mix(bilinear(x-dx/2,y-dy/2),bilinear(x+dx/2,y+dy/2),.5),.5);
 const target=(lum(B)<lo||lum(B)>hi)?A:B;
 const boundLow=c.map((v,k)=>Math.min(v,n[k],s[k],west[k],east[k]));
 const boundHigh=c.map((v,k)=>Math.max(v,n[k],s[k],west[k],east[k]));
 return c.map((v,k)=>lerp(v,clamp(target[k],boundLow[k],boundHigh[k]),0.85));
}
test('AA0E HF1: flat fields remain identical to OFF and preserve sky',()=>{
 const c=[0.26,0.51,0.72];const scene=Array.from({length:9},()=>Array.from({length:9},()=>c));
 for(let y=0;y<9;y++)for(let x=0;x<9;x++)assert.deepEqual(edgeResolve(scene,x,y),c);
});
test('AA0E HF1: a diagonal high-contrast edge actually changes first-frame pixels',()=>{
 const image=Array.from({length:13},(_,y)=>Array.from({length:13},(_,x)=>
  (x-y>0?[0.96,0.96,0.96]:[0.04,0.04,0.04])));
 let changed=0;
 for(let y=2;y<11;y++)for(let x=2;x<11;x++){
  const out=edgeResolve(image,x,y),before=image[y][x];
  if(out.some((v,k)=>Math.abs(v-before[k])>0.001))changed++;
  for(const v of out)assert.ok(v>=0.0399&&v<=0.9601,'No overshoot/halo out of local range');
 }
 assert.ok(changed>=4,`Expected spatial AA impact on diagonal, got ${changed} affected pixels`);
});
test('AA0E HF1: edge response is bounded to a compact vicinity',()=>{
 const image=Array.from({length:13},(_,y)=>Array.from({length:13},(_,x)=>
  (x-y>0?[1,1,1]:[0,0,0])));
 for(let y=2;y<11;y++)for(let x=2;x<11;x++){
  if(Math.abs(x-y)>3)assert.deepEqual(edgeResolve(image,x,y),image[y][x]);
 }
});
