// RW_SEMANTIC_PROFILE_2D A1: reuse TW-VED's candidate engine for semantic shape properties.
// Picker is UI-only. The canonical authoring object remains Profile2D.
import {suggestAutoBindings} from './twved_autobind.js';
import {autoBindExpressionLabel} from './twved_quick_picker.js';
import {evaluateExpression,validateExpressionAst} from './typed_expression.js';
import {shapeFields,shapeFieldDimension,resolveShapeProperties} from './semantic_shape2d.js';
import {validateDefinition,resolveProfile2D} from './profile2d_model.js';
export function planShapePropertyBinding(profile,loopUid,field,ast,inputs={}){
 const next=structuredClone(profile),loop=next.elements.find(l=>l.loopUid===loopUid);
 if(!loop?.shape||!shapeFields(loop.shape).includes(field))throw Error('SEMANTIC_BIND_PROPERTY_MISSING');
 validateExpressionAst(ast);loop.shape[field]=structuredClone(ast);
 validateDefinition(next);resolveProfile2D(next,inputs);
 return next;
}
export function planShapePropertyUnbind(profile,loopUid,field,inputs={}){
 const next=structuredClone(profile),loop=next.elements.find(l=>l.loopUid===loopUid);
 if(!loop?.shape||!shapeFields(loop.shape).includes(field))throw Error('SEMANTIC_UNBIND_PROPERTY_MISSING');
 if(typeof loop.shape[field]==='number')return next;
 loop.shape[field]=resolveShapeProperties(loop.shape,inputs)[field];
 validateDefinition(next);resolveProfile2D(next,inputs);
 return next;
}
export function planShapePropertyAutoBind(profile,loopUid,field,symbol,inputs={}){
 const next=structuredClone(profile),loop=next.elements.find(l=>l.loopUid===loopUid);
 if(!loop?.shape||!shapeFields(loop.shape).includes(field))throw Error('SEMANTIC_BIND_PROPERTY_MISSING');
 const before=resolveShapeProperties(loop.shape,inputs)[field];
 const dimension=shapeFieldDimension(field);
 const live=inputs[symbol?.portUid];
 if((live?.type==='integer'?'scalar':live?.type)!==dimension||!Number.isFinite(live.value)||Math.abs(live.value-Number(symbol.value))>1e-10)throw Error('TWVED_SOURCE_SNAPSHOT_MISMATCH');
 const proposed=dimension==='length'?suggestAutoBindings(before,symbol,{limit:1})[0]:{ast:Math.abs(before-live.value)<1e-10?{input:symbol.portUid}:{op:'add',args:[{input:symbol.portUid},{const:before-live.value,type:dimension}]},multiplier:1,offsetMM:before-live.value};
 const typedInputs=Object.fromEntries(Object.entries(inputs).map(([id,q])=>[id,q?.type==='integer'?{...q,type:'scalar'}:q]));
 const confirmed=evaluateExpression(proposed.ast,typedInputs);
 if((confirmed.type==='integer'?'scalar':confirmed.type)!==dimension||Math.abs(confirmed.value-before)>1e-8)throw Error('SEMANTIC_BIND_POSITION_MISMATCH');
 loop.shape[field]=structuredClone(proposed.ast);
 validateDefinition(next);resolveProfile2D(next,inputs);
 return {profile:next,entry:proposed,replacing:typeof profile.elements.find(e=>e.loopUid===loopUid)?.shape?.[field]!=='number'};
}
export function createSemanticShapeQuickPicker({shape,field,symbols,inputs,onChoose,onUnbind,onMore,onCancel}){
 const current=resolveShapeProperties(shape,inputs)[field];
 const root=document.createElement('section');root.className='rw-twved-picker';root.setAttribute('role','dialog');root.setAttribute('aria-label','Quick Bind shape '+field);
 const title=document.createElement('div');title.className='rw-twved-picker-heading';title.textContent='QUICK BIND · '+shape.kind.toUpperCase()+' · '+field.toUpperCase();root.append(title);
 const hint=document.createElement('p');hint.className='rw-twved-picker-hint';hint.textContent='Connect parameter · preserve current shape size';root.append(hint);
 const list=document.createElement('div');list.className='rw-twved-picker-list';root.append(list);
 let pending=null;
 const dim=shapeFieldDimension(field);const compatible=s=>s.connected&&(s.type==='integer'?'scalar':s.type)===dim;
 for(const symbol of symbols.filter(compatible)){
  const button=document.createElement('button');button.type='button';button.className='rw-twved-picker-choice';
  const line=document.createElement('span');line.className='rw-twved-picker-choice-line';const name=document.createElement('strong');name.textContent=symbol.name;const value=document.createElement('span');value.textContent=symbol.value+(dim==='length'?' mm':dim==='angle'?'°':'');line.append(name,value);button.append(line);
  const info=document.createElement('span');info.className='rw-twved-picker-formula';let candidate=null;
  try{candidate=dim==='length'?suggestAutoBindings(current,symbol,{limit:1})[0]:{ast:Math.abs(current-symbol.value)<1e-10?{input:symbol.portUid}:{op:'add',args:[{input:symbol.portUid},{const:current-symbol.value,type:dim}]},multiplier:1,offsetMM:current-symbol.value};info.textContent=dim==='length'?autoBindExpressionLabel(candidate,symbol.name)+' = '+current+' mm':symbol.name+' + '+Number((current-symbol.value).toFixed(2))+' = '+current+(dim==='angle'?'°':'');}
  catch(error){info.textContent=String(error.message||error);button.disabled=true}
  button.append(info);button.addEventListener('click',()=>{
   if(typeof shape[field]!=='number'&&pending!==symbol.portUid){pending=symbol.portUid;hint.textContent='REPLACE existing expression? Click '+symbol.name+' again to confirm';return;}
   onChoose({symbol,candidate});
  });list.append(button);
 }
 if(!list.children.length){const no=document.createElement('p');no.className='rw-twved-picker-hint';no.textContent='No connected '+dim+' inputs';list.append(no)}
 const footer=document.createElement('div');footer.className='rw-twved-picker-footer';
 if(typeof shape[field]!=='number'&&onUnbind){const unbind=document.createElement('button');unbind.type='button';unbind.textContent='UNBIND';unbind.title='Freeze current value; preserve shape position and dimensions';unbind.addEventListener('click',onUnbind);footer.append(unbind)}
 if(onMore){const more=document.createElement('button');more.type='button';more.textContent='MORE…';more.title='Open exact binding editor';more.addEventListener('click',onMore);footer.append(more)}
 const cancel=document.createElement('button');cancel.type='button';cancel.textContent='CLOSE';cancel.addEventListener('click',onCancel);footer.append(cancel);root.append(footer);
 root.addEventListener('keydown',event=>{if(event.key==='Escape'){event.stopPropagation();onCancel()}});
 return {root,focus:()=>root.querySelector('button:not(:disabled)')?.focus({preventScroll:true})};
}
