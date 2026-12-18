import {projectSurface} from './material_definition.js';
/** S192: bounded optical gestures. Drafts are presentation-only; one commit. */
export const OPTICAL_KEYS=Object.freeze(['color','metallic','roughness','clearcoat','emissionStrength','emissionColor']);
// S193: drafts never call store.editUser. Same bounds as committed optical edits.
export function validOpticalDraft(changes){
 if(!changes||typeof changes!=='object'||Array.isArray(changes)||Object.keys(changes).length!==1)return false;
 const [key]=Object.keys(changes),v=changes[key];
 if(key==='surface'){try{if(JSON.stringify(v).length>32768)return false;projectSurface(v);return true;}catch{return false;}}
 if(key==='color'||key==='emissionColor')return typeof v==='string'&&/^#[0-9a-f]{6}$/i.test(v);
 const limits={metallic:[0,1],roughness:[.04,1],clearcoat:[0,1],emissionStrength:[0,16]};
 return Object.hasOwn(limits,key)&&typeof v==='number'&&Number.isFinite(v)&&v>=limits[key][0]&&v<=limits[key][1];
}
export function opticalValue(m,key){return m[key]??(key==='emissionStrength'?0:null);}
export function createOpticalHistory(store,{limit=64}={}){
 let revision=store.projectRevision(),undo=[],redo=[];
 const reconcile=()=>{if(revision!==store.projectRevision()){undo=[];redo=[];revision=store.projectRevision();}};
 function reset(){undo=[];redo=[];revision=store.projectRevision();}
 return {reset,reconcile,status(){reconcile();return {undo:undo.length>0,redo:redo.length>0};},
  record(id,key,before){const after=opticalValue(store.resolve(id),key);revision=store.projectRevision();
   if(Object.is(before,after))return;undo.push({id,key,before,after});if(undo.length>limit)undo.shift();redo=[];},
  step(direction){reconcile();const source=direction==='undo'?undo:redo,target=direction==='undo'?redo:undo;
   const entry=source.at(-1);if(!entry)throw Error('MATERIAL_HISTORY_EMPTY');
   const m=store.resolve(entry.id),expected=direction==='undo'?entry.after:entry.before;
   if(!m||!Object.is(opticalValue(m,entry.key),expected)){reset();throw Error('MATERIAL_HISTORY_STALE');}
   store.editUser(entry.id,{[entry.key]:direction==='undo'?entry.before:entry.after});
   source.pop();target.push(entry);revision=store.projectRevision();return {id:entry.id,libraryChanged:false};}
 };
}
export function createOpticalGesture({preview,commit,cancel}){
 let active=null;
 return {begin(key,value,guard){if(active)this.cancel();const token=Symbol(key);active={key,value,guard,token};return token;},
  update(key,value,token){if(!active||active.key!==key||(token!==undefined&&active.token!==token))return false;if(!active.guard()){this.cancel();return false;}preview({[key]:value});return true;},
  finish(key,value,token){if(!active||active.key!==key||(token!==undefined&&active.token!==token))return false;const a=active;active=null;
   if(!a.guard()||(key==='texture'?JSON.stringify(a.value)===JSON.stringify(value):Object.is(a.value,value))){cancel();return false;}commit({[key]:value});return true;},
  cancel(token){if(!active||(token!==undefined&&active.token!==token))return false;active=null;cancel();return true;},
  get active(){return !!active;}};
}
