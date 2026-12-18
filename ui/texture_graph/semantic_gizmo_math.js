/** SC-6: pure semantic handle layout and edits. No raster sampling or graph mutation. */
import {scalarDisplay,componentBounds} from '../artist_semantics.js';
const EPS=.001,MAX=100000;
const clamp=(v,l,h)=>Math.max(l,Math.min(h,v));
const round=(v,step)=>Math.round(v/step)*step;
const add=(a,b)=>[a[0]+b[0],a[1]+b[1]],sub=(a,b)=>[a[0]-b[0],a[1]-b[1]],mul=(a,n)=>a.map(v=>v*n);
const unit=a=>[Math.cos(a*Math.PI/180),Math.sin(a*Math.PI/180)];
const dot=(a,b)=>a[0]*b[0]+a[1]*b[1];
const finite=v=>typeof v==='number'&&Number.isFinite(v)&&Math.abs(v)<=MAX;
const vec=v=>Array.isArray(v)&&v.length===2&&v.every(finite);
const positive=v=>finite(v)&&v>0;
const validKnots=p=>p.length===5&&p.every(vec)&&p[4][1]===0&&p.every((v,i)=>!i||Math.fround(Math.fround(v[0])-Math.fround(p[i-1][0]))>=Math.fround(EPS));
const primitives=new Set(['circle','rectangle','roundedRect','chamferedRect','ellipse','polygon','slot','line','ring','arc','sector']);
const arrays=new Set(['linear','rectangular','staggered','radial','concentric','path','border','corner','scatter','mirror']);
const profiles=new Set(['raised','recess','vGroove','uGroove','rim','countersink','stepped','custom']);
export function gizmoKind(op){const [family,name]=String(op).split('@')[0].split('.');if(!String(op).endsWith('@1'))return null;if(['shape2','maskShape'].includes(family)&&primitives.has(name))return 'shape';if(family==='array'&&arrays.has(name))return 'array';if(family==='profile'&&profiles.has(name))return 'profile';if(family==='shape2'&&['translate','rotate','scale','mirror'].includes(name))return 'transform';return null;}
export function gizmoContext(doc,node,signature){const kind=gizmoKind(node?.op);if(!kind)return null;const tile=doc.recipe.tile.defaultSizeMm;if(!vec(tile)||!tile.every(positive))return null;const values={},locked=new Set();for(const [k,v] of Object.entries(node.inputs)){if(v.param){const p=doc.recipe.parameters.find(p=>p.id===v.param);values[k]=p?.default;locked.add(k);}else if(Object.hasOwn(v,'value'))values[k]=v.value;}return {kind,name:node.op.split('.')[1].split('@')[0],id:node.id,op:node.op,values,locked,tile,doc,descriptors:Object.fromEntries((signature?.inputs??[]).map(p=>[p.id,p]))};}
/** Guide geometry uses native-admitted effective values; a live source is
 * locked, including a partially bound vector. No evaluation in the UI. */
export function pcsGizmoContext(doc,node,signature){
 if(doc?.recipe?.schema!=='rw.texture.recipe/0.4'||!doc.pcsEditorView)return null;
 const kind=gizmoKind(node?.op),tile=doc.recipe.tile.defaultSizeMm;
 if(!kind||!vec(tile)||!tile.every(positive)||doc.pcsEditorView.missingSpatialInputs?.length)return null;
 const values={},locked=new Set(),descriptors=Object.fromEntries((signature?.inputs??[]).map(p=>[p.id,p]));
 for(const row of doc.pcsEditorView.controls.filter(p=>p.nodeId===node.id)){
  const c=node.inputs[row.portId]?.control;if(!c)continue;values[row.portId]=structuredClone(row.effective);
  if(c.source)locked.add(row.portId);
  // Use native canonical values/bounds for the guide; metadata retains labels.
  const p=descriptors[row.portId]??{};descriptors[row.portId]={...p,unit:row.unit??undefined,min:Array.isArray(row.min)?undefined:row.min??undefined,max:Array.isArray(row.max)?undefined:row.max??undefined,componentBounds:Array.isArray(row.min)||Array.isArray(row.max)?(row.components??[]).map((_,i)=>({min:row.min?.[i]??undefined,max:row.max?.[i]??undefined})):p.componentBounds};
 }
 for(const row of (doc.pcsEditorView.enumControls??[]).filter(p=>p.nodeId===node.id)){values[row.portId]=row.effective;locked.add(row.portId);}
 const context={kind,name:node.op.split('.')[1].split('@')[0],id:node.id,op:node.op,values,locked,tile,doc,descriptors};
 return (kind==='profile'?profileLayout(context):gizmoLayout(context))?context:null;
}
export function pcsGizmoEditCommand(doc,context,handle,value){
 const node=doc.recipe.nodes.find(n=>n.id===context.id),c=node?.inputs[handle.key]?.control,row=doc.pcsEditorView?.controls.find(p=>p.nodeId===context.id&&p.portId===handle.key);
 if(doc!==context.doc||node?.op!==context.op||!c||c.source||context.locked.has(handle.key)||!row||JSON.stringify(row.effective)!==JSON.stringify(context.values[handle.key]))throw Error('Gizmo source changed or linked. Edit the parameter in Inspector.');
 if(!(finite(value)||vec(value))||!withinDescriptor(context,handle.key,value))throw Error('Invalid gizmo value');
 const next={...context,values:{...context.values,[handle.key]:value}};
 if(!(context.kind==='profile'?profileLayout(next):gizmoLayout(next)))throw Error('Invalid gizmo constraints');
 return {kind:'setLocal',nodeId:context.id,portId:handle.key,local:{kind:'literal',value:structuredClone(value)}};
}
export function metricProjection(rect,tile){if(!rect||![rect.x,rect.y,rect.w,rect.h,...tile].every(Number.isFinite)||rect.w<=0||rect.h<=0||!tile.every(positive))return null;return {toScreen:p=>[rect.x+rect.w*(p[0]/tile[0]+.5),rect.y+rect.h*(p[1]/tile[1]+.5)],toMetric:p=>[( (p[0]-rect.x)/rect.w-.5)*tile[0],((p[1]-rect.y)/rect.h-.5)*tile[1]]};}
// Shared native descriptor bounds supplement the geometric/coupled guide constraints.
// No clamping here: invalid edits are rejected, never silently corrected.
function withinDescriptor(c,key,value){const p=c.descriptors?.[key];if(!p)return true;const bounded=(v,b)=>Number.isFinite(v)&&(!Number.isFinite(b.min)||v>=b.min)&&(!Number.isFinite(b.max)||v<=b.max);return Array.isArray(value)?value.every((v,i)=>bounded(v,componentBounds(p,i))):bounded(value,p);}
export function gizmoParameterText(c,key,value){const p=c.descriptors?.[key];const fallback={label:key,unit:key.endsWith('Deg')?'deg':key.endsWith('Mm')||/^knot[0-4]$/.test(key)?'mm':undefined};const d=scalarDisplay(p??fallback);const fmt=v=>String(Number(d.toDisplay(v).toFixed(3)));return `${p?.label??key} · ${Array.isArray(value)?value.map(fmt).join(', '):fmt(value)}${d.unit?' '+d.unit:''}`;}
// All guides are in local mm (+Y down, matching native texel coordinates). Guides are NOT evaluated silhouettes.
export function gizmoLayout(c){if(!c)return null;const v=c.values,handles=[],guides=[],name=c.name;
 const handle=(key,p,mode,extra={})=>{if(!vec(p)||!(vec(v[key])||finite(v[key])))return;handles.push({id:key+(extra.component??''),key,p,mode,locked:c.locked.has(key),...extra});};
 const line=(a,b)=>{if(vec(a)&&vec(b))guides.push({points:[a,b]});};
 const poly=(points,closed=false)=>{if(points.every(vec))guides.push({points,closed});};
 const circle=(p,r,start=0,sweep=360)=>{if(vec(p)&&positive(r)&&finite(start)&&positive(sweep))poly(Array.from({length:65},(_,i)=>add(p,mul(unit(start+sweep*i/64),r))),sweep===360);};
 const point=(key)=>{if(vec(v[key]))handle(key,v[key],'point');};
 const axis=(key,p,d,rate=1,min=EPS,max=MAX,component)=>handle(key,p,'axis',{axis:d,rate,min,max,component});
 const angle=(key,p,r,base=0)=>{if(positive(r)&&finite(v[key])){const q=add(p,mul(unit(base+v[key]),r));line(p,q);handle(key,q,'angle',{center:p});}};
 const box=(p,s,a=0)=>{if(!vec(p)||!vec(s)||!s.every(positive)||!finite(a))return;const x=unit(a),y=unit(a+90);poly([[-1,-1],[1,-1],[1,1],[-1,1]].map(([i,j])=>add(p,add(mul(x,s[0]*i/2),mul(y,s[1]*j/2)))),true);};
 const size=(key,p,a=0,min=[EPS,EPS])=>{if(!vec(v[key])||!v[key].every(positive)||!vec(p))return;const x=unit(a),y=unit(a+90);box(p,v[key],a);axis(key,add(p,mul(x,v[key][0]/2)),x,2,min[0],MAX,0);axis(key,add(p,mul(y,v[key][1]/2)),y,2,min[1],MAX,1);};
 if(c.kind==='shape'){
  const p=v.centerMm,a=v.rotationDeg??0,x=unit(a),y=unit(a+90);if(!vec(p)||!finite(a))return null;point('centerMm');
  if(['rectangle','roundedRect','chamferedRect','ellipse'].includes(name)){
   if(!vec(v.sizeMm)||!v.sizeMm.every(positive))return null;const r=v.cornerRadiusMm??v.chamferMm??0;if(!finite(r)||r<0||r>Math.min(...v.sizeMm)/2)return null;size('sizeMm',p,a,[Math.max(EPS,2*r),Math.max(EPS,2*r)]);
   if(name==='ellipse'){poly(Array.from({length:65},(_,i)=>{const u=unit(i*360/64);return add(p,add(mul(x,u[0]*v.sizeMm[0]/2),mul(y,u[1]*v.sizeMm[1]/2)));}),true);angle('rotationDeg',p,Math.max(...v.sizeMm)*.65,45);}
   for(const k of ['cornerRadiusMm','chamferMm'])if(finite(v[k])){const corner=add(p,[v.sizeMm[0]/2,-v.sizeMm[1]/2]);axis(k,add(corner,[-v[k],0]),[-1,0],1,0,Math.min(...v.sizeMm)/2);}
  }else if(['slot','line'].includes(name)){
   if(!positive(v.lengthMm)||!positive(v.widthMm)||(name==='slot'&&v.lengthMm<v.widthMm))return null;const outer=name==='slot'?v.lengthMm:v.lengthMm+v.widthMm;box(p,[outer,v.widthMm],a);axis('lengthMm',add(p,mul(x,v.lengthMm/2)),x,2,name==='slot'?v.widthMm:EPS);axis('widthMm',add(p,mul(y,v.widthMm/2)),y,2,EPS,name==='slot'?v.lengthMm:MAX);angle('rotationDeg',p,Math.max(outer,v.widthMm)*.7,45);
  }else if(name==='ring'){
   if(!positive(v.innerRadiusMm)||!positive(v.outerRadiusMm)||v.innerRadiusMm>=v.outerRadiusMm)return null;circle(p,v.outerRadiusMm);circle(p,v.innerRadiusMm);axis('outerRadiusMm',add(p,[v.outerRadiusMm,0]),[1,0],1,v.innerRadiusMm+Math.max(EPS,v.innerRadiusMm*1e-6));axis('innerRadiusMm',add(p,[0,v.innerRadiusMm]),[0,1],1,EPS,v.outerRadiusMm-Math.max(EPS,v.outerRadiusMm*1e-6));
  }else{
   const r=v.radiusMm;if(!positive(r))return null;
   if(name==='polygon'&&Number.isInteger(v.sides)&&v.sides>=3&&v.sides<=64)poly(Array.from({length:v.sides},(_,i)=>add(p,mul(unit(a+360*i/v.sides),r))),true);
   else if(['arc','sector'].includes(name)){if(!positive(v.sweepDeg)||v.sweepDeg>360||(name==='arc'&&(!positive(v.widthMm)||v.widthMm>=2*r)))return null;circle(p,r,a-v.sweepDeg/2,v.sweepDeg);if(name==='sector'){line(p,add(p,mul(unit(a-v.sweepDeg/2),r)));line(p,add(p,mul(unit(a+v.sweepDeg/2),r)));}else{circle(p,r+v.widthMm/2,a-v.sweepDeg/2,v.sweepDeg);circle(p,r-v.widthMm/2,a-v.sweepDeg/2,v.sweepDeg);axis('widthMm',add(p,mul(x,r+v.widthMm/2)),x,2,EPS,2*r-Math.max(EPS,r*1e-6));}const q=add(p,mul(unit(a+v.sweepDeg/2),r));handle('sweepDeg',q,'angle',{center:p,rate:2,min:EPS,max:360});}
   else circle(p,r);
   axis('radiusMm',add(p,mul(x,r)),x,1,name==='arc'?v.widthMm/2+Math.max(EPS,r*1e-6):EPS);if(finite(v.rotationDeg))angle('rotationDeg',p,r*1.35,45);
  }
 }else if(c.kind==='array'){
  const a=v.rotationDeg??0;if(!finite(a))return null;const x=unit(a),y=unit(a+90);
  if(name==='path'){const keys=['pathStartMm','pathCornerMm','pathEndMm'];if(!keys.every(k=>vec(v[k]))||!Number.isInteger(v.arrayCount)||v.arrayCount<1||v.arrayCount>128)return null;const p=keys.map(k=>v[k].map(Math.fround)),a=Math.hypot(...sub(p[1],p[0])),b=Math.hypot(...sub(p[2],p[1]));if(a<=0||b<=0||a+b>MAX)return null;poly(keys.map(k=>v[k]));keys.forEach(point);}
  else if(['radial','concentric'].includes(name)){
   const p=v.centerMm,r=v.pcdMm/2,s=v.startAngleDeg,w=v.sweepDeg;if(!vec(p)||!positive(r)||!finite(s)||!positive(w)||w>360||!positive(v.pcdMm)||!Number.isInteger(v.arrayCount)||v.arrayCount<1||v.arrayCount>128)return null;if(name==='concentric'&&(!Number.isInteger(v.ringCount)||v.ringCount<1||v.ringCount*v.arrayCount>128||!finite(v.ringPitchMm)||v.ringPitchMm<0||(v.ringCount>1&&v.ringPitchMm<=0)||r+v.ringPitchMm*(v.ringCount-1)>MAX))return null;point('centerMm');circle(p,r,s,w);const u=unit(s+w*.25);axis('pcdMm',add(p,mul(u,r)),u,2);angle('startAngleDeg',p,r);handle('sweepDeg',add(p,mul(unit(s+w),r*.8)),'angle',{center:p,min:EPS,max:360});if(name==='concentric'&&v.ringCount>1&&positive(v.ringPitchMm)){for(let i=1;i<Math.min(128,v.ringCount);i++)circle(p,r+v.ringPitchMm*i,s,w);axis('ringPitchMm',add(p,mul(u,r+v.ringPitchMm)),u,1,EPS,Math.min(MAX,(MAX-r)/(v.ringCount-1)));}
  }else if(['linear','rectangular','staggered'].includes(name)){
   // Lattice is translation relative to source, not a set of child geometry centers.
   const key=name==='linear'?'pitchOrExtentMm':name==='staggered'?'pitchXYMm':'pitchOrExtentXYMm',n=name==='linear'?[v.arrayCount,1]:v.arrayCounts,sp=name==='linear'?[v[key],0]:v[key];if(!Array.isArray(n)||n.some(k=>!Number.isInteger(k)||k<1||k>128)||n[0]*n[1]>128||!vec(sp)||sp.some(k=>k<0))return null;const f=v.alignment==='start'?0:v.alignment==='end'?1:.5,extent=v.spacingMode==='extent',p=sp.map((s,i)=>name==='staggered'?s:n[i]===1?0:extent?s/(n[i]-1):s),shift=name==='staggered'&&n[1]>1?p[0]*v.rowShift:0,span=[p[0]*(n[0]-1)+shift,p[1]*(n[1]-1)],origin=add(mul(x,-f*span[0]),mul(y,-f*span[1]));if(span.some(k=>!finite(k)||k<0)||n.some((k,i)=>extent?k===1?sp[i]!==0:sp[i]<=0:k>1&&sp[i]<=0)||name==='staggered'&&(!sp.every(positive)||!finite(v.rowShift)||v.rowShift<0||v.rowShift>1))return null;for(let j=0;j<n[1];j++){const first=add(origin,add(mul(y,p[1]*j),mul(x,j%2?shift:0)));line(first,add(first,mul(x,p[0]*(n[0]-1))));}line(origin,add(origin,mul(y,span[1])));for(let i=0;i<2;i++){if(span[i]<=0||n[i]<=1&&!(name==='staggered'&&i===0&&n[1]>1))continue;const dir=i?y:x,den=extent?1:n[i]-1+(i===0&&shift>0?v.rowShift:0),sign=f===1?-1:1,coeff=(f===1?1:1-f)*den;axis(key,add(origin,mul(dir,sign===1?span[i]:0)),mul(dir,sign),1/coeff,EPS,Math.min(MAX,MAX/den),name==='linear'?undefined:i);}angle('rotationDeg',[0,0],Math.max(1,...span)*.65,45);
  }else if(['border','corner','scatter'].includes(name)){if(!vec(v.centerMm)||!vec(v.spanMm)||!v.spanMm.every(positive))return null;point('centerMm');size('spanMm',v.centerMm,a);angle('rotationDeg',v.centerMm,Math.max(...v.spanMm)*.65,45);}
  else if(name==='mirror'){if(!vec(v.pivotMm))return null;const r=Math.min(...c.tile)*.2;point('pivotMm');if(v.mirrorAxes!=='y')line(add(v.pivotMm,mul(x,-r)),add(v.pivotMm,mul(x,r)));if(v.mirrorAxes!=='x')line(add(v.pivotMm,mul(y,-r)),add(v.pivotMm,mul(y,r)));angle('rotationDeg',v.pivotMm,r,45);}
 }else if(c.kind==='transform'){
  if(name==='translate'){point('translationMm');if(vec(v.translationMm))line([0,0],v.translationMm);}
  else if(vec(v.pivotMm)){const r=Math.min(...c.tile)*.2;point('pivotMm');if(name==='scale'&&finite(v.scaleFactor)){axis('scaleFactor',add(v.pivotMm,[r*v.scaleFactor,0]),[1,0],1/r,.25,4);}else angle('rotationDeg',v.pivotMm,r,45);}
 }
 return {handles,guides};
}
const smooth=t=>t*t*(3-2*t),curve=(t,mode)=>{t=clamp(t,0,1);return mode==='smooth'?smooth(t):mode==='round'?Math.sqrt(t*(2-t)):t;};
/** Physical cross-section in signed distance/height coordinates, +height up. */
export function profileLayout(c){if(c?.kind!=='profile')return null;const v=c.values,n=c.name,handles=[];const h=(key,p,mode,extra={})=>handles.push({id:key,key,p,mode,locked:c.locked.has(key),...extra});let range,heightAt;
 if(n==='custom'){const pts=Array.from({length:5},(_,i)=>v['knot'+i]);if(!validKnots(pts)||!['linear','smooth'].includes(v.customInterpolation))return null;range=[pts[0][0],pts[4][0]];heightAt=d=>{if(d<=range[0])return pts[0][1];if(d>=range[1])return 0;const i=pts.findIndex(p=>p[0]>d);return pts[i-1][1]+(pts[i][1]-pts[i-1][1])*curve((d-pts[i-1][0])/(pts[i][0]-pts[i-1][0]),v.customInterpolation);};pts.forEach((p,i)=>h('knot'+i,p,'knot',{index:i}));}
 else {if(!finite(v.heightMm)||v.heightMm<0)return null;const sign=['recess','vGroove','uGroove','countersink'].includes(n)?-1:1,H=sign*v.heightMm;
  if(['raised','recess'].includes(n)){const w=v.bevelWidthMm;if(!positive(w)||w<EPS||!['linear','smooth','round'].includes(v.profileMode))return null;range=[-w,0];heightAt=d=>H*curve(-d/w,v.profileMode);h('heightMm',[-w,H],'axis',{axis:[0,1],rate:sign,min:0,max:MAX});h('bevelWidthMm',[-w,0],'axis',{axis:[-1,0],rate:1,min:EPS,max:MAX});}
  else if(['vGroove','uGroove','rim'].includes(n)){const w=v.widthMm,core=n==='vGroove'?0:v.coreFraction;if(!positive(w)||w<EPS||!finite(core)||core<0||core>.95)return null;range=[-w/2,w/2];heightAt=d=>H*curve((1-Math.abs(d)*2/w)/(1-core),n==='vGroove'?'linear':'smooth');h('heightMm',[0,H],'axis',{axis:[0,1],rate:sign,min:0,max:MAX});h('widthMm',[w/2,0],'axis',{axis:[1,0],rate:2,min:EPS,max:MAX});if(n!=='vGroove')h('coreFraction',[w*core/2,H],'axis',{axis:[1,0],rate:2/w,min:0,max:.95});}
  else {const w=v.bevelWidthMm,s=v.shelfWidthMm,i=v.innerWidthMm,f=v.stepHeightMm;if(!positive(w)||w<EPS||!positive(i)||i<EPS||!finite(s)||s<0||!finite(f)||f<0||f>v.heightMm)return null;range=[-w-s-i,0];heightAt=d=>sign*(f*curve(-d/w,'linear')+(v.heightMm-f)*curve((-d-w-s)/i,'linear'));h('heightMm',[range[0],H],'axis',{axis:[0,1],rate:sign,min:f,max:MAX});h('stepHeightMm',[-w,sign*f],'axis',{axis:[0,1],rate:sign,min:0,max:v.heightMm});h('bevelWidthMm',[-w,0],'axis',{axis:[-1,0],rate:1,min:EPS,max:MAX});h('shelfWidthMm',[-w-s,sign*f],'axis',{axis:[-1,0],rate:1,min:0,max:MAX});h('innerWidthMm',[range[0],0],'axis',{axis:[-1,0],rate:1,min:EPS,max:MAX});}
 }
 const w=Math.max(range[1]-range[0],EPS),lo=range[0]-w*.15,hi=range[1]+w*.15,points=Array.from({length:129},(_,i)=>{const d=lo+(hi-lo)*i/128;return [d,heightAt(d)];});const ys=[0,...points.map(p=>p[1]),...handles.map(h=>h.p[1])],a=Math.min(...ys),b=Math.max(...ys),pad=Math.max((b-a)*.2,.1);return {handles,guides:[{points}],bounds:[lo,hi,a-pad,b+pad]};
}
export function profileProjection(rect,bounds){const [lo,hi,a,b]=bounds;return {toScreen:p=>[rect.x+(p[0]-lo)/(hi-lo)*rect.w,rect.y+(b-p[1])/(b-a)*rect.h],toMetric:p=>[lo+(p[0]-rect.x)/rect.w*(hi-lo),b-(p[1]-rect.y)/rect.h*(b-a)]};}
/** Compute from original snapshot, never incremental accumulated deltas. Shift snaps 1 mm / 15 deg. */
export function dragValue(c,h,start,end,snap=false){if(!c||!h||h.locked||!start.every(Number.isFinite)||!end.every(Number.isFinite))return null;const old=c.values[h.key],delta=sub(end,start),q=snap?1:.001;if(delta[0]===0&&delta[1]===0)return old;let value;
 if(h.mode==='point')value=old.map((v,i)=>clamp(v+round(delta[i],q),-MAX,MAX));
 else if(h.mode==='axis'){const base=h.component===undefined?old:old[h.component],step=h.key==='coreFraction'?.01:h.key==='scaleFactor'?.01:q,n=clamp(base+round(dot(delta,h.axis)*h.rate,step),h.min,h.max);value=h.component===undefined?n:old.map((v,i)=>i===h.component?n:v);}
 else if(h.mode==='angle'){const a=sub(start,h.center),b=sub(end,h.center);if(Math.hypot(...a)<EPS||Math.hypot(...b)<EPS)return null;const d=Math.atan2(a[0]*b[1]-a[1]*b[0],dot(a,b))*180/Math.PI;value=clamp(old+round(d*(h.rate??1),snap?15:.1),h.min??-MAX,h.max??MAX);}
 else if(h.mode==='knot'){const p=Array.from({length:5},(_,i)=>[...c.values['knot'+i]]),i=h.index,gap=Math.max(.002,Math.abs(old[0])*1e-6);const lo=i?p[i-1][0]+gap:-MAX,hi=i<4?p[i+1][0]-gap:MAX;if(lo>hi)return null;value=[clamp(old[0]+round(delta[0],q),lo,hi),i===4?0:clamp(old[1]+round(delta[1],q),-MAX,MAX)];p[i]=value;if(!validKnots(p))return null;}
 else return null;
 if(!(finite(value)||vec(value))||!withinDescriptor(c,h.key,value))return null;const next={...c,values:{...c.values,[h.key]:value}};if(c.name==='path'&&['pathStartMm','pathCornerMm','pathEndMm'].every(k=>vec(next.values[k]))){const p=next.values;if(Math.hypot(...sub(p.pathStartMm,p.pathCornerMm))<EPS||Math.hypot(...sub(p.pathEndMm,p.pathCornerMm))<EPS)return null;}
 if(!(c.kind==='profile'?profileLayout(next):gizmoLayout(next)))return null;return value;
}
export function applyGizmoEdit(doc,context,handle,value){const n=doc.recipe.nodes.find(n=>n.id===context.id),binding=n?.inputs[handle.key];if(!n||n.op!==context.op||!Object.hasOwn(binding??{},'value')||context.locked.has(handle.key)||JSON.stringify(binding.value)!==JSON.stringify(context.values[handle.key]))throw Error('Gizmo source changed or linked. Edit the parameter in Inspector.');if(!(finite(value)||vec(value))||!withinDescriptor(context,handle.key,value))throw Error('Invalid gizmo value');const next={...context,values:{...context.values,[handle.key]:value}};if(!(context.kind==='profile'?profileLayout(next):gizmoLayout(next)))throw Error('Invalid gizmo constraints');binding.value=Array.isArray(value)?[...value]:value;}
