/** RW_RENDER_CONTRACTS/0.8 — portable, deterministic, backend-neutral DTO and service contract.
 * No renderer, editor document, window handles or geometry-engine structures here.
 * Matrices are column-major, RH Z-up, world units millimetres.
 */
export const RENDER_CONTRACT='rw.render/0.8';
export const AUTHORED_UV_SCENE='rw.render/0.8+authored-uv/1';
export const AUTHORED_UV_CONTRACT='RW_AUTHORED_UV_0.1';
export const AUTHORED_FRAME_SCENE='rw.render/0.8+authored-frames/1';
export const AUTHORED_FRAME_CONTRACT='RW_AUTHORED_SHADING_FRAME_0.1';
const uvF32=v=>finite(v)&&Number.isFinite(Math.fround(v))&&(v===0||Math.fround(v)!==0);
export const RENDER_ABI_MAJOR=0;
export const RENDER_ABI_MINOR=8;
export const CAPABILITIES=Object.freeze({
 SOLID:'raster.solid',WIRE:'raster.wire',DEPTH:'raster.depth',ID:'raster.object-id',
 GRID:'overlay.grid',SELECTION:'overlay.selection',GIZMO:'overlay.gizmo',
 PICK:'picking.async',BEAUTY:'beauty.interactive',BEAUTY_PROGRESSIVE:'beauty.progressive',MATERIAL_PREVIEW:'preview.material',
 TRANSPARENT:'raster.transparent',CLAY:'raster.clay',PRESENT:'presentation.surface',
});
const modes=[
 ['solid','Solid',[CAPABILITIES.SOLID]],
 ['solid-wire','Solid + Wire',[CAPABILITIES.SOLID,CAPABILITIES.WIRE,CAPABILITIES.DEPTH]],
 ['wire','Wireframe',[CAPABILITIES.WIRE]],
 ['hidden-line','Hidden Line',[CAPABILITIES.WIRE,CAPABILITIES.DEPTH]],
 ['x-ray','X-Ray',[CAPABILITIES.SOLID,CAPABILITIES.TRANSPARENT]],
 ['ghost','Ghost',[CAPABILITIES.SOLID,CAPABILITIES.TRANSPARENT]],
 ['clay','Clay',[CAPABILITIES.CLAY]],
 ['beauty','Beauty Interactive',[CAPABILITIES.BEAUTY]],
 ['beauty-progressive','Beauty Progressive',[CAPABILITIES.BEAUTY_PROGRESSIVE]],
];
export const VIEW_MODES=Object.freeze(modes.map(([id,label,requiredCapabilities])=>Object.freeze({id,label,requiredCapabilities:Object.freeze(requiredCapabilities)})));
function fail(code){throw new Error(code);}
function obj(v){return v!==null&&typeof v==='object'&&!Array.isArray(v);}
function safeId(v){return typeof v==='string'&&v.length>0&&v.length<=256&&![...v].some(c=>c.codePointAt(0)<32);}
function nonneg(v){return Number.isSafeInteger(v)&&v>=0;}
function finite(v){return typeof v==='number'&&Number.isFinite(v);}
function vec(v,n){return Array.isArray(v)&&v.length===n&&v.every(finite);}
function matrix(v){return vec(v,16);}
function uniqueIdList(items,name){
 if(!Array.isArray(items))fail('RW_RENDER_'+name+'_LIST_INVALID');
 const set=new Set();
 for(const item of items){
  if(!obj(item)||!safeId(item.id)||set.has(item.id))fail('RW_RENDER_'+name+'_IDENTITY_INVALID');
  set.add(item.id);
 }
 return set;
}
export function assertViewportState(v){
 if(!obj(v)||v.contract!==RENDER_CONTRACT||!safeId(v.viewportId)||!nonneg(v.epoch)||
    !obj(v.rect)||!finite(v.rect.x)||!finite(v.rect.y)||
    !Number.isSafeInteger(v.rect.width)||v.rect.width<1||v.rect.width>32768||
    !Number.isSafeInteger(v.rect.height)||v.rect.height<1||v.rect.height>32768||
    !finite(v.dpr)||v.dpr<=0||v.dpr>16||
    !obj(v.camera)||!matrix(v.camera.view)||!matrix(v.camera.projection)||
    !['ortho','perspective'].includes(v.camera.kind)||
    v.frame?.units!=='mm'||v.frame?.handedness!=='RH'||v.frame?.up!=='Z')
  fail('RW_RENDER_VIEWPORT_INVALID');
 return v;
}
export function assertSceneSnapshot(v){
 if(!obj(v)||![RENDER_CONTRACT,AUTHORED_UV_SCENE,AUTHORED_FRAME_SCENE].includes(v.contract)||!safeId(v.sceneId)||!nonneg(v.revision)||
    !obj(v.epochs)||!['geometry','transform','appearance'].every(k=>nonneg(v.epochs[k]))||
    v.units!=='mm'||v.up!=='Z'||v.handedness!=='RH')fail('RW_RENDER_SCENE_HEADER_INVALID');
 const meshIds=uniqueIdList(v.meshes,'MESH');
 const hasUv=v.meshes.some(m=>Object.hasOwn(m,'authoredUv'));
 const hasFrames=v.meshes.some(m=>Object.hasOwn(m,'authoredFrames'));
 if(v.contract!==(hasFrames?AUTHORED_FRAME_SCENE:hasUv?AUTHORED_UV_SCENE:RENDER_CONTRACT))fail('RW_RENDER_SCENE_HEADER_INVALID');
 const materialIds=uniqueIdList(v.materials,'MATERIAL');
 uniqueIdList(v.lights,'LIGHT');
 uniqueIdList(v.instances,'INSTANCE');
 for(const mesh of v.meshes){
  if(!Array.isArray(mesh.positions)||mesh.positions.length%3||!mesh.positions.every(finite)||
     !Array.isArray(mesh.indices)||mesh.indices.length%3||
     mesh.indices.some(n=>!nonneg(n)||n>=mesh.positions.length/3))fail('RW_RENDER_MESH_INVALID');
 }
 for(const m of v.materials){
  if(!vec(m.baseColor,4)||m.baseColor.some(n=>n<0||n>1)||
     !finite(m.metallic)||m.metallic<0||m.metallic>1||
     !finite(m.roughness)||m.roughness<0||m.roughness>1)fail('RW_RENDER_MATERIAL_INVALID');
 }
 for(const l of v.lights){
  if(l.direction!==undefined&&!vec(l.direction,3))fail('RW_RENDER_LIGHT_INVALID');
 }
 let triangles=0,payload=0;
 for(const mesh of v.meshes){
  triangles+=mesh.indices.length/3;payload+=mesh.positions.length*8+mesh.indices.length*4;
  if(Object.hasOwn(mesh,'authoredFrames')){
   const f=mesh.authoredFrames,c=mesh.indices.length;
   const err='RW_RENDER_AUTHORED_FRAME_INVALID';
   if(!Object.hasOwn(mesh,'authoredUv')||!obj(f)||Object.keys(f).some(k=>!['contract','cornerNormals','cornerTangents'].includes(k))||
      f.contract!==AUTHORED_FRAME_CONTRACT||!c||c>6_000_000||!Array.isArray(f.cornerNormals)||!Array.isArray(f.cornerTangents)||
      f.cornerNormals.length!==c*3||f.cornerTangents.length!==c*4||!f.cornerNormals.every(uvF32)||!f.cornerTangents.every(uvF32))fail(err);
   for(let i=0;i<c;i++){
    const n=f.cornerNormals.slice(i*3,i*3+3).map(Math.fround),t=f.cornerTangents.slice(i*4,i*4+3).map(Math.fround),w=f.cornerTangents[i*4+3];
    if(Math.abs(Math.sqrt(n.reduce((s,x)=>s+x*x,0))-1)>1e-3||Math.abs(Math.sqrt(t.reduce((s,x)=>s+x*x,0))-1)>1e-3||
       Math.abs(n.reduce((s,x,k)=>s+x*t[k],0))>1e-3||(w!==1&&w!==-1)||w!==f.cornerTangents[(i-i%3)*4+3])fail(err);
   }
   payload+=(f.cornerNormals.length+f.cornerTangents.length)*8;
  }
  if(Object.hasOwn(mesh,'authoredUv')){
   const uv=mesh.authoredUv;
   if(!obj(uv)||Object.keys(uv).some(k=>!['contract','units','referenceMm','cornerUv'].includes(k))||
      uv.contract!==AUTHORED_UV_CONTRACT||!mesh.indices.length||mesh.indices.length>6_000_000||
      !mesh.positions.length||mesh.positions.length/3>2_000_000||
      !Array.isArray(uv.cornerUv)||uv.cornerUv.length!==mesh.indices.length*2||!uv.cornerUv.every(uvF32)||
      !uvF32(uv.referenceMm)||!(uv.units==='METRIC_METRES'?uv.referenceMm===1000:uv.units==='NORMALIZED'&&uv.referenceMm>0))
    fail('RW_RENDER_AUTHORED_UV_INVALID');
   if(!v.instances.some(i=>i.meshId===mesh.id))fail('RW_RENDER_AUTHORED_UV_UNUSED_MESH');
   payload+=uv.cornerUv.length*8;
  }
 }
 if(triangles>2_000_000||payload>256*1024*1024)fail('RW_RENDER_MESH_INVALID');
 for(const i of v.instances){
  if(!safeId(i.meshId)||!meshIds.has(i.meshId)||!matrix(i.transform)||
     (i.materialId!==null&&i.materialId!==undefined&&!materialIds.has(i.materialId)))
   fail('RW_RENDER_INSTANCE_INVALID');
 }
 return v;
}
export function assertSceneDelta(d,baseline){
 if(!obj(d)||d.contract!==RENDER_CONTRACT||!safeId(d.sceneId)||
   !nonneg(d.baseRevision)||!nonneg(d.revision)||d.revision<=d.baseRevision||
   !Array.isArray(d.operations)||!d.operations.length)fail('RW_RENDER_DELTA_INVALID');
 if(baseline!==undefined&&d.baseRevision!==baseline)fail('RW_RENDER_DELTA_STALE');
 const allowed=new Set(['mesh.upsert','mesh.remove','instance.upsert','instance.remove',
  'instance.transform','instance.visibility','material.upsert','material.remove',
  'light.upsert','light.remove']);
 for(const op of d.operations){
  if(!obj(op)||!allowed.has(op.kind)||!safeId(op.id)||
    (op.kind==='instance.transform'&&!matrix(op.transform)))fail('RW_RENDER_DELTA_OPERATION_INVALID');
 }
 return d;
}
export function assertOverlayBuffer(v){
 if(!obj(v)||v.contract!==RENDER_CONTRACT||!safeId(v.viewportId)||
   !nonneg(v.epoch)||!Array.isArray(v.commands))fail('RW_RENDER_OVERLAY_INVALID');
 const allowed=new Set(['line','polyline','arc','marker','bounds','gizmo','grid','label-anchor']);
 for(const cmd of v.commands){
  if(!obj(cmd)||!safeId(cmd.id)||!allowed.has(cmd.kind)||
   !['world','screen'].includes(cmd.space)||!nonneg(cmd.priority??0)||
   (cmd.color!==undefined&&!vec(cmd.color,4))||
   (cmd.widthPx!==undefined&&(!finite(cmd.widthPx)||cmd.widthPx<=0))||
   (cmd.semanticKey!==undefined&&!safeId(cmd.semanticKey))||
   (cmd.pointsWorld!==undefined&&(!Array.isArray(cmd.pointsWorld)||
      cmd.pointsWorld.length!==2||cmd.pointsWorld.some(p=>!vec(p,3))))||
   (cmd.anchorWorld!==undefined&&!vec(cmd.anchorWorld,3))||
   (cmd.offsetsPx!==undefined&&(!Array.isArray(cmd.offsetsPx)||
      cmd.offsetsPx.length!==2||cmd.offsetsPx.some(p=>!vec(p,2))))||
   ((cmd.anchorWorld===undefined)!==(cmd.offsetsPx===undefined)))
    fail('RW_RENDER_OVERLAY_COMMAND_INVALID');
 }
 return v;
}
export function assertPickRequest(v){
 if(!obj(v)||v.contract!==RENDER_CONTRACT||!safeId(v.viewportId)||!nonneg(v.epoch)||
  !nonneg(v.pointerEpoch)||!vec(v.xyPhysical,2)||
  !Array.isArray(v.filters)||v.filters.some(x=>!safeId(x)))fail('RW_RENDER_PICK_REQUEST_INVALID');
 return v;
}
export function assertMaterialPreviewRequest(v){
 if(!obj(v)||v.contract!==RENDER_CONTRACT||!safeId(v.requestId)||
   !safeId(v.materialId)||!['box','sphere','cylinder','custom'].includes(v.primitive)||
   !Number.isSafeInteger(v.width)||v.width<1||v.width>4096||
   !Number.isSafeInteger(v.height)||v.height<1||v.height>4096||
   !safeId(v.environmentId))fail('RW_RENDER_MATERIAL_PREVIEW_INVALID');
 return v;
}
export function hasCapabilities(descriptor,required=[]){
 if(!obj(descriptor)||!Array.isArray(descriptor.capabilities)||!Array.isArray(required))return false;
 return required.every(c=>descriptor.capabilities.includes(c));
}
export function availableModes(descriptor){
 const candidate=Array.isArray(descriptor?.viewModes)?descriptor.viewModes:VIEW_MODES;
 return candidate.filter(m=>m&&safeId(m.id)&&hasCapabilities(descriptor,m.requiredCapabilities));
}
export function assertProviderDescriptor(d){
 if(!obj(d)||!safeId(d.id)||d.contract!==RENDER_CONTRACT||
  !Array.isArray(d.capabilities)||d.capabilities.some(c=>!safeId(c))||
  new Set(d.capabilities).size!==d.capabilities.length||
  (d.viewModes!==undefined&&(!Array.isArray(d.viewModes)||d.viewModes.some(m=>!obj(m)||!safeId(m.id)||!Array.isArray(m.requiredCapabilities))))||
  !Number.isSafeInteger(d.priority??0))fail('RW_RENDER_PROVIDER_INVALID');
 return d;
}
/** Registry never examines the provider implementation: no backend-name branches. */
export function createRendererRegistry(providers=[]){
 const entries=new Map();
 const register=provider=>{
  if(!obj(provider)||typeof provider.createSession!=='function')fail('RW_RENDER_PROVIDER_FACTORY_REQUIRED');
  assertProviderDescriptor(provider.descriptor);
  const id=provider.descriptor.id;
  if(entries.has(id))fail('RW_RENDER_PROVIDER_DUPLICATE');
  entries.set(id,provider);
  return id;
 };
 providers.forEach(register);
 return Object.freeze({
  register,
  discover(){return [...entries.values()].map(p=>p.descriptor).sort((a,b)=>(b.priority??0)-(a.priority??0)||a.id.localeCompare(b.id));},
  async create({requiredCapabilities=[],preferredProviderId=null,options={}}={}){
   if(!Array.isArray(requiredCapabilities)||requiredCapabilities.some(x=>!safeId(x)))fail('RW_RENDER_REQUIRED_CAPS_INVALID');
   const matches=[...entries.values()].filter(p=>hasCapabilities(p.descriptor,requiredCapabilities)&&
      (preferredProviderId===null||p.descriptor.id===preferredProviderId));
   matches.sort((a,b)=>(b.descriptor.priority??0)-(a.descriptor.priority??0)||a.descriptor.id.localeCompare(b.descriptor.id));
   if(!matches.length)fail('RW_RENDER_CAPABILITY_UNAVAILABLE');
   const provider=matches[0],session=await provider.createSession({options,descriptor:provider.descriptor});
   if(!obj(session)||typeof session.createViewport!=='function'||typeof session.dispose!=='function')
    fail('RW_RENDER_SESSION_CONTRACT_INVALID');
   return Object.freeze({descriptor:provider.descriptor,session});
  },
 });
}
export function createNullRendererProvider(){
 return Object.freeze({
  descriptor:Object.freeze({id:'rw.renderer.null',contract:RENDER_CONTRACT,
   priority:-1000,capabilities:Object.freeze([]),description:'No GPU or image output'}),
  async createSession(){return {
   async createViewport(){fail('RW_RENDER_CAPABILITY_UNAVAILABLE');},
   async dispose(){},
  };},
 });
}
