/** RW08 I6 transitional authoring -> renderer transport guard.
 * Portable DTOs. Never persists in RW_KERNEL document and never requires GL.
 * All matrices continue to come from canonical Rust Document preview maths.
 */
const isVec=(v,n)=>Array.isArray(v)&&v.length===n&&v.every(Number.isFinite);
function assertId(id){return typeof id==='string'&&id.length>0&&id.length<=256&&!/[\x00-\x1F]/.test(id);}
export function validateNativePreview(items){
 if(!Array.isArray(items)||items.length>128)throw Error('RW08_I6_PREVIEW_LIMIT');
 const ids=new Set();
 return items.map(item=>{
  if(!item||!assertId(item.id)||ids.has(item.id)||
    !['position','rotation','scale'].every(k=>isVec(item[k],3))||
    item.position.some(x=>Math.abs(x)>1e8)||
    item.rotation.some(x=>Math.abs(x)>1e8)||
    item.scale.some(x=>x<.0001||Math.abs(x)>1e8))
   throw Error('RW08_I6_PREVIEW_INVALID');
  ids.add(item.id);
  return {id:item.id,position:[...item.position],rotation:[...item.rotation],scale:[...item.scale]};
 });
}
export function validateNativeGizmoLines(items){
 if(!Array.isArray(items)||items.length>1024)throw Error('RW08_I6_GIZMO_LINES_LIMIT');
 const ids=new Set();
 return items.map(line=>{
  if(!line||!assertId(line.id)||ids.has(line.id)||
    !isVec(line.start,3)||!isVec(line.end,3)||!isVec(line.rgba,4)||
    line.rgba.some(v=>v<0||v>1)||!Number.isFinite(line.widthPx)||
    line.widthPx<=0||line.widthPx>12||
    !['ALWAYS','TEST'].includes(line.depthMode??'ALWAYS')||
    typeof (line.pickable??true)!=='boolean')throw Error('RW08_I6_GIZMO_LINE_INVALID');
  ids.add(line.id);
  return {id:line.id,start:[...line.start],end:[...line.end],
    rgba:[...line.rgba],widthPx:line.widthPx,
    depthMode:line.depthMode??'ALWAYS',pickable:line.pickable??true};
 });
}

/** C2 ephemeral primitive shape for the native renderer, no mesh transport. */
export function validateNativeDirectGeometryPreview(item){
 if(item===null)return null;
 if(!item||!assertId(item.objectId)||!assertId(item.parameterUid)||
    !Number.isSafeInteger(item.baseRevision)||item.baseRevision<0||
    !Number.isFinite(item.value)||item.value<=0||item.value>1e8)
  throw Error('RW08_I6C_DIRECT_GEOMETRY_PREVIEW_INVALID');
 return {objectId:item.objectId,parameterUid:item.parameterUid,
   baseRevision:item.baseRevision,value:item.value};
}
