// S182: file selection is input only; native DocumentState validates geometry,
// revision, units, exact corner count and memory budget before commit.
export const UV_SOURCE_CONTRACT='RW_AUTHORED_UV_SOURCE_0.1';
export const FRAME_SOURCE_CONTRACT='RW_AUTHORED_UV_SOURCE_0.2';
export const UV_TEMPLATE_CONTRACT='RW_AUTHORED_UV_TEMPLATE_0.1';
export const UV_SOURCE_FILE_LIMIT=2*1024*1024;
export function parseAuthoredUvFile(text){
 if(typeof text!=='string'||text.length>UV_SOURCE_FILE_LIMIT)throw Error('RW_UV182_FILE_BUDGET');
 const json=JSON.parse(text);
 const source=json?.contract===UV_TEMPLATE_CONTRACT?json.source:json;
 if(!source||!((source.contract===UV_SOURCE_CONTRACT&&!Object.hasOwn(source,'frames'))||(source.contract===FRAME_SOURCE_CONTRACT&&source.frames?.contract==='RW_AUTHORED_SHADING_FRAME_0.1'))||!source.uv||typeof source.geometrySha256!=='string')throw Error('RW_UV182_SOURCE_INVALID');
 return source;
}
export async function readAuthoredUvFile(file){
 if(!file||file.size>UV_SOURCE_FILE_LIMIT)throw Error('RW_UV182_FILE_BUDGET');
 return parseAuthoredUvFile(await file.text());
}

// Diagnostic generator only: fixed per-triangle chart and intentionally tilted
// shading frames. Not an unwrap or MikkTSpace. A/B/N share identical UV bytes.
const sub=(a,b)=>a.map((v,i)=>v-b[i]);
const cross=(a,b)=>[a[1]*b[2]-a[2]*b[1],a[2]*b[0]-a[0]*b[2],a[0]*b[1]-a[1]*b[0]];
const unit=a=>{const l=Math.hypot(...a);if(!Number.isFinite(l)||l<1e-8)throw Error('RW_FRAME188_QA_DEGENERATE');return a.map(v=>v/l);};
const mix=(a,b,angle)=>a.map((v,i)=>v*Math.cos(angle)+b[i]*Math.sin(angle));
export function makeFrameQaSource(template,variant){
 const {source,positionsMM:p,indices}=template??{};
 if(template?.contract!==UV_TEMPLATE_CONTRACT||!['A','B','N'].includes(variant)||!source||!Array.isArray(p)||!p.length||p.length%3||p.length/3>12288||!p.every(Number.isFinite)||!Array.isArray(indices)||!indices.length||indices.length%3||indices.length>12288||!indices.every(i=>Number.isInteger(i)&&i>=0&&i<p.length/3))throw Error('RW_FRAME188_QA_TEMPLATE_INVALID');
 const cornerUv=[],cornerNormals=[],cornerTangents=[];
 for(let i=0;i<indices.length;i+=3){
  const points=indices.slice(i,i+3).map(k=>p.slice(3*k,3*k+3));
  const e=sub(points[1],points[0]),d=sub(points[2],points[0]);
  const sign=i/3%2?-1:1;
  const n=unit(cross(e,d)),t=unit(e).map(v=>v*sign),b=cross(n,t);
  cornerUv.push(0,0,sign,0,0,1);
  for(let k=0;k<3;k++){
   // N changes N only (rotate about T); B changes T only (rotate about N).
   const normal=mix(n,b,(k-1)*0.16+(variant==='N'?0.35:0));
   const tangent=variant==='B'?mix(t,cross(normal,t),0.55):t;
   cornerNormals.push(...normal.map(v=>v===0?0:v));cornerTangents.push(...tangent.map(v=>v===0?0:v),sign);
  }
 }
 return {contract:FRAME_SOURCE_CONTRACT,geometrySha256:source.geometrySha256,uv:{contract:'RW_AUTHORED_UV_0.1',units:'NORMALIZED',referenceMm:500,cornerUv},frames:{contract:'RW_AUTHORED_SHADING_FRAME_0.1',cornerNormals,cornerTangents}};
}
