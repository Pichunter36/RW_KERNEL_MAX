// RW_2D_PRECONSTRUCTION C1 / Curve2D prototype.
// Shared mathematical representation for future Profile2D and Path2D consumers.
// Strictly no Tension, no hidden smoothing strength, no authored Bezier handles.
// Author inputs are points with stable pointUid and behavior "sharp" | "smooth";
// computed cubic controls and tessellation are transient results only.
const ERROR='CURVE2D_';
const finite=n=>typeof n==='number'&&Number.isFinite(n)&&Math.abs(n)<=1e9;
const distance=(a,b)=>Math.hypot(a[0]-b[0],a[1]-b[1]);
const add=(a,b)=>[a[0]+b[0],a[1]+b[1]];
const sub=(a,b)=>[a[0]-b[0],a[1]-b[1]];
const mul=(p,s)=>[p[0]*s,p[1]*s];
const coord=p=>[p.u,p.v];
const isSmooth=p=>p.behavior==='smooth';

export function validateCurvePoints(points,{closed=false,derived=false}={}){
 if(!Array.isArray(points)||points.length<(closed?3:2)||points.length>(derived?8192:256))throw Error(ERROR+'POINT_COUNT');
 const uids=new Set();
 for(let i=0;i<points.length;i++){
  const p=points[i];
  if(typeof p?.pointUid!=='string'||!p.pointUid||uids.has(p.pointUid))throw Error(ERROR+'POINT_UID');
  uids.add(p.pointUid);
  if(!finite(p.u)||!finite(p.v))throw Error(ERROR+'POINT_COORDINATE');
  if(!['sharp','smooth'].includes(p.behavior))throw Error(ERROR+'POINT_BEHAVIOR');
  if('tension' in p||'handleIn' in p||'handleOut' in p||'controlPoints' in p)throw Error(ERROR+'UNSUPPORTED_AUTHORING_FIELD');
  if(i&&distance(coord(points[i-1]),coord(p))<1e-6)throw Error(ERROR+'DEGENERATE_SEGMENT');
 }
 if(closed&&distance(coord(points[0]),coord(points.at(-1)))<1e-6)throw Error(ERROR+'DEGENERATE_SEGMENT');
 return true;
}

// Non-uniform centripetal Catmull–Rom derivative (alpha = 0.5, fixed by contract).
// It is NOT user-controllable. A smooth point shares one parametric derivative
// across its incoming/outgoing cubic segments. Sharp points use the edge chord.
function derivative(points,i,closed){
 const n=points.length,p=coord(points[i]);
 if(!closed&&(i===0||i===n-1)){
  const other=coord(points[i===0?1:n-2]);
  const delta=i===0?sub(other,p):sub(p,other);
  return mul(delta,1/Math.sqrt(distance(other,p)));
 }
 const previous=coord(points[(i-1+n)%n]),next=coord(points[(i+1)%n]);
 const dt0=Math.sqrt(distance(previous,p)),dt1=Math.sqrt(distance(p,next));
 const term0=mul(sub(p,previous),1/dt0);
 const term1=mul(sub(next,previous),1/(dt0+dt1));
 const term2=mul(sub(next,p),1/dt1);
 return add(sub(term0,term1),term2);
}
export function buildCurve2D(points,{closed=false,derived=false}={}){
 validateCurvePoints(points,{closed,derived});
 const segments=[];
 const count=closed?points.length:points.length-1;
 for(let i=0;i<count;i++){
  const j=(i+1)%points.length,a=points[i],b=points[j],p0=coord(a),p3=coord(b);
  const uid=`${a.pointUid}__${b.pointUid}`;
  if(!isSmooth(a)&&!isSmooth(b)){
   segments.push({kind:'line',segmentUid:uid,startUid:a.pointUid,endUid:b.pointUid,p0,p3});continue;
  }
  const dt=Math.sqrt(distance(p0,p3));
  const d0=isSmooth(a)?derivative(points,i,closed):mul(sub(p3,p0),1/dt);
  const d1=isSmooth(b)?derivative(points,j,closed):mul(sub(p3,p0),1/dt);
  const c1=add(p0,mul(d0,dt/3)),c2=sub(p3,mul(d1,dt/3));
  segments.push({kind:'cubic',segmentUid:uid,startUid:a.pointUid,endUid:b.pointUid,p0,c1,c2,p3});
 }
 return {kind:'Curve2D',closed,segments};
}
const midpoint=(a,b)=>[(a[0]+b[0])/2,(a[1]+b[1])/2];
const pointLineDistance=(p,a,b)=>{const d=sub(b,a),len=Math.hypot(...d);return len<1e-12?distance(p,a):Math.abs(d[0]*(a[1]-p[1])-d[1]*(a[0]-p[0]))/len;};
function subdivide(p0,c1,c2,p3,threshold,depth,out){
 if(depth>=12||Math.max(pointLineDistance(c1,p0,p3),pointLineDistance(c2,p0,p3))<=threshold){out.push(p3);return;}
 const a=midpoint(p0,c1),b=midpoint(c1,c2),c=midpoint(c2,p3),d=midpoint(a,b),e=midpoint(b,c),mid=midpoint(d,e);
 subdivide(p0,a,d,mid,threshold,depth+1,out);subdivide(mid,e,c,p3,threshold,depth+1,out);
}
export function sampleCurve2D(curve,{chordErrorMm=0.05,maxPoints=8192}={}){
 if(curve?.kind!=='Curve2D'||!Array.isArray(curve.segments)||!curve.segments.length)throw Error(ERROR+'INVALID_CURVE');
 if(!finite(chordErrorMm)||chordErrorMm<=0||chordErrorMm>100||!Number.isInteger(maxPoints)||maxPoints<2)throw Error(ERROR+'QUALITY_INVALID');
 const points=[{pointUid:curve.segments[0].startUid,u:curve.segments[0].p0[0],v:curve.segments[0].p0[1]}];
 for(const segment of curve.segments){
  const sampled=[];
  if(segment.kind==='cubic')subdivide(segment.p0,segment.c1,segment.c2,segment.p3,chordErrorMm,0,sampled);
  else if(segment.kind==='line')sampled.push(segment.p3);
  else throw Error(ERROR+'SEGMENT_KIND');
  for(const [i,p] of sampled.entries()){
   if(curve.closed&&segment===curve.segments.at(-1)&&i===sampled.length-1)continue;
   const uid=i===sampled.length-1?segment.endUid:segment.segmentUid+'__sample_'+i;
   points.push({pointUid:uid,u:p[0],v:p[1]});
   if(points.length>maxPoints)throw Error(ERROR+'POINT_LIMIT');
  }
 }
 return points;
}
