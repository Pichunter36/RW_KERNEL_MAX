/** Stable display order of the current Document objects; no authoring state.
 * Parent lookup is linear overall and malformed/orphaned references are retained.
 */
export function orderSceneObjects(objects){
 const children=new Map(),ordered=[],seen=new Set();
 for(const object of objects){
  const parent=object.parent??null;
  if(!children.has(parent))children.set(parent,[]);
  children.get(parent).push(object);
 }
 const visit=root=>{
  const stack=[root];
  while(stack.length){
   const item=stack.pop();
   if(seen.has(item.id))continue;
   seen.add(item.id);ordered.push(item);
   const descendants=children.get(item.id)||[];
   for(let i=descendants.length-1;i>=0;i--)stack.push(descendants[i]);
  }
 };
 for(const root of children.get(null)||[])visit(root);
 for(const object of objects)if(!seen.has(object.id))visit(object);
 return ordered;
}
