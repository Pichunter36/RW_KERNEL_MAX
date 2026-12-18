// Numeric label scrubbing. One committed change per gesture; typing remains accessible.
export function scrubValue(start,delta,{step=0.1,min=-Infinity,max=Infinity,shift=false,ctrl=false}={}){
 const factor=shift?.1:ctrl?10:1;const candidate=start+delta*step*factor;
 const precision=Math.min(8,Math.max(0,Math.ceil(-Math.log10(step||1))+2));
 return Number(Math.min(max,Math.max(min,candidate)).toFixed(precision));
}
export function attachNumericScrub(root,{onBegin,onPreview,onCommit,onCancel}={}){
 const onDown=e=>{const label=e.target.closest('.rw-graph-field, .construction-param, .field, [data-scrub-label], .rw-param-node-summary');if(!label||e.button!==0||e.target.closest('input,button,select,textarea'))return;
  const input=label.querySelector('input[type="number"]');if(!input||input.disabled)return;
  e.preventDefault();const initial=Number(input.value);if(!Number.isFinite(initial))return;
  const step=Number(input.step)>0?Number(input.step):0.1,min=input.min===''?-Infinity:Number(input.min),max=input.max===''?Infinity:Number(input.max),origin=e.clientX;
  const context=onBegin?.({label,input,initial});
  label.setPointerCapture(e.pointerId);label.classList.add('rw-scrubbing');let moved=false;
  const move=ev=>{if(Math.abs(ev.clientX-origin)>2)moved=true;if(moved){
   const value=scrubValue(initial,ev.clientX-origin,{step,min,max,shift:ev.shiftKey,ctrl:ev.ctrlKey});
   input.value=String(value);onPreview?.({context,label,input,initial,value});
  }};
  const end=ev=>{label.removeEventListener('pointermove',move);label.removeEventListener('pointerup',end);label.removeEventListener('pointercancel',end);label.classList.remove('rw-scrubbing');if(ev.type==='pointercancel'||!moved||Number(input.value)===initial){input.value=String(initial);onCancel?.({context,label,input,initial,moved});return;}const value=Number(input.value);if(onCommit?.({context,label,input,initial,value})===true)return;input.dispatchEvent(new Event('change',{bubbles:true}));};
  label.addEventListener('pointermove',move);label.addEventListener('pointerup',end);label.addEventListener('pointercancel',end);
 };
 root.addEventListener('pointerdown',onDown);
 return ()=>root.removeEventListener('pointerdown',onDown);
}

/** Shared Inspector label gesture. Preview is disposable, commit is one change.
 * Bound to the label only; never intercept typing or adjacent controls. */
export function bindNumericLabelScrub(label,input,{step=Number(input.step)||.1,min=input.min===''?-Infinity:Number(input.min),max=input.max===''?Infinity:Number(input.max),integer=false,onPreview=()=>{},onCommit=()=>input.dispatchEvent(new Event('change',{bubbles:true})),onCancel=()=>{}}={}){
 if(!Number.isFinite(step)||step<=0)step=.1;
 let drag=null;label.classList.add('rw-numeric-scrub-label');label.title=(label.textContent||input.getAttribute('aria-label')||'Value')+' · Drag to adjust · Shift fine · Ctrl coarse · Esc cancel';
 const show=v=>{input.value=String(v);onPreview(v);};
 function end(cancel=false){if(!drag)return;const d=drag;drag=null;label.classList.remove('rw-scrubbing');if(label.hasPointerCapture(d.id))label.releasePointerCapture(d.id);if(cancel||!d.moved){input.value=String(d.value);onCancel(d.value);return;}if(Number(input.value)!==d.value)onCommit(Number(input.value));}
 label.addEventListener('pointerdown',e=>{if(drag&&e.button===2){e.preventDefault();end(true);return;}if(e.button!==0||input.disabled||!Number.isFinite(input.valueAsNumber))return;e.preventDefault();label.focus();drag={id:e.pointerId,x:e.clientX,value:input.valueAsNumber,moved:false};label.setPointerCapture(e.pointerId);label.classList.add('rw-scrubbing');});
 label.tabIndex=0;label.addEventListener('pointermove',e=>{if(drag?.id!==e.pointerId)return;if(Math.abs(e.clientX-drag.x)>2)drag.moved=true;if(!drag.moved)return;let v=scrubValue(drag.value,e.clientX-drag.x,{step,min,max,shift:e.shiftKey,ctrl:e.ctrlKey});if(integer){const base=Number.isFinite(min)?min:0,increment=Math.max(1,step);v=Math.max(min,Math.min(max,Math.round(base+Math.round((v-base)/increment)*increment)));}show(v);});
 label.addEventListener('pointerup',e=>{if(drag?.id===e.pointerId)end();});label.addEventListener('pointercancel',()=>end(true));label.addEventListener('lostpointercapture',()=>end(true));label.addEventListener('contextmenu',e=>{if(drag){e.preventDefault();end(true);}});label.addEventListener('keydown',e=>{if(e.key==='Escape'&&drag){e.preventDefault();e.stopPropagation();end(true);}});
 return ()=>end(true);
}
