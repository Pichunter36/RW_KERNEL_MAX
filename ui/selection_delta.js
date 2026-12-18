/** R4 RC8: selection-only transport response from the same Rust Document Authority. */
export const SELECTION_DELTA_SCHEMA='rw.kernel.max.selection-delta/0.1';

/** Returns null when revision is stale and a fresh native scene_snapshot is required. */
export function applySelectionDelta(scene,delta){
 if(!scene||delta?.schema!==SELECTION_DELTA_SCHEMA)throw Error('SELECTION_DELTA_SCHEMA_INVALID');
 if(!Number.isSafeInteger(delta.revision)||delta.revision<0)throw Error('SELECTION_DELTA_REVISION_INVALID');
 if(delta.revision!==scene.revision)return null;
 if(!Array.isArray(delta.selectedIds)||delta.selectedIds.some(id=>typeof id!=='string')||
    !(delta.selected===null||typeof delta.selected==='string')||
    typeof delta.canUndo!=='boolean'||typeof delta.canRedo!=='boolean'||
    delta.selected!==(delta.selectedIds.at(-1)??null)||new Set(delta.selectedIds).size!==delta.selectedIds.length)
  throw Error('SELECTION_DELTA_INVALID');
 const available=new Set((scene.objects||[]).map(object=>object.id));
 if(delta.selectedIds.some(id=>!available.has(id)))return null;
 return {...scene,selected:delta.selected,selectedIds:[...delta.selectedIds],canUndo:delta.canUndo,canRedo:delta.canRedo};
}
