/** SC-6 SVG adapter: local gesture preview; one guarded commit through the graph session. */
import {gizmoLayout,profileLayout,metricProjection,profileProjection,dragValue,gizmoParameterText} from './semantic_gizmo_math.js';
const NS='http://www.w3.org/2000/svg';
const svg=(name,attrs={})=>{const el=document.createElementNS(NS,name);for(const [k,v] of Object.entries(attrs))el.setAttribute(k,String(v));return el;};
const sameRect=(a,b)=>a&&b&&['x','y','w','h'].every(k=>a[k]===b[k]);
export function createSemanticGizmoOverlay({getContext,commit,onGesture=()=>{}}){
 const element=svg('svg',{class:'rw-image-crop-overlay rw-sc-gizmo-overlay',tabindex:'-1','aria-label':'Semantic handles. Drag local parameter, Shift snaps, Escape cancels. Use Inspector for numeric or linked parameters.'});
 let view=null,drag=null,projection=null,layout=null,context=null,frame=null;
 function queueRender(){if(frame!==null)return;frame=requestAnimationFrame(()=>{frame=null;render();});}
 function clearFrame(){if(frame!==null){cancelAnimationFrame(frame);frame=null;}}
 function text(x,y,label,cls='rw-sc-gizmo-label'){const n=svg('text',{x,y,class:cls});n.textContent=label;element.append(n);return n;}
 function render(){element.replaceChildren();if(!view)return;const ctx=drag?{...drag.ctx,values:{...drag.ctx.values,[drag.handle.key]:drag.value}}:getContext();context=ctx;if(!ctx)return;
  layout=ctx.kind==='profile'?profileLayout(ctx):gizmoLayout(ctx);if(!layout)return;
  if(ctx.kind==='profile'){
   const W=element.clientWidth,H=element.clientHeight;if(W<180||H<160)return;const w=Math.min(W-24,380),h=Math.min(H-66,160),rect={x:22,y:H-h-24,w:w-24,h:h-10};
   projection=drag?.projection??profileProjection(rect,layout.bounds);element.append(svg('rect',{x:8,y:H-h-52,width:w+8,height:h+44,rx:2,class:'rw-sc-gizmo-panel'}));
   const a=projection.toScreen([0,0]);if(a[1]>=rect.y&&a[1]<=rect.y+rect.h)element.append(svg('line',{x1:rect.x,y1:a[1],x2:rect.x+rect.w,y2:a[1],class:'rw-sc-gizmo-axis'}));if(a[0]>=rect.x&&a[0]<=rect.x+rect.w)element.append(svg('line',{x1:a[0],y1:rect.y,x2:a[0],y2:rect.y+rect.h,class:'rw-sc-gizmo-axis'}));text(16,H-h-35,'SECTION · distance / height (mm)');
  }else projection=drag?.projection??metricProjection(view,ctx.tile);
  if(!projection)return;
  for(const g of layout.guides){const p=g.points.map(projection.toScreen);if(!p.every(q=>q.every(Number.isFinite)))continue;element.append(svg(g.closed?'polygon':'polyline',{points:p.map(q=>q.join(',')).join(' '),class:'rw-sc-gizmo-guide'}));}
  const placed=[];for(const h of layout.handles){const [ax,ay]=projection.toScreen(h.p);if(!Number.isFinite(ax)||!Number.isFinite(ay))continue;let x=ax,y=ay;const free=(a,b)=>placed.every(p=>Math.hypot(p[0]-a,p[1]-b)>=20);if(!free(x,y)){for(let i=0;i<24;i++){const a=i*Math.PI/4,r=22*(1+Math.floor(i/8)),nx=ax+r*Math.cos(a),ny=ay+r*Math.sin(a);if(free(nx,ny)&&nx>=9&&ny>=9&&nx<=element.clientWidth-9&&ny<=element.clientHeight-9){x=nx;y=ny;break;}}}placed.push([x,y]);if(x!==ax||y!==ay)element.append(svg('line',{x1:ax,y1:ay,x2:x,y2:y,class:'rw-sc-gizmo-axis'}));const group=svg('g',{class:'rw-sc-gizmo-marker'+(h.locked?' locked':'')+(drag?.handle.id===h.id?' active':''),'data-gizmo':h.id});const label=gizmoParameterText(ctx,h.key,ctx.values[h.key])+(h.component===undefined?'':h.component===0?' · X':' · Y')+(h.locked?' · linked (edit Inspector)':'');const title=svg('title');title.textContent=label;group.append(title,svg('circle',{cx:x,cy:y,r:9,class:'rw-sc-gizmo-hit'}));
   if(h.mode==='angle')group.append(svg('path',{d:`M${x} ${y-5}L${x+5} ${y}L${x} ${y+5}L${x-5} ${y}Z`,class:'rw-sc-gizmo-handle'}));else if(h.mode==='axis')group.append(svg('rect',{x:x-4,y:y-4,width:8,height:8,class:'rw-sc-gizmo-handle'}));else group.append(svg('circle',{cx:x,cy:y,r:4,class:'rw-sc-gizmo-handle'}));element.append(group);
  }
  text(12,18,drag?`${gizmoParameterText(ctx,drag.handle.key,drag.value)} · ${drag.valid?'release to apply':'invalid · release cancels'}`:(ctx.kind==='array'&&['linear','rectangular','staggered'].includes(ctx.name)?'DIRECT · translation lattice (relative to source)':'DIRECT · semantic guides · Shift snap / Esc cancel'));
 }
 function update(rect){if(!rect){stop(true);clearFrame();view=null;element.replaceChildren();return;}if(drag&&!sameRect(view,rect))stop(true);view={...rect};render();}
 function pixel(e){const b=element.getBoundingClientRect();return [e.clientX-b.left,e.clientY-b.top];}
 function move(e){if(!drag||drag.id!==e.pointerId)return;const c=getContext();if(!c||c.doc!==drag.ctx.doc||c.id!==drag.ctx.id||(e.buttons&2)){stop(true);return;}const xy=pixel(e);if(Math.hypot(xy[0]-drag.pixelStart[0],xy[1]-drag.pixelStart[1])>=7)drag.moved=true;
  if(!drag.moved)return;const p=drag.projection.toMetric(xy),anchor=drag.handle.p;const v=dragValue(drag.ctx,drag.handle,anchor,[anchor[0]+p[0]-drag.start[0],anchor[1]+p[1]-drag.start[1]],e.shiftKey);drag.valid=v!==null;if(drag.valid)drag.value=v;queueRender();}
 function stop(cancel){if(!drag)return;const d=drag;drag=null;clearFrame();if(element.hasPointerCapture?.(d.id))element.releasePointerCapture(d.id);onGesture(false);const c=getContext();if(!cancel&&d.valid&&d.moved&&c?.doc===d.ctx.doc&&c.id===d.ctx.id&&JSON.stringify(d.value)!==JSON.stringify(d.ctx.values[d.handle.key]))commit(d.ctx,d.handle,d.value);render();}
 element.addEventListener('pointerdown',e=>{if(drag&&e.button===2){e.preventDefault();e.stopPropagation();stop(true);return;}if(e.button!==0||drag||!view||!projection)return;const target=e.target.closest?.('[data-gizmo]'),h=layout?.handles.find(h=>h.id===target?.dataset.gizmo),c=getContext();if(!h||h.locked||!c||context?.doc!==c.doc||context.id!==c.id)return;e.preventDefault();e.stopPropagation();element.focus({preventScroll:true});drag={id:e.pointerId,ctx:c,handle:h,projection,start:projection.toMetric(pixel(e)),pixelStart:pixel(e),value:c.values[h.key],valid:true,moved:false};element.setPointerCapture(e.pointerId);onGesture(true);render();});
 element.addEventListener('pointermove',e=>{if(drag?.id===e.pointerId){e.preventDefault();e.stopPropagation();move(e);}});
 element.addEventListener('pointerup',e=>{if(drag?.id===e.pointerId){e.preventDefault();e.stopPropagation();const [x,y]=pixel(e);if(e.button!==0||x<0||y<0||x>element.clientWidth||y>element.clientHeight){stop(true);return;}move(e);stop(false);}});
 element.addEventListener('contextmenu',e=>{if(drag){e.preventDefault();e.stopPropagation();stop(true);}});
 element.addEventListener('pointercancel',e=>{if(drag?.id===e.pointerId)stop(true);});element.addEventListener('lostpointercapture',e=>{if(drag?.id===e.pointerId)stop(true);});
 element.addEventListener('keydown',e=>{if(drag&&e.key==='Escape'){e.preventDefault();e.stopPropagation();stop(true);}});element.addEventListener('blur',()=>stop(true));
 element.addEventListener('wheel',e=>{if(drag){e.preventDefault();e.stopPropagation();}},{passive:false});
 return {element,update,refresh:render,cancelGesture:()=>stop(true),get dragging(){return !!drag;}};
}
