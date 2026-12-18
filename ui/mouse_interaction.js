// Single pointer interaction gateway. Explicit capture-loss and focus rollback
// are required by native Direct 2.0 gestures: lost capture can NEVER commit.
export function createMouseInteraction(host,handlers={}){
 let pointer=null,moved=false,lastClick=0;
 const xy=e=>{const b=host.getBoundingClientRect();return {x:e.clientX-b.left,y:e.clientY-b.top};};
 const onDown=e=>{
  if(pointer)return;
  const p=xy(e);pointer={id:e.pointerId,button:e.button,start:p,last:p,shift:e.shiftKey,ctrl:e.ctrlKey,alt:e.altKey};moved=false;
  const result=handlers.down?.(e,p,pointer);
  // A selection/document callback can invalidate the pointer synchronously inside down().
  if(result===false){if(pointer?.id===e.pointerId)pointer=null;return;}
  if(pointer?.id!==e.pointerId)return;
  try{host.setPointerCapture(e.pointerId);}catch(error){cancel({pointerId:e.pointerId,reason:'capture-refused'});}
 };
 const onMove=e=>{
  // Never route a different pointer into an active drag/navigation/marquee.
  if(pointer&&pointer.id!==e.pointerId)return;
  const p=xy(e);if(pointer){if(Math.hypot(p.x-pointer.start.x,p.y-pointer.start.y)>3)moved=true;pointer.last=p;}
  handlers.move?.(e,p,pointer,moved);
 };
 const onUp=e=>{
  if(!pointer||pointer.id!==e.pointerId)return;
  const p=xy(e),was=pointer;pointer=null;
  handlers.up?.(e,p,was,moved);
  if(!moved&&e.button===0){const t=performance.now();if(t-lastClick<330)handlers.doubleClick?.(e,p,was);lastClick=t;}
 };
 const cancel=e=>{if(!pointer||e?.pointerId!==undefined&&e.pointerId!==pointer.id)return false;
  const old=pointer;pointer=null;moved=false;handlers.cancel?.(e,old);
  // Programmatic cancellation must also release browser capture. A late
  // lostpointercapture/pointerup from that pointer cannot re-enter commit.
  if(e?.reason&&typeof host.releasePointerCapture==='function'){
   try{if(!host.hasPointerCapture||host.hasPointerCapture(old.id))host.releasePointerCapture(old.id);}catch{}
  }
  return true;
 };
 const onContext=e=>{e.preventDefault();handlers.context?.(e,xy(e));};
 const onLeave=e=>{if(!pointer)handlers.leave?.(e);};
 const onBlur=()=>cancel({reason:'window-blur'});
 const onVisibility=()=>{if(document.hidden)cancel({reason:'document-hidden'});};
 host.addEventListener('pointerdown',onDown);host.addEventListener('pointermove',onMove);
 host.addEventListener('pointerup',onUp);host.addEventListener('pointercancel',cancel);
 host.addEventListener('lostpointercapture',cancel);host.addEventListener('pointerleave',onLeave);host.addEventListener('contextmenu',onContext);
 window.addEventListener('blur',onBlur);document.addEventListener('visibilitychange',onVisibility);
 return {get active(){return pointer;},cancelActive(reason='external-invalidation'){return cancel({reason});},destroy(){cancel({reason:'destroy'});
  host.removeEventListener('pointerdown',onDown);host.removeEventListener('pointermove',onMove);
  host.removeEventListener('pointerup',onUp);host.removeEventListener('pointercancel',cancel);
  host.removeEventListener('lostpointercapture',cancel);host.removeEventListener('pointerleave',onLeave);host.removeEventListener('contextmenu',onContext);
  window.removeEventListener('blur',onBlur);document.removeEventListener('visibilitychange',onVisibility);
 }};
}
