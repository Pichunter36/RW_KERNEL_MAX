/** RW LIGHTING SYSTEM LIGHT-1A: pure, replaceable authoring core.
 * This is NOT a published Pilot Resource or a production Scene Light ABI.
 * Legacy Appearance remains the persisted authority in this stage.
 */
export const LIGHTING_DOCUMENT_CONTRACT='RW_LIGHTING_DOCUMENT_0.1';
export const SYSTEM_STUDIO_UIDS=Object.freeze(['studio:key','studio:fill','studio:rim']);
export const MAX_AUTHORED_LIGHTS=256;
// Persisted Appearance 0.2 Light detail validator. Do NOT silently clamp a
// damaged project into some different light; legacy v1 defaults are separate.
export function validateStudioLightDetails(details){
 if(!Array.isArray(details)||details.length!==3)throw Error('RW_LIGHT2_DETAILS_INVALID');
 return details.map(d=>{
  if(!d||typeof d!=='object'||Array.isArray(d)||
     Object.keys(d).length!==3||!['colorLinear','widthScale','heightScale'].every(k=>Object.hasOwn(d,k))||
     !Array.isArray(d.colorLinear)||d.colorLinear.length!==3||
     !d.colorLinear.every(v=>Number.isFinite(v)&&v>=0&&v<=1)||
     ![d.widthScale,d.heightScale].every(v=>Number.isFinite(v)&&v>=.25&&v<=3))
    throw Error('RW_LIGHT2_DETAILS_INVALID');
  return {colorLinear:[...d.colorLinear],widthScale:d.widthScale,heightScale:d.heightScale};
 });
}

// LIGHT-2B / authoring-only pose: rig-relative offsets in multiples of
// evaluated scene radius, and intrinsic local XYZ Euler angles in degrees.
// These are NOT absolute Scene Light transforms or world millimetres.
export const DEFAULT_STUDIO_LIGHT_POSES=Object.freeze(Array.from({length:3},()=>Object.freeze({
 offsetR:Object.freeze([0,0,0]),rotationDegXYZ:Object.freeze([0,0,0])
})));
export const studioLightPosesDefault=()=>DEFAULT_STUDIO_LIGHT_POSES.map(p=>({offsetR:[...p.offsetR],rotationDegXYZ:[...p.rotationDegXYZ]}));
export function validateStudioLightPoses(poses){
 if(!Array.isArray(poses)||poses.length!==3)throw Error('RW_LIGHT2B_POSES_INVALID');
 return poses.map(p=>{
  if(!p||typeof p!=='object'||Array.isArray(p)||Object.keys(p).length!==2||
    !Object.hasOwn(p,'offsetR')||!Object.hasOwn(p,'rotationDegXYZ'))throw Error('RW_LIGHT2B_POSE_FIELDS_INVALID');
  const check=(v,min,max)=>Array.isArray(v)&&v.length===3&&v.every(x=>typeof x==='number'&&Number.isFinite(x)&&x>=min&&x<=max);
  if(!check(p.offsetR,-3,3)||!check(p.rotationDegXYZ,-180,180))throw Error('RW_LIGHT2B_POSE_VALUE_INVALID');
  return {offsetR:[...p.offsetR],rotationDegXYZ:[...p.rotationDegXYZ]};
 });
}
export const SYSTEM_STUDIO_COLORS=Object.freeze([[1,.96,.91],[.76,.84,1],[1,1,1]]);
const COLORS=SYSTEM_STUDIO_COLORS;
const copy=value=>JSON.parse(JSON.stringify(value));
const finite=(value,min,max,field)=>{
 if(typeof value!=='number'||!Number.isFinite(value)||value<min||value>max)
  throw Error('RW_LIGHTING_INVALID_'+field);
 return value;
};
const vector=(values,n,min,max,field)=>{
 if(!Array.isArray(values)||values.length!==n)throw Error('RW_LIGHTING_INVALID_'+field);
 return values.map(x=>finite(x,min,max,field));
};
const idValid=value=>typeof value==='string'&&/^[a-z][a-z0-9:_-]{1,95}$/.test(value);
export function makeStudioLight(i,{intensity=1,sizeScale=1,widthFactor=1,heightFactor=1,colorLinear=null}={}){
 const role=['KEY','FILL','RIM'][i];
 if(!role)throw Error('RW_LIGHTING_STUDIO_ROLE_INVALID');
 return {lightUid:SYSTEM_STUDIO_UIDS[i],name:role,ownership:'SYSTEM_STUDIO',role,
  enabled:true,type:'RECTANGLE',
  emission:{intensity,colorLinear:colorLinear?[...colorLinear]:[...COLORS[i]]},
  shape:{widthScale:sizeScale*widthFactor,heightScale:sizeScale*heightFactor},
  transform:{positionMM:[0,0,0],rotationQuatXYZW:[0,0,0,1]},
  frame:'RIG_LOCAL',shadowEnabled:true};
}
export function defaultLightingDocument(){
 return {contract:LIGHTING_DOCUMENT_CONTRACT,revision:1,activeSource:'STUDIO',
  studioRig:{mode:'CAMERA_FOLLOW',azimuthDeg:0},
  environment:{enabled:true,intensity:.9,rotationDeg:0,assetId:''},
  lights:[makeStudioLight(0,{intensity:2.2}),makeStudioLight(1,{intensity:.95}),makeStudioLight(2,{intensity:1.35})],
  nextLightOrdinal:1};
}
export function validateLightingDocument(value){
 if(!value||typeof value!=='object'||Array.isArray(value)||value.contract!==LIGHTING_DOCUMENT_CONTRACT)
  throw Error('RW_LIGHTING_DOCUMENT_CONTRACT_INVALID');
 if(!Number.isSafeInteger(value.revision)||value.revision<1)throw Error('RW_LIGHTING_DOCUMENT_REVISION_INVALID');
 if(!['STUDIO','SCENE'].includes(value.activeSource))throw Error('RW_LIGHTING_SOURCE_INVALID');
 const rig=value.studioRig;
 if(!rig||!['CAMERA_FOLLOW','WORLD_LOCKED'].includes(rig.mode))throw Error('RW_LIGHTING_RIG_MODE_INVALID');
 finite(rig.azimuthDeg,0,360,'AZIMUTH');
 const env=value.environment;
 if(!env||typeof env.enabled!=='boolean'||typeof env.assetId!=='string'||env.assetId.length>128)
  throw Error('RW_LIGHTING_ENVIRONMENT_INVALID');
 finite(env.intensity,0,3,'ENV_INTENSITY');finite(env.rotationDeg,0,360,'ENV_ROTATION');
 if(!Array.isArray(value.lights)||value.lights.length<3||value.lights.length>MAX_AUTHORED_LIGHTS)
  throw Error('RW_LIGHTING_LIGHT_COUNT_INVALID');
 if(!Number.isSafeInteger(value.nextLightOrdinal)||value.nextLightOrdinal<1)throw Error('RW_LIGHTING_UID_COUNTER_INVALID');
 const ids=new Set();
 for(const l of value.lights){
  if(!l||!idValid(l.lightUid)||ids.has(l.lightUid))throw Error('RW_LIGHTING_LIGHT_UID_INVALID');
  ids.add(l.lightUid);
  if(typeof l.name!=='string'||l.name.length<1||l.name.length>128)throw Error('RW_LIGHTING_NAME_INVALID');
  if(!['SYSTEM_STUDIO','USER_STUDIO','SCENE'].includes(l.ownership))throw Error('RW_LIGHTING_OWNER_INVALID');
  if(l.type!=='RECTANGLE')throw Error('RW_LIGHTING_TYPE_UNSUPPORTED'); // reserved types fail closed
  if(typeof l.enabled!=='boolean'||typeof l.shadowEnabled!=='boolean')throw Error('RW_LIGHTING_FLAGS_INVALID');
  if(!l.emission||!l.shape||!l.transform)throw Error('RW_LIGHTING_FIELDS_MISSING');
  finite(l.emission.intensity,0,8,'INTENSITY');vector(l.emission.colorLinear,3,0,32,'COLOR');
  finite(l.shape.widthScale,.01,100,'WIDTH_SCALE');finite(l.shape.heightScale,.01,100,'HEIGHT_SCALE');
  vector(l.transform.positionMM,3,-1.e9,1.e9,'POSITION');
  vector(l.transform.rotationQuatXYZW,4,-1,1,'ROTATION');
  if(l.ownership==='USER_STUDIO'){
   if(l.studioOffsetR&&!Array.isArray(l.studioOffsetR))throw Error('RW_LIGHTING_USER_OFFSET_INVALID');
   if(l.studioOffsetR)vector(l.studioOffsetR,3,-3,3,'USER_OFFSET');
   if(l.studioRotationDegXYZ)vector(l.studioRotationDegXYZ,3,-180,180,'USER_ROTATION');
  }
  if(l.studioPose){
   if(l.ownership!=='SYSTEM_STUDIO')throw Error('RW_LIGHTING_STUDIO_POSE_OWNER_INVALID');
   validateStudioLightPoses([l.studioPose,l.studioPose,l.studioPose]);
  }
  if(!['RIG_LOCAL','WORLD'].includes(l.frame))throw Error('RW_LIGHTING_FRAME_INVALID');
  if(l.ownership==='SYSTEM_STUDIO'&&l.frame!=='RIG_LOCAL')throw Error('RW_LIGHTING_SYSTEM_FRAME_INVALID');
 }
 for(let i=0;i<3;i++){
  const l=value.lights.find(l=>l.lightUid===SYSTEM_STUDIO_UIDS[i]);
  if(!l||l.ownership!=='SYSTEM_STUDIO'||l.role!==['KEY','FILL','RIM'][i])
   throw Error('RW_LIGHTING_SYSTEM_LIGHT_MISSING');
 }
 for(const l of value.lights)if(l.ownership==='SYSTEM_STUDIO'&&!SYSTEM_STUDIO_UIDS.includes(l.lightUid))
  throw Error('RW_LIGHTING_SYSTEM_LIGHT_UID_UNKNOWN');
 return copy(value);
}
export function resolveLightingDocument(document,{source=document.activeSource}={}){
 const d=validateLightingDocument(document);
 if(!['STUDIO','SCENE'].includes(source))throw Error('RW_LIGHTING_SOURCE_INVALID');
 return {source,rig:copy(d.studioRig),environment:copy(d.environment),
  lights:d.lights.filter(l=>l.enabled && (source==='STUDIO'?l.ownership!=='SCENE':l.ownership==='SCENE')),
  revision:d.revision};
}
export function createLightingModule(initial=defaultLightingDocument()){
 let doc=validateLightingDocument(initial);
 const listeners=new Set();
 const emit=()=>{for(const f of listeners)f({type:'LIGHTING_CHANGED',revision:doc.revision});};
 const replace=(next)=>{doc=validateLightingDocument({...next,revision:doc.revision+1});emit();};
 return {
  getDocument:()=>copy(doc),
  resolve:context=>resolveLightingDocument(doc,context),
  subscribe(fn){if(typeof fn!=='function')throw Error('RW_LIGHTING_LISTENER_INVALID');listeners.add(fn);return ()=>listeners.delete(fn);},
  dispatch(command){
   if(!command||typeof command!=='object')throw Error('RW_LIGHTING_COMMAND_INVALID');
   const draft=copy(doc),p=command.payload||{};
   if(command.type==='SET_SOURCE')draft.activeSource=p.source;
   else if(command.type==='SET_RIG')draft.studioRig={...draft.studioRig,...p};
   else if(command.type==='SET_ENVIRONMENT')draft.environment={...draft.environment,...p};
   else if(command.type==='ADD_LIGHT'){
    const owner=p.ownership||'USER_STUDIO';
    if(!['USER_STUDIO','SCENE'].includes(owner))throw Error('RW_LIGHTING_CANNOT_ADD_SYSTEM_LIGHT');
    if(draft.lights.length>=MAX_AUTHORED_LIGHTS)throw Error('RW_LIGHTING_LIGHT_BUDGET_EXCEEDED');
    const uid=`${owner==='SCENE'?'scene':'studio'}:user-${String(draft.nextLightOrdinal++).padStart(4,'0')}`;
    draft.lights.push({lightUid:uid,name:p.name||'New Light',ownership:owner,
      enabled:true,type:'RECTANGLE',emission:{intensity:1,colorLinear:[1,1,1]},
      shape:{widthScale:1,heightScale:1},transform:{positionMM:[0,0,0],rotationQuatXYZW:[0,0,0,1]},
      frame:owner==='SCENE'?'WORLD':'RIG_LOCAL',shadowEnabled:true});
   } else if(command.type==='UPDATE_LIGHT'){
    const l=draft.lights.find(l=>l.lightUid===p.lightUid);
    if(!l)throw Error('RW_LIGHTING_LIGHT_NOT_FOUND');
    if('ownership'in p||'lightUid'in (p.patch||{})||'ownership'in (p.patch||{})||'type'in (p.patch||{}))
     throw Error('RW_LIGHTING_LIGHT_IDENTITY_IMMUTABLE');
    const patch=p.patch||{};
    Object.assign(l,patch);
    if(patch.emission)l.emission={...doc.lights.find(x=>x.lightUid===p.lightUid).emission,...patch.emission};
    if(patch.shape)l.shape={...doc.lights.find(x=>x.lightUid===p.lightUid).shape,...patch.shape};
    if(patch.transform)l.transform={...doc.lights.find(x=>x.lightUid===p.lightUid).transform,...patch.transform};
   }else if(command.type==='REMOVE_LIGHT'){
    const l=draft.lights.find(l=>l.lightUid===p.lightUid);
    if(!l)throw Error('RW_LIGHTING_LIGHT_NOT_FOUND');
    if(l.ownership==='SYSTEM_STUDIO')throw Error('RW_LIGHTING_SYSTEM_LIGHT_PROTECTED');
    draft.lights=draft.lights.filter(l=>l.lightUid!==p.lightUid);
   }else throw Error('RW_LIGHTING_COMMAND_UNSUPPORTED');
   replace(draft);return this.getDocument();
  },
 };
}
