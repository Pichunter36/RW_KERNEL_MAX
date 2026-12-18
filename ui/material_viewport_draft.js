/** S193: detached optical draft transport. One bounded latest-value sender,
 * authoritative host validates window/stamp/sequence. No project mutation. */
import {isTextureDraft,projectTextureDraft,sameTextureBindings} from './material_texture_live.js';
import {validOpticalDraft,opticalValue} from './material_live_edit.js';
export function createViewportDraftSender({send,context,interval=125,setTimer=setTimeout,clearTimer=clearTimeout,onError=()=>{}}){
 let sequence=0,pending=null,timer=null,busy=false,active=false,disposed=false;
 const emit=async packet=>{busy=true;try{await send(packet);}catch(e){onError(e);}finally{busy=false;schedule();}};
 function schedule(){if(disposed||busy||timer!==null||!pending)return;timer=setTimer(()=>{timer=null;if(!pending||disposed)return;const p=pending;pending=null;void emit(p);},interval);}
 function seal(){if(!active&&!pending)return sequence;active=false;pending=null;if(timer!==null){clearTimer(timer);timer=null;}return ++sequence;}
 function clear(force=false){const wasActive=active||!!pending;seal();if(!wasActive&&!force)return sequence;
  const c=context();if(c){const p={...c,sequence:++sequence,kind:'clear'};try{void Promise.resolve(send(p)).catch(onError)}catch(e){onError(e)};}return sequence;}
 return {update(id,changes){if(disposed||!(validOpticalDraft(changes)||isTextureDraft(changes)))return;const c=context();if(!c)return;active=true;pending={...c,sequence:++sequence,kind:'update',id,changes:structuredClone(changes)};schedule();},
  clear,seal,watermark:()=>sequence,dispose(){clear();disposed=true;}};
}
export function createViewportDraftHost({store,stamp,windowEpoch,visible,onChange,leaseMs=15000,setTimer=setTimeout,clearTimer=clearTimeout}){
 let draft=null,watermark=0,timer=null;
 function clear(){if(timer!==null){clearTimer(timer);timer=null;}if(draft){draft=null;onChange();}}
 function barrier(sequence){if(Number.isSafeInteger(sequence)&&sequence>=0){if(sequence<watermark)return;watermark=sequence;}clear();}
 function read(){if(draft&&(!visible()||draft.stamp!==stamp()||draft.windowEpoch!==windowEpoch()))clear();return draft?{id:draft.id,changes:structuredClone(draft.changes)}:null;}
 return {read,clear,barrier,reset(){clear();watermark=0;},accept(p){
  if(!visible()||!p||p.windowEpoch!==windowEpoch()||!Number.isSafeInteger(p.sequence)||p.sequence<=watermark||p.stamp!==stamp())return false;
  // Malformed messages cannot advance the sequence or clear a valid draft.
  if(p.kind!=='clear'&&(p.kind!=='update'||typeof p.id!=='string'||!p.id.startsWith('user:')||!(validOpticalDraft(p.changes)||isTextureDraft(p.changes))))return false;
  if(p.kind==='update'&&(!store.resolve(p.id)||![...store.getAssignments().values()].includes(p.id)))return false;
  let unchanged=false;
  if(p.kind==='update'&&isTextureDraft(p.changes)){try{const d=store.textureDrafts();unchanged=sameTextureBindings(d,projectTextureDraft(d,p.id,p.changes));}catch{return false;}}
  watermark=p.sequence;
  if(p.kind==='clear'){clear();return true;}
  const [key]=Object.keys(p.changes);
  if(unchanged||(!isTextureDraft(p.changes)&&(key==='surface'?JSON.stringify(opticalValue(store.resolve(p.id),key))===JSON.stringify(p.changes[key]):Object.is(opticalValue(store.resolve(p.id),key),p.changes[key])))){clear();return true;}
  if(timer!==null)clearTimer(timer);
  const changed=!draft||draft.id!==p.id||JSON.stringify(draft.changes)!==JSON.stringify(p.changes);
  draft={id:p.id,changes:structuredClone(p.changes),stamp:p.stamp,windowEpoch:p.windowEpoch};
  timer=setTimer(()=>{timer=null;clear();},leaseMs);if(changed)onChange();return true;
 }};
}
