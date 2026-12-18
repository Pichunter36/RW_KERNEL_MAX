// RW_TW-VED TW2. One-click compact authoring picker. No duplicate parameter
// state or parser: it presents pure proposals and delegates exactly one commit.
import {planAutoBind} from './twved_autobind.js';
import {formatReadout} from './profile_binding_model.js';

export function autoBindExpressionLabel(entry,name){
 const a=entry.multiplier,b=entry.offsetMM;
 const factor=a===1?'':a===-1?'−':a===.5?'½ ':a===-.5?'−½ ':`${formatReadout(a)} × `;
 const offset=Math.abs(b)<=1e-10?'':` ${b>=0?'+':'−'} ${formatReadout(Math.abs(b))} mm`;
 return `${factor}${name}${offset}`;
}
export function quickPickerChoices(profile,targets,symbols,inputs){
 return symbols.filter(s=>s.connected&&s.type==='length').map(symbol=>{
  try{return {symbol,plan:planAutoBind(profile,targets,symbol,inputs),error:null}}
  catch(error){return {symbol,plan:null,error:String(error.message||error)}}
 });
}
export function createTWVEDQuickPicker({profile,targets,symbols,inputs,onChoose,onMore,onUnbind,onCancel}){
 const choices=quickPickerChoices(profile,targets,symbols,inputs);
 const root=document.createElement('section');root.className='rw-twved-picker';root.setAttribute('role','dialog');root.setAttribute('aria-modal','false');root.setAttribute('aria-label','Quick Bind parameter picker');
 const header=document.createElement('div');header.className='rw-twved-picker-heading';header.textContent=`QUICK BIND · ${targets[0]?.axis?.toUpperCase()||'U'} · ${targets.length} ${targets.length===1?'POINT':'POINTS'}`;root.append(header);
 const hint=document.createElement('p');hint.className='rw-twved-picker-hint';hint.textContent='Choose parameter to bind at the current position';root.append(hint);
 let preferredPortUid=choices.find(c=>c.plan)?.symbol.portUid||choices[0]?.symbol.portUid||null;
 let pendingReplace=null;
 const list=document.createElement('div');list.className='rw-twved-picker-list';root.append(list);
 for(const choice of choices){
  const button=document.createElement('button');button.type='button';button.className='rw-twved-picker-choice';
  button.dataset.portUid=choice.symbol.portUid;
  const line=document.createElement('span');line.className='rw-twved-picker-choice-line';
  const name=document.createElement('strong');name.textContent=choice.symbol.name;
  const value=document.createElement('span');value.textContent=Number.isFinite(Number(choice.symbol.value))?`${formatReadout(Number(choice.symbol.value))} mm`:'—';
  line.append(name,value);button.append(line);
  const formula=document.createElement('span');formula.className='rw-twved-picker-formula';
  if(choice.plan){const first=choice.plan.entries[0];formula.textContent=autoBindExpressionLabel(first,choice.symbol.name)+` = ${formatReadout(first.beforeMM)} mm`+(targets.length>1?' · per-point offsets':'')}
  else formula.textContent=choice.error==='TWVED_ZERO_SOURCE_AMBIGUOUS'?'ZERO VALUE · use MORE':choice.error||'No automatic proposal';
  button.append(formula);
  const manualFallback=choice.error==='TWVED_ZERO_SOURCE_AMBIGUOUS';
  button.disabled=!choice.plan&&!manualFallback;
  button.setAttribute('aria-label',choice.plan?`Bind ${targets.length} ${targets.length===1?'coordinate':'coordinates'} to ${choice.symbol.name}: ${formula.textContent}`:`${choice.symbol.name}: manual binding required`);
  button.addEventListener('mouseenter',()=>{preferredPortUid=choice.symbol.portUid});
  button.addEventListener('focus',()=>{preferredPortUid=choice.symbol.portUid});
  button.addEventListener('click',()=>{
   if(!choice.plan){if(manualFallback)onMore({portUid:choice.symbol.portUid,entry:null,count:targets.length});return}
   preferredPortUid=choice.symbol.portUid;
   if(choice.plan.replacing&&pendingReplace!==choice.symbol.portUid){
    pendingReplace=choice.symbol.portUid;
    hint.textContent=`REPLACE ${choice.plan.replacing} existing binding${choice.plan.replacing===1?'':'s'}? Click ${choice.symbol.name} again to confirm.`;
    root.dataset.confirmReplace='true';
    button.setAttribute('aria-label',`Confirm replace ${choice.plan.replacing} bindings with ${choice.symbol.name}`);
    return;
   }
   onChoose(choice.plan);
  });
  list.append(button);
 }
 if(!choices.length){const empty=document.createElement('div');empty.className='rw-twved-picker-hint';empty.textContent='No connected Length parameters';list.append(empty)}
 const footer=document.createElement('div');footer.className='rw-twved-picker-footer';
 if(onUnbind&&targets.some(({loopUid,pointUid,axis})=>{
  const element=profile.elements.find(e=>e.loopUid===loopUid);
  return typeof element?.points.find(p=>p.pointUid===pointUid)?.[axis]!=='number';
 })){
  const unbind=document.createElement('button');unbind.type='button';unbind.textContent='UNBIND';unbind.title='Freeze selected coordinates at current values';
  unbind.addEventListener('click',onUnbind);footer.append(unbind);
 }
 const more=document.createElement('button');more.type='button';more.textContent='MORE…';more.title='Edit multiplier and offset in Tool Properties';
 more.addEventListener('click',()=>{const selected=choices.find(c=>c.symbol.portUid===preferredPortUid)||choices[0];onMore({portUid:selected?.symbol.portUid||null,entry:selected?.plan?.entries[0]||null,count:targets.length})});
 const cancel=document.createElement('button');cancel.type='button';cancel.textContent='CLOSE';cancel.addEventListener('click',onCancel);
 footer.append(more,cancel);root.append(footer);
 root.addEventListener('keydown',e=>{
  if(e.key==='Escape'){e.preventDefault();e.stopPropagation();onCancel();return}
  if(e.key==='ArrowDown'||e.key==='ArrowUp'){
   const enabled=[...root.querySelectorAll('button:not(:disabled)')];const at=enabled.indexOf(document.activeElement);
   const next=(at+(e.key==='ArrowDown'?1:-1)+enabled.length)%enabled.length;
   if(enabled.length)enabled[next].focus();e.preventDefault();e.stopPropagation();
  }
 });
 return {root,focus(){root.querySelector('button:not(:disabled)')?.focus({preventScroll:true})}};
}
