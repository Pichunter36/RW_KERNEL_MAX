// RW DIRECT: revision-aware visual transaction barrier.
// A completed direct gesture keeps its confirmed geometry pinned until a
// DIFFERENT authoring edit changes that object's canonical geometry signature.
// Incremental/scheduler results may arrive out-of-order and MUST NOT overwrite it.
import {compareDirectMesh} from './direct_geometry_consistency.js';

export function directGeometrySignature(object){
 if(!object)return null;
 return JSON.stringify({asset:object.geometryAsset,kind:object.kind,construction:object.construction,
  parameters:object.graphParameterValues,dimensions:object.dimensions,
  position:object.position,rotation:object.rotation,scale:object.scale});
}

export function createDirectGeometryGate(){
 const pending=new Map(),confirmed=new Map();
 return {
  start(id,mesh){confirmed.delete(id);pending.set(id,mesh);},
  preview(id,mesh){if(pending.has(id))pending.set(id,mesh);},
  cancel(id){pending.delete(id);confirmed.delete(id);},
  confirm(id,mesh,object){
   if(!pending.has(id)||!object)throw Error('DIRECT_CONFIRM_WITHOUT_TRANSACTION');
   confirmed.set(id,{mesh,signature:directGeometrySignature(object)});
   pending.delete(id);
  },
  // Native parity failure: hold safe preview but allow the next canonical edit to recover.
  holdFailed(id,mesh,object){
   if(!pending.has(id)||!object)throw Error('DIRECT_FAIL_WITHOUT_TRANSACTION');
   confirmed.set(id,{mesh,signature:directGeometrySignature(object),mismatch:true});
   pending.delete(id);
  },
  reconcile(objects){
   const byId=new Map(objects.map(o=>[o.id,o]));
   for(const [id,entry] of confirmed)if(directGeometrySignature(byId.get(id))!==entry.signature)confirmed.delete(id);
  },
  guarded(id){return pending.has(id)||confirmed.has(id);},
  accept(id,mesh){
   const target=pending.get(id)||confirmed.get(id)?.mesh;
   if(!target)return true;
   try{return compareDirectMesh(target,mesh).match;}catch{return false;}
  },
  // Preserve other objects while rejecting stale direct geometry and deletes.
  filter(batch){
   return {...batch,meshes:batch.meshes.filter(m=>this.accept(m.objectId,m)),
    removed:batch.removed.filter(id=>!this.guarded(id))};
  },
  get size(){return pending.size+confirmed.size;}
 };
}
