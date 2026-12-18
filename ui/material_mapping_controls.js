/** S199: graphical authoring of the existing canonical UV tuple. No resource or GPU authority. */
const clamp=(v,min,max)=>Math.min(max,Math.max(min,v));
const rounded=(v,places)=>Number(v.toFixed(places))||0;
export function mappingFromPointer(kind,uv,rect,x,y,{shift=false}={}){
 if(!['rotation','offset'].includes(kind)||![rect.left,rect.top,rect.width,rect.height,x,y].every(Number.isFinite)||rect.width<=0||rect.height<=0)return null;
 const u=2*(x-rect.left)/rect.width-1,v=1-2*(y-rect.top)/rect.height;
 if(kind==='rotation'){
  if(Math.hypot(u,v)<.12)return null; // undefined angle at the pivot
  const deg=Math.atan2(u,v)*180/Math.PI; // clockwise dial, value is canonical rotationDeg
  return {...uv,rotationDeg:shift?clamp(Math.round(deg/15)*15,-180,180):rounded(deg,1)};
 }
 // Pad axes: right = +U, up = +V. One full half-span = one texture cycle.
 return {...uv,offsetU:rounded(clamp(u,-1,1),shift?1:2),offsetV:rounded(clamp(v,-1,1),shift?1:2)};
}
export function mappingFromKey(kind,uv,key,shift=false){
 if(!['rotation','offset'].includes(kind))return null;
 if(key==='Home')return kind==='rotation'?{...uv,rotationDeg:0}:{...uv,offsetU:0,offsetV:0};
 const dirs={ArrowLeft:[-1,0],ArrowRight:[1,0],ArrowUp:[0,1],ArrowDown:[0,-1]};if(!Object.hasOwn(dirs,key))return null;const dir=dirs[key];
 if(kind==='rotation')return {...uv,rotationDeg:rounded(clamp(uv.rotationDeg+(dir[0]||dir[1])*(shift?15:1),-180,180),3)};
 return {...uv,offsetU:rounded(clamp(uv.offsetU+dir[0]*(shift?.1:.01),-1,1),6),offsetV:rounded(clamp(uv.offsetV+dir[1]*(shift?.1:.01),-1,1),6)};
}
export function wireMappingSurface({control,kind,value,gesture,guard,operation,display}){
 let drag=null;
 const sample=e=>mappingFromPointer(kind,value,control.getBoundingClientRect(),e.clientX,e.clientY,{shift:e.shiftKey});
 const release=id=>{if(control.hasPointerCapture?.(id))control.releasePointerCapture(id);};
 const abort=()=>{if(!drag)return;const {id,token}=drag;drag=null;const owned=gesture.cancel(token);release(id);if(owned)display(value);};
 const update=e=>{if(!drag||e.pointerId!==drag.id)return;const next=sample(e);if(!next)return;
  if(gesture.update('texture',operation(next),drag.token)){drag.next=next;display(next);}else{const id=drag.id;drag=null;release(id);if(!gesture.active)display(value);}
 };
 control.addEventListener('pointerdown',e=>{
  if(control.disabled||e.button!==0||e.isPrimary===false||drag)return;
  e.preventDefault();control.focus();const valid=guard();if(!valid())return;
  const next=sample(e);if(!next)return;
  const token=gesture.begin('texture',operation(value),valid);drag={id:e.pointerId,token,next:value};
  try{control.setPointerCapture(e.pointerId);}catch{abort();return;}
  update(e);
 });
 control.addEventListener('pointermove',update);
 control.addEventListener('pointerup',e=>{if(drag?.id!==e.pointerId)return;update(e);if(!drag)return;const {id,token,next}=drag;drag=null;release(id);if(!gesture.finish('texture',operation(next),token))display(value);});
 for(const event of ['pointercancel','lostpointercapture'])control.addEventListener(event,e=>{if(drag?.id===e.pointerId)abort();});
 control.addEventListener('blur',abort);
 control.addEventListener('keydown',e=>{
  if(e.key==='Escape'&&drag){e.preventDefault();e.stopPropagation();abort();return;}
  if(control.disabled||drag||e.repeat)return;
  const next=mappingFromKey(kind,value,e.key,e.shiftKey);if(!next)return;
  e.preventDefault();const valid=guard();if(!valid())return;
  const token=gesture.begin('texture',operation(value),valid);
  if(gesture.update('texture',operation(next),token)){display(next);if(!gesture.finish('texture',operation(next),token))display(value);}
 });
}
const NS='http://www.w3.org/2000/svg';
const svg=(tag,attrs={})=>{const n=document.createElementNS(NS,tag);for(const [k,v] of Object.entries(attrs))n.setAttribute(k,String(v));return n;};
export function createMappingControls({value,gesture,guard,operation,onDisplay,enabled}){
 const root=document.createElement('div');root.className='mp-mapping-controls';
 function surface(label,description){
  const group=document.createElement('div');group.className='mp-mapping-group';
  const title=document.createElement('span');title.className='mp-mapping-label';title.textContent=label;
  const control=document.createElement('button');control.type='button';control.className='mp-mapping-surface';control.disabled=!enabled;control.title=description;control.setAttribute('aria-label',description);
  const drawing=svg('svg',{viewBox:'0 0 100 100','aria-hidden':'true'});control.append(drawing);
  const readout=document.createElement('span');readout.className='mp-mapping-readout';group.append(title,control,readout);root.append(group);
  return {control,drawing,readout};
 }
 const dial=surface('ROTATION','Rotation dial · clockwise positive · Shift snap 15° · arrows / Home');
 const pad=surface('UV OFFSET','UV offset pad · U right / V up · Shift snap 0.1 cycle · arrows / Home');
 dial.drawing.append(svg('circle',{cx:50,cy:50,r:42,class:'mp-mapping-grid'}));
 for(let i=0;i<24;i++){const a=i*Math.PI/12,r=i%6===0?35:39;dial.drawing.append(svg('line',{x1:50+Math.sin(a)*r,y1:50-Math.cos(a)*r,x2:50+Math.sin(a)*42,y2:50-Math.cos(a)*42,class:'mp-mapping-grid'}));}
 const needle=svg('line',{x1:50,y1:50,x2:50,y2:14,class:'mp-mapping-accent'}),pivot=svg('rect',{x:47,y:47,width:6,height:6,class:'mp-mapping-marker'});dial.drawing.append(needle,pivot);
 // The entire pad surface is the coordinate domain (including edge values).
 for(const i of [25,50,75])pad.drawing.append(svg('path',{d:`M${i} 0V100M0 ${i}H100`,class:i===50?'mp-mapping-axis':'mp-mapping-grid'}));
 const marker=svg('rect',{width:6,height:6,class:'mp-mapping-marker'});pad.drawing.append(marker);
 function paint(uv){
  const a=uv.rotationDeg*Math.PI/180;needle.setAttribute('x2',String(50+36*Math.sin(a)));needle.setAttribute('y2',String(50-36*Math.cos(a)));
  marker.setAttribute('x',String(clamp((uv.offsetU+1)*50-3,0,94)));marker.setAttribute('y',String(clamp((1-uv.offsetV)*50-3,0,94)));
  dial.readout.textContent=`${uv.rotationDeg}°`;pad.readout.textContent=`${uv.offsetU} / ${uv.offsetV}`;
  dial.control.setAttribute('aria-label',`${dial.control.title} · ${uv.rotationDeg}°`);pad.control.setAttribute('aria-label',`${pad.control.title} · U ${uv.offsetU}, V ${uv.offsetV}`);
 }
 const display=uv=>{paint(uv);onDisplay(uv);};paint(value);
 if(enabled)for(const [kind,{control}] of [['rotation',dial],['offset',pad]])wireMappingSurface({control,kind,value,gesture,guard,operation,display});
 return {root,paint};
}
