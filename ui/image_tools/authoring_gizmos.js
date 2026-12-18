/** UI-only manipulations: exact parameters remain the authority. */
const clamp=(v,lo,hi)=>Math.max(lo,Math.min(hi,v));
const ns='http://www.w3.org/2000/svg';
export function angleDelta(base,start,current,snap=false){let a=((base+(current-start)*180/Math.PI+540)%360+360)%360-180;return clamp(Math.round(a/(snap?15:.1))*(snap?15:.1),-180,180);}
export function createRotateOverlay({getAngle,onChange,onConfirm,isPanGesture}){
 const element=document.createElementNS(ns,'svg');element.setAttribute('class','rw-image-crop-overlay');element.setAttribute('aria-label','Rotate: drag square handle; Shift snaps 15 degrees');let view=null,drag=null;
 function update(rect){if(drag&&!rect)return;view=rect;element.style.display=rect?'':'none';if(!rect){element.replaceChildren();return;}const angle=getAngle();if(!Number.isFinite(angle)){element.replaceChildren();return;}const {x,y,w,h}=rect,cx=x+w/2,cy=y+h/2;const a=angle*Math.PI/180,rad=Math.min(w,h)*.42,rx=cx+Math.sin(a)*rad,ry=cy-Math.cos(a)*rad;
 element.innerHTML=`<rect class="rw-crop-guide" x="${x}" y="${y}" width="${w}" height="${h}"/><rect class="rw-it-rotate-frame" x="${x}" y="${y}" width="${w}" height="${h}" transform="rotate(${angle} ${cx} ${cy})"/><circle class="rw-crop-guide" cx="${cx}" cy="${cy}" r="${rad}"/><path class="rw-crop-guide" d="M${cx-6} ${cy}h12 M${cx} ${cy-6}v12 M${cx} ${cy}L${rx} ${ry}"/><rect class="rw-crop-handle" data-rotate="1" x="${rx-5}" y="${ry-5}" width="10" height="10"/><text class="rw-crop-dimensions" x="${cx}" y="${cy+20}" text-anchor="middle">${angle.toFixed(1)}°</text>`;
 }
 function pointerAngle(e,v){const b=element.getBoundingClientRect();return Math.atan2(e.clientY-b.top-v.y-v.h/2,e.clientX-b.left-v.x-v.w/2);}
 function stop(cancel){if(!drag)return;const d=drag;drag=null;if(cancel)onChange(d.base);if(element.hasPointerCapture?.(d.id))element.releasePointerCapture(d.id);}
 element.addEventListener('pointerdown',e=>{if(e.button===2){e.preventDefault();e.stopPropagation();if(drag)stop(true);else onConfirm();return;}if(e.button!==0||!view||!e.target.dataset.rotate||isPanGesture())return;const base=getAngle();if(!Number.isFinite(base))return;e.preventDefault();e.stopPropagation();drag={id:e.pointerId,base,start:pointerAngle(e,view),view:{...view}};element.setPointerCapture(e.pointerId);});
 element.addEventListener('pointermove',e=>{if(drag?.id!==e.pointerId)return;e.stopPropagation();onChange(angleDelta(drag.base,drag.start,pointerAngle(e,drag.view),e.shiftKey));});
 element.addEventListener('pointerup',e=>{if(drag?.id===e.pointerId){e.stopPropagation();stop(false);}});element.addEventListener('pointercancel',()=>stop(true));element.addEventListener('lostpointercapture',()=>stop(true));element.addEventListener('contextmenu',e=>e.preventDefault());
 return {element,update,get dragging(){return !!drag;},cancelGesture:()=>stop(true)};
}
export function createCurveEditor(get,onChange){
 const svg=document.createElementNS(ns,'svg');svg.setAttribute('viewBox','0 0 240 160');svg.setAttribute('class','rw-it-curve');svg.setAttribute('aria-label','Curve: five fixed input positions, drag output values');let drag=null;
 function draw(){const op=get();if(!op)return;const pts=Array.from({length:5},(_,i)=>[10+55*i,150-140*clamp(Number(op['y'+i])||0,0,1)]);svg.innerHTML=`<path class="rw-it-curve-grid" d="M10 10H230V150H10Z M65 10V150 M120 10V150 M175 10V150 M10 45H230 M10 80H230 M10 115H230 M10 150L230 10"/><polyline class="rw-it-curve-line" points="${pts.map(p=>p.join(',')).join(' ')}"/>`+pts.map(([x,y],i)=>`<rect class="rw-it-curve-point" data-point="${i}" x="${x-4}" y="${y-4}" width="8" height="8"/>`).join('');}
 function move(e){const matrix=svg.getScreenCTM();if(!matrix)return;const p=new DOMPoint(e.clientX,e.clientY).matrixTransform(matrix.inverse());onChange('y'+drag.index,Math.round(clamp((150-p.y)/140,0,1)*1000)/1000);draw();}
 svg.addEventListener('pointerdown',e=>{if(e.button!==0||e.target.dataset.point==null)return;drag={id:e.pointerId,index:Number(e.target.dataset.point),base:get()['y'+e.target.dataset.point]};svg.setPointerCapture(e.pointerId);e.preventDefault();});
 svg.addEventListener('pointermove',e=>{if(drag?.id===e.pointerId)move(e);});
 function stop(cancel){if(!drag)return;const d=drag;drag=null;if(cancel){onChange('y'+d.index,d.base);draw();}if(svg.hasPointerCapture?.(d.id))svg.releasePointerCapture(d.id);}
 svg.addEventListener('pointerup',e=>{if(drag?.id===e.pointerId)stop(false);});svg.addEventListener('pointercancel',()=>stop(true));svg.addEventListener('lostpointercapture',()=>stop(true));draw();return {element:svg,draw};
}
