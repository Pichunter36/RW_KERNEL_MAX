/** RW08 I6-B renderer-neutral pointer/hover coordinator.
 * The capture identity is frozen from pointerdown. Changes in camera/preview
 * geometry do NOT silently retarget an active handle. Authoring context changes
 * invalidate capture; document commands are owned by MAX, never by this FSM.
 */
export function createNativePointerRouter({getHandleHit,getSceneHit,onHover=()=>{}}={}){
 if(typeof getHandleHit!=='function'||typeof getSceneHit!=='function')throw Error('RW08_I6B_POINTER_CALLBACK_INVALID');
 let capture=null,hover=null,context='default',generation=0;
 const same=(a,b)=>a?.kind===b?.kind&&a?.handleId===b?.handleId&&a?.objectId===b?.objectId&&a?.featureUid===b?.featureUid;
 function resolve(pos){return getHandleHit(pos)||getSceneHit(pos)||null;}
 function setHover(next){if(same(hover,next))return hover;hover=next;onHover(next);return hover;}
 function move(pos){if(capture)return capture.hit;return setHover(resolve(pos));}
 function down(pos,{pointerId,button=0,altKey=false}={}){
  if(capture||button!==0||altKey)return null;
  const hit=resolve(pos);
  if(hit?.kind==='handle'&&hit.authority&&hit.source?.enabled!==false){
   capture={pointerId,hit,context,generation};
   setHover(hit);
  }else setHover(hit);
  return hit;
 }
 function up(pointerId){if(!capture||capture.pointerId!==pointerId)return null;
  const hit=capture.hit;capture=null;return hit;
 }
 function cancel(pointerId=null){if(!capture||pointerId!==null&&pointerId!==capture.pointerId)return false;
  capture=null;setHover(null);return true;
 }
 function setContext(token){if(typeof token!=='string')throw Error('RW08_I6B_CONTEXT_INVALID');
  if(token===context)return false;
  context=token;generation++;capture=null;setHover(null);return true;
 }
 function clear(){capture=null;setHover(null);generation++;}
 return {move,down,up,cancel,clear,setContext,resolve,
  get capture(){return capture;},get hover(){return hover;},get context(){return context;},get generation(){return generation;}};
}
