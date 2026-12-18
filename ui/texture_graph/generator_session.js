/** Saved-document session handoff. Exact CAS baseline is never silently advanced. */
import {canonicalAuthoring,configureSavedDraft} from './generator_authoring.js';
import {createSession,authoredSnapshotKey} from './model.js';
import {pcsMissingSpatial} from './pcs_editor.js';
const copy=v=>structuredClone(v);
const authored=v=>{const out=copy(v);delete out.pcsEditorView;return out;};
export function createAuthoringSessions(){
 const records=new Map(),deleted=new Set(),retired=new WeakSet();
 return {
  acquire(draft,editorDraft=draft){const id=draft.recipe.id;if(editorDraft.recipe.id!==id||authoredSnapshotKey(draft)!==authoredSnapshotKey(editorDraft))throw Error('Authoring document identity mismatch.');if(deleted.has(id))throw Error('Generator was deleted.');const snapshot=authored(draft),baseline=canonicalAuthoring(snapshot),old=records.get(id);if(old?.baseline===baseline){if(!old.session.dirty&&Object.hasOwn(editorDraft,'pcsEditorView'))old.session.edit(g=>{g.pcsEditorView=copy(editorDraft.pcsEditorView);});return old.session;}if(old?.session.dirty)throw Error('Document changed on disk while an authoring session has unsaved changes. Resolve in Construction.');if(old)retired.add(old.session);const session=createSession(editorDraft);session.markSaved();records.set(id,{baseline,snapshot,session});return session;},
  record(session,draft){const id=draft.recipe.id,old=records.get(id);if(deleted.has(id))throw Error('Generator was deleted.');if(session.doc.recipe.id!==id)throw Error('Authoring document identity mismatch.');if(retired.has(session)||old&&old.session!==session)throw Error('Another working session owns this document. Reload before saving.');const snapshot=authored(draft);records.set(id,{baseline:canonicalAuthoring(snapshot),snapshot,session});},
  lookup(session){const row=records.get(session.doc.recipe.id);return row?.session===session?{baseline:row.baseline,snapshot:copy(row.snapshot),session:row.session}:null;},
  dirty(id){return !!records.get(id)?.session.dirty;},
  forget(id){const old=records.get(id);if(old)retired.add(old.session);records.delete(id);deleted.add(id);},
  isDeleted(id){return deleted.has(id);},
  clear(){for(const row of records.values())retired.add(row.session);records.clear();deleted.clear();}
 };
}
/** Project a working document onto the exact saved recipe only when the changes
 * can be represented by its parameter overrides / seed / tile, never by stale graph substitution. */
export function libraryConfiguration(saved,working){
 if(saved.recipe.id!==working.recipe.id)return null;
 const base=authored(saved),next=authored(working);const overrides={};
 if(base.recipe.parameters.length!==next.recipe.parameters.length)return null;
 for(const p of base.recipe.parameters){const w=next.recipe.parameters.find(x=>x.id===p.id);if(!w)return null;if(canonicalAuthoring(p.default)!==canonicalAuthoring(w.default)){if(base.recipe.schema==='rw.texture.recipe/0.4'&&p.visibility!=='public')return null;overrides[p.id]=copy(w.default);}}
 const config={overrides,seed:working.settings.seed,tile:copy(working.recipe.tile.defaultSizeMm)};
 if(canonicalAuthoring(configureSavedDraft(base,config))!==canonicalAuthoring(next))return null;
 return config;
}
export function graphPreviewSource(draft,max=512){
 if(pcsMissingSpatial(draft).length)throw Error('Connect required spatial inputs before 3D preview.');
 const recipe=copy(draft.recipe);delete recipe.presentation;
 if(!recipe.outputs.length||recipe.outputs.some(o=>!o.source))throw Error('Connect all declared outputs before 3D preview.');
 const tile=recipe.tile.defaultSizeMm.slice();if(tile.length!==2||tile.some(x=>!Number.isFinite(x)||x<.1||x>100000))throw Error('Invalid tile dimensions.');
 const [x,y]=tile,width=x>=y?max:Math.max(1,Math.round(max*x/y)),height=y>=x?max:Math.max(1,Math.round(max*y/x));
 return {graphRecipeJson:canonicalAuthoring(recipe),requestJson:JSON.stringify({recipeId:recipe.id,overrides:{},seed:draft.settings.seed,tileSizeMm:tile,width,height,output:recipe.outputs[0].id}),label:'Working construction · '+recipe.id.slice(0,14)};
}
