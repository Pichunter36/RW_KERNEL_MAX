import {authoredParameterValue,isParameterDriven} from './owned_parameter.js';
import {createMouseInteraction} from './mouse_interaction.js';
import {worldMatrices,matPoint,matVector,matInverse,matIdentity,qfromEuler,qaxis,qmul,qeuler,qrotate,vadd,vsub,vmul,dot,cross,norm} from './transform_math.js';
// Pure renderer/view manipulation. Document mutations are emitted as commands, never direct kernel calls.
import {meshProjectedBounds,sceneProjectedBounds} from './viewport_geometry_bounds.js';
import {directHandleParameters} from './direct_handle_resolution.js';
import {PBR_VERTEX_SHADER,PBR_FRAGMENT_SHADER} from './viewport_pbr.js';
import {createWebGLStudioIBL} from './studio_ibl.js';
import {createViewportQualityPass} from './viewport_quality.js';
import {createBeautyPathTracer} from './beauty_path_tracer.js';
import {eyeDirectionFromViewDepth} from './viewport_shading_directions.js';
import {cameraStudioLightDirections,lightModeCode} from './lighting_mode.js';
import {createViewportWebGPU} from './viewport_webgpu.js';
import {computeViewportProjection,viewportScreenRay,viewportWorldToScreen,DEFAULT_PERSPECTIVE_FOV_DEG,perspectiveTanHalfFov} from './viewport_projection.js';
import {drawDepthOccludedSelection} from './native_overlay_depth.js';
import {drawDepthTestedFeatureBounds} from './renderer/solid_bound_depth.js';
import {clearLegacyCanvasForNative} from './renderer/native_canvas_takeover.js';
import {createNativeScenePicker} from './interaction/native_scene_picker.js';
import {findCadMoveSnap} from './interaction/cad_feature_geometry.js';
import {buildNativeHandleFrame,buildNativeHoverOutline} from './interaction/native_handle_picker.js';
import {createNativePointerRouter} from './interaction/native_pointer_router.js';
import {buildDirectPrimitiveControlFrameC1} from './interaction/direct_control_frames_c1.js';
import {startDirectGestureC2,updateDirectGestureC2} from './interaction/direct_gestures_c2.js';
import {hexToLinear,DEFAULT_LIGHTING,normalizeLighting} from './preview_materials.js';
const rc14CompositionOverlay=typeof location!=='undefined'&&(location.pathname.endsWith('/rc14_composition_editor.html')||location.pathname.endsWith('/rc15_composition_editor.html'));
export function createViewport(canvas,host,{onPick=()=>{},onTransformPreview=()=>{},onTransformCommit=()=>{},onTransformCancel=()=>{},onDirectPreview=()=>{},onDirectStart=()=>{},onDirectCancel=()=>{},onDirectCommit=()=>{},onNativeDirectFormStart=()=>false,onNativeDirectFormPreview=()=>false,onNativeDirectFormCommit=()=>{},onNativeDirectFormCancel=()=>{},onSelection=()=>{},onSelectionBox=()=>{},onCadSelection=()=>{},onContext=()=>{},onDuplicateDrag=async()=>null,onDoubleClick=()=>{}}={}){
 const gl=canvas.getContext('webgl2',{antialias:true,depth:true,alpha:true});
 if(!gl){
  // Renderer unavailable: keep the complete viewport adapter contract alive.
  // Scene, Create, Construction, commands and view switching must remain usable.
  let yaw=.62,pitch=.55,projection='ortho',perspectiveFovDeg=DEFAULT_PERSPECTIVE_FOV_DEG,onCameraChange=()=>{};const cameraListeners=new Set();
  const emitCameraChange=()=>{onCameraChange();for(const fn of cameraListeners)fn();};
  const orientations={persp:[.62,.55],left:[Math.PI/2,0],right:[-Math.PI/2,0],front:[0,0],back:[Math.PI,0],top:[0,Math.PI/2],bottom:[0,-Math.PI/2]};
  const notice=document.createElement('div');notice.className='viewport-renderer-unavailable';
  notice.textContent='WEBGL2 UNAVAILABLE · geometry viewport disabled';host.appendChild(notice);
  const noop=()=>{};
  return {render:noop,frameScene:noop,framePreviewObject:noop,setPreviewOnly:noop,setMeshes:noop,applyMeshDelta:noop,getMeshGeometry:()=>null,
    setObjectPositions:noop,setSelection:noop,setSelections:noop,setMode:noop,setTool:noop,setExternalRendererActive:noop,cancelInteraction:()=>false,
    setSnap:noop,setCadSelectionMode:noop,setCadSnapEnabled:noop,getCadSelection:()=>null,setSpace:noop,setPivot:noop,setPreviewAppearance:noop,getBackend:()=> 'UNAVAILABLE',
    onCameraChange(fn){onCameraChange=fn;},
    subscribeCameraChange(fn){cameraListeners.add(fn);return ()=>cameraListeners.delete(fn);},
    getView(){return {yaw,pitch,zoom:1,pan:[0,0],projection,perspectiveFovDeg,width:host.clientWidth||1,height:host.clientHeight||1};},
    getPerspectiveFov:()=>perspectiveFovDeg,setPerspectiveFov(deg){perspectiveTanHalfFov(deg);perspectiveFovDeg=deg;emitCameraChange();},
    getProjection(){return projection;},setProjection(next){if(next!=='ortho'&&next!=='persp')throw Error('RW_VIEWPORT_PROJECTION_INVALID');projection=next;emitCameraChange();},
    setView(name){if(!orientations[name])return;[yaw,pitch]=orientations[name];emitCameraChange();}};
 }
 function program(vs,fs){function compile(type,source){const s=gl.createShader(type);gl.shaderSource(s,source);gl.compileShader(s);if(!gl.getShaderParameter(s,gl.COMPILE_STATUS))throw Error(gl.getShaderInfoLog(s));return s;}const p=gl.createProgram();gl.attachShader(p,compile(gl.VERTEX_SHADER,vs));gl.attachShader(p,compile(gl.FRAGMENT_SHADER,fs));gl.linkProgram(p);if(!gl.getProgramParameter(p,gl.LINK_STATUS))throw Error(gl.getProgramInfoLog(p));return p;}
 const shader=program(`#version 300 es
 in vec3 p;in vec3 n;uniform mat4 vp;uniform mat4 model;out vec3 N;void main(){gl_Position=vp*model*vec4(p,1.);N=mat3(transpose(inverse(model)))*n;}`,`#version 300 es
 precision highp float;in vec3 N;out vec4 c;uniform vec4 base;uniform int lit;uniform vec3 keyLight,fillLight;void main(){float nk=max(dot(normalize(N),normalize(keyLight)),0.);float nf=max(dot(normalize(N),normalize(fillLight)),0.);float k=lit==0?1.:.34+1.02*nk+.46*nf;c=vec4(base.rgb*k,base.a);}`);
 const loc={p:gl.getAttribLocation(shader,'p'),n:gl.getAttribLocation(shader,'n'),vp:gl.getUniformLocation(shader,'vp'),model:gl.getUniformLocation(shader,'model'),base:gl.getUniformLocation(shader,'base'),lit:gl.getUniformLocation(shader,'lit'),key:gl.getUniformLocation(shader,'keyLight'),fill:gl.getUniformLocation(shader,'fillLight')};
 // Separate PBR program: legacy flat program remains authoritative for grid, wire, pick overlays and gizmos.
 let pbr=null,pbrLoc=null;
 try{
  pbr=program(PBR_VERTEX_SHADER,PBR_FRAGMENT_SHADER);
  pbrLoc=Object.fromEntries(['p','n','vp','model','baseLinear','metallic','roughness','clearcoat','alpha','exposure','ambientStrength','environmentStrength','cameraDirection','keyDirection','fillDirection','rimDirection','keyTint','fillTint','rimTint','keyStrength','fillStrength','rimStrength','technicalMode','iblSpecular','iblDiffuse','iblEnabled','iblYAxisUp','lightingMode'].map(name=>[name,name==='p'||name==='n'?gl.getAttribLocation(pbr,name):gl.getUniformLocation(pbr,name)]));
 }catch(error){console.warn('RW_VIEWPORT_PBR_UNAVAILABLE: legacy shading active',error);}
 let ibl=null;try{ibl=createWebGLStudioIBL(gl)}catch(error){console.warn('RW_STUDIO_IBL_WEBGL_FALLBACK',error)}
 let quality=null;try{quality=createViewportQualityPass(gl)}catch(error){console.warn('RW_VIEWPORT_QUALITY_DISABLED',error)}
 let appearance={lighting:normalizeLighting(DEFAULT_LIGHTING),assignments:new Map(),materials:new Map()};
 let beautyFrame=false,beautyRequest=null,beautyTracer=null,beautyUnavailable=false,traceSceneRevision=0;
 let nativeActive=false;
 let externalRendererActive=false; // RW08 I5: GPU-only Wry; JS input math only
 const beautyStatus=document.createElement('div');beautyStatus.className='rw-beauty-tracing-status';
 beautyStatus.setAttribute('role','status');beautyStatus.hidden=true;host.appendChild(beautyStatus);
 const cadSnapHint=document.createElement('div');cadSnapHint.className='rw-cad-snap-hint';
 cadSnapHint.setAttribute('role','status');cadSnapHint.hidden=true;host.appendChild(cadSnapHint);
 let gpuStage=null; // Asynchronous primary renderer; WebGL2 remains available for all modes/failure paths.
 let gpuInfo='WEBGL2';
 function setPreviewAppearance(value={}){
  appearance={lighting:normalizeLighting(value.lighting||appearance.lighting),assignments:value.assignments instanceof Map?new Map(value.assignments):appearance.assignments,
   materials:value.materials instanceof Map?new Map(value.materials):appearance.materials};
  traceSceneRevision++;render();
 }
 const pbrBind=(vertexBuffer,normalBuffer)=>{
  gl.bindBuffer(gl.ARRAY_BUFFER,vertexBuffer);gl.enableVertexAttribArray(pbrLoc.p);gl.vertexAttribPointer(pbrLoc.p,3,gl.FLOAT,false,0,0);
  gl.bindBuffer(gl.ARRAY_BUFFER,normalBuffer);gl.enableVertexAttribArray(pbrLoc.n);gl.vertexAttribPointer(pbrLoc.n,3,gl.FLOAT,false,0,0);
 };
 function drawPBR(m,model,obj,lights){
  if(!pbr)return false;
  const l=appearance.lighting;
  const material=appearance.materials.get(appearance.assignments.get(m.id));
  const oldColor=(obj?.displayColor||[.58,.60,.63]);
  const base=material?hexToLinear(material.color):oldColor.map(v=>{const n=Math.max(0,Math.min(1,v));return n<=.04045?n/12.92:((n+.055)/1.055)**2.4});
  const clay=l.clay,alpha=mode==='ghost'?.22:1;
  gl.useProgram(pbr);pbrBind(m.vb,m.nb);
  gl.uniform1i(pbrLoc.iblYAxisUp,0);gl.uniform1i(pbrLoc.lightingMode,lightModeCode(l.mode));
  if(ibl)ibl.bind(pbrLoc);else gl.uniform1i(pbrLoc.iblEnabled,0);
  gl.uniformMatrix4fv(pbrLoc.vp,false,new Float32Array(lights.vp));gl.uniformMatrix4fv(pbrLoc.model,false,new Float32Array(model));
  gl.uniform3fv(pbrLoc.baseLinear,new Float32Array(clay?[.38,.40,.42]:base));
  gl.uniform1f(pbrLoc.metallic,clay?0:(material?.metallic??.2));gl.uniform1f(pbrLoc.roughness,clay?.8:(material?.roughness??.55));
  gl.uniform1f(pbrLoc.clearcoat,clay?0:(material?.clearcoat??0));gl.uniform1f(pbrLoc.alpha,alpha);
  gl.uniform1f(pbrLoc.exposure,l.exposure);gl.uniform1f(pbrLoc.ambientStrength,l.ambient);gl.uniform1f(pbrLoc.environmentStrength,l.environment);
  gl.uniform3fv(pbrLoc.cameraDirection,new Float32Array(eyeDirectionFromViewDepth(lights.viewDepth)));
  gl.uniform3fv(pbrLoc.keyDirection,new Float32Array(lights.key));gl.uniform3fv(pbrLoc.fillDirection,new Float32Array(lights.fill));gl.uniform3fv(pbrLoc.rimDirection,new Float32Array(lights.rim));
  gl.uniform3f(pbrLoc.keyTint,1,.95,.87);gl.uniform3f(pbrLoc.fillTint,.78,.86,1);gl.uniform3f(pbrLoc.rimTint,1,1,1);
  gl.uniform1f(pbrLoc.keyStrength,l.key);gl.uniform1f(pbrLoc.fillStrength,l.fill);gl.uniform1f(pbrLoc.rimStrength,l.rim);
  gl.uniform1i(pbrLoc.technicalMode,l.preset==='Technical'?1:0);
  gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER,m.tri);gl.drawElements(gl.TRIANGLES,m.triCount,gl.UNSIGNED_INT,0);
  gl.useProgram(shader);
  return true;
 }
 const createBuffer=(array,target=gl.ARRAY_BUFFER)=>{const b=gl.createBuffer();gl.bindBuffer(target,b);gl.bufferData(target,array,gl.STATIC_DRAW);return b;};
 let meshes=[],objects=[],transforms=new Map(),selected=null,selectedIds=[],tool='select',mode='solid',space='world',pivotMode='object',snap={enabled:false,move:1,rotate:15,scale:.1};
 const nativeScenePicker=createNativeScenePicker();
 let cadMode='OBJECT',selectedCad=null,hoverCad=null,cadSnapTarget=null;
 const cadRay=(x,y)=>ray(x,y);
 const cadHit=(x,y)=>nativeScenePicker.pickCad({x,y,mode:cadMode,rayFromScreen:cadRay,project:point});
 const clearCadSelection=()=>{if(selectedCad){selectedCad=null;onCadSelection(null);}hoverCad=null;cadSnapTarget=null;};
 const reconcileCadSelection=()=>{if(selectedCad&&!nativeScenePicker.hasCadFeature(selectedCad))clearCadSelection();
  if(hoverCad&&!nativeScenePicker.hasCadFeature(hoverCad))hoverCad=null;};
 let nativeDirectPlacement=null,nativeDirectStatus='IDLE',documentRevision=0;
 let previewOnly=false,previewObjectId=null;
 let cameraChanged=()=>{};const cameraListeners=new Set();const emitCameraChange=()=>{cameraChanged();for(const fn of cameraListeners)fn();};
 // CAD hover is a presentational overlay, NOT a new camera/Beauty frame.
 const overlayListeners=new Set();const emitOverlayChange=()=>{for(const fn of overlayListeners)fn();};let yaw=.62,pitch=.55,zoom=1,pan=[0,0],projection='ortho',perspectiveFovDeg=DEFAULT_PERSPECTIVE_FOV_DEG,navigation=null,drag=null,viewInfo=null,hover=null,hoverObject=null,marquee=null;
 let mouseInteraction=null; // Programmatic semantic invalidation also clears browser pointer ownership.
 let pointerEpoch=0; // Pending async Shift+duplicate must never resurrect an aborted gesture.
 const selectionRect=document.createElement('div');selectionRect.className='rw-selection-rect';host.appendChild(selectionRect);
 const axes=[{id:'x',dir:[1,0,0],color:[.87,.36,.30]},{id:'y',dir:[0,1,0],color:[.36,.75,.45]},{id:'z',dir:[0,0,1],color:[.37,.62,.92]}];
 const grid=[];for(let i=-20;i<=20;i++){grid.push(-200,i*10,0,200,i*10,0,i*10,-200,0,i*10,200,0);}
 const gridBuffer=createBuffer(new Float32Array(grid)),zeroNormal=createBuffer(new Float32Array(grid.length)),axisBuffer=createBuffer(new Float32Array([0,0,0,4,0,0,0,0,0,0,4,0,0,0,0,0,0,4]));
 const axisNormals=createBuffer(new Float32Array(18));
 const gizmoPos=createBuffer(new Float32Array(2048),gl.ARRAY_BUFFER),gizmoNorm=createBuffer(new Float32Array(2048));
 const identity=matIdentity();
 // Renderer-neutral input. No GPU mesh buffer, WebGL readPixels or triangle ID authority.
 const nativeInput=createNativePointerRouter({
  getHandleHit:({x,y})=>nativeHandleFrame().pick(x,y),
  getSceneHit:({x,y})=>{const hit=tool==='select'&&cadMode!=='OBJECT'?cadHit(x,y):null;
   return hit?{...hit,featureKind:hit.kind,kind:'cad_feature'}:nativeScenePicker.pickRay(ray(x,y));},
  onHover:hit=>{
   const nextHandle=hit?.kind==='handle'?hit.source:null;
   const nextObject=hit?.kind==='object'?hit.objectId:null;
   const nextCad=hit?.kind==='cad_feature'?{...hit,kind:hit.featureKind}:null;
   if(hover?.id===nextHandle?.id&&hoverObject===nextObject&&hoverCad?.featureUid===nextCad?.featureUid)return;
   hover=nextHandle;hoverObject=nextObject;hoverCad=nextCad;
   host.style.cursor=hit?'pointer':'default';
   render();if(externalRendererActive)emitOverlayChange();
  }
 });
 function nativeHandleFrame({deviceScale=1}={}){
  // One immutable camera/selection snapshot drives draw AND hit-test.
  const q=viewInfo||(view(),viewInfo);
  return buildNativeHandleFrame({handles:gizmoGeometry(),tool,targetId:selected||'',
   camera:q,deviceScale,hoveredHandleId:hover?.id||null});
 }

 function meshRelease(){for(const m of meshes)for(const key of ['vb','nb','tri','wire','bound','raw','rawNormals'])gl.deleteBuffer(m[key]);}
 function meshNormals(vertices,indices){const face=[],facesAt=new Map();const key=i=>[vertices[3*i],vertices[3*i+1],vertices[3*i+2]].map(x=>Math.round(x*1e5)).join(':');for(let i=0;i<indices.length;i+=3){const ids=[...indices.slice(i,i+3)];const a=ids.map(j=>vertices.slice(j*3,j*3+3));const n=norm(cross(vsub(a[1],a[0]),vsub(a[2],a[0])));face.push({ids,n});for(const id of ids){const k=key(id);if(!facesAt.has(k))facesAt.set(k,[]);facesAt.get(k).push(n);}}
 const verticesOut=[],normalsOut=[],triOut=[];for(const f of face){for(const id of f.ids){const p=vertices.slice(id*3,id*3+3),ns=facesAt.get(key(id)).filter(n=>dot(n,f.n)>=Math.cos(24*Math.PI/180));const n=norm(ns.reduce((a,b)=>vadd(a,b),[0,0,0]));verticesOut.push(...p);normalsOut.push(...n);triOut.push(triOut.length);}}return {vertices:new Float32Array(verticesOut),normals:new Float32Array(normalsOut),indices:new Uint32Array(triOut)};}
 function edges(vertices,indices){const wire=[],boundaryMap=new Map(),idxKey=i=>vertices.slice(i*3,i*3+3).map(x=>Math.round(x*1e5)).join(':');for(let i=0;i<indices.length;i+=3){const a=[...indices.slice(i,i+3)],p=a.map(j=>vertices.slice(j*3,j*3+3)),n=norm(cross(vsub(p[1],p[0]),vsub(p[2],p[0])));for(let j=0;j<3;j++){let u=a[j],v=a[(j+1)%3];wire.push(u,v);const k=[idxKey(u),idxKey(v)].sort().join('|');if(!boundaryMap.has(k))boundaryMap.set(k,{u,v,normals:[]});boundaryMap.get(k).normals.push(n);}}const bound=[];for(const e of boundaryMap.values())if(e.normals.length!==2||dot(e.normals[0],e.normals[1])<Math.cos(24*Math.PI/180))bound.push(e.u,e.v);return {wire:new Uint32Array(wire),bound:new Uint32Array(bound)};}
 function setMeshes(batch){traceSceneRevision++;nativeScenePicker.replaceMeshes(batch);nativeScenePicker.setObjects(objects);reconcileCadSelection();meshRelease();meshes=[];for(const entry of batch){const vertices=Array.from(entry.positions),indices=new Uint32Array(entry.indices);if(!vertices.length||!indices.length)continue;const shaded=meshNormals(vertices,indices),lines=edges(vertices,indices);meshes.push({id:entry.objectId,vertices,indices,triCount:shaded.indices.length,vb:createBuffer(shaded.vertices),nb:createBuffer(shaded.normals),tri:createBuffer(shaded.indices,gl.ELEMENT_ARRAY_BUFFER),wire:createBuffer(lines.wire,gl.ELEMENT_ARRAY_BUFFER),bound:createBuffer(lines.bound,gl.ELEMENT_ARRAY_BUFFER),wireCount:lines.wire.length,boundCount:lines.bound.length,raw:createBuffer(new Float32Array(vertices)),rawNormals:createBuffer(new Float32Array(vertices.length)),shaded});}render();}
 function applyMeshDelta(batch){
  traceSceneRevision++;
  nativeScenePicker.applyMeshDelta(batch);nativeScenePicker.setObjects(objects);reconcileCadSelection();
  const removed=new Set(batch.removed||[]), updated=new Set((batch.meshes||[]).map(m=>m.objectId));
  const keep=[];
  for(const m of meshes){if(removed.has(m.id)||updated.has(m.id)){for(const key of ['vb','nb','tri','wire','bound','raw','rawNormals'])gl.deleteBuffer(m[key]);}else keep.push(m);}
  meshes=keep;
  for(const entry of batch.meshes||[]){const vertices=Array.from(entry.positions),indices=new Uint32Array(entry.indices);if(!vertices.length||!indices.length)continue;
   const shaded=meshNormals(vertices,indices),lines=edges(vertices,indices);
   
   meshes.push({id:entry.objectId,vertices,indices,triCount:shaded.indices.length,vb:createBuffer(shaded.vertices),nb:createBuffer(shaded.normals),tri:createBuffer(shaded.indices,gl.ELEMENT_ARRAY_BUFFER),wire:createBuffer(lines.wire,gl.ELEMENT_ARRAY_BUFFER),bound:createBuffer(lines.bound,gl.ELEMENT_ARRAY_BUFFER),wireCount:lines.wire.length,boundCount:lines.bound.length,raw:createBuffer(new Float32Array(vertices)),rawNormals:createBuffer(new Float32Array(vertices.length)),shaded});
  }
  render();
 }
 function setObjectPositions(sceneObjects){traceSceneRevision++;objects=sceneObjects.map(o=>({...o,position:[...(o.position||[0,0,0])],rotation:[...(o.rotation||[0,0,0])],scale:[...(o.scale||[1,1,1])],pivot:[...(o.pivot||[0,0,0])]}));transforms=worldMatrices(objects);nativeScenePicker.setObjects(objects);reconcileCadSelection();render();}
 function view(){const calculated=computeViewportProjection({yaw,pitch,zoom,pan,
  width:host.clientWidth||1,height:host.clientHeight||1,projection,perspectiveFovDeg});
  viewInfo=calculated.info;return calculated.matrix;}
 function point(v){const q=viewInfo||(view(),viewInfo);return viewportWorldToScreen(q,v);}
 function ray(x,y){const q=viewInfo||(view(),viewInfo);return viewportScreenRay(q,x,y);}
 function triangleHit(origin,dir,a,b,c){const e1=vsub(b,a),e2=vsub(c,a),h=cross(dir,e2),d=dot(e1,h);if(Math.abs(d)<1e-8)return Infinity;const f=1/d,s=vsub(origin,a),u=f*dot(s,h);if(u<0||u>1)return Infinity;const q=cross(s,e1),v=f*dot(dir,q);if(v<0||u+v>1)return Infinity;const t=f*dot(e2,q);return t>0?t:Infinity;}
 function pick(x,y){const r=ray(x,y);let best=null,d=Infinity;for(const m of meshes){const tr=transforms.get(m.id)||identity;for(let i=0;i<m.indices.length;i+=3){const t=triangleHit(r.origin,r.dir,...Array.from(m.indices.slice(i,i+3),j=>matPoint(tr,m.vertices.slice(j*3,j*3+3))));if(t<d){d=t;best=m.id;}}}return best;}
 function bind(vb,nb){gl.bindBuffer(gl.ARRAY_BUFFER,vb);gl.enableVertexAttribArray(loc.p);gl.vertexAttribPointer(loc.p,3,gl.FLOAT,false,0,0);gl.bindBuffer(gl.ARRAY_BUFFER,nb);gl.enableVertexAttribArray(loc.n);gl.vertexAttribPointer(loc.n,3,gl.FLOAT,false,0,0);}
 function draw(vb,nb,ibo,count,primitive,model,c,light=false){if(!count)return;bind(vb,nb);gl.uniformMatrix4fv(loc.model,false,new Float32Array(model));gl.uniform4f(loc.base,...c,(mode==='ghost'&&light)?0.22:1);gl.uniform1i(loc.lit,light?1:0);gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER,ibo);gl.drawElements(primitive,count,gl.UNSIGNED_INT,0);}
 function lines(verts,c,model=identity){if(!verts.length)return;gl.bindBuffer(gl.ARRAY_BUFFER,gizmoPos);gl.bufferData(gl.ARRAY_BUFFER,new Float32Array(verts),gl.DYNAMIC_DRAW);bind(gizmoPos,gizmoNorm);gl.uniformMatrix4fv(loc.model,false,new Float32Array(model));gl.uniform4f(loc.base,...c,1);gl.uniform1i(loc.lit,0);gl.drawArrays(gl.LINES,0,verts.length/3);}
 function axesFor(o){const world=transforms.get(o.id)||identity;return axes.map(a=>({...a,dir:space==='local'?norm(matVector(world,a.dir)):a.dir}));}
 function pivotFor(o){const world=transforms.get(o.id)||identity;return matPoint(world,pivotMode==='origin'?[0,0,0]:(o.pivot||[0,0,0]));}
 function gizmoGeometry(){const o=objects.find(o=>o.id===selected);if(!o||tool==='select')return [];
 if(externalRendererActive&&tool==='direct'){
  // C2 uses the same immutable C1 handle frame for rendering, hit-testing and gestures.
  if(selectedIds.length!==1||o.visible===false||o.locked===true){nativeDirectStatus='MULTI_OR_UNAVAILABLE';return [];}
  try{
   const camera=viewInfo||(view(),viewInfo);
   const previous=drag?.directC2?.placement||(nativeDirectPlacement?.objectId===o.id?nativeDirectPlacement.placement:null);
   const frame=buildDirectPrimitiveControlFrameC1({object:o,objects,camera,previousPlacement:previous});
   nativeDirectPlacement={objectId:o.id,placement:frame.placement};nativeDirectStatus='C2_GESTURES';
   return frame.handles;
  }catch(error){nativeDirectStatus=String(error?.message||'DIRECT_C1_UNAVAILABLE');return [];}
 }
 const center=pivotFor(o),q=viewInfo||(view(),viewInfo),px=Math.max(0.01,q.k);
 const length=68/px, radius=71/px;
 if(tool==='direct'){
   const graphControls=directHandleParameters(o);
   if(graphControls.length){const mat=transforms.get(o.id)||identity;return graphControls.filter(p=>!isParameterDriven(o.construction,p)).map(p=>{
     const meta=p.directHandle,axis=Number(meta.axis),sign=Number(meta.sign)||1,extentFactor=Number(meta.extentFactor)||1;
     const value=Number(authoredParameterValue(o,p));const local=[0,0,0];local[axis]=sign*value*.5*extentFactor;
     const world=matPoint(mat,local),dir=norm(matVector(mat,axes[axis].dir));
     return {id:'graph_'+p.uid,kind:'direct',index:axis,sign,color:axes[axis].color,center:world,end:world,dir,
       parameterUid:p.uid,startValue:value,extentFactor,min:p.min??0.1,max:p.max??1e8,label:p.label,dimensionAxes:meta.dimensionAxes||[]};
   })}
   return [];
 }
 const aa=axesFor(o).map(axis=>({...axis,kind:'axis',center,end:vadd(center,vmul(axis.dir,tool==='rotate'?radius:length))}));
 if(tool==='move'||tool==='scale')for(const [a,b] of [[0,1],[0,2],[1,2]]){
   const d1=aa[a].dir,d2=aa[b].dir,dist=length*.29;
   aa.push({id:'plane_'+axes[a].id+axes[b].id,kind:'plane',a,b,center,end:vadd(center,vadd(vmul(d1,dist),vmul(d2,dist))),color:[.58,.61,.64],dir:norm(vadd(d1,d2))});
 }
 return aa;
}
 function drawGizmo(){const o=objects.find(o=>o.id===selected);if(previewOnly||!o||tool==='select')return;
  const geos=gizmoGeometry();gl.disable(gl.DEPTH_TEST);
  for(const a of geos){const active=(drag?.axis?.id===a.id),hot=(hover?.id===a.id)||active;
   const color=hot?[.99,.83,.68]:a.color;
   if(drag&&!active)continue;
   if(tool==='direct'){
     const q=viewInfo||(view(),viewInfo),r=6/q.k,up=q.up,right=q.right;
     const c=a.center, A=vadd(c,vmul(right,r)),B=vsub(c,vmul(right,r)),C=vadd(c,vmul(up,r)),D=vsub(c,vmul(up,r));
     lines([...A,...C,...C,...B,...B,...D,...D,...A],color);continue;
   }
   if(a.kind==='plane'){
     const q=viewInfo||(view(),viewInfo),r=5/q.k,c=a.end;
     const a1=vadd(c,vmul(q.right,r)),a2=vadd(c,vmul(q.up,r)),a3=vsub(c,vmul(q.right,r)),a4=vsub(c,vmul(q.up,r));
     lines([...a1,...a2,...a2,...a3,...a3,...a4,...a4,...a1],color);continue;
   }
   if(tool==='rotate'){
     const c=a.center,n=norm(a.dir),x=norm(cross(n,Math.abs(n[2])<.8?[0,0,1]:[0,1,0])),y=cross(n,x),segments=[];
     const rad=71/(viewInfo?.k||1);
     for(let i=0;i<72;i++){const t=i*2*Math.PI/72,u=(i+1)*2*Math.PI/72;const p=tt=>vadd(c,vadd(vmul(x,Math.cos(tt)*rad),vmul(y,Math.sin(tt)*rad)));segments.push(...p(t),...p(u));}
     lines(segments,color);
   }else{
     const c=a.center,e=a.end,q=viewInfo||(view(),viewInfo),rad=7/q.k;
     lines([...c,...e],color);
     const tip=vsub(e,vmul(a.dir,rad*1.4)),ortho=norm(cross(a.dir,q.depth));
     if(tool==='move')lines([...e,...vadd(tip,vmul(ortho,rad*.5)),...e,...vsub(tip,vmul(ortho,rad*.5))],color);
     if(tool==='scale'){const r=rad*.48;lines([...vadd(e,vmul(q.right,r)),...vadd(e,vmul(q.up,r)),...vadd(e,vmul(q.up,r)),...vsub(e,vmul(q.right,r)),...vsub(e,vmul(q.right,r)),...vsub(e,vmul(q.up,r)),...vsub(e,vmul(q.up,r)),...vadd(e,vmul(q.right,r))],color);}
   }
  }
  gl.enable(gl.DEPTH_TEST);
 }
 function render(){
  // Keep visible proof of armed/captured CAD SNAP even when the native GPU
  // has no feature under the pointer. The hint is UI, not another renderer.
  const cadSnapArmed=externalRendererActive&&snap.cadEnabled;
  cadSnapHint.hidden=!cadSnapArmed;
  if(cadSnapArmed){
   const label=tool!=='move'?'SELECT MOVE (W)':
    !drag?'READY · MOVE PIVOT':cadSnapTarget?`${cadSnapTarget.snapType} · CAPTURED`:'SEARCHING · MOVE PIVOT';
   cadSnapHint.textContent='CAD SNAP · '+label;
   cadSnapHint.dataset.captured=String(Boolean(cadSnapTarget));
  }
  // One authoritative GPU image; no WebGL depth, wire or gizmo draw in RW08.
  // Camera/pointer calculations stay temporarily in the InteractionAdapter.
  if(externalRendererActive){view();return;}
  const continuation=beautyFrame;beautyFrame=false;
  if(!continuation){beautyTracer?.reset();if(beautyRequest!=null){cancelAnimationFrame(beautyRequest);beautyRequest=null;}}
  const dpr=Math.min(2,devicePixelRatio||1),w=Math.max(1,Math.round(host.clientWidth*dpr)),h=Math.max(1,Math.round(host.clientHeight*dpr));
  if(canvas.width!==w||canvas.height!==h){canvas.width=w;canvas.height=h;}
  gl.viewport(0,0,w,h);
  const vp=view();
  if(rc14CompositionOverlay||nativeActive){
   // DirectComposition DXR owns beauty pixels. WebGL owns interaction only:
   // first fill the depth buffer WITHOUT changing a single color/alpha pixel,
   // then draw visible selection edges against it. Back edges stay occluded.
   gl.clearColor(0,0,0,0);gl.clear(gl.COLOR_BUFFER_BIT|gl.DEPTH_BUFFER_BIT);
   gl.useProgram(shader);gl.uniformMatrix4fv(loc.vp,false,new Float32Array(vp));
   const visibleObjectIds=new Set(objects.filter(o=>o.visible!==false&&o.kind!=='group').map(o=>o.id));
   drawDepthOccludedSelection(gl,{
    meshes,
    isVisible:m=>(!previewOnly||!previewObjectId||m.id===previewObjectId)&&visibleObjectIds.has(m.id),
    modelFor:m=>transforms.get(m.id)||identity,
    isSelected:id=>selectedIds.includes(id),hoverObject,
    drawTriangles:(m,model)=>draw(m.vb,m.nb,m.tri,m.triCount,gl.TRIANGLES,model,[0,0,0]),
    drawEdges:(m,model,chosen)=>draw(m.raw,m.rawNormals,m.bound,m.boundCount,gl.LINES,model,
       chosen?[.98,.78,.68]:[.50,.66,.76]),
    drawGizmo,
   });
   return;
  }
  const bg=hexToLinear(appearance.lighting.background).map(v=>v<=.0031308?12.92*v:1.055*v**(1/2.4)-.055);
  if(gpuStage?.active)try{gpuStage.render({meshes,objects,transforms,view:{...viewInfo,vp},lighting:appearance.lighting,materials:appearance.materials,assignments:appearance.assignments,mode,previewOnly,previewObjectId,identity});}
  catch(error){console.warn('WEBGPU_DRAW_FALLBACK_TO_WEBGL2',error);gpuStage.dispose();gpuStage=null;gpuInfo='WEBGL2';}
  gl.clearColor(...(gpuStage?.active?[0,0,0]:bg),gpuStage?.active?0:1);gl.clear(gl.COLOR_BUFFER_BIT|gl.DEPTH_BUFFER_BIT);
  gl.enable(gl.DEPTH_TEST);gl.depthFunc(gl.LEQUAL);gl.useProgram(shader);
  gl.uniformMatrix4fv(loc.vp,false,new Float32Array(vp));
  // Studio lamps follow the current camera basis. HDRI remains world-locked.
  const {key,fill,rim}=cameraStudioLightDirections(viewInfo);
  gl.uniform3fv(loc.key,new Float32Array(key));gl.uniform3fv(loc.fill,new Float32Array(fill));
  if(!gpuStage?.active){
   gl.bindBuffer(gl.ARRAY_BUFFER,gridBuffer);bind(gridBuffer,zeroNormal);
   gl.uniformMatrix4fv(loc.model,false,new Float32Array(identity));gl.uniform4f(loc.base,.20,.21,.23,1);gl.uniform1i(loc.lit,0);gl.drawArrays(gl.LINES,0,grid.length/3);
   bind(axisBuffer,axisNormals);for(let i=0;i<3;i++){gl.uniform4f(loc.base,...axes[i].color,1);gl.drawArrays(gl.LINES,i*2,2);}
  }
  if(mode==='ghost')gl.disable(gl.DEPTH_TEST);
  for(const m of meshes){
   if(previewOnly&&previewObjectId&&m.id!==previewObjectId)continue;
   const model=transforms.get(m.id)||identity;
   const obj=objects.find(o=>o.id===m.id),c=obj?.displayColor||[.58,.60,.63];
   if(mode==='solid'||mode==='solid_bound'||mode==='ghost'){
    if(mode==='ghost'){gl.enable(gl.BLEND);gl.blendFunc(gl.SRC_ALPHA,gl.ONE_MINUS_SRC_ALPHA);gl.depthMask(false);}
    if(!gpuStage?.active||mode==='ghost'){if(!drawPBR(m,model,obj,{vp,viewDepth:viewInfo.depth,key,fill,rim}))draw(m.vb,m.nb,m.tri,m.triCount,gl.TRIANGLES,model,c,true);}
    if(mode==='ghost'){gl.depthMask(true);gl.disable(gl.BLEND);}
   }
  }
  // Quality passes are image-only: no picking or Document mutation. Shaded pass
  // runs first; diagnostic wire/bounds/gizmo are deliberately drawn afterwards.
  const activeMeshes=previewOnly&&previewObjectId?meshes.filter(m=>m.id===previewObjectId):meshes;
  const qualityEligible=!nativeActive&&!drag&&!navigation&&['solid','solid_bound'].includes(mode);
  const wantsPathTrace=qualityEligible&&appearance.lighting.pathTracing;
  if(!wantsPathTrace)beautyStatus.hidden=true;
  if(wantsPathTrace&&!beautyTracer&&!beautyUnavailable){
   try{beautyTracer=createBeautyPathTracer(gl)}catch(error){beautyUnavailable=true;console.warn('RW_BEAUTY_PATH_TRACING_UNAVAILABLE',error);
    beautyStatus.hidden=false;beautyStatus.textContent='BEAUTY UNAVAILABLE · '+String(error.message||error).slice(0,100);}
  }
  if(wantsPathTrace&&beautyTracer){
   try{
    const status=beautyTracer.render({meshes:activeMeshes,transforms,identity,objects,
     assignments:appearance.assignments,materials:appearance.materials,
     lighting:appearance.lighting,previewOnly,previewObjectId,
     sceneRevision:traceSceneRevision,vp,viewInfo,width:w,height:h,lights:{key,fill,rim}});
    beautyStatus.hidden=false;
    if(status.samples%8===0||status.samples===1||!status.needsNext)
     beautyStatus.textContent='BEAUTY PATH TRACING · '+status.samples+'/96 samples';
    if(status.needsNext&&beautyRequest==null){beautyRequest=requestAnimationFrame(()=>{beautyRequest=null;beautyFrame=true;render();});}
   }catch(error){console.warn('RW_BEAUTY_PATH_TRACING_FALLBACK',error);
    beautyUnavailable=true;beautyTracer.dispose();beautyTracer=null;
    beautyStatus.hidden=false;beautyStatus.textContent='BEAUTY UNAVAILABLE · '+String(error.message||error).slice(0,100);
    gl.bindFramebuffer(gl.FRAMEBUFFER,null);gl.viewport(0,0,w,h);gl.activeTexture(gl.TEXTURE0);
    gl.depthMask(true);gl.enable(gl.DEPTH_TEST);gl.disable(gl.BLEND);
   }
  }
  // AO remains independent from Cast Shadows. The true path-traced Beauty pass
  // does not stack a second screen-space darkening filter on top of its rays.
  if(qualityEligible&&quality&&appearance.lighting.softShadows!==false&&(!wantsPathTrace||beautyUnavailable))try{
   quality.render({meshes:activeMeshes,transforms,identity,vp,width:w,height:h,
    lightDirection:key,lighting:appearance.lighting});
  }catch(error){console.warn('RW_VIEWPORT_QUALITY_FALLBACK',error);quality.dispose();quality=null;
   gl.bindFramebuffer(gl.FRAMEBUFFER,null);gl.viewport(0,0,w,h);gl.activeTexture(gl.TEXTURE0);
   gl.depthMask(true);gl.enable(gl.DEPTH_TEST);gl.disable(gl.BLEND);
  }
  gl.useProgram(shader);gl.uniformMatrix4fv(loc.vp,false,new Float32Array(vp));
  if(mode==='solid_bound'){
   // Rebuild depth after ALL image-only quality passes. The standard solid
   // depth buffer can be stale/empty after WebGPU or WebGL postprocessing.
   const visibleIds=new Set(objects.filter(o=>o.visible!==false&&o.kind!=='group').map(o=>o.id));
   drawDepthTestedFeatureBounds(gl,{
    meshes,isVisible:m=>(!previewOnly||!previewObjectId||m.id===previewObjectId)&&visibleIds.has(m.id),
    modelFor:m=>transforms.get(m.id)||identity,
    drawTriangles:(m,model)=>draw(m.vb,m.nb,m.tri,m.triCount,gl.TRIANGLES,model,[0,0,0]),
    drawEdges:(m,model)=>{const sel=selectedIds.includes(m.id),hot=hoverObject===m.id;
      draw(m.raw,m.rawNormals,m.bound,m.boundCount,gl.LINES,model,
        sel?[.98,.78,.68]:hot?[.48,.46,.43]:[.55,.59,.63]);},
   });
  }
  for(const m of meshes){
   if(previewOnly&&previewObjectId&&m.id!==previewObjectId)continue;
   const model=transforms.get(m.id)||identity,sel=selectedIds.includes(m.id),hot=hoverObject===m.id;
   if(mode==='wire')draw(m.raw,m.rawNormals,m.wire,m.wireCount,gl.LINES,model,sel?[.97,.79,.67]:[.70,.72,.74]);
   if(mode==='bound'||mode==='ghost'||(mode==='solid'&&(sel||hot)))
    draw(m.raw,m.rawNormals,m.bound,m.boundCount,gl.LINES,model,sel?[.98,.78,.68]:hot?[.48,.46,.43]:[.55,.59,.63]);
  }
  gl.enable(gl.DEPTH_TEST);drawGizmo();
 }

 /** I6 transitional native interaction adapter: exactly the SAME geometry as
  * hitGizmo/drawGizmo, but output as portable GPU overlay line descriptors.
  * No GL draw calls; no separate scene / authoring state.
  */
 function getNativeGizmoLines({deviceScale=1}={}){
  if(!externalRendererActive)return [];
  const handles=tool==='select'?[]:nativeHandleFrame({deviceScale}).lines;
  const outline=hoverObject&&!selectedIds.includes(hoverObject)?buildNativeHoverOutline(nativeScenePicker.getWorldBoundsCorners(hoverObject),{deviceScale}):[];
  const cadSelected=nativeScenePicker.cadOverlay(selectedCad,{deviceScale});
  const cadHover=hoverCad?.featureUid===selectedCad?.featureUid?[]:nativeScenePicker.cadOverlay(hoverCad,{deviceScale,hover:true});
  const snapMark=[];
  if(cadSnapTarget){const c=cadSnapTarget.worldPoint,q=viewInfo||(view(),viewInfo),r=6/Math.max(1e-6,q.k||1);
   for(const basis of [q.right,q.up])snapMark.push({id:'cad_snap_'+snapMark.length,
    start:vsub(c,vmul(basis,r)),end:vadd(c,vmul(basis,r)),rgba:[.26,.94,.66,1],widthPx:2*deviceScale,depthMode:'TEST',pickable:false});
  }
  return [...handles,...outline,...cadSelected,...cadHover,...snapMark];
 }
 function hitGizmo(x,y){let best=null,dist=13;
  for(const a of gizmoGeometry()){
   if(a.kind==='plane'||a.kind==='direct'){
     const p=point(a.end),d=Math.hypot(x-p[0],y-p[1]);
     if(d<dist){dist=d;best=a;}continue;
   }
   const segs=tool==='rotate'?Array.from({length:72},(_,i)=>{
    const n=norm(a.dir),u=norm(cross(n,Math.abs(n[2])<.8?[0,0,1]:[0,1,0])),v=cross(n,u);
    const rad=71/(viewInfo?.k||1),calc=t=>point(vadd(a.center,vadd(vmul(u,Math.cos(t)*rad),vmul(v,Math.sin(t)*rad))));
    return [calc(i*2*Math.PI/72),calc((i+1)*2*Math.PI/72)];
   }):[[point(a.center),point(a.end)]];
   for(const [p,q] of segs){const dx=q[0]-p[0],dy=q[1]-p[1],t=Math.max(.20,Math.min(1,((x-p[0])*dx+(y-p[1])*dy)/(dx*dx+dy*dy||1))),d=Math.hypot(x-p[0]-t*dx,y-p[1]-t*dy);
    if(d<dist){dist=d;best=a;}
   }
  }
  return best;
 }
 const snapVal=(x,step)=>snap.enabled?Math.round(x/step)*step:x;
 const boxSelectMode=e=>e.ctrlKey?(e.shiftKey?'remove':'toggle'):'replace';
 function showMarquee(){if(!marquee){selectionRect.style.display='none';return;}const x=Math.min(marquee.x,marquee.endX),y=Math.min(marquee.y,marquee.endY);selectionRect.style.display='block';selectionRect.style.left=x+'px';selectionRect.style.top=y+'px';selectionRect.style.width=Math.abs(marquee.endX-marquee.x)+'px';selectionRect.style.height=Math.abs(marquee.endY-marquee.y)+'px';}
 function boxIds(rect){if(externalRendererActive)return nativeScenePicker.queryRect(rect,point);const ids=[];for(const m of meshes){const bounds=meshProjectedBounds(m.vertices,transforms.get(m.id)||identity,point);if(bounds&&bounds.minX<=rect.maxX&&bounds.maxX>=rect.minX&&bounds.minY<=rect.maxY&&bounds.maxY>=rect.minY)ids.push(m.id);}return ids;}
 function hasSelectedParent(o){let parent=o.parent;const seen=new Set();while(parent&&!seen.has(parent)){seen.add(parent);if(selectedIds.includes(parent))return true;parent=objects.find(x=>x.id===parent)?.parent;}return false;}
 function beginDrag(e,x,y,a){const o=objects.find(o=>o.id===selected);if(!o)return;const start=JSON.parse(JSON.stringify(o)),parentMatrix=o.parent?transforms.get(o.parent):identity;const projected=point(a.kind==='direct'?vadd(a.center,vmul(a.dir,28)):a.end),center=point(a.center);const dx=projected[0]-center[0],dy=projected[1]-center[1],n=Math.hypot(dx,dy)||1;const worldHandleLength=a.kind==='axis'?Math.hypot(...vsub(a.end,a.center)):28;drag={id:e.pointerId,obj:o.id,start,axis:a,anchorWorld:matPoint(transforms.get(o.id)||identity,o.pivot||[0,0,0]),from:[x,y],screenDir:[dx/n,dy/n],pxPerUnit:n/worldHandleLength,parentMatrix,center:a.center,groupStarts:new Map(objects.filter(v=>selectedIds.includes(v.id)&&!hasSelectedParent(v)).map(v=>[v.id,structuredClone(v)]))};if(a.kind==='direct'&&a.parameterUid&&onDirectStart({id:o.id,parameterUid:a.parameterUid,startValue:a.startValue})===false){drag=null;return false;}return true;}
 function beginNativeDirectC2(e,p,handle){
  const o=objects.find(obj=>obj.id===selected);
  if(!o||selectedIds.length!==1||!handle.gestureEnabled)return false;
  let gesture;
  try{gesture=startDirectGestureC2({object:o,objects,handle,
    camera:viewInfo||(view(),viewInfo),pointer:p,baseRevision:documentRevision,
    placement:nativeDirectPlacement?.placement||null});
  }catch(error){nativeDirectStatus=String(error?.message||error);render();return false;}
  if(handle.kind==='direct_form'&&onNativeDirectFormStart({objectId:o.id,baseRevision:documentRevision,
    parameterUid:handle.parameterUid})!==true)return false;
  drag={id:e.pointerId,obj:o.id,start:structuredClone(o),axis:handle,directC2:gesture,
    lastC2:null,groupStarts:new Map([[o.id,structuredClone(o)]])};
  return true;
 }
 function moveNativeDirectC2(p){
  if(!drag?.directC2)return;
  let result;
  try{result=updateDirectGestureC2(drag.directC2,p,{...snap,mode:snap.mode||(snap.enabled?'STEP':'OFF'),spacingMM:snap.spacingMM??snap.move});}
  catch(error){nativeDirectStatus=String(error?.message||error);cancelOngoingInteraction('direct-solver-invalid');return;}
  if(!result){cancelOngoingInteraction('direct-plane-invalid');return;}
  if(Math.abs(result.delta-(drag.lastC2?.delta??0))<1e-7)return;
  const o=objects.find(x=>x.id===drag.obj);if(!o){cancelOngoingInteraction('direct-target-missing');return;}
  if(result.kind==='FORM'){
   if(!result.plan){
    if(onNativeDirectFormPreview({objectId:o.id,baseRevision:documentRevision,plan:null})!==true){cancelOngoingInteraction('direct-preview-rejected');return;}
    const src=drag.directC2.startObject;Object.assign(o,{position:[...src.position],construction:structuredClone(src.construction)});
   }else{
    if(onNativeDirectFormPreview({objectId:o.id,baseRevision:documentRevision,plan:result.plan})!==true){cancelOngoingInteraction('direct-preview-rejected');return;}
    // setObjectPositions() uses shallow view records. Detach the Construction
    // before writing a transient value: the mirrored state.scene stays immutable.
    o.construction=structuredClone(drag.directC2.startObject.construction);
    o.position=[...result.plan.newPosition];
    const node=o.construction?.nodes?.find(n=>n.id===result.plan.source.sourceNodeId);
    if(node)node.parameters[result.plan.field]=result.plan.newValue;
    const parameter=o.construction?.interfaceParameters?.find(n=>n.uid===drag.directC2.handle.parameterUid);
    if(parameter)parameter.defaultValue=result.plan.newValue;
   }
  }else{
   Object.assign(o,{position:[...result.transform.position],rotation:[...result.transform.rotation],scale:[...result.transform.scale]});
   onTransformPreview({items:[result.transform]});
  }
  drag.lastC2=result;transforms=worldMatrices(objects);nativeScenePicker.setObjects(objects);
  render();if(externalRendererActive)emitCameraChange();
 }
 function down(e,p){const {x,y}=p;if(previewOnly){if(e.button===0||e.button===2){navigation={x:e.clientX,y:e.clientY,button:e.button,id:e.pointerId};return;}return false;}if(e.button===2){navigation={x:e.clientX,y:e.clientY,button:e.button,id:e.pointerId,origin:[e.clientX,e.clientY]};return;}if(e.button!==0)return false;if(e.altKey){navigation={x:e.clientX,y:e.clientY,button:0,id:e.pointerId};return;}
 // Native Direct never falls into the legacy scalar edit path. Gesture
 // capture owns the selected semantic handle for the entire pointer lifetime.
 const nativeHit=externalRendererActive?nativeInput.down({x,y},{pointerId:e.pointerId,button:e.button,altKey:e.altKey}):null;
 if(externalRendererActive&&tool==='select'&&cadMode!=='OBJECT'&&nativeHit?.kind==='cad_feature'){
  selectedCad={...nativeHit,kind:nativeHit.featureKind};cadSnapTarget=null;onCadSelection(selectedCad);
  onSelection({ids:[nativeHit.objectId],mode:boxSelectMode(e)});render();return true;
 }
 if(externalRendererActive&&tool==='direct'&&nativeHit?.kind==='handle'){
  if(!beginNativeDirectC2(e,{x,y},nativeHit.source)){nativeInput.cancel(e.pointerId);return false;}
  return true;
 }
 const a=externalRendererActive?(nativeHit?.kind==='handle'?nativeHit.source:null):hitGizmo(x,y);if(a){if(e.shiftKey&&tool!=='direct'){const epoch=pointerEpoch;onDuplicateDrag([...selectedIds]).then(snapshot=>{
  // The async document action can finish after pointer loss or context replacement.
  // The document dispatcher owns duplication; stale completion cannot start a drag.
  if(epoch!==pointerEpoch||mouseInteraction?.active?.id!==e.pointerId)return;
  if(snapshot?.objects){setObjectPositions(snapshot.objects);selectedIds=snapshot.selectedIds||[];selected=selectedIds.at(-1)||null;beginDrag(e,x,y,{...a});render();}
 }).catch(console.error);}else if(beginDrag(e,x,y,a)===false)return false;return;}
 const id=externalRendererActive?(nativeHit?.kind==='object'?nativeHit.objectId:null):pick(x,y);if(id&&selectedCad?.objectId!==id)clearCadSelection();if(id){onSelection({ids:[id],mode:boxSelectMode(e)});return;}
 marquee={x,y,endX:x,endY:y,mode:boxSelectMode(e),initial:[...selectedIds]};
 }
 function move(e,p,ptr,moved){const {x,y}=p;if(marquee){marquee.endX=x;marquee.endY=y;if(moved)showMarquee();return;}
 if(!drag&&!navigation){if(externalRendererActive)nativeInput.move({x,y});else{const hovered=pick(x,y);if(hovered!==hoverObject){hoverObject=hovered;render();}const next=hitGizmo(x,y);if(next?.id!==hover?.id){hover=next;host.style.cursor=hover?'pointer':'default';render();}}}
 if(drag?.directC2){moveNativeDirectC2({x,y});return;}
 if(drag){const delta=dot([x-drag.from[0],y-drag.from[1]],drag.screenDir);let o=objects.find(o=>o.id===drag.obj);if(!o)return;const orig=drag.start;let pos=[...orig.position],rot=[...orig.rotation],sc=[...orig.scale];const axis=drag.axis.dir,i='xyz'.indexOf(drag.axis.id);
 if(tool==='direct'&&drag.axis.parameterUid){
  const h=drag.axis,change=snapVal(delta/(drag.pxPerUnit||1),snap.move)*2*h.sign/h.extentFactor;
  const nextValue=Math.max(h.min,Math.min(h.max,h.startValue+change));
  // Reject impossible Profile2D candidate BEFORE mutating the gizmo view model.
  // A successful callback supplies the actual new mesh; never apply GPU scaling in DIRECT.
  const mode=onDirectPreview({id:o.id,parameterUid:h.parameterUid,label:h.label,value:nextValue});
  if(mode===false)return;
  drag.lastDirectValue=nextValue; // commit exactly the last accepted preview, not a stale re-rendered object snapshot
  // Native mesh preview is authoritative. Never apply a GPU scale to the mesh.
  
  render();return;
 }
 if(tool==='direct'){return;}
 let worldDelta=[0,0,0],angle=0,scaleFactors=[1,1,1];
 if(tool==='move'){if(drag.axis.kind==='plane'){const handles=axesFor(o),a=handles[drag.axis.a].dir,b=handles[drag.axis.b].dir;const p0=point(drag.center),pa=point(vadd(drag.center,a)),pb=point(vadd(drag.center,b));const ax=pa[0]-p0[0],ay=pa[1]-p0[1],bx=pb[0]-p0[0],by=pb[1]-p0[1];const mdx=x-drag.from[0],mdy=y-drag.from[1],det=ax*by-ay*bx;if(Math.abs(det)>1e-4){const da=snapVal((mdx*by-mdy*bx)/det,snap.move),db=snapVal((ax*mdy-ay*mdx)/det,snap.move);worldDelta=vadd(vmul(a,da),vmul(b,db));}}else worldDelta=vmul(axis,snapVal(delta/(drag.pxPerUnit||1),snap.move));}
 if(tool==='move'){
  cadSnapTarget=null;
  if(externalRendererActive&&snap.cadEnabled&&drag.anchorWorld){
   const basis=axesFor(o),a=drag.axis;
   const constraint=a.kind==='plane'?{planeAxes:[basis[a.a].dir,basis[a.b].dir]}:{axis:basis.find(v=>v.id===a.id)?.dir||a.dir};
   const target=findCadMoveSnap({picker:nativeScenePicker,anchorWorld:drag.anchorWorld,
    proposedWorldDelta:worldDelta,project:point,rayFromScreen:cadRay,
    excludeObjectIds:selectedIds,...constraint,radiusPx:16,
    toleranceMm:Math.max(.05,12/Math.max(1e-6,viewInfo?.k||1))});
   if(target){worldDelta=target.snapWorldDelta;cadSnapTarget=target;}
  }
 }
 if(tool==='rotate'){const p=point(drag.center),a0=Math.atan2(drag.from[1]-p[1],drag.from[0]-p[0]),a1=Math.atan2(y-p[1],x-p[0]);angle=(a1-a0)*180/Math.PI;const step=e.ctrlKey?15:(snap.enabled?snap.rotate:0);if(step)angle=Math.round(angle/step)*step;}
 if(tool==='scale'){if(drag.axis.kind==='plane'){const ai=drag.axis.a,bi=drag.axis.b;const directions=axesFor(o),a=directions[ai].dir,b=directions[bi].dir,c=point(drag.center),pa=point(vadd(drag.center,a)),pb=point(vadd(drag.center,b));const ax=pa[0]-c[0],ay=pa[1]-c[1],bx=pb[0]-c[0],by=pb[1]-c[1],det=ax*by-ay*bx;if(Math.abs(det)>1e-4){const ux=((x-drag.from[0])*by-(y-drag.from[1])*bx)/det,uy=(ax*(y-drag.from[1])-ay*(x-drag.from[0]))/det;scaleFactors[ai]=Math.max(.0001,1+ux/110);scaleFactors[bi]=Math.max(.0001,1+uy/110);}}else if(i>=0)scaleFactors[i]=Math.max(.0001,1+delta/110);}
 const center=drag.center,updates=[];
 for(const [id,src] of drag.groupStarts){const target=objects.find(v=>v.id===id);if(!target)continue;let p=[...src.position],r=[...src.rotation],s=[...src.scale];const parent=src.parent?transforms.get(src.parent)||identity:identity;
 if(tool==='move')p=vadd(src.position,matVector(matInverse(parent),worldDelta));
 if(tool==='rotate'){const localAxis=norm(matVector(matInverse(parent),axis));r=qeuler(qmul(qaxis(localAxis,angle*Math.PI/180),qfromEuler(src.rotation)));if(id!==drag.obj||selectedIds.length>1){const world=transforms.get(id)||identity;const worldP=matPoint(world,src.pivot||[0,0,0]);const rotated=vadd(center,qrotate(qaxis(axis,angle*Math.PI/180),vsub(worldP,center)));p=vadd(p,matVector(matInverse(parent),vsub(rotated,worldP)));}}
 if(tool==='scale'){s=src.scale.map((v,j)=>Math.max(.0001,v*scaleFactors[j]));if(selectedIds.length>1){const world=transforms.get(id)||identity,worldP=matPoint(world,src.pivot||[0,0,0]);const diff=vsub(worldP,center),shift=[diff[0]*(scaleFactors[0]-1),diff[1]*(scaleFactors[1]-1),diff[2]*(scaleFactors[2]-1)];p=vadd(p,matVector(matInverse(parent),shift));}}
 Object.assign(target,{position:p,rotation:r,scale:s});updates.push({id,position:p,rotation:r,scale:s});}
 transforms=worldMatrices(objects);render();onTransformPreview({items:updates});return;}
 if(!navigation)return;const dx=e.clientX-navigation.x,dy=e.clientY-navigation.y;navigation.x=e.clientX;navigation.y=e.clientY;if(navigation.button===2&&!e.altKey){pan[0]+=dx/(host.clientWidth*.5);pan[1]-=dy/(host.clientHeight*.5);}else{yaw+=dx*.008;pitch=Math.max(-1.4,Math.min(1.4,pitch+dy*.008));}render();emitCameraChange();
 }
 function up(e,p,ptr,moved){if(marquee){const m=marquee;marquee=null;showMarquee();if(moved){const ids=boxIds({minX:Math.min(m.x,m.endX),maxX:Math.max(m.x,m.endX),minY:Math.min(m.y,m.endY),maxY:Math.max(m.y,m.endY)});onSelectionBox({ids,mode:m.mode});}else if(m.mode==='replace')onSelection({ids:[],mode:'replace'});return;}if(!previewOnly&&navigation?.button===2&&!moved){const id=externalRendererActive?nativeScenePicker.pickRay(ray(p.x,p.y))?.objectId:pick(p.x,p.y);onContext({x:p.x,y:p.y,id});}finish();}
 mouseInteraction=createMouseInteraction(host,{down,move,up,leave(){if(externalRendererActive&&!drag&&!navigation)nativeInput.clear();},cancel(){pointerEpoch++;nativeInput.cancel();marquee=null;showMarquee();finish(true)},context:e=>e.preventDefault(),doubleClick:(e,p)=>{if(!previewOnly)onDoubleClick({id:externalRendererActive?nativeScenePicker.pickRay(ray(p.x,p.y))?.objectId:pick(p.x,p.y)})}});
 function finish(cancel=false){if(externalRendererActive){if(cancel)nativeInput.cancel();else if(drag)nativeInput.up(drag.id);}const hadNavigation=!!navigation;navigation=null;if(!drag){if(hadNavigation)render();return;}const d=drag;drag=null;cadSnapTarget=null;const o=objects.find(o=>o.id===d.obj);if(cancel){if(o){for(const [id,start] of d.groupStarts){const item=objects.find(v=>v.id===id);if(item)Object.assign(item,{position:start.position,rotation:start.rotation,scale:start.scale,construction:structuredClone(start.construction)});}Object.assign(o,{position:d.start.position,rotation:d.start.rotation,scale:d.start.scale,dimensions:d.start.dimensions,graphParameterValues:d.start.graphParameterValues});transforms=worldMatrices(objects);nativeScenePicker.setObjects(objects);render();}if(d.directC2){if(d.directC2.kind==='direct_form')onNativeDirectFormCancel({objectId:d.obj});else onTransformCancel({id:d.obj,start:d.start});return;}if(d.axis?.parameterUid)onDirectCancel({id:d.obj,parameterUid:d.axis.parameterUid});else onTransformCancel({id:d.obj,start:d.start});return;}
 if(d.directC2){
  if(d.directC2.kind==='direct_form'){
   const plan=d.lastC2?.plan;
   if(!plan||!Number.isFinite(d.lastC2.delta)||Math.abs(d.lastC2.delta)<1e-7)onNativeDirectFormCancel({objectId:d.obj});
   else onNativeDirectFormCommit({objectId:d.obj,baseRevision:d.directC2.baseRevision,plan});
  }else if(d.lastC2&&Math.abs(d.lastC2.delta)>1e-7)onTransformCommit({items:[d.lastC2.transform]});
  else onTransformCancel({id:d.obj,start:d.start});
  return;
 }
 if(o){if(tool==='direct'){
    if(d.axis.parameterUid){const committed=d.lastDirectValue??d.axis.startValue;
     if(committed===d.axis.startValue)onDirectCancel({id:o.id,parameterUid:d.axis.parameterUid});
     else onDirectCommit({id:o.id,parameterUid:d.axis.parameterUid,value:committed});}
    else onDirectCancel({id:o.id});} else onTransformCommit({items:[...d.groupStarts.keys()].map(id=>{const item=objects.find(v=>v.id===id);return {id,position:item.position,rotation:item.rotation,scale:item.scale};})});}}
 document.addEventListener('keydown',e=>{if(e.key==='Escape'&&(drag||marquee||navigation)){e.preventDefault();cancelOngoingInteraction('escape');}});host.addEventListener('wheel',e=>{e.preventDefault();if(drag?.directC2)cancelOngoingInteraction('camera-wheel');zoom=Math.max(1e-12,Math.min(8,zoom*Math.exp(-e.deltaY*.001)));render();emitCameraChange();},{passive:false});let lastHostSize=[host.clientWidth,host.clientHeight];new ResizeObserver(()=>{const currentSize=[host.clientWidth,host.clientHeight];const changed=currentSize.some((n,i)=>n!==lastHostSize[i]);lastHostSize=currentSize;if(changed&&drag?.directC2)cancelOngoingInteraction('camera-resize');render();}).observe(host);
 // Invalidate the WHOLE active gesture, not just NativePointerRouter capture.
 // Always rollback preview before installing a new semantic input context.
 function cancelOngoingInteraction(reason){
  if(mouseInteraction?.active)return mouseInteraction.cancelActive(reason);
  if(drag||marquee||navigation){pointerEpoch++;marquee=null;showMarquee();finish(true);return true;}
  return false;
 }
 function setNativeInputContext(token,reason){
  if(!externalRendererActive||nativeInput.context===token)return false;
  nativeDirectPlacement=null; // semantic context changed; do not reuse a stale camera sector
  cancelOngoingInteraction(reason);
  nativeInput.setContext(token);return true;
 }
 function setInteractionContext(token){
  if(Number.isSafeInteger(token)&&token>=0)documentRevision=token;
  setNativeInputContext('document:'+String(token),'document-revision');
 }
 function setExternalRendererActive(value){
  const next=Boolean(value);
  if(next!==externalRendererActive)cancelOngoingInteraction('renderer-switch');
  if(next&&beautyRequest!==null){cancelAnimationFrame(beautyRequest);beautyRequest=null;}
  externalRendererActive=next;
  nativeInput.clear();nativeDirectPlacement=null;hover=null;hoverObject=null;host.style.cursor='default';
  // I5-HF3: a paused WebGL2 canvas still retains its previous OPAQUE pixels.
  // The pre-native frame included grid + XYZ axes and could completely hide
  // the Wry DComp native raster underneath. Clear exactly once on takeover,
  // leaving a transparent canvas for the existing input coordinate surface.
  // Do NOT hide/remove/reparent the canvas: pointer routing still owns the host.
  if(next){
    clearLegacyCanvasForNative(gl);
  }
  beautyStatus.hidden=true;render();
 }
 function setNativeActive(value){
  nativeActive=Boolean(value);
  if(nativeActive&&beautyRequest!==null){cancelAnimationFrame(beautyRequest);beautyRequest=null;}
  beautyStatus.hidden=true;render();
 }
 function setPreviewOnly(value,id=null){
  cancelOngoingInteraction('preview-mode');navigation=null;marquee=null;showMarquee();
  previewOnly=!!value;previewObjectId=previewOnly?id:null;
  hover=null;hoverObject=null;nativeInput.clear();host.style.cursor=previewOnly?'grab':'default';render();
 }
 function framePreviewObject(id){
  const mesh=meshes.find(m=>m.id===id);if(!mesh)return;
  const world=transforms.get(id)||identity,points=[];
  for(let i=0;i<mesh.vertices.length;i+=3)points.push(matPoint(world,mesh.vertices.slice(i,i+3)));
  if(!points.length)return;
  const min=[Infinity,Infinity,Infinity],max=[-Infinity,-Infinity,-Infinity];
  for(const p of points)for(let i=0;i<3;i++){min[i]=Math.min(min[i],p[i]);max[i]=Math.max(max[i],p[i]);}
  const center=min.map((v,i)=>(v+max[i])/2);
  const right=[Math.cos(yaw),-Math.sin(yaw),0],up=[Math.sin(yaw)*Math.sin(pitch),Math.cos(yaw)*Math.sin(pitch),Math.cos(pitch)];
  let r=10,u=10;for(const p of points){r=Math.max(r,Math.abs(dot(vsub(p,center),right))+6);u=Math.max(u,Math.abs(dot(vsub(p,center),up))+6);}
  const w=Math.max(1,host.clientWidth),h=Math.max(1,host.clientHeight),small=Math.min(w,h);
  if(drag?.directC2)cancelOngoingInteraction('camera-frame-object');
  zoom=Math.max(.012,Math.min(8,Math.min(w*.43/(small*.018*r),h*.43/(small*.018*u))));
  const k=small*.018*zoom;pan=[-2*dot(center,right)*k/w,-2*dot(center,up)*k/h];render();emitCameraChange();
 }
 // Direct integration into the editor, not a parallel proof-of-concept app.
 // WebGPU initializes asynchronously; if unavailable/error the complete WebGL2 PBR path stays active.
 if(!globalThis.navigator?.gpu){const tag=host.querySelector('.viewport-tag span');if(tag)tag.textContent=' · WEBGL2 PBR / EXACT PICKING';}
 if(globalThis.navigator?.gpu)Promise.resolve().then(()=>createViewportWebGPU(host,canvas,{onBackendChange(name,reason){
  gpuInfo=name;if(name==='WEBGL2'){gpuStage=null;console.warn(reason||'WEBGPU_FALLBACK');render();}
  const tag=host.querySelector('.viewport-tag span');if(tag)tag.textContent=' · '+name+' PBR / EXACT PICKING';
 }})).then(stage=>{if(!stage.active)return;gpuStage=stage;render();}).catch(error=>{console.warn('WEBGPU_INIT_FALLBACK_TO_WEBGL2',error);gpuInfo='WEBGL2';const tag=host.querySelector('.viewport-tag span');if(tag)tag.textContent=' · WEBGL2 PBR / EXACT PICKING';});
 return {setPreviewOnly,setNativeActive,setExternalRendererActive,setInteractionContext,
  cancelInteraction(){return cancelOngoingInteraction('explicit-cancel');},
  framePreviewObject,frameScene(){
  const right=[Math.cos(yaw),-Math.sin(yaw),0],up=[Math.sin(yaw)*Math.sin(pitch),Math.cos(yaw)*Math.sin(pitch),Math.cos(pitch)];
  const visible=new Set(objects.filter(o=>o.visible&&o.kind!=='group').map(o=>o.id));
  const bounds=sceneProjectedBounds(meshes,transforms,visible,right,up,identity);
  if(!bounds)return;
  const centerX=(bounds.minX+bounds.maxX)*.5,centerY=(bounds.minY+bounds.maxY)*.5;
  const spanX=Math.max(10,(bounds.maxX-bounds.minX)*.5*1.08);
  const spanY=Math.max(10,(bounds.maxY-bounds.minY)*.5*1.08);
  const w=Math.max(1,host.clientWidth),h=Math.max(1,host.clientHeight),small=Math.min(w,h);
  if(drag?.directC2)cancelOngoingInteraction('camera-frame-scene');
  zoom=Math.max(1e-12,Math.min(8,Math.min(w*.43/(small*.018*spanX),h*.43/(small*.018*spanY))));
  const k=small*.018*zoom;
  pan=[-2*centerX*k/w,-2*centerY*k/h];render();emitCameraChange();
 } ,setDiagnosticCameraPose(pose){
  // RC68: deterministic QA camera transport, no synthetic DOM input/Document mutation.
  if(!pose||!Number.isFinite(pose.yaw)||!Number.isFinite(pose.pitch)||
    !Number.isFinite(pose.zoom)||pose.zoom<=0||pose.zoom>8||Math.abs(pose.pitch)>1.4||
    !Array.isArray(pose.pan)||pose.pan.length!==2||!pose.pan.every(Number.isFinite)||
    !['ortho','persp'].includes(pose.projection))throw Error('RC68_QA_CAMERA_INVALID');
  if(drag||marquee||navigation)throw Error('RC68_QA_CAMERA_CAPTURE_ACTIVE');
  yaw=pose.yaw;pitch=pose.pitch;zoom=pose.zoom;pan=[...pose.pan];projection=pose.projection;
  render();emitCameraChange();
 },onCameraChange(fn){cameraChanged=fn;},subscribeCameraChange(fn){cameraListeners.add(fn);return ()=>cameraListeners.delete(fn);},subscribeOverlayChange(fn){overlayListeners.add(fn);return ()=>overlayListeners.delete(fn);},setView(name){const positions={persp:[.62,.55],left:[Math.PI/2,0],right:[-Math.PI/2,0],front:[0,0],back:[Math.PI,0],top:[0,Math.PI/2],bottom:[0,-Math.PI/2]};if(positions[name]){if(drag?.directC2)cancelOngoingInteraction('camera-view');[yaw,pitch]=positions[name];pan=[0,0];render();emitCameraChange();}},getView(){return {yaw,pitch,zoom,pan:[...pan],projection,perspectiveFovDeg,width:host.clientWidth||1,height:host.clientHeight||1};},getPerspectiveFov:()=>perspectiveFovDeg,setPerspectiveFov(deg){perspectiveTanHalfFov(deg);if(deg===perspectiveFovDeg)return;if(drag?.directC2)cancelOngoingInteraction('camera-lens');perspectiveFovDeg=deg;render();emitCameraChange();},getProjection(){return projection;},setProjection(next){if(next!=='ortho'&&next!=='persp')throw Error('RW_VIEWPORT_PROJECTION_INVALID');if(next!==projection){if(drag?.directC2)cancelOngoingInteraction('camera-projection');projection=next;render();emitCameraChange();}},getNativeGizmoLines,getNativeDirectStatus:()=>nativeDirectStatus,getNativePickingStats:()=>({...nativeScenePicker.stats,hover:nativeInput.hover?.objectId||null,cadSelection:selectedCad?.featureUid||null,capturedHandle:nativeInput.capture?.hit?.handleId||null}),getMeshGeometry(id){const m=meshes.find(m=>m.id===id);return m?{positions:m.vertices,indices:m.indices}:null;},setMeshes,applyMeshDelta,setObjectPositions,setSelection(id){const nextIds=id?[id]:[];const changed=selectedIds.length!==nextIds.length||selectedIds.some((x,i)=>x!==nextIds[i]);if(!changed)return;
  if(selectedCad&&id!==selectedCad.objectId)clearCadSelection();setNativeInputContext('selection:'+nextIds.join('|'),'selection-change');selected=id;selectedIds=nextIds;render();if(externalRendererActive)emitOverlayChange();},
 setSelections(ids){const changed=selectedIds.length!==ids.length||selectedIds.some((x,i)=>x!==ids[i]);if(!changed)return;
  if(selectedCad&&!ids.includes(selectedCad.objectId))clearCadSelection();setNativeInputContext('selection:'+ids.join('|'),'selection-change');selectedIds=[...ids];selected=ids.at(-1)||null;render();if(externalRendererActive)emitOverlayChange();},
 setMode(id){mode=id;render();},setTool(id){if(tool===id)return;setNativeInputContext('tool:'+id+':'+String(selected),'tool-change');tool=id;render();if(externalRendererActive)emitOverlayChange();},setCadSelectionMode(value){if(!['OBJECT','FACE','EDGE'].includes(value))throw Error('RW08_CAD_B_MODE_INVALID');
  if(value!=='OBJECT'&&!externalRendererActive)throw Error('RW08_CAD_B_NATIVE_REQUIRED');
  if(drag||navigation)cancelOngoingInteraction('cad-mode');cadMode=value;clearCadSelection();nativeInput.clear();render();if(externalRendererActive)emitOverlayChange();
 },getCadSelection:()=>selectedCad?structuredClone(selectedCad):null,
 setCadSnapEnabled(value){snap.cadEnabled=Boolean(value);cadSnapTarget=null;render();if(externalRendererActive)emitOverlayChange();},
 setSnap(v){snap={...snap,...v};if(v.mode&&['OFF','STEP','GRID'].includes(v.mode))snap.enabled=v.mode!=='OFF';else if(Object.hasOwn(v,'enabled'))snap.mode=v.enabled?'STEP':'OFF';render();if(externalRendererActive)emitOverlayChange();},setSpace(v){space=v;render();if(externalRendererActive)emitOverlayChange();},setPivot(v){pivotMode=v;render();if(externalRendererActive)emitOverlayChange();},setPreviewAppearance,getBackend(){return externalRendererActive?'RW_KERNEL_GPU_NATIVE_08':nativeActive?'NATIVE_DXR_WRY':gpuStage?.active?'WEBGPU':'WEBGL2'},render};
}
