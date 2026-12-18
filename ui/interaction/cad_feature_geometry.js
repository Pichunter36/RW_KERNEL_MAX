/** CAD-B: evaluated analytic CAD features -> view-only picking/snap candidates.
 * Only accepted RW_KERNEL topology/1 may enter. No triangle, tessellation or
 * renderer stroke index ever becomes a feature identity.
 */
import {matPoint,dot,cross,norm,vsub,vadd,vmul} from '../transform_math.js';
const PI=Math.PI,SMALL=1e-8;
const dist=(a,b)=>Math.hypot(...vsub(a,b));
const finite=v=>Array.isArray(v)&&v.length===3&&v.every(Number.isFinite);
const normal=(a,b,c)=>norm(cross(vsub(b,a),vsub(c,a)));
const absDot=(a,b)=>Math.abs(dot(a,b));
const normalize=v=>{const d=Math.hypot(...v);return d>SMALL?v.map(x=>x/d):null;};
export const validCadTopology=t=>t?.schema==='rw.kernel.topology/1'&&t.status==='RESOLVED'&&Array.isArray(t.features);
function planeDistance(p,origin,n){return Math.abs(dot(vsub(p,origin),normalize(n)||[0,0,0]));}
function polygonContains(p,vertices,n){
 // Dominant-axis projection and even/odd rule: handles nonconvex Extrude caps.
 const axis=n.map(Math.abs).indexOf(Math.max(...n.map(Math.abs))),dims=[0,1,2].filter(x=>x!==axis);
 const [x,y]=dims.map(i=>p[i]);let inside=false;
 for(let i=0,j=vertices.length-1;i<vertices.length;j=i++){
  const a=vertices[i],b=vertices[j],yi=a[dims[1]],yj=b[dims[1]];
  if((yi>y)!==(yj>y)&&x<((b[dims[0]]-a[dims[0]])*(y-yi)/(yj-yi)+a[dims[0]]))inside=!inside;
 }
 return inside;
}
export function cadFaceError(feature,p,tolerance=1e-3){
 if(feature?.kind!=='face'||!finite(p))return Infinity;
 const g=feature.geometry||{};let error=Infinity;
 if(g.type==='plane'&&finite(g.originMm)&&finite(g.normal))error=planeDistance(p,g.originMm,g.normal);
 if(g.type==='polygon'&&Array.isArray(g.verticesMm)&&g.verticesMm.length>=3){
  const basis=g.verticesMm.slice(0,3),area=Math.hypot(...cross(vsub(basis[1],basis[0]),vsub(basis[2],basis[0])));
  if(area<SMALL)return Infinity;
  const n=normal(...basis);
  error=polygonContains(p,g.verticesMm,n)?planeDistance(p,g.verticesMm[0],n):Infinity;
 }
 if(g.type==='cylinder'&&finite(g.centerMm)&&finite(g.axis)&&Number.isFinite(g.radiusMm)&&Number.isFinite(g.heightMm)){
  const axis=normalize(g.axis);if(!axis)return Infinity;
  const delta=vsub(p,g.centerMm),axial=dot(delta,axis);
  if(Math.abs(axial)>g.heightMm/2+tolerance)return Infinity;
  error=Math.abs(Math.hypot(...vsub(delta,vmul(axis,axial)))-g.radiusMm);
 }
 return error<=tolerance?error:Infinity;
}
function circleBasis(n){const axis=normalize(n);if(!axis)return null;
 const helper=Math.abs(axis[2])<.9?[0,0,1]:[0,1,0];
 const u=normalize(cross(axis,helper));if(!u)return null;
 return [u,normalize(cross(axis,u))];
}
/** Analytic curves in object-local mm. Sampling is exclusively for screen
 * distance and view overlay; sampled vertex ordinals are never feature IDs. */
export function cadEdgePolyline(feature,samples=96){const g=feature?.geometry;if(feature?.kind!=='edge'||!g)return null;
 if(g.type==='segment'&&finite(g.startMm)&&finite(g.endMm))return [g.startMm,g.endMm];
 if(g.type!=='circle'||!finite(g.centerMm)||!finite(g.normal)||!Number.isFinite(g.radiusMm)||g.radiusMm<=0)return null;
 const basis=circleBasis(g.normal);if(!basis)return null;const [u,v]=basis;
 const count=Math.max(24,Math.min(192,Math.trunc(samples)));
 return Array.from({length:count+1},(_,i)=>vadd(g.centerMm,
  vadd(vmul(u,g.radiusMm*Math.cos(i*2*PI/count)),vmul(v,g.radiusMm*Math.sin(i*2*PI/count)))));
}
export function cadFeatureOutline(feature,topology){
 if(!feature||!validCadTopology(topology))return [];
 const g=feature.geometry||{};
 if(feature.kind==='edge'){const p=cadEdgePolyline(feature);return p?[p]:[];}
 if(g.type==='polygon')return [[...g.verticesMm,g.verticesMm[0]]];
 const candidates=topology.features.filter(f=>f.kind==='edge');
 const result=[];
 for(const edge of candidates){const points=cadEdgePolyline(edge);if(!points)continue;
  if(g.type==='plane'){
   if(points.every(p=>planeDistance(p,g.originMm,g.normal)<1e-3))result.push(points);
  }else if(g.type==='cylinder'&&edge.geometry?.type==='circle'){
   const axis=normalize(g.axis);if(axis&&Math.abs(dot(vsub(edge.geometry.centerMm,g.centerMm),axis))<=g.heightMm/2+1e-3)result.push(points);
  }
 }
 return result;
}
const screenDistance=(a,b)=>Math.hypot(a[0]-b[0],a[1]-b[1]);
function nearestOnScreenPolyline(points,project,x,y){let best=null;
 for(let i=0;i<points.length-1;i++){
  const a=project(points[i]),b=project(points[i+1]);
  if(!a||!b||!Number.isFinite(a[0])||!Number.isFinite(b[0]))continue;
  const dx=b[0]-a[0],dy=b[1]-a[1],n=dx*dx+dy*dy;
  const t=n>SMALL?Math.max(0,Math.min(1,((x-a[0])*dx+(y-a[1])*dy)/n)):0;
  const proj=[a[0]+dx*t,a[1]+dy*t],d=screenDistance(proj,[x,y]);
  if(!best||d<best.distancePx)best={distancePx:d,localPoint:vadd(points[i],vmul(vsub(points[i+1],points[i]),t)),screen:proj,segment:i,segmentT:t};
 }
 return best;
}
function makeSnapCandidates(feature){const g=feature.geometry||{},points=[];
 if(g.type==='segment'){
  points.push({snapType:'ENDPOINT',point:g.startMm},{snapType:'ENDPOINT',point:g.endMm},
   {snapType:'MIDPOINT',point:vmul(vadd(g.startMm,g.endMm),.5)});
 }
 if(g.type==='circle'){
  points.push({snapType:'CENTER',point:g.centerMm});
  const ring=cadEdgePolyline(feature,96);if(ring)for(const i of [0,24,48,72])points.push({snapType:'QUADRANT',point:ring[i]});
 }
 return points;
}
/** CPU CAD screen-space edge hit. All geometry is transformed using the same
 * world matrix as the BVH mesh. Optional meshRaycast blocks occluded edges. */
export function locateCadEdge(instances,{x,y,project,rayAt,pickMeshRay,radiusPx=10,snap=false,
 excludeObjectIds=[],acceptTarget=null}={}){
 const excluded=new Set(excludeObjectIds);
 if(!Number.isFinite(x)||!Number.isFinite(y)||typeof project!=='function'||typeof rayAt!=='function')throw Error('CAD_B_PICK_ARGUMENT_INVALID');
 const options=[];let inspected=0;
 for(const item of instances){if(excluded.has(item.id)||!validCadTopology(item.topology))continue;
  for(const feature of item.topology.features){if(feature.kind!=='edge')continue;
   if(++inspected>8192)throw Error('RW08_CAD_B_PICK_COMPLEXITY_LIMIT');
   const local=cadEdgePolyline(feature);if(!local)continue;
   const world=local.map(p=>matPoint(item.world,p));
   const near=nearestOnScreenPolyline(world,project,x,y);if(near&&near.distancePx<=radiusPx)
    options.push({...near,snapType:'NEAREST',item,feature,worldPoint:near.localPoint});
   if(snap)for(const candidate of makeSnapCandidates(feature)){
    const wp=matPoint(item.world,candidate.point),screen=project(wp);
    if(!screen||!Number.isFinite(screen[0]))continue;
    const d=screenDistance(screen,[x,y]);if(d<=radiusPx)options.push({distancePx:d,screen,worldPoint:wp,snapType:candidate.snapType,item,feature});
   }
  }
 }
 // ENDPOINT/CENTER/MIDPOINT get precedence over a nearby continuous edge.
 const priority={ENDPOINT:0,CENTER:0,MIDPOINT:1,QUADRANT:1,NEAREST:2};
 options.sort((a,b)=>(snap?(Number(a.snapType==='NEAREST')-Number(b.snapType==='NEAREST')):0)||
  a.distancePx-b.distancePx||priority[a.snapType]-priority[b.snapType]||a.feature.uid.localeCompare(b.feature.uid));
 for(const c of options){const ray=rayAt(c.screen[0],c.screen[1]);if(!ray)continue;
  const along=dot(vsub(c.worldPoint,ray.origin),ray.dir);if(along<=0)continue;
  // Exact-edge BVH rays may miss because triangle barycentric tests reject
  // the shared boundary at floating-point precision. Four subpixel probes
  // inside/outside the boundary prevent a rear authored edge from slipping
  // through that numerical gap as an apparently visible silhouette.
  // A subpixel ray does NOT pass through the same surface point as the
  // centre ray. On a sloping/oblique face it can hit the SAME visible face
  // slightly sooner. The old fixed ~0.05 mm epsilon incorrectly classified
  // the top-cap CENTER of a perfectly aligned Cylinder as OCCLUDED at
  // common camera angles (reproduced with an actual triangle BVH).
  // Measure one screen pixel as a world-space ray footprint at target depth.
  // This is only a *visibility* epsilon; the snapped world point retains its
  // exact analytic CAD coordinates. A genuinely hidden feature farther behind
  // a surface than this pixel footprint remains occluded.
  const pixelAt=(sx,sy)=>{
   const r=rayAt(sx,sy);
   if(!r)return 0;
   const base=vadd(ray.origin,vmul(ray.dir,along));
   const shifted=vadd(r.origin,vmul(r.dir,along));
   return dist(base,shifted);
  };
  const pixelWorld=Math.max(pixelAt(c.screen[0]+1,c.screen[1]),pixelAt(c.screen[0],c.screen[1]+1));
  const tolerance=Math.max(0.03,along*1e-5,1.5*pixelWorld);
  let occluded=false;
  for(const [ox,oy] of [[0,0],[.4,0],[-.4,0],[0,.4],[0,-.4]]){
   const testRay=ox||oy?rayAt(c.screen[0]+ox,c.screen[1]+oy):ray;
   const front=pickMeshRay?.(testRay,{excludeObjectIds:excluded});
   const targetDistance=dot(vsub(c.worldPoint,testRay.origin),testRay.dir);
   if(front&&front.distance<targetDistance-tolerance){occluded=true;break;}
  }
  if(occluded)continue;
  // The candidate must be valid for the selected Move axis/plane before we
  // settle on it; the nearest *invalid* feature must not mask the next one.
  const projected=snap&&acceptTarget?acceptTarget(c):null;
  if(snap&&acceptTarget&&(!Array.isArray(projected)||projected.length!==3||!projected.every(Number.isFinite)))continue;
  const f=c.feature;return {kind:f.kind,objectId:c.item.id,featureUid:f.uid,instanceUid:f.instanceUid??c.item.topology.instanceUid??c.item.id,
   role:f.role,featureType:f.geometry.type,worldPoint:[...c.worldPoint],hitPoint:[...c.worldPoint],distancePx:c.distancePx,
   snapType:c.snapType,snapWorldDelta:projected,source:'RW_KERNEL_ANALYTIC',distance:along};
 }
 return null;
}
export function locateCadFace(meshHit,topology,inverseWorld){
 if(!meshHit||!validCadTopology(topology))return null;
 // meshHit is the frontmost visible BVH intersection; do not pick a plane
 // behind an occluder or extend an infinite analytic plane beyond the mesh.
 const p=matPoint(inverseWorld,meshHit.hitPoint);
 const ranked=[];
 for(const f of topology.features){if(f.kind!=='face')continue;
  const err=cadFaceError(f,p,Math.max(0.05,Math.hypot(...p)*1e-5));
  if(Number.isFinite(err))ranked.push({f,err});
 }
 ranked.sort((a,b)=>a.err-b.err||a.f.uid.localeCompare(b.f.uid));
 const best=ranked[0];if(!best)return null;
 return {kind:'face',objectId:meshHit.objectId,featureUid:best.f.uid,
  instanceUid:best.f.instanceUid??topology.instanceUid??meshHit.objectId,role:best.f.role,
  featureType:best.f.geometry.type,worldPoint:[...meshHit.hitPoint],hitPoint:[...meshHit.hitPoint],
  distance:meshHit.distance,source:'RW_KERNEL_ANALYTIC'};
}
export function cadSelectionOverlay(selection,topology,world,{deviceScale=1,hover=false}={}){
 if(!selection||!validCadTopology(topology)||!world)return [];
 const feature=topology.features.find(f=>f.uid===selection.featureUid&&f.kind===selection.kind);
 if(!feature)return [];
 const color=hover?[.52,.84,1,.94]:[1,.75,.32,1],lines=[];let index=0;
 for(const polyline of cadFeatureOutline(feature,topology))for(let i=1;i<polyline.length;i++){
  lines.push({id:`cad_${hover?'hover':'selected'}_${index++}`,start:matPoint(world,polyline[i-1]),end:matPoint(world,polyline[i]),
   rgba:color,widthPx:(hover?2:2.8)*deviceScale,depthMode:'TEST',pickable:false});
 }
 return lines;
}

/** Project a target onto a constrained Move gizmo; a snap is valid only when
 * its full world position lies close to the axis/plane. Never quietly turn an
 * axis drag into unrestricted 3D translation. */
export function cadMoveSnapDelta(anchor,target,{axis=null,planeAxes=null,toleranceMm=.5}={}){
 if(!finite(anchor)||!finite(target)||!Number.isFinite(toleranceMm)||toleranceMm<=0)return null;
 const delta=vsub(target,anchor);
 if(axis){const u=normalize(axis);if(!u)return null;const along=dot(delta,u),projected=vmul(u,along);
  return dist(delta,projected)<=toleranceMm?projected:null;
 }
 if(Array.isArray(planeAxes)&&planeAxes.length===2){const [a,b]=planeAxes.map(normalize);if(!a||!b)return null;
  const n=normalize(cross(a,b));if(!n||Math.abs(dot(a,b))>1e-4)return null;
  return Math.abs(dot(delta,n))<=toleranceMm?vsub(delta,vmul(n,dot(delta,n))):null;
 }
 return null;
}

/** CAD-B Windows acceptance path. The moving PIVOT, not the mouse (which is
 * offset by the gizmo handle), is the anchor for screen-space attraction.
 * Reject own objects and invalid constraints before candidate ranking.
 */
export function findCadMoveSnap({picker,anchorWorld,proposedWorldDelta,project,rayFromScreen,
 excludeObjectIds=[],axis=null,planeAxes=null,radiusPx=16,toleranceMm=.5}={}){
 if(!picker||typeof picker.snapCad!=='function'||!finite(anchorWorld)||!finite(proposedWorldDelta)||
  typeof project!=='function'||typeof rayFromScreen!=='function')return null;
 const screen=project(vadd(anchorWorld,proposedWorldDelta));
 if(!Array.isArray(screen)||screen.length<2||!Number.isFinite(screen[0])||!Number.isFinite(screen[1]))return null;
 return picker.snapCad({x:screen[0],y:screen[1],project,rayFromScreen,radiusPx,
  excludeObjectIds,acceptTarget:hit=>cadMoveSnapDelta(anchorWorld,hit.worldPoint,{axis,planeAxes,toleranceMm})});
}
