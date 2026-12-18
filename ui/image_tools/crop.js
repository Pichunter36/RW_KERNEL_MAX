/** Crop overlay works in source pixel coordinates; never transforms image pixels. */
const clamp=(v,lo,hi)=>Math.max(lo,Math.min(hi,v));
export function dragCrop(base,handle,dx,dy,width,height,{square=false,symmetric=false}={}){
 dx=Math.round(dx);dy=Math.round(dy);
 if(handle==='move')return {...base,x:clamp(base.x+dx,0,width-base.width),y:clamp(base.y+dy,0,height-base.height)};
 let l=base.x,r=l+base.width,t=base.y,b=t+base.height;
 if(handle.includes('w')){l=clamp(l+dx,0,r-1);if(symmetric){r=clamp(r-(l-base.x),l+1,width);l=clamp(2*base.x+base.width-r,0,r-1);}}
 if(handle.includes('e')){r=clamp(r+dx,l+1,width);if(symmetric){l=clamp(base.x-(r-base.x-base.width),0,r-1);r=clamp(2*base.x+base.width-l,l+1,width);}}
 if(handle.includes('n')){t=clamp(t+dy,0,b-1);if(symmetric){b=clamp(b-(t-base.y),t+1,height);t=clamp(2*base.y+base.height-b,0,b-1);}}
 if(handle.includes('s')){b=clamp(b+dy,t+1,height);if(symmetric){t=clamp(base.y-(b-base.y-base.height),0,b-1);b=clamp(2*base.y+base.height-t,t+1,height);}}
 // Shift preserves starting aspect on corner gestures, snapped to integer pixels.
 if(square&&!symmetric&&handle.length===2){const ratio=base.width/base.height,anchorX=handle.includes('w')?base.x+base.width:base.x,anchorY=handle.includes('n')?base.y+base.height:base.y;
  const maxW=handle.includes('w')?anchorX:width-anchorX,maxH=handle.includes('n')?anchorY:height-anchorY;
  const w=Math.max(1,Math.min(maxW,Math.floor(maxH*ratio)||1,Math.round(Math.abs(r-l)))),h=clamp(Math.round(w/ratio),1,maxH);
  l=handle.includes('w')?anchorX-w:anchorX;r=l+w;t=handle.includes('n')?anchorY-h:anchorY;b=t+h;
 }
 return {kind:'crop',x:l,y:t,width:r-l,height:b-t};
}
const handles=['nw','n','ne','w','e','sw','s','se'];
export function createCropOverlay({getCrop,onChange,onConfirm=()=>{},isPanGesture=()=>false}){
 const element=document.createElementNS('http://www.w3.org/2000/svg','svg');element.setAttribute('class','rw-image-crop-overlay');element.setAttribute('aria-label','Crop frame: drag handles or move selection');
 let view=null,drag=null;
 function update(rect){if(drag&&!rect)return;view=rect;element.style.display=rect?'':'none';if(!rect){element.replaceChildren();return;}const op=getCrop();if(!op){element.replaceChildren();return;}
  const {x,y,w,h,imageWidth,imageHeight}=rect,sx=w/imageWidth,sy=h/imageHeight,l=x+op.x*sx,t=y+op.y*sy,r=l+op.width*sx,b=t+op.height*sy;
  if(![l,t,r,b].every(Number.isFinite)||r<=l||b<=t){element.replaceChildren();return;}
  const coords=[[l,t],[(l+r)/2,t],[r,t],[l,(t+b)/2],[r,(t+b)/2],[l,b],[(l+r)/2,b],[r,b]];
  element.innerHTML=`<rect class="rw-crop-hit" data-handle="new" x="${x}" y="${y}" width="${w}" height="${h}"/><path class="rw-crop-shade" d="M${x} ${y}H${x+w}V${y+h}H${x}Z M${l} ${t}H${r}V${b}H${l}Z" fill-rule="evenodd"/><rect class="rw-crop-frame" data-handle="move" x="${l}" y="${t}" width="${r-l}" height="${b-t}"/><path class="rw-crop-guide" d="M${l+(r-l)/3} ${t}V${b} M${l+2*(r-l)/3} ${t}V${b} M${l} ${t+(b-t)/3}H${r} M${l} ${t+2*(b-t)/3}H${r}"/>`+coords.map(([a,c],i)=>`<rect class="rw-crop-handle" data-handle="${handles[i]}" x="${a-4}" y="${c-4}" width="8" height="8"/>`).join('')+`<text class="rw-crop-dimensions" x="${(l+r)/2}" y="${t-8}" text-anchor="middle">${op.width} × ${op.height}</text>`;
 }
 function stop(cancel){if(!drag)return;const d=drag;drag=null;if(cancel)onChange(d.base);if(element.hasPointerCapture?.(d.id))element.releasePointerCapture(d.id);}
 element.addEventListener('pointerdown',e=>{if(e.button===2){e.preventDefault();e.stopPropagation();if(drag)stop(true);else onConfirm();return;}const handle=e.target.dataset.handle;if(e.button!==0||!view||!handle||isPanGesture())return;e.preventDefault();e.stopPropagation();const base=getCrop();if(!base)return;const bounds=element.getBoundingClientRect();const start={x:clamp(Math.round((e.clientX-bounds.left-view.x)*view.imageWidth/view.w),0,view.imageWidth-1),y:clamp(Math.round((e.clientY-bounds.top-view.y)*view.imageHeight/view.h),0,view.imageHeight-1)};drag={id:e.pointerId,x:e.clientX,y:e.clientY,handle,base:{...base},view:{...view},start};element.setPointerCapture(e.pointerId);if(handle==='new')onChange({kind:'crop',x:start.x,y:start.y,width:1,height:1});});
 element.addEventListener('pointermove',e=>{if(drag?.id!==e.pointerId)return;e.stopPropagation();const d=drag;if(d.handle==='new'){const x=clamp(d.start.x+Math.round((e.clientX-d.x)*d.view.imageWidth/d.view.w),0,d.view.imageWidth-1),y=clamp(d.start.y+Math.round((e.clientY-d.y)*d.view.imageHeight/d.view.h),0,d.view.imageHeight-1);onChange({kind:'crop',x:Math.min(d.start.x,x),y:Math.min(d.start.y,y),width:Math.abs(x-d.start.x)+1,height:Math.abs(y-d.start.y)+1});return;}onChange(dragCrop(d.base,d.handle,(e.clientX-d.x)*d.view.imageWidth/d.view.w,(e.clientY-d.y)*d.view.imageHeight/d.view.h,d.view.imageWidth,d.view.imageHeight,{square:e.shiftKey,symmetric:e.altKey}));});
 element.addEventListener('pointerup',e=>{if(drag?.id===e.pointerId){e.stopPropagation();stop(false);}});element.addEventListener('pointercancel',()=>stop(true));element.addEventListener('lostpointercapture',()=>stop(true));element.addEventListener('contextmenu',e=>e.preventDefault());
 return {element,update,get dragging(){return !!drag;},cancelGesture:()=>stop(true)};
}
