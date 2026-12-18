// Construction View navigation via shared canvas gesture controller.
// No dependency on object geometry or WebGL camera.
import {clamp,zoomAtPoint} from './construction_geometry.js';
import {attachCanvasGestures} from './canvas_gestures.js';
export function attachConstructionNavigation(root,body,{onZoom,onResize,onContext}={}){
 let zoom=1; // Dock Host owns the pane resize grip and persistent height.
 let panningStart=null;
 const nav=attachCanvasGestures(body,{
  onWheel:(delta,e)=>{const next=clamp(zoom*Math.exp(-delta*.00135),.35,2.5);const rect=body.getBoundingClientRect(),mx=e.clientX-rect.left,my=e.clientY-rect.top;
   const [left,top]=zoomAtPoint(zoom,next,mx,my,body.scrollLeft,body.scrollTop);zoom=next;onZoom?.(zoom);body.scrollLeft=left;body.scrollTop=top;},
  onPan:(dx,dy)=>{if(!panningStart){panningStart={left:body.scrollLeft,top:body.scrollTop};body.classList.add('construction-panning')}body.scrollLeft=panningStart.left-dx;body.scrollTop=panningStart.top-dy;},
  onPanEnd:()=>{panningStart=null;body.classList.remove('construction-panning');},onContext:e=>onContext?.(e)
 });
 return {getZoom:()=>zoom,setZoom(value){zoom=clamp(value,.35,2.5);onZoom?.(zoom)},dispose:nav.dispose};
}
