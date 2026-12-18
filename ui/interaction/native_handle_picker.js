/** RW08 I6-B: one semantic handle frame drives BOTH GPU overlay and picking.
 * Visual roles and stable target refs belong to MAX; renderer sees only strokes.
 * Direct 2.0 FORM/PARAM and relationship/surface handles may use this same
 * descriptor service once their canonical editing authorities are implemented.
 */
import {vadd,vsub,vmul,cross,norm} from '../transform_math.js';
import {viewportWorldToScreen} from '../viewport_projection.js';
const valid3=a=>Array.isArray(a)&&a.length===3&&a.every(Number.isFinite);
const MIN_HIT_CSS=11, TWO_PI=2*Math.PI;
function segmentDistance(x,y,p,q,start=0){const dx=q[0]-p[0],dy=q[1]-p[1],den=dx*dx+dy*dy;
 const t=den>1e-12?Math.max(start,Math.min(1,((x-p[0])*dx+(y-p[1])*dy)/den)):0;
 return Math.hypot(x-p[0]-t*dx,y-p[1]-t*dy);
}
const ALLOWED_VERBS=new Set(['FORM','MOVE','ROTATE','SCALE','PARAM']);
const ALLOWED_FAMILIES=new Set(['SPATIAL','DIMENSION','CONSTRUCTION','RELATIONSHIP','SURFACE']);
const ALLOWED_AUTHORITY=new Set(['TRANSFORM','TYPED_PARAMETER','RELATIONSHIP','DIRECT_GEOMETRY']);
function semantics(tool,handle){
 // Future Direct 2.0 and TW-VED providers must resolve canonical authority
 // explicitly; no fallback to arbitrary mesh IDs or inferred properties.
 if(handle.semantic){
  const {family,verb,authority,parameterRef=null}=handle.semantic;
  if(!ALLOWED_FAMILIES.has(family)||!ALLOWED_VERBS.has(verb)||!ALLOWED_AUTHORITY.has(authority)||
     (authority==='TYPED_PARAMETER'&&(!parameterRef||typeof parameterRef!=='string')))
   throw Error('RW08_I6B_SEMANTIC_HANDLE_INVALID');
  return {family,verb,authority,parameterRef};
 }
 if(handle.kind==='direct')return {family:'DIMENSION',verb:'FORM',authority:'TYPED_PARAMETER',parameterRef:handle.parameterUid||null};
 return {family:'SPATIAL',verb:({move:'MOVE',rotate:'ROTATE',scale:'SCALE'})[tool]||'NONE',authority:'TRANSFORM',parameterRef:null};
}
export function buildNativeHandleFrame({handles=[],tool,targetId,camera,deviceScale=1,hoveredHandleId=null}={}){
 if(!camera||!Number.isFinite(camera.k)||camera.k<=0||!Number.isFinite(deviceScale)||deviceScale<=0||deviceScale>4)throw Error('RW08_I6B_HANDLE_CAMERA_INVALID');
 if(!Array.isArray(handles)||handles.length>128)throw Error('RW08_I6B_HANDLE_LIMIT');
 const records=[],lines=[],seen=new Set();
 const project=p=>viewportWorldToScreen(camera,p);
 for(const source of handles){
  if(!source||!source.id||!valid3(source.center)||!valid3(source.end)||!valid3(source.color))throw Error('RW08_I6B_HANDLE_INVALID');
  const ownerId=source.targetRef||targetId;
  if(typeof ownerId!=='string'||!ownerId||ownerId.length>256)throw Error('RW08_I6B_HANDLE_TARGET_INVALID');
  const handleId=`${ownerId}:${tool}:${source.id}`;
  if(seen.has(handleId))throw Error('RW08_I6B_HANDLE_DUPLICATE');seen.add(handleId);
  const enabled=source.enabled!==false,visible=source.visible!==false;
  if(!visible)continue;
  const sem=semantics(tool,source);
  const record={handleId,targetRef:ownerId,ownerId,...sem,
   enabled,visible,priority:Number.isFinite(source.priority)?source.priority:(source.kind==='plane'?20:10),
   kind:source.kind,source,screen:[],radiusCss:Math.max(MIN_HIT_CSS,source.hitRadiusCss||0)};
  const rgba=source.id===hoveredHandleId||handleId===hoveredHandleId?
   source.color.map(c=>Math.min(1,c*.45+.55)).concat(1):[...source.color,1];
  const put=(a,b,widthCss=2.2,pickStart=0)=>{
   if(!valid3(a)||!valid3(b))throw Error('RW08_I6B_HANDLE_SEGMENT_INVALID');
   const pa=project(a),pb=project(b);
   if(!pa.every(Number.isFinite)||!pb.every(Number.isFinite))return;
   record.screen.push({start:pa,end:pb,pickStart});
   lines.push({id:`h${records.length}_l${record.screen.length-1}`,start:[...a],end:[...b],rgba:[...rgba],widthPx:widthCss*deviceScale});
  };
  const c=source.center,e=source.end,unit=1/camera.k;
  // The same native strokes are projected for drawing AND used for CSS picking.
  // At perspective depth, keep Direct glyphs screen-size invariant per anchor.
  const pxWorld=pixels=>{
   const depth=camera.projection==='persp'&&valid3(camera.focus)&&valid3(camera.depth)&&Number.isFinite(camera.distance)?
    Math.max(.01,(camera.distance+(c[0]-camera.focus[0])*camera.depth[0]+(c[1]-camera.focus[1])*camera.depth[1]+(c[2]-camera.focus[2])*camera.depth[2])/camera.distance):1;
   return pixels*depth/camera.k;
  };
  if(source.kind==='direct_form'){
   const r=pxWorld(5.7),pts=[vadd(c,vmul(camera.right,r)),vadd(c,vmul(camera.up,r)),
     vsub(c,vmul(camera.right,r)),vsub(c,vmul(camera.up,r))];
   for(let j=0;j<4;j++)put(pts[j],pts[(j+1)%4],2.2);
  }else if(source.kind==='direct_micro_move'){
   const d=norm(source.dir),tip=vadd(c,vmul(d,pxWorld(16)));
   const lateral=norm(cross(d,Math.abs(d[2])<.8?[0,0,1]:[0,1,0]));
   const rear=vsub(tip,vmul(d,pxWorld(6)));
   put(c,tip,1.8);put(tip,vadd(rear,vmul(lateral,pxWorld(3.5))),1.8);
   put(tip,vsub(rear,vmul(lateral,pxWorld(3.5))),1.8);
  }else if(source.kind==='direct_micro_rotate'){
   const d=norm(source.dir),u=norm(cross(d,Math.abs(d[2])<.8?[0,0,1]:[0,1,0])),v=cross(d,u);
   const radius=pxWorld(9),at=t=>vadd(c,vadd(vmul(u,Math.cos(t)*radius),vmul(v,Math.sin(t)*radius)));
   for(let j=0;j<24;j++)put(at(j*TWO_PI/24),at((j+1)*TWO_PI/24),1.8);
  }else if(source.kind==='plane'||source.kind==='direct'){
   const r=(source.kind==='direct'?6:5)*unit;
   const pts=source.kind==='direct'?
    [vadd(c,vmul(camera.right,r)),vadd(c,vmul(camera.up,r)),vsub(c,vmul(camera.right,r)),vsub(c,vmul(camera.up,r))]:
    [vadd(e,vmul(camera.right,r)),vadd(e,vmul(camera.up,r)),vsub(e,vmul(camera.right,r)),vsub(e,vmul(camera.up,r))];
   for(let j=0;j<4;j++)put(pts[j],pts[(j+1)%4],source.kind==='direct'?2.2:1.8);
  }else if(tool==='rotate'){
   const n=norm(source.dir),u=norm(cross(n,Math.abs(n[2])<.8?[0,0,1]:[0,1,0])),v=cross(n,u),r=71*unit;
   const ring=t=>vadd(c,vadd(vmul(u,Math.cos(t)*r),vmul(v,Math.sin(t)*r)));
   for(let j=0;j<72;j++)put(ring(j*TWO_PI/72),ring((j+1)*TWO_PI/72),1.8);
  }else{
   // Axis shafts are not pickable near the pivot: avoid stealing plane grips.
   put(c,e,2.2,.20);
   const r=7*unit;
   if(tool==='move'){
    const tip=vsub(e,vmul(source.dir,r*1.4)),side=norm(cross(source.dir,camera.depth));
    put(e,vadd(tip,vmul(side,r*.5)));put(e,vsub(tip,vmul(side,r*.5)));
   }else if(tool==='scale'){
    const half=r*.48;
    const pts=[vadd(e,vmul(camera.right,half)),vadd(e,vmul(camera.up,half)),vsub(e,vmul(camera.right,half)),vsub(e,vmul(camera.up,half))];
    for(let j=0;j<4;j++)put(pts[j],pts[(j+1)%4]);
   }
  }
  records.push(record);
 }
 function pick(x,y){if(!Number.isFinite(x)||!Number.isFinite(y))return null;
  let best=null,dist=Infinity;
  for(const h of records){if(!h.enabled||!h.visible)continue;
   for(const segment of h.screen){const d=segmentDistance(x,y,segment.start,segment.end,segment.pickStart);
    if(d>h.radiusCss)continue;
    if(!best||h.priority>best.priority||(h.priority===best.priority&&(d<dist-1e-8||Math.abs(d-dist)<=1e-8&&h.handleId<best.handleId))){best=h;dist=d;}
   }
  }
  return best?{kind:'handle',handleId:best.handleId,targetRef:best.targetRef,
   objectId:best.ownerId,verb:best.verb,family:best.family,authority:best.authority,
   parameterRef:best.parameterRef,source:best.source,distanceCss:dist}:null;
 }
 return {records,lines,pick};
}

/** 12 edges of a canonical object's local AABB, transformed by the scene
 * snapshot; this is VIEW feedback, never authored or persisted geometry.
 */
export function buildNativeHoverOutline(corners,{deviceScale=1,color=[.68,.79,.85,.8]}={}){
 if(!Array.isArray(corners)||corners.length!==8||corners.some(p=>!valid3(p)))return [];
 if(!Number.isFinite(deviceScale)||deviceScale<=0||deviceScale>4)throw Error('RW08_I6B_HOVER_DPR_INVALID');
 const lines=[];for(let a=0;a<8;a++)for(let bit=0;bit<3;bit++){
  const b=a^(1<<bit);if(a>=b)continue;
  lines.push({id:`hover_e${a}_${b}`,start:[...corners[a]],end:[...corners[b]],
   rgba:[...color],widthPx:1.55*deviceScale,depthMode:'TEST',pickable:false});
 }
 return lines;
}
