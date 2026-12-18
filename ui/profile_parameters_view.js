// Parameter name scrubs the actual canonical value; U/V Bind uses its own picker.
// No pointer drag-to-bind on this panel. Exactly one Document Command on release.
import {formatReadout} from './profile_binding_model.js';
import {scrubParameterValue} from './twved_parameter_scrub.js';
export function createProfileParametersView(symbols,{onChange=()=>{},onScrubPreview=()=>true,onScrubCommit=()=>{},onScrubCancel=()=>{},busy=false}={}){
 const root=document.createElement('section');root.className='rw-visual-parameters';root.setAttribute('aria-label','Connected parameters');
 const title=document.createElement('div');title.className='rw-visual-section-title';
 title.textContent='PARAMETERS';const count=document.createElement('span');count.textContent=`${symbols.filter(s=>s.connected).length} CONNECTED`;title.append(count);root.append(title);
 if(!symbols.length){const hint=document.createElement('p');hint.className='rw-visual-help';hint.textContent='Connect Parameter Nodes to Profile 2D in Construction.';root.append(hint)}
 for(const symbol of symbols){
  const row=document.createElement('div');row.className='rw-visual-param-row';
  const type=symbol.type;
  const isNumeric=['length','angle','scalar','integer'].includes(type);
  const isEditable=symbol.connected&&symbol.editable===true&&!!symbol.parameterUid&&isNumeric&&typeof symbol.value==='number'&&Number.isFinite(symbol.value);
  const label=document.createElement('button');label.type='button';label.className='rw-visual-param';
  label.disabled=!isEditable||busy;
  label.title=isEditable?'Drag left/right to adjust value · Shift fine · Alt coarse; exact value in adjacent field':'Read-only or disconnected parameter';
  label.setAttribute('aria-label',`${symbol.name}: drag horizontally to change parameter`);
  const name=document.createElement('strong');name.textContent=symbol.name;label.append(name);row.append(label);
  let input=null;
  if(isEditable){
   input=document.createElement('input');input.type='number';input.step=type==='integer'?'1':'any';
   input.className='rw-visual-param-input';input.value=String(symbol.value);
   if(symbol.min!=null)input.min=String(symbol.min);if(symbol.max!=null)input.max=String(symbol.max);
   input.disabled=busy;input.setAttribute('aria-label',`Edit ${symbol.name} parameter${type==='length'?' in millimeters':type==='angle'?' in degrees':''}`);
   input.title='Enter or leave field to commit one Document Command';
   input.addEventListener('pointerdown',e=>e.stopPropagation());
   input.addEventListener('change',()=>{if(input.value.trim()===String(symbol.value))return;onChange(symbol,input.value,input)});
   input.addEventListener('keydown',e=>{e.stopPropagation();if(e.key==='Enter'){e.preventDefault();input.blur()}else if(e.key==='Escape'){e.preventDefault();input.value=String(symbol.value);input.blur()}});
   row.append(input);
   let session=null;
   label.addEventListener('pointerdown',e=>{if(e.button!==0||session)return;e.preventDefault();session={id:e.pointerId,x:e.clientX,start:Number(symbol.value),value:Number(symbol.value),moved:false};label.setPointerCapture(e.pointerId)});
   label.addEventListener('pointermove',e=>{if(!session||e.pointerId!==session.id)return;
    if(Math.abs(e.clientX-session.x)>=3)session.moved=true;
    if(!session.moved)return;
    const value=scrubParameterValue(symbol,session.start,e.clientX-session.x,{fine:e.shiftKey,coarse:e.altKey});
    if(value===session.value)return;
    if(onScrubPreview(symbol,value)!==false){session.value=value;input.value=String(value)}
   });
   const stop=(e,cancel)=>{if(!session||e.pointerId!==session.id)return;const last=session;session=null;
    if(label.hasPointerCapture?.(e.pointerId))label.releasePointerCapture(e.pointerId);
    if(cancel||!last.moved||last.value===last.start){input.value=String(symbol.value);onScrubCancel(symbol);return}
    onScrubCommit(symbol,last.value);
   };
   label.addEventListener('pointerup',e=>stop(e,false));
   label.addEventListener('pointercancel',e=>stop(e,true));
   label.addEventListener('lostpointercapture',e=>{if(session&&e.pointerId===session.id)stop(e,true)});
  }else{
   const value=document.createElement('span');value.className='rw-visual-param-value';
   value.textContent=symbol.connected&&symbol.value!=null?(isNumeric?formatReadout(Number(symbol.value)):String(symbol.value)):'NOT CONNECTED';
   value.title=symbol.connected?'Read-only parameter':'Parameter not connected';row.append(value);
  }
  if(symbol.connected){const unit=document.createElement('span');unit.className='rw-visual-param-unit';unit.textContent=type==='length'?'mm':type==='angle'?'°':'';row.append(unit)}
  root.append(row);
 }
 return root;
}
