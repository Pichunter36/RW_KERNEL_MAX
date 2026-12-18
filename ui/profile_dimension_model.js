import {dimensionEditPlan} from './profile_dimension_edit.js';
// VC4: pure, read-only measurements resolved from canonical Profile2D + typed inputs.
// An annotation is VIEW DATA; it never becomes document or expression authority.
import {resolveProfile2D} from './profile2d_model.js';
import {coordinateReadout,classifyCoordinateBinding} from './profile_binding_model.js';
const rounded=n=>Number(n.toFixed(2)).toString();
const key=(loop,pt)=>`${loop}:${pt}`;
const finite=n=>Number.isFinite(n)&&Math.abs(n)<1e10;
function dimension(id,kind,a,b,value,label,meta={}){
 if(!finite(value))throw Error('DIMENSION_NONFINITE');
 return {id,kind,a,b,valueMM:value,label,...meta,readonly:true};
}
export function createDimensionAnnotations(profile,inputs={},selection=new Set(),symbols=[],options={}){
 const resolved=resolveProfile2D(profile,inputs),authored=profile.elements,result=[];
 const selected=selection instanceof Set?selection:new Set(selection||[]);
 const showAllLinked=options.showAllLinked===true;
 const maxAll=16;
 for(const l of [resolved.outerLoop,...resolved.holes].filter(Boolean)){
  const src=authored.find(x=>x.loopUid===l.loopUid);
  for(const p of l.points){
   const source=src?.points.find(x=>x.pointUid===p.pointUid);if(!source)continue;
   const chosen=selected.has(key(l.loopUid,p.pointUid));
   if(!chosen&&!showAllLinked)continue;
   for(const axis of ['u','v']){
    const coord=source[axis];if(!chosen&&typeof coord==='number')continue;
    const numeric=p[axis],isU=axis==='u';
    const summary=coordinateReadout(coord,symbols);
    // A half-radius is a coordinate, NEVER the full diameter of the pipe.
    const note=summary.kind==='SIMPLE'?`${summary.label} · `:summary.kind==='COMPLEX'?'ƒ · ':'';
    const label=`${note}${axis.toUpperCase()} ${rounded(numeric)} mm`;
    result.push(dimension(`${l.loopUid}:${p.pointUid}:${axis}`, 'coordinate',isU?[0,p.v]:[p.u,0],[p.u,p.v],numeric,label,{axis,loopUid:l.loopUid,pointUid:p.pointUid,linked:typeof coord!=='number'}));
   }
   if(showAllLinked&&!chosen&&result.length>=maxAll)break;
  }
  if(showAllLinked&&result.length>=maxAll)break;
 }
 // When exactly two selected points form a pair, provide signed U/V delta and
 // true Euclidean distance. Never infer an editable parameter from coincidence.
 const chosen=[];
 for(const loop of [resolved.outerLoop,...resolved.holes].filter(Boolean))for(const pt of loop.points)if(selected.has(key(loop.loopUid,pt.pointUid)))chosen.push({...pt,loopUid:loop.loopUid});
 if(chosen.length===2){const [a,b]=chosen,pointA=[a.u,a.v],pointB=[b.u,b.v],du=b.u-a.u,dv=b.v-a.v;
  const derivedAxis=axis=>{
   const sourceA=authored.find(l=>l.loopUid===a.loopUid)?.points.find(p=>p.pointUid===a.pointUid);
   const sourceB=authored.find(l=>l.loopUid===b.loopUid)?.points.find(p=>p.pointUid===b.pointUid);
   const c1=classifyCoordinateBinding(sourceA?.[axis],symbols),c2=classifyCoordinateBinding(sourceB?.[axis],symbols);
   if(c1.kind!=='SIMPLE'||c2.kind!=='SIMPLE'||c1.portUid!==c2.portUid)return null;
   const factor=c2.multiplier-c1.multiplier,offset=c2.offsetMM-c1.offsetMM;
   return Math.abs(Math.abs(factor)-1)<1e-10&&Math.abs(offset)<1e-10 ? c1.name : null;
  };
  const duName=derivedAxis('u'),dvName=derivedAxis('v');
  result.push(dimension('pair:'+a.pointUid+':'+b.pointUid+':du','delta-u',pointA,pointB,du,`${duName?duName+' · ':''}ΔU ${du>=0?'+':''}${rounded(du)} mm`,{pointUids:[a.pointUid,b.pointUid]}));
  result.push(dimension('pair:'+a.pointUid+':'+b.pointUid+':dv','delta-v',pointA,pointB,dv,`${dvName?dvName+' · ':''}ΔV ${dv>=0?'+':''}${rounded(dv)} mm`,{pointUids:[a.pointUid,b.pointUid]}));
  const distance=Math.hypot(du,dv),name=du===0?dvName:dv===0?duName:null;
  result.push(dimension('pair:'+a.pointUid+':'+b.pointUid+':length','length',pointA,pointB,distance,`${name?name+' · ':''}DIST ${rounded(distance)} mm`,{pointUids:[a.pointUid,b.pointUid]}));
 }
 for(const item of result){
  const edit=dimensionEditPlan(item,profile,symbols);
  if(edit){item.edit=edit;item.readonly=false;}
 }
 return result;
}
