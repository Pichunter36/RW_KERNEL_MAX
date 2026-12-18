// RW_2D_PRECONSTRUCTION: pure, unified Select editing for polygon + semantic shapes.
// Profile2D remains the only authored document; UI gestures commit exactly once.
import {classifyCoordinateBinding,buildQuickBindAst} from './profile_binding_model.js';
import {resolveProfile2D,validateDefinition} from './profile2d_model.js';
import {resolveShapeProperties} from './semantic_shape2d.js';
const copy=v=>structuredClone(v);
const finite=n=>typeof n==='number'&&Number.isFinite(n)&&Math.abs(n)<1e9;
export function offsetExpression(expr,delta){
 if(!finite(delta))throw Error('SELECT_OFFSET_INVALID');
 if(Math.abs(delta)<1e-12)return copy(expr);
 if(typeof expr==='number')return expr+delta;
 const b=classifyCoordinateBinding(expr);
 if(b.kind!=='SIMPLE')throw Error('SELECT_COMPLEX_RELATIONSHIP_READ_ONLY');
 return buildQuickBindAst({portUid:b.portUid,multiplier:b.multiplier,offsetMM:b.offsetMM+delta});
}
export function selectedElementBounds(profile,loopUids,inputs={}){
 const ids=new Set(loopUids);const elements=profile.elements.filter(e=>ids.has(e.loopUid));
 if(!elements.length||elements.length!==ids.size)throw Error('SELECT_ELEMENTS_MISSING');
 const points=resolveProfile2D(profile,inputs).elements.filter(e=>ids.has(e.loopUid)).flatMap(e=>e.points);
 const u=points.map(p=>p.u),v=points.map(p=>p.v);
 return {minU:Math.min(...u),maxU:Math.max(...u),minV:Math.min(...v),maxV:Math.max(...v),
  centerU:(Math.min(...u)+Math.max(...u))/2,centerV:(Math.min(...v)+Math.max(...v))/2};
}
export function moveSelectedElements(profile,loopUids,deltaU,deltaV,inputs={}){
 if(!finite(deltaU)||!finite(deltaV))throw Error('SELECT_DELTA_INVALID');
 const next=copy(profile),ids=new Set(loopUids);let count=0;
 for(const e of next.elements){if(!ids.has(e.loopUid))continue;count++;
  if(e.shape){e.shape.centerU=offsetExpression(e.shape.centerU,deltaU);e.shape.centerV=offsetExpression(e.shape.centerV,deltaV);}
  else for(const p of e.points){p.u=offsetExpression(p.u,deltaU);p.v=offsetExpression(p.v,deltaV);}
 }
 if(count!==ids.size||!count)throw Error('SELECT_ELEMENTS_MISSING');
 validateDefinition(next);resolveProfile2D(next,inputs);return next;
}
function angleOffsetExpression(expr,delta){
 if(!finite(delta))throw Error('SELECT_OFFSET_INVALID');if(Math.abs(delta)<1e-12)return copy(expr);
 if(typeof expr==='number')return expr+delta;
 return {op:'add',args:[copy(expr),{const:delta,type:'angle'}]};
}
export function resizeSemanticElement(profile,loopUid,handle,target,inputs={}){
 const next=copy(profile),e=next.elements.find(x=>x.loopUid===loopUid);
 if(!e?.shape||!target?.every(finite))throw Error('SELECT_RESIZE_TARGET_INVALID');
 const s=e.shape,p=resolveShapeProperties(s,inputs),u=target[0],v=target[1];
 if(s.kind==='circle'){
  if(handle!=='radius')throw Error('SELECT_RESIZE_HANDLE_INVALID');
  const radius=Math.hypot(u-p.centerU,v-p.centerV);if(radius<=0.001)throw Error('PROFILE2D_SHAPE_SIZE');
  s.radius=offsetExpression(s.radius,radius-p.radius);
 }else if(s.kind==='rectangle'){
  const side=handle;
  const newWidth=side==='right'?u-(p.centerU-p.width/2):side==='left'?(p.centerU+p.width/2)-u:p.width;
  const newHeight=side==='top'?v-(p.centerV-p.height/2):side==='bottom'?(p.centerV+p.height/2)-v:p.height;
  if(!['left','right','top','bottom'].includes(side)||newWidth<=0.001||newHeight<=0.001)throw Error('PROFILE2D_SHAPE_SIZE');
  if(side==='left'||side==='right'){
   const centerDelta=(newWidth-p.width)*(side==='right'?0.5:-0.5);
   s.width=offsetExpression(s.width,newWidth-p.width);
   s.centerU=offsetExpression(s.centerU,centerDelta);
  }else{
   const centerDelta=(newHeight-p.height)*(side==='top'?0.5:-0.5);
   s.height=offsetExpression(s.height,newHeight-p.height);
   s.centerV=offsetExpression(s.centerV,centerDelta);
  }
 }else if(s.kind==='regularPolygon'){
  if(handle==='size'){const r=Math.hypot(u-p.centerU,v-p.centerV),a=Math.PI/p.sides;const value=s.sizeMode==='circumradius'?r:s.sizeMode==='inradius'?r*Math.cos(a):s.sizeMode==='edge'?2*r*Math.sin(a):2*r*Math.cos(a);if(value<=.001)throw Error('PROFILE2D_SHAPE_SIZE');s.size=offsetExpression(s.size,value-p.size);}
  else if(handle==='rotation'){const raw=Math.atan2(v-p.centerV,u-p.centerU)*180/Math.PI-30;const delta=((raw-p.rotation+540)%360)-180;s.rotation=angleOffsetExpression(s.rotation,delta);}
  else throw Error('SELECT_RESIZE_HANDLE_INVALID');
 }else if(s.kind==='ellipse'){
  if(handle==='radiusU'){
   const value=Math.abs(u-p.centerU);if(value<=0.001)throw Error('PROFILE2D_SHAPE_SIZE');
   s.radiusU=offsetExpression(s.radiusU,value-p.radiusU);
  }else if(handle==='radiusV'){
   const value=Math.abs(v-p.centerV);if(value<=0.001)throw Error('PROFILE2D_SHAPE_SIZE');
   s.radiusV=offsetExpression(s.radiusV,value-p.radiusV);
  }else throw Error('SELECT_RESIZE_HANDLE_INVALID');
 }else throw Error('PROFILE2D_SHAPE_KIND');
 validateDefinition(next);resolveProfile2D(next,inputs);return next;
}
export function duplicateSelectedElements(profile,loopUids,inputs={},deltaU=10,deltaV=-10){
 const next=copy(profile),ids=new Set(loopUids);
 const existing=new Set([next.profileUid,...next.elements.flatMap(e=>[e.elementUid,e.loopUid,...e.points.map(p=>p.pointUid),...(e.shape?[e.shape.shapeUid]:[]),...(e.mirror?[e.mirror.ruleUid]:[]),...(e.repeat?[e.repeat.ruleUid]:[])])]);
 let serial=1;const newUid=prefix=>{let id;do{id='copy_'+prefix+'_'+serial++;}while(existing.has(id));existing.add(id);return id};
 const copied=[];for(const e of profile.elements){if(!ids.has(e.loopUid))continue;
  const c=copy(e);c.elementUid=newUid('element');c.loopUid=newUid('loop');
  if(c.mirror)c.mirror.ruleUid=newUid('mirror');
  if(c.repeat)c.repeat.ruleUid=newUid('repeat');
  if(c.shape){c.shape.shapeUid=newUid('shape');c.shape.centerU=offsetExpression(c.shape.centerU,deltaU);c.shape.centerV=offsetExpression(c.shape.centerV,deltaV);}
  else for(const p of c.points){p.pointUid=newUid('point');p.u=offsetExpression(p.u,deltaU);p.v=offsetExpression(p.v,deltaV);}
  next.elements.push(c);copied.push(c.loopUid);
 }
 if(copied.length!==ids.size||!copied.length)throw Error('SELECT_ELEMENTS_MISSING');
 validateDefinition(next);resolveProfile2D(next,inputs);return {profile:next,loopUids:copied};
}
export function alignSelectedElements(profile,loopUids,axis,inputs={}){
 if(!['u','v'].includes(axis)||loopUids.length<2)throw Error('SELECT_ALIGN_INVALID');
 const centers=loopUids.map(uid=>selectedElementBounds(profile,[uid],inputs));
 const key=axis==='u'?'centerU':'centerV',target=centers.reduce((sum,p)=>sum+p[key],0)/centers.length;
 let result=profile;for(let i=0;i<loopUids.length;i++){
  const difference=target-centers[i][key];
  result=moveSelectedElements(result,[loopUids[i]],axis==='u'?difference:0,axis==='v'?difference:0,inputs);
 }return result;
}
export function distributeSelectedElements(profile,loopUids,axis,inputs={}){
 if(!['u','v'].includes(axis)||loopUids.length<3)throw Error('SELECT_DISTRIBUTE_INVALID');
 const key=axis==='u'?'centerU':'centerV',sorted=loopUids.map(uid=>({uid,pos:selectedElementBounds(profile,[uid],inputs)[key]})).sort((a,b)=>a.pos-b.pos);
 const step=(sorted.at(-1).pos-sorted[0].pos)/(sorted.length-1);
 let result=profile;for(let i=1;i<sorted.length-1;i++){
  const delta=sorted[0].pos+step*i-sorted[i].pos;
  result=moveSelectedElements(result,[sorted[i].uid],axis==='u'?delta:0,axis==='v'?delta:0,inputs);
 }return result;
}
