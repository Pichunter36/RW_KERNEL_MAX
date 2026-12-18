/** LIGHT-3 Studio authoring: persistent, strictly validated rectangle list.
 * UID / ordinal are stable across Save/Open; Scene Light ownership is separate.
 */
export const MAX_USER_STUDIO_LIGHTS=253; // 256 GPU slots - protected Key/Fill/Rim
const copy=x=>JSON.parse(JSON.stringify(x));
const finite=(v,lo,hi)=>typeof v==='number'&&Number.isFinite(v)&&v>=lo&&v<=hi;
const v3=(v,lo,hi)=>Array.isArray(v)&&v.length===3&&v.every(x=>finite(x,lo,hi));
const uidPattern=/^studio:user-([0-9]{4,})$/;
export function validateUserStudioLights(lights,nextOrdinal=1){
 if(!Array.isArray(lights)||lights.length>MAX_USER_STUDIO_LIGHTS||
    !Number.isSafeInteger(nextOrdinal)||nextOrdinal<1||nextOrdinal>10000000)
  throw Error('RW_LIGHT3_LIST_BUDGET_OR_ORDINAL_INVALID');
 const ids=new Set();let high=0;
 for(const l of lights){
  if(!l||typeof l!=='object'||Array.isArray(l)||
     Object.keys(l).length!==9||
     !['lightUid','name','enabled','intensity','colorLinear','widthScale','heightScale','offsetR','rotationDegXYZ'].every(k=>Object.hasOwn(l,k)))
   throw Error('RW_LIGHT3_LIGHT_FIELDS_INVALID');
  const m=typeof l.lightUid==='string'&&uidPattern.exec(l.lightUid);
  if(!m||ids.has(l.lightUid))throw Error('RW_LIGHT3_UID_INVALID');
  const ordinal=Number(m[1]);
  if(!Number.isSafeInteger(ordinal)||ordinal<1||ordinal>=nextOrdinal)throw Error('RW_LIGHT3_UID_ORDINAL_INVALID');
  high=Math.max(high,ordinal);ids.add(l.lightUid);
  if(typeof l.name!=='string'||l.name.trim().length<1||l.name.length>64||/[\x00-\x1f]/.test(l.name)||
     typeof l.enabled!=='boolean'||!finite(l.intensity,0,8)||
     !v3(l.colorLinear,0,1)||!finite(l.widthScale,.25,3)||!finite(l.heightScale,.25,3)||
     !v3(l.offsetR,-3,3)||!v3(l.rotationDegXYZ,-180,180))
   throw Error('RW_LIGHT3_LIGHT_VALUE_INVALID');
 }
 return copy(lights);
}
export function makeUserStudioLight(ordinal,source=null){
 const base=source||{};
 return {lightUid:`studio:user-${String(ordinal).padStart(4,'0')}`,
  name:source?`${source.name} Copy`.slice(0,64):'Area Light',enabled:true,
  intensity:base.intensity??1,colorLinear:copy(base.colorLinear??[1,1,1]),
  widthScale:base.widthScale??1,heightScale:base.heightScale??1,
  offsetR:copy(base.offsetR??[0,0,0]),rotationDegXYZ:copy(base.rotationDegXYZ??[0,0,0])};
}
export function applyUserStudioLightCommand(lighting,command){
 const current=validateUserStudioLights(lighting.userStudioLights??[],lighting.userStudioNextOrdinal??1);
 let ordinal=lighting.userStudioNextOrdinal??1;
 let next=current;
 const target=()=>{const found=current.find(l=>l.lightUid===command.lightUid);if(!found)throw Error('RW_LIGHT3_LIGHT_NOT_FOUND');return found;};
 if(command.type==='ADD'||command.type==='DUPLICATE'){
  if(current.length>=MAX_USER_STUDIO_LIGHTS||ordinal>9999999)throw Error('RW_LIGHT3_LIGHT_BUDGET_EXCEEDED');
  const source=command.type==='DUPLICATE'?target():(command.source??null);
  next=[...current,makeUserStudioLight(ordinal++,source)];
 }else if(command.type==='UPDATE'){
  target();if(!command.patch||typeof command.patch!=='object'||
    Object.keys(command.patch).some(k=>!['name','enabled','intensity','colorLinear','widthScale','heightScale','offsetR','rotationDegXYZ'].includes(k)))
   throw Error('RW_LIGHT3_PATCH_INVALID');
  next=current.map(l=>l.lightUid===command.lightUid?{...l,...copy(command.patch)}:l);
 }else if(command.type==='REMOVE'){
  target();next=current.filter(l=>l.lightUid!==command.lightUid);
 }else throw Error('RW_LIGHT3_COMMAND_UNSUPPORTED');
 validateUserStudioLights(next,ordinal);
 return {userStudioLights:next,userStudioNextOrdinal:ordinal};
}
