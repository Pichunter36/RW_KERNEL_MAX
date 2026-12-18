/** II2-A: derived visibility for a canonical scene hierarchy.
 * No GPU/document ownership. A hidden ancestor, orphan or cyclic chain is
 * never interpreted as a visible stand-alone drawable.
 */
export function effectiveSceneVisibility(objects){
 if(!Array.isArray(objects))throw Error('RW08_II2A_SCENE_OBJECTS_INVALID');
 const byId=new Map();
 for(const object of objects){
  if(typeof object?.id!=='string'||!object.id||byId.has(object.id))
   throw Error('RW08_II2A_SCENE_ID_INVALID');
  byId.set(object.id,object);
 }
 const memo=new Map(),visiting=new Set();
 function visit(id){
  if(memo.has(id))return memo.get(id);
  if(visiting.has(id))throw Error('RW08_II2A_SCENE_PARENT_CYCLE');
  const object=byId.get(id);
  if(!object)return false;
  visiting.add(id);
  const visible=object.visible!==false&&(!object.parent||visit(object.parent));
  visiting.delete(id);memo.set(id,visible);return visible;
 }
 for(const object of objects)visit(object.id);
 return memo;
}
