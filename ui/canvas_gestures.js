// Shared Canvas navigation controller for editable 2D workspaces.
// Wheel = zoom to cursor; RMB drag = pan; stationary RMB = host context menu.
// It only emits gestures. It has no geometry, document, or renderer dependencies.
export function normalizeWheelDelta(e){const scale=e.deltaMode===1?16:e.deltaMode===2?500:1;return Math.max(-600,Math.min(600,e.deltaY*scale));}
export function attachCanvasGestures(element,{onWheel,onPan,onPanEnd,onContext}={}){
 let pan=null,suppressContext=false;
 const down=e=>{if(e.button!==2)return;e.preventDefault();suppressContext=false;pan={id:e.pointerId,x:e.clientX,y:e.clientY,moved:false};element.setPointerCapture(e.pointerId);};
 const move=e=>{if(!pan||pan.id!==e.pointerId)return;const dx=e.clientX-pan.x,dy=e.clientY-pan.y;if(Math.hypot(dx,dy)>4)pan.moved=true;onPan?.(dx,dy,e);};
 const end=e=>{if(!pan||pan.id!==e.pointerId)return;const wasMoved=pan.moved;pan=null;try{element.releasePointerCapture(e.pointerId)}catch{}suppressContext=wasMoved;onPanEnd?.(wasMoved,e);};
 const cancel=e=>{if(!pan||pan.id!==e.pointerId)return;pan=null;onPanEnd?.(false,e);};
 const wheel=e=>{e.preventDefault();onWheel?.(normalizeWheelDelta(e),e)};
 const context=e=>{e.preventDefault();if(suppressContext||pan?.moved){suppressContext=false;return;}onContext?.(e)};
 element.addEventListener('pointerdown',down);element.addEventListener('pointermove',move);element.addEventListener('pointerup',end);element.addEventListener('pointercancel',cancel);element.addEventListener('lostpointercapture',cancel);
 element.addEventListener('wheel',wheel,{passive:false});element.addEventListener('contextmenu',context);
 return {isPanning:()=>Boolean(pan),dispose(){element.removeEventListener('pointerdown',down);element.removeEventListener('pointermove',move);element.removeEventListener('pointerup',end);element.removeEventListener('pointercancel',cancel);element.removeEventListener('lostpointercapture',cancel);element.removeEventListener('wheel',wheel);element.removeEventListener('contextmenu',context);}};
}
