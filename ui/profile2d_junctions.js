// P6 — derived Boolean junction identity and result treatments.
// A junction is the crossing of TWO semantic source edges. It is never a
// tessellation vertex, never a nearest-position match, and never authored into
// Profile2D.elements[].points. Missing/invisible events are DORMANT.
import {validateExpressionAst,evaluateExpression} from './typed_expression.js';
import {resolvePointBehaviors} from './profile2d_point_behaviors.js';

const isEdge=e=>!!e&&typeof e==='object'&&!Array.isArray(e)&&Object.keys(e).sort().join(',')==='fromPointUid,loopUid,toPointUid'&&
 ['loopUid','fromPointUid','toPointUid'].every(k=>typeof e[k]==='string'&&e[k].trim())&&e.fromPointUid!==e.toPointUid;
const edgeKey=e=>[e.loopUid,...[e.fromPointUid,e.toPointUid].sort()].join('|');
export const junctionKey=(a,b)=>[edgeKey(a),edgeKey(b)].sort().join(' <> ');
const validSize=v=>{if(typeof v==='number'){if(!Number.isFinite(v)||v<=0||v>1e9)throw Error('P6_JUNCTION_SIZE_INVALID');}else validateExpressionAst(v);};
export function validateJunctionTreatments(profile,seen=new Set()){
 const rules=profile.junctionTreatments??[];
 if(!Array.isArray(rules)||rules.length>128)throw Error('P6_JUNCTION_RULE_LIMIT');
 const keys=new Set();
 for(const r of rules){if(!r||typeof r!=='object'||Array.isArray(r)||Object.keys(r).some(k=>!['junctionUid','edgeA','edgeB','kind','radiusMm','setbackMm'].includes(k)))throw Error('P6_JUNCTION_FIELDS');
  if(typeof r.junctionUid!=='string'||!r.junctionUid.trim()||seen.has(r.junctionUid))throw Error('P6_JUNCTION_UID');seen.add(r.junctionUid);
  if(!isEdge(r.edgeA)||!isEdge(r.edgeB)||edgeKey(r.edgeA)===edgeKey(r.edgeB))throw Error('P6_JUNCTION_PROVENANCE');
  const key=junctionKey(r.edgeA,r.edgeB);if(keys.has(key))throw Error('P6_JUNCTION_DUPLICATE');keys.add(key);
  if(r.kind==='fillet'){if(!Object.hasOwn(r,'radiusMm')||Object.hasOwn(r,'setbackMm'))throw Error('P6_JUNCTION_SIZE_REQUIRED');validSize(r.radiusMm);}
  else if(r.kind==='chamfer'){if(!Object.hasOwn(r,'setbackMm')||Object.hasOwn(r,'radiusMm'))throw Error('P6_JUNCTION_SIZE_REQUIRED');validSize(r.setbackMm);}
  else throw Error('P6_JUNCTION_KIND');
 }
 return rules;
}
const sub=(a,b)=>[a[0]-b[0],a[1]-b[1]];
const cross=(a,b)=>a[0]*b[1]-a[1]*b[0];
const norm=a=>Math.hypot(a[0],a[1]);
const diff=(a,b)=>Math.hypot(a[0]-b[0],a[1]-b[1]);
// Only authorable polygon edges and straight semantic shape sides are addressable.
// Rectangle and RegularPolygon use stable shapeUid + side ordinal, which is
// semantic, not a variable-tessellation vertex. Curved circle/ellipse samples
// and generated fillet/chamfer points never become persisted junction anchors.
const actualLine=(e,straightShapes)=>{
 if([e.fromPointUid,e.toPointUid].some(s=>s.includes('__corner_')))return false;
 const generated=[e.fromPointUid,e.toPointUid].filter(s=>s.includes('_sample_'));
 if(!generated.length)return true;
 return generated.length===2&&[...straightShapes].some(uid=>generated.every(s=>s.startsWith(uid+'_sample_')));
};
function intersection(a,b){
 const r=sub(a.to,a.from),s=sub(b.to,b.from),det=cross(r,s),tol=1e-9*Math.max(1,norm(r),norm(s));
 if(Math.abs(det)<=tol*tol)return null; // overlap, parallel and tangency require a separate exact contract
 const d=sub(b.from,a.from),t=cross(d,s)/det,u=cross(d,r)/det;
 if(t<=1e-7||t>=1-1e-7||u<=1e-7||u>=1-1e-7)return null; // strict interior-interior crossing
 return [a.from[0]+t*r[0],a.from[1]+t*r[1]];
}
const edgesFrom=(elements,straightShapes)=>elements.flatMap(loop=>{
 const pts=loop.points||[];
 return pts.map((p,i)=>{const q=pts[(i+1)%pts.length];return {loopUid:loop.loopUid,fromPointUid:p.pointUid,toPointUid:q.pointUid,from:[p.u,p.v],to:[q.u,q.v]};}).filter(e=>actualLine(e,straightShapes));
});
const regionsContainVertex=(regions,p,tol)=>regions.some(r=>[r.outerLoop,...r.holes].some(l=>l.points.some(v=>diff([v.u,v.v],p)<=tol)));
export function detectBooleanJunctions(evaluatedElements,regions,rules=[],straightShapes=new Set()){
 const edges=edgesFrom(evaluatedElements,straightShapes),found=new Map();
 const extent=Math.max(1,...edges.flatMap(e=>[...e.from,...e.to].map(Math.abs)));
 const tolerance=Math.max(1e-6,extent*1e-8);
 for(let i=0;i<edges.length;i++)for(let j=i+1;j<edges.length;j++){
  const a=edges[i],b=edges[j];if(a.loopUid===b.loopUid)continue;
  const p=intersection(a,b);if(!p)continue;
  const edgeA={loopUid:a.loopUid,fromPointUid:a.fromPointUid,toPointUid:a.toPointUid},edgeB={loopUid:b.loopUid,fromPointUid:b.fromPointUid,toPointUid:b.toPointUid};
  const key=junctionKey(edgeA,edgeB);const status=regionsContainVertex(regions,p,tolerance)?'ACTIVE':'DORMANT';
  if(found.has(key))throw Error('P6_JUNCTION_AMBIGUOUS');
  found.set(key,{key,edgeA,edgeB,u:p[0],v:p[1],status});
 }
 const rulesByKey=new Map(rules.map(r=>[junctionKey(r.edgeA,r.edgeB),r]));
 const events=[...found.values()].map(e=>({...e,rule:rulesByKey.get(e.key)||null}));
 for(const [key,rule] of rulesByKey)if(!found.has(key))events.push({key,edgeA:rule.edgeA,edgeB:rule.edgeB,u:null,v:null,status:'DORMANT',rule});
 return events.sort((a,b)=>a.key.localeCompare(b.key));
}
export function setBooleanJunctionTreatment(profile,event,kind,size=2){
 if(!event||!event.edgeA||!event.edgeB)throw Error('P6_JUNCTION_EVENT_REQUIRED');
 const next=structuredClone(profile),key=junctionKey(event.edgeA,event.edgeB);next.contract='RW_KERNEL_PROFILE2D_2.1';
 next.junctionTreatments??=[];next.junctionTreatments=next.junctionTreatments.filter(r=>junctionKey(r.edgeA,r.edgeB)!==key);
 if(kind!==null){if(!['fillet','chamfer'].includes(kind))throw Error('P6_JUNCTION_KIND');
  const ids=new Set([next.profileUid,...next.elements.flatMap(e=>[e.elementUid,e.loopUid,...e.points.map(p=>p.pointUid)]),...next.junctionTreatments.map(r=>r.junctionUid)]);
  const old=event.rule?.junctionUid;let uid=old||'junction_0001',i=1;while(ids.has(uid))uid='junction_'+String(++i).padStart(4,'0');
  next.junctionTreatments.push({junctionUid:uid,edgeA:event.edgeA,edgeB:event.edgeB,kind,...(kind==='fillet'?{radiusMm:size}:{setbackMm:size})});}
 if(!next.junctionTreatments.length)delete next.junctionTreatments;
 validateJunctionTreatments(next);return next;
}
export function applyBooleanJunctionTreatments(regions,events,inputs={}){
 const active=events.filter(e=>e.status==='ACTIVE'&&e.rule);if(!active.length)return regions;
 const extent=Math.max(1,...regions.flatMap(r=>[r.outerLoop,...r.holes].flatMap(l=>l.points.flatMap(p=>[Math.abs(p.u),Math.abs(p.v)]))));
 const tol=Math.max(1e-6,extent*1e-8);
 return regions.map(r=>{
  const process=loop=>{
   const chosen=loop.points.map(p=>{const matches=active.filter(e=>diff([p.u,p.v],[e.u,e.v])<=tol);
    if(matches.length>1)throw Error('P6_JUNCTION_AMBIGUOUS');
    const rule=matches[0]?.rule;
    return {...p,treatment:rule?{kind:rule.kind,...(rule.kind==='fillet'?{radiusMm:rule.radiusMm}:{setbackMm:rule.setbackMm})}:{kind:'sharp'}};
   });
   if(!chosen.some(p=>['fillet','chamfer'].includes(p.treatment.kind)))return loop;
   const rounded=resolvePointBehaviors(chosen,null,inputs);
   return {...loop,points:rounded};
  };
  return {outerLoop:process(r.outerLoop),holes:r.holes.map(process)};
 });
}
