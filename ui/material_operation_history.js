/** S204: main-Host-only material transaction history. Never records drafts.
 * Bounded serialized canonical checkpoints, no GPU handles or geometry.
 * Revision fencing prevents restoration into another document or external edit.
 */
export function createMaterialOperationHistory(store,{sceneRevision=()=>0,limit=64,byteLimit=32*1024*1024}={}){
 if(!Number.isSafeInteger(limit)||limit<1||!Number.isSafeInteger(byteLimit)||byteLimit<1)throw Error('MATERIAL_HISTORY_LIMIT_INVALID');
 let revision=store.projectRevision(),scene=sceneRevision(),undo=[],redo=[],bytes=0,active=null;
 const capture=()=>JSON.stringify(store.exportProjectState());
 const cost=e=>2*(e.before.length+e.after.length); // conservative UTF-16 payload accounting
 function reset(){undo=[];redo=[];bytes=0;active=null;revision=store.projectRevision();scene=sceneRevision();}
 function reconcile(){if(revision!==store.projectRevision()||scene!==sceneRevision())reset();}
 function prepareStep(direction){
   if(direction!=='undo'&&direction!=='redo')throw Error('MATERIAL_HISTORY_DIRECTION_INVALID');
   reconcile();const source=direction==='undo'?undo:redo,target=direction==='undo'?redo:undo;
   const entry=source.at(-1);if(!entry)throw Error('MATERIAL_HISTORY_EMPTY');
   const expected=direction==='undo'?entry.after:entry.before;
   const candidate=direction==='undo'?entry.before:entry.after;
   if(capture()!==expected){reset();throw Error('MATERIAL_HISTORY_STALE');}
   const preparedRevision=revision,preparedScene=scene;
   return {project:JSON.parse(candidate),presentationOnly:entry.presentationOnly,commit(){
    reconcile();if(revision!==preparedRevision||scene!==preparedScene||source!==(direction==='undo'?undo:redo)||source.at(-1)!==entry||capture()!==expected)throw Error('MATERIAL_HISTORY_STALE');
    // Commit the exact checkpoint; never install a caller-mutated candidate.
    active=null;store.restoreHistoryState(JSON.parse(candidate));
    source.pop();target.push(entry);revision=store.projectRevision();
    const id=direction==='undo'?entry.beforeId:entry.afterId;
    return {id:id&&store.resolve(id)?id:null,libraryChanged:entry.libraryChanged,...(entry.presentationOnly?{presentationOnly:true}:{})};
   }};
 }
 return {
  reset,reconcile,prepareStep,
  usesTextureSource(key){reconcile();const has=text=>{const d=JSON.parse(text).textureDrafts;return (d?.assets??[]).some(a=>a.workspaceSource?.bundleKey===key)||(d?.sceneSets??[]).includes(key);};return [...undo,...redo].some(e=>has(e.before)||has(e.after));},
  status(){reconcile();return {undo:undo.length>0,redo:redo.length>0};},
  begin(){reconcile();active=Object.freeze({before:capture(),revision,scene});return active;},
  record(transaction,{beforeId,afterId,libraryChanged,presentationOnly=false}){
   // A transaction is synchronous from begin to record; async imports begin only after revalidation.
   if(!transaction||transaction!==active||transaction.revision!==revision||transaction.scene!==scene||scene!==sceneRevision()){reconcile();return false;}
   active=null;
   const after=capture();revision=store.projectRevision();
   if(transaction.before===after)return false; // retain redo on true no-op
   const entry={before:transaction.before,after,beforeId,afterId,libraryChanged:!!libraryChanged,presentationOnly:!!presentationOnly};
   for(const e of redo)bytes-=cost(e);redo=[];
   const size=cost(entry);
   if(size>byteLimit){reset();return false;}
   while(undo.length&&(undo.length>=limit||bytes+size>byteLimit))bytes-=cost(undo.shift());
   undo.push(entry);bytes+=size;return true;
  },
  step(direction){return prepareStep(direction).commit();}
 };
}
