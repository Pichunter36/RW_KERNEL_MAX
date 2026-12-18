import {el} from './dom.js';
/** Common palette gestures; no document mutation or domain dependency. */
export function bindPaletteActivation(row,{select,activate}){row.addEventListener('click',()=>select());row.addEventListener('dblclick',e=>{e.preventDefault();activate();});row.addEventListener('keydown',e=>{if(e.key==='Enter'&&!e.repeat){e.preventDefault();activate();}});}
/** Pointer-based palette drag. No scene mutation until accepted drop. The caller
 * supplies the existing canvas mapper and authoritative insertion intent. */
export function bindGraphPaletteDrag(row,{label,canStart,dropPoint,onDrop}){
 let drag=null,ghost=null,suppressUntil=0;
 function stop(){const d=drag;drag=null;if(d?.moved)suppressUntil=performance.now()+400;ghost?.remove();ghost=null;row.classList.remove('dragging');if(!d)return;window.removeEventListener('keydown',key,true);window.removeEventListener('blur',stop);window.removeEventListener('pointerdown',right,true);if(row.hasPointerCapture?.(d.id))row.releasePointerCapture(d.id);}
 function key(e){if(e.key==='Escape'){e.preventDefault();e.stopImmediatePropagation();stop();}}
 function right(e){if(e.button===2){e.preventDefault();e.stopPropagation();stop();}}
 row.addEventListener('pointerdown',e=>{if(e.button!==0||!e.isPrimary||!canStart()||drag)return;drag={id:e.pointerId,x:e.clientX,y:e.clientY,moved:false};row.setPointerCapture?.(e.pointerId);window.addEventListener('keydown',key,true);window.addEventListener('blur',stop);window.addEventListener('pointerdown',right,true);});
 row.addEventListener('pointermove',e=>{if(drag?.id!==e.pointerId)return;if(!drag.moved&&Math.hypot(e.clientX-drag.x,e.clientY-drag.y)<7)return;if(!drag.moved){drag.moved=true;row.classList.add('dragging');ghost=el('div','rw-node-drag-ghost',label);document.body.append(ghost);}ghost.style.left=(e.clientX+12)+'px';ghost.style.top=(e.clientY+12)+'px';ghost.classList.toggle('valid',!!dropPoint(e.clientX,e.clientY));});
 row.addEventListener('pointerup',e=>{if(drag?.id!==e.pointerId)return;const moved=drag.moved;const point=moved&&canStart()?dropPoint(e.clientX,e.clientY):null;if(moved)suppressUntil=performance.now()+400;stop();if(point)onDrop(point);});
 for(const type of ['pointercancel','lostpointercapture'])row.addEventListener(type,stop);
 for(const type of ['click','dblclick'])row.addEventListener(type,e=>{if(performance.now()<suppressUntil){e.preventDefault();e.stopImmediatePropagation();}},{capture:true});
 return stop;
}
