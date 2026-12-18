/** Editor-local selection authority. No store mutation, DOM or transport. */
import {DEFAULT_PREVIEW_MATERIAL_ID} from '../preview_materials.js';
export function createEditorContext(store){
 let id=DEFAULT_PREVIEW_MATERIAL_ID,epoch=0;
 const set=idNext=>{id=idNext;epoch++;};
 return {
  get id(){return id;},
  current:()=>store.resolve(id)||store.resolve(DEFAULT_PREVIEW_MATERIAL_ID),
  has:idNext=>!!store.resolve(idNext),
  select(idNext){if(!store.resolve(idNext))return false;set(idNext);return true;},
  reset(){set(DEFAULT_PREVIEW_MATERIAL_ID);},
  invalidate(){epoch++;},
  reconcile(){if(!store.resolve(id)&&id!==DEFAULT_PREVIEW_MATERIAL_ID)set(DEFAULT_PREVIEW_MATERIAL_ID);},
  capture(){const capturedId=id,capturedEpoch=epoch;return ()=>id===capturedId&&epoch===capturedEpoch;},
 };
}
