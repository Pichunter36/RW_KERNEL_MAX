// SP2D-B3. Deterministic planar Boolean on evaluated/sampled closed contours.
// Native Rust implementation is the document/evaluation authority. This mirror
// supports synchronous editor previews only; no sampled vertices are authored.
const cross=(a,b)=>a[0]*b[1]-a[1]*b[0];
const minus=(a,b)=>[a[0]-b[0],a[1]-b[1]];
const along=(a,b,t)=>[a[0]+(b[0]-a[0])*t,a[1]+(b[1]-a[1])*t];
const area=p=>p.reduce((s,a,i)=>s+cross(a,p[(i+1)%p.length]),0)*.5;
function inside(poly,p){let yes=false;for(let i=0,j=poly.length-1;i<poly.length;j=i++){const a=poly[i],b=poly[j];if((a[1]>p[1])!==(b[1]>p[1])&&p[0]<(b[0]-a[0])*(p[1]-a[1])/(b[1]-a[1])+a[0])yes=!yes;}return yes;}
const between=(v)=>v>=-1e-9&&v<=1+1e-9;
function splits(a,b,c,d,tol){
 const r=minus(b,a),s=minus(d,c),ca=minus(c,a),det=cross(r,s);
 if(Math.abs(det)>tol*tol){let t=cross(ca,s)/det,u=cross(ca,r)/det;return between(t)&&between(u)?[[Math.max(0,Math.min(1,t)),Math.max(0,Math.min(1,u))]]:[];}
 if(Math.abs(cross(ca,r))>tol*Math.hypot(...r))return [];
 const rr=r[0]*r[0]+r[1]*r[1],ss=s[0]*s[0]+s[1]*s[1];
 if(rr<tol*tol||ss<tol*tol)throw Error('PROFILE2D_BOOLEAN_DEGENERATE_EDGE');
 const out=[];
 for(const p of [c,d]){const t=((p[0]-a[0])*r[0]+(p[1]-a[1])*r[1])/rr;if(between(t))out.push([Math.max(0,Math.min(1,t)),null]);}
 for(const p of [a,b]){const u=((p[0]-c[0])*s[0]+(p[1]-c[1])*s[1])/ss;if(between(u))out.push([null,Math.max(0,Math.min(1,u))]);}
 return out;
}
function canonicalStart(poly){
 let best=0;for(let i=1;i<poly.length;i++){
  if(poly[i][0]<poly[best][0]||poly[i][0]===poly[best][0]&&poly[i][1]<poly[best][1])best=i;
 }return poly.slice(best).concat(poly.slice(0,best));
}
function removeCollinear(points,tol){let p=points.slice();for(let pass=0;pass<2;pass++){p=p.filter((x,i)=>{const a=p[(i+p.length-1)%p.length],b=p[(i+1)%p.length];return Math.hypot(...minus(x,a))>tol&&Math.abs(cross(minus(x,a),minus(b,x)))>tol*tol;});}return p;}
/** Evaluate union(ADD) minus union(SUBTRACT). Input contour elements are sampled.
 * Returns ordered regions, each with CCW outer and CW hole arrays.
 * Rejects ambiguous topologies rather than inventing a valid-looking region.
 */
export function clipRegion2D(elements){
 if(!Array.isArray(elements)||!elements.length||elements.every(e=>e.operation!=='ADD'))throw Error('PROFILE2D_PRIMARY_ADD_REQUIRED');
 const extent=Math.max(1,...elements.flatMap(e=>e.points.flatMap(p=>p.map(Math.abs))));
 const tol=Math.max(1e-8,extent*1e-9),eps=Math.max(1e-6,extent*1e-7);
 let edgeCount=0;const edges=[];
 for(const e of elements){if(!['ADD','SUBTRACT'].includes(e.operation)||!Array.isArray(e.points)||e.points.length<3)throw Error('PROFILE2D_BOOLEAN_ELEMENT');
  for(let i=0;i<e.points.length;i++)edges.push({a:e.points[i],b:e.points[(i+1)%e.points.length],ts:[0,1]});edgeCount+=e.points.length;}
 if(edgeCount>8192)throw Error('PROFILE2D_BOOLEAN_EDGE_LIMIT');
 for(let i=0;i<edges.length;i++)for(let j=i+1;j<edges.length;j++){
  const a=edges[i],b=edges[j];for(const [t,u] of splits(a.a,a.b,b.a,b.b,tol)){if(t!==null)a.ts.push(t);if(u!==null)b.ts.push(u);}
 }
 const region=p=>{let add=false,sub=false;for(const e of elements){if(inside(e.points,p)){if(e.operation==='ADD')add=true;else sub=true;}}return add&&!sub;};
 const raw=[];
 for(const e of edges){e.ts.sort((a,b)=>a-b);for(let k=0;k<e.ts.length-1;k++){
  if(e.ts[k+1]-e.ts[k]<1e-10)continue;
  let a=along(e.a,e.b,e.ts[k]),b=along(e.a,e.b,e.ts[k+1]);const len=Math.hypot(...minus(b,a));if(len<tol)continue;
  const mid=along(a,b,.5),left=[-(b[1]-a[1])/len,(b[0]-a[0])/len],h=Math.min(eps,len*.15);
  const il=region([mid[0]+h*left[0],mid[1]+h*left[1]]),ir=region([mid[0]-h*left[0],mid[1]-h*left[1]]);
  if(il===ir)continue;if(!il)[a,b]=[b,a];raw.push({a,b});
 }}
 const quant=p=>p.map(v=>Math.round(v/tol)).join(':');
 // Collapse geometrically coincident directed pieces; opposing duplicates cancel.
 const unique=new Map();for(const e of raw){const a=quant(e.a),b=quant(e.b),key=a+'>'+b,rev=b+'>'+a;if(unique.has(rev))unique.delete(rev);else if(!unique.has(key))unique.set(key,{...e,ka:a,kb:b});}
 const parts=[...unique.values()];if(!parts.length)return [];
 const byStart=new Map();for(let i=0;i<parts.length;i++){const k=parts[i].ka;if(!byStart.has(k))byStart.set(k,[]);byStart.get(k).push(i);}
 const visited=new Set(),loops=[];
 for(let first=0;first<parts.length;first++){
  if(visited.has(first))continue;const start=parts[first].ka;let at=first;const pts=[];
  for(let safety=0;safety<=parts.length;safety++){
   if(visited.has(at))throw Error('PROFILE2D_BOOLEAN_TOPOLOGY_AMBIGUOUS');
   const piece=parts[at];visited.add(at);pts.push(piece.a);
   if(piece.kb===start)break;
   const options=(byStart.get(piece.kb)||[]).filter(i=>!visited.has(i));
   if(options.length!==1)throw Error('PROFILE2D_BOOLEAN_TOPOLOGY_AMBIGUOUS');at=options[0];
  }
  const clean=removeCollinear(pts,tol);
  if(clean.length<3||Math.abs(area(clean))<=tol*tol)throw Error('PROFILE2D_BOOLEAN_DEGENERATE_REGION');
  loops.push(canonicalStart(clean));
 }
 const positives=loops.filter(p=>area(p)>0),negatives=loops.filter(p=>area(p)<0);
 const result=positives.map(p=>({outer:p,holes:[]}));
 for(const hole of negatives){const p=hole[0],hosts=result.filter(r=>inside(r.outer,p)).sort((a,b)=>Math.abs(area(a.outer))-Math.abs(area(b.outer)));if(!hosts.length)throw Error('PROFILE2D_BOOLEAN_HOLE_ORPHAN');hosts[0].holes.push(hole);}
 result.sort((a,b)=>a.outer[0][0]-b.outer[0][0]||a.outer[0][1]-b.outer[0][1]);
 for(const region of result)region.holes.sort((a,b)=>a[0][0]-b[0][0]||a[0][1]-b[0][1]);
 return result;
}
