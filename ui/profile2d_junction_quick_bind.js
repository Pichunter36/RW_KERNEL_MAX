// P6.2 compact Junction Quick Bind: one click, current radius is preserved.
// UI owns no parameter state; it emits the existing Typed Length AST.
import {buildQuickBindAst} from './profile_binding_model.js';
import {evaluateExpression} from './typed_expression.js';
export function junctionSizeMM(value,inputs){
 const result=typeof value==='number'?{type:'length',value}:evaluateExpression(value,inputs);
 if(result.type!=='length'||!Number.isFinite(result.value)||result.value<=0)throw Error('P6_JUNCTION_SIZE_INVALID');
 return result.value;
}
export function junctionQuickBindAst(value,symbol,inputs){
 const size=junctionSizeMM(value,inputs);
 if(!symbol?.connected||symbol.type!=='length'||typeof symbol.portUid!=='string'||!Number.isFinite(Number(symbol.value)))throw Error('P6_JUNCTION_BIND_PARAMETER_INVALID');
 const offsetMM=Number((size-Number(symbol.value)).toFixed(7));
 return buildQuickBindAst({portUid:symbol.portUid,multiplier:1,offsetMM});
}
export function createJunctionQuickBindPicker({value,symbols,inputs,onChoose,onMore,onUnbind,onCancel}){
 const root=document.createElement('section');root.className='rw-twved-picker';root.setAttribute('role','dialog');root.setAttribute('aria-label','Quick Bind Boolean junction size');
 const h=document.createElement('div');h.className='rw-twved-picker-heading';h.textContent='QUICK BIND · JUNCTION SIZE';root.append(h);
 const list=document.createElement('div');list.className='rw-twved-picker-list';root.append(list);
 for(const symbol of symbols.filter(s=>s.connected&&s.type==='length')){
  const button=document.createElement('button');button.type='button';button.className='rw-twved-picker-choice';
  button.textContent=symbol.name+' · '+Number(symbol.value).toFixed(2)+' mm';
  button.title='Bind with an offset preserving the current radius/distance';
  button.addEventListener('click',()=>{try{onChoose(junctionQuickBindAst(value,symbol,inputs))}catch(err){button.title=String(err.message||err)}});
  list.append(button);
 }
 if(!list.children.length){const hint=document.createElement('p');hint.className='rw-twved-picker-hint';hint.textContent='Connect a Length Graph Parameter to this Profile2D source first.';list.append(hint)}
 const footer=document.createElement('div');footer.className='rw-twved-picker-footer';
 if(typeof value!=='number'){const unbind=document.createElement('button');unbind.type='button';unbind.textContent='UNBIND';unbind.addEventListener('click',onUnbind);footer.append(unbind)}
 const more=document.createElement('button');more.type='button';more.textContent='MORE…';more.addEventListener('click',onMore);footer.append(more);
 const close=document.createElement('button');close.type='button';close.textContent='CLOSE';close.addEventListener('click',onCancel);footer.append(close);
 root.append(footer);root.addEventListener('keydown',e=>{if(e.key==='Escape'){e.preventDefault();e.stopPropagation();onCancel()}});
 return {root,focus(){root.querySelector('button:not(:disabled)')?.focus({preventScroll:true})}};
}
