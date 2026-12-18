// SP2D-B2 UX: exact binding editor for any semantic shape Length property.
// UI-only adapter. Candidate ranking and typed AST remain shared with TW-VED.
import {suggestAutoBindings} from './twved_autobind.js';
import {buildQuickBindAst,classifyCoordinateBinding,formatReadout} from './profile_binding_model.js';
import {evaluateExpression} from './typed_expression.js';
import {shapeFieldDimension,resolveShapeProperties} from './semantic_shape2d.js';
import {parseRepeatField,repeatFieldToText} from './profile2d_repeat.js';
import {autoBindExpressionLabel} from './twved_quick_picker.js';
import {coordinateToText,parseCoordinate} from './profile2d_expressions.js';

export function createSemanticShapeDetailedBind({shape,field,symbols,inputs,onApply,onExpression,onUnbind,onCancel}){
 if(shapeFieldDimension(field)!=='length')return createDiscreteOrAngularBind({shape,field,symbols,inputs,onApply,onExpression,onUnbind,onCancel});
 return createLengthPropertyDetailedBind({label:shape.kind+' · '+field,value:shape[field],current:resolveShapeProperties(shape,inputs)[field],symbols,inputs,onApply,onExpression,onUnbind,onCancel});
}

export function createLengthPropertyDetailedBind({label,value,current,symbols,inputs,onApply,onExpression,onUnbind,onCancel}){
 const root=document.createElement('section');root.className='rw-visual-quick-bind rw-semantic-detailed-bind';
 root.setAttribute('aria-label',`Detailed Bind ${label}`);
 const h=document.createElement('div');h.className='rw-visual-section-title';h.textContent=`Bind · ${label}`;root.append(h);
 const summary=document.createElement('div');summary.className='rw-visual-help';summary.textContent=`CURRENT · ${formatReadout(current)} mm · choose a Length input or edit a typed expression directly in Outline`;root.append(summary);
 const available=symbols.filter(s=>s.connected&&s.type==='length');
 const select=document.createElement('select');select.className='rw-visual-select';select.setAttribute('aria-label','Source parameter for shape property');
 for(const s of available){const option=document.createElement('option');option.value=s.portUid;option.textContent=`${s.name} · ${formatReadout(Number(s.value))} mm`;select.append(option)}
 const original=classifyCoordinateBinding(value,symbols);
 if(original.kind==='SIMPLE'&&available.some(s=>s.portUid===original.portUid))select.value=original.portUid;
 root.append(select);
 const auto=document.createElement('button');auto.type='button';auto.className='rw-profile-side-action';auto.textContent='AUTO · PROPOSE';auto.title='Suggest several expressions that preserve the current dimension';root.append(auto);
 const alternatives=document.createElement('div');alternatives.className='rw-twved-detailed-auto-choices';root.append(alternatives);
 const multiplierRow=document.createElement('label');multiplierRow.className='rw-visual-number-row';
 const multiplierName=document.createElement('span');multiplierName.textContent='MULTIPLIER';const multiplier=document.createElement('input');multiplier.type='number';multiplier.step='any';multiplier.value=String(original.kind==='SIMPLE'?original.multiplier:1);multiplier.setAttribute('aria-label','Shape property multiplier');multiplierRow.append(multiplierName,multiplier);root.append(multiplierRow);
 const offsetRow=document.createElement('label');offsetRow.className='rw-visual-number-row';
 const offsetName=document.createElement('span');offsetName.textContent='OFFSET · mm';const offset=document.createElement('input');offset.type='number';offset.step='any';offset.value=String(original.kind==='SIMPLE'?original.offsetMM:0);offset.setAttribute('aria-label','Shape property offset');offsetRow.append(offsetName,offset);root.append(offsetRow);
 const preview=document.createElement('div');preview.className='rw-visual-preview';preview.setAttribute('role','status');root.append(preview);
 const advanced=document.createElement('details');advanced.className='rw-visual-advanced';
 const summaryExpr=document.createElement('summary');summaryExpr.textContent='ADVANCED · EDIT EXPRESSION';advanced.append(summaryExpr);
 const expression=document.createElement('input');expression.type='text';expression.autocomplete='off';expression.spellcheck=false;
 expression.className='rw-profile-coordinate rw-profile-expression-input';expression.value=coordinateToText(value,symbols);
 expression.setAttribute('aria-label','Exact typed expression for '+label);advanced.append(expression);
 const expressionHelp=document.createElement('div');expressionHelp.className='rw-visual-help';
 expressionHelp.textContent='Edit the full expression using connected parameter names; stable portUid is retained in the document.';advanced.append(expressionHelp);
 const applyExpression=document.createElement('button');applyExpression.type='button';applyExpression.textContent='APPLY EXPRESSION';
 applyExpression.addEventListener('click',()=>{try{const value=parseCoordinate(expression.value,symbols);onExpression(value)}catch(error){preview.textContent=String(error.message||error)}});
 expression.addEventListener('keydown',e=>{if(e.key==='Enter'){e.preventDefault();applyExpression.click()}});
 advanced.append(applyExpression);root.append(advanced);
 const actions=document.createElement('div');actions.className='rw-visual-actions';
 const apply=document.createElement('button');apply.type='button';apply.textContent='APPLY';apply.className='rw-visual-apply';actions.append(apply);
 if(typeof value!=='number'){
  const unbind=document.createElement('button');unbind.type='button';unbind.textContent='UNBIND';unbind.title='Freeze current dimension as literal millimeters';unbind.addEventListener('click',onUnbind);actions.append(unbind);
 }
 const cancel=document.createElement('button');cancel.type='button';cancel.textContent='CLOSE';cancel.addEventListener('click',onCancel);actions.append(cancel);root.append(actions);
 let proposed=null;
 function update(){try{
  const symbol=available.find(s=>s.portUid===select.value);if(!symbol)throw Error('No connected Length parameter');
  if(multiplier.value.trim()===''||offset.value.trim()==='')throw Error('Enter multiplier and offset');
  proposed=buildQuickBindAst({portUid:symbol.portUid,multiplier:Number(multiplier.value),offsetMM:Number(offset.value)});
  const result=evaluateExpression(proposed,inputs);if(result.type!=='length'||!Number.isFinite(result.value))throw Error('Length required');
  preview.textContent=`${autoBindExpressionLabel({multiplier:Number(multiplier.value),offsetMM:Number(offset.value)},symbol.name)} = ${formatReadout(result.value)} mm`;
  apply.disabled=false;
 }catch(error){proposed=null;preview.textContent=String(error.message||error);apply.disabled=true}}
 function propose(){alternatives.replaceChildren();try{
  const symbol=available.find(s=>s.portUid===select.value);if(!symbol)throw Error('No connected Length parameter');
  const options=suggestAutoBindings(current,symbol,{limit:5});
  for(const [index,candidate] of options.entries()){
   const button=document.createElement('button');button.type='button';button.className='rw-twved-detailed-auto-choice';
   button.textContent=(index===0?'BEST · ':'')+autoBindExpressionLabel(candidate,symbol.name)+` = ${formatReadout(current)} mm`;
   button.addEventListener('click',()=>{multiplier.value=String(candidate.multiplier);offset.value=String(candidate.offsetMM);update();for(const child of alternatives.children)child.setAttribute('aria-pressed',String(child===button))});alternatives.append(button);
  }
  if(options.length){multiplier.value=String(options[0].multiplier);offset.value=String(options[0].offsetMM);alternatives.children[0]?.setAttribute('aria-pressed','true');update()}
 }catch(error){const help=document.createElement('div');help.className='rw-visual-help';help.textContent=String(error.message||error);alternatives.append(help)}}
 auto.addEventListener('click',propose);select.addEventListener('change',()=>{alternatives.replaceChildren();update()});
 multiplier.addEventListener('input',()=>{alternatives.replaceChildren();update()});offset.addEventListener('input',()=>{alternatives.replaceChildren();update()});
 apply.addEventListener('click',()=>{if(proposed)onApply(structuredClone(proposed))});
 update();return root;
}

// Shared typed AST, but a scalar/angle property must never use Length constants.
function createDiscreteOrAngularBind({shape,field,symbols,inputs,onApply,onExpression,onUnbind,onCancel}){
 const dim=shapeFieldDimension(field),current=resolveShapeProperties(shape,inputs)[field];
 const root=document.createElement('section');root.className='rw-visual-quick-bind rw-semantic-detailed-bind';
 const heading=document.createElement('div');heading.className='rw-visual-section-title';heading.textContent='Bind · '+field;root.append(heading);
 const hint=document.createElement('div');hint.className='rw-visual-help';hint.textContent='Current: '+current+(dim==='angle'?'°':'')+' · typed '+dim+' input';root.append(hint);
 const select=document.createElement('select');select.className='rw-visual-select';select.setAttribute('aria-label','Source parameter');
 for(const sym of symbols.filter(x=>x.connected&&(x.type==='integer'?'scalar':x.type)===dim)){
  const option=document.createElement('option');option.value=sym.portUid;option.textContent=sym.name;select.append(option);
 }root.append(select);
 const multiply=document.createElement('input');multiply.type='number';multiply.step='any';multiply.value='1';multiply.setAttribute('aria-label','Multiplier');
 const offset=document.createElement('input');offset.type='number';offset.step='any';offset.value='0';offset.setAttribute('aria-label','Offset '+dim);
 for(const [name,control] of [['Multiplier',multiply],['Offset',offset]]){const row=document.createElement('label');row.className='rw-visual-number-row';const label=document.createElement('span');label.textContent=name;row.append(label,control);root.append(row)}
 const status=document.createElement('div');status.className='rw-visual-preview';root.append(status);
 const apply=document.createElement('button');apply.type='button';apply.textContent='Apply bind';apply.addEventListener('click',()=>{
  try{const sym=symbols.find(x=>x.portUid===select.value),m=Number(multiply.value),o=Number(offset.value);
   if(!sym||!Number.isFinite(m)||!Number.isFinite(o))throw Error('BIND_PROPERTY_INVALID');
   let ast={input:sym.portUid};if(m!==1)ast={op:'mul',args:[ast,{const:m}]};
   if(o!==0)ast={op:'add',args:[ast,{const:o,type:dim}]};
   onApply(ast);
  }catch(e){status.textContent=String(e.message||e)}
 });root.append(apply);
 const advanced=document.createElement('details');advanced.className='rw-visual-advanced';const summary=document.createElement('summary');summary.textContent='Exact expression';advanced.append(summary);
 const expr=document.createElement('input');expr.type='text';expr.className='rw-profile-coordinate';expr.value=repeatFieldToText(shape[field],field==='sides'?'count':'stepAngle',symbols);
 const exact=document.createElement('button');exact.type='button';exact.textContent='Apply expression';exact.addEventListener('click',()=>{
  try{onExpression(parseRepeatField(expr.value,field==='sides'?'count':'stepAngle',symbols,inputs))}
  catch(e){status.textContent=String(e.message||e)}
 });advanced.append(expr,exact);root.append(advanced);
 if(typeof shape[field]!=='number'){const unbind=document.createElement('button');unbind.type='button';unbind.textContent='Unbind';unbind.addEventListener('click',onUnbind);root.append(unbind)}
 const close=document.createElement('button');close.type='button';close.textContent='Close';close.addEventListener('click',onCancel);root.append(close);
 return root;
}
