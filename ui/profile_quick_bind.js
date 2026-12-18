// VISUAL CONSTRUCT — Quick Bind is a UI session, not a new document authority.
import {buildQuickBindAst,formatReadout,QUICK_BIND_PRESETS} from './profile_binding_model.js';
import {evaluateExpression} from './typed_expression.js';
import {detailedAutoCandidates} from './twved_detailed_bind_auto.js';
export function createProfileQuickBind({symbols,axis='u',targets=[],initialPortUid=null,initialMultiplier=1,initialOffsetMM=0,replacing=0,profile=null,inputs={},onApply,onCancel}){
 const root=document.createElement('section');root.className='rw-visual-quick-bind';root.setAttribute('aria-label','Quick Bind');
 const inputList=symbols.filter(s=>s.connected&&s.type==='length'&&s.value!==null&&s.value!==undefined&&Number.isFinite(Number(s.value)));
 let portUid=initialPortUid&&inputList.some(s=>s.portUid===initialPortUid)?initialPortUid:inputList[0]?.portUid;
 let multiplier=initialMultiplier,offsetMM=initialOffsetMM,replacementApproved=false;
 const title=document.createElement('div');title.className='rw-visual-section-title';title.textContent=`QUICK BIND · ${axis.toUpperCase()} · ${targets.length} ${targets.length===1?'POINT':'POINTS'}`;root.append(title);
 const tip=document.createElement('p');tip.className='rw-visual-help';tip.textContent=targets.length>1?'MANUAL MULTI BIND applies one identical formula to every selected coordinate. For preserved per-point offsets, use the Auto Quick Picker.':'Choose a parameter and multiplier. Changes are applied together, with one Undo.';root.append(tip);
 const select=document.createElement('select');select.className='rw-visual-select';select.setAttribute('aria-label','Source parameter');
 inputList.forEach(s=>{const option=document.createElement('option');option.value=s.portUid;option.textContent=`${s.name} · ${formatReadout(Number(s.value))} mm`;select.append(option)});
 if(portUid)select.value=portUid;root.append(select);
 // TW3: explicit AUTO; alternatives only suggest values, never commit by themselves.
 const autoRow=document.createElement('div');autoRow.className='rw-twved-detailed-auto-header';
 const auto=document.createElement('button');auto.type='button';auto.textContent='AUTO';auto.title='Suggest an affine expression preserving this coordinate';
 const autoHint=document.createElement('span');autoHint.textContent=targets.length===1?'PROPOSED RELATIONSHIP':'AUTO · SINGLE COORDINATE ONLY';
 auto.disabled=targets.length!==1||!profile;
 autoRow.append(auto,autoHint);root.append(autoRow);
 const alternatives=document.createElement('div');alternatives.className='rw-twved-detailed-auto-choices';alternatives.setAttribute('role','group');alternatives.setAttribute('aria-label','Alternative expressions');root.append(alternatives);
 const label=document.createElement('div');label.className='rw-visual-subtitle';label.textContent='MULTIPLIER';root.append(label);
 const buttons=document.createElement('div');buttons.className='rw-visual-presets';root.append(buttons);
 const presetLabels=['1','½','−½','−1'];
 const presets=QUICK_BIND_PRESETS.map((value,i)=>{const b=document.createElement('button');b.type='button';b.textContent=presetLabels[i];b.dataset.multiplier=String(value);b.setAttribute('aria-label','Multiplier '+String(value));buttons.append(b);return b});
 const customRow=document.createElement('label');customRow.className='rw-visual-number-row';const customLabel=document.createElement('span');customLabel.textContent='CUSTOM';const custom=document.createElement('input');custom.type='number';custom.step='any';custom.value=String(initialMultiplier);custom.setAttribute('aria-label','Custom multiplier');customRow.append(customLabel,custom);root.append(customRow);
 const offsetRow=document.createElement('label');offsetRow.className='rw-visual-number-row';const offsetLabel=document.createElement('span');offsetLabel.textContent='OFFSET · mm';const offset=document.createElement('input');offset.type='number';offset.step='any';offset.value=String(initialOffsetMM);offset.setAttribute('aria-label','Offset in millimeters');offsetRow.append(offsetLabel,offset);root.append(offsetRow);
 let checkbox=null;
 if(replacing>0){const row=document.createElement('label');row.className='rw-visual-confirm';checkbox=document.createElement('input');checkbox.type='checkbox';const warning=document.createElement('span');warning.textContent=`Replace ${replacing} existing coordinate binding${replacing===1?'':'s'}`;row.append(checkbox,warning);root.append(row);checkbox.addEventListener('change',()=>{replacementApproved=checkbox.checked;update()})}
 const preview=document.createElement('div');preview.className='rw-visual-preview';preview.setAttribute('role','status');root.append(preview);
 const actions=document.createElement('div');actions.className='rw-visual-actions';
 const apply=document.createElement('button');apply.type='button';apply.textContent='APPLY';apply.className='rw-visual-apply';
 const cancel=document.createElement('button');cancel.type='button';cancel.textContent='CANCEL';actions.append(apply,cancel);root.append(actions);
 let current=null,valid=false;
 function showAuto(){
  alternatives.replaceChildren();
  try{
   const symbol=inputList.find(s=>s.portUid===portUid);
   const proposals=detailedAutoCandidates(profile,targets,symbol,inputs).candidates;
   for(const [index,candidate] of proposals.entries()){
    const button=document.createElement('button');button.type='button';button.className='rw-twved-detailed-auto-choice';
    button.textContent=`${index===0?'BEST · ':''}${symbol.name} × ${formatReadout(candidate.multiplier)} ${candidate.offsetMM<0?'−':'+'} ${formatReadout(Math.abs(candidate.offsetMM))} mm`;
    button.title='Use candidate in fields; press APPLY to commit';
    button.addEventListener('click',()=>{custom.value=String(candidate.multiplier);offset.value=String(candidate.offsetMM);update();markChoice(button)});
    alternatives.append(button);
   }
   const best=proposals[0];custom.value=String(best.multiplier);offset.value=String(best.offsetMM);update();
   markChoice(alternatives.children[0]);
  }catch(error){const help=document.createElement('span');help.className='rw-visual-help';help.textContent=String(error.message||error);alternatives.append(help);}
 }
 function markChoice(button){for(const item of alternatives.children)item.setAttribute('aria-pressed',String(item===button))}
 auto.addEventListener('click',showAuto);

 function update(){
  presets.forEach((button,i)=>button.setAttribute('aria-pressed',String(QUICK_BIND_PRESETS[i]===multiplier&&Number(custom.value)===multiplier)));
  try{
   if(!inputList.length)throw Error('No connected Length parameter');
   if(custom.value.trim()===''||offset.value.trim()==='')throw Error('Enter multiplier and offset');
   multiplier=Number(custom.value);offsetMM=Number(offset.value);
   current=buildQuickBindAst({portUid,multiplier,offsetMM});
   const symbol=inputList.find(s=>s.portUid===portUid);if(!symbol)throw Error('Parameter not connected');
   const result=evaluateExpression(current,{[portUid]:{type:'length',value:Number(symbol.value)}});
   if(result.type!=='length')throw Error('Length expected');
   preview.textContent=`${axis.toUpperCase()} = ${symbol.name} × ${formatReadout(multiplier)} ${offsetMM<0?'−':'+'} ${formatReadout(Math.abs(offsetMM))} mm = ${formatReadout(result.value)} mm`;
   valid=true;
  }catch(error){preview.textContent=String(error.message||error);valid=false;current=null}
  apply.disabled=!valid||!targets.length||(replacing>0&&!replacementApproved);
 }
 select.addEventListener('change',()=>{portUid=select.value;alternatives.replaceChildren();update()});
 presets.forEach((button,i)=>button.addEventListener('click',()=>{multiplier=QUICK_BIND_PRESETS[i];custom.value=String(multiplier);alternatives.replaceChildren();update()}));
 custom.addEventListener('input',()=>{alternatives.replaceChildren();update()});offset.addEventListener('input',()=>{alternatives.replaceChildren();update()});
 apply.addEventListener('click',()=>{if(valid&&current&&(!replacing||replacementApproved))onApply(structuredClone(current),structuredClone(targets))});
 cancel.addEventListener('click',onCancel);
 root.addEventListener('keydown',e=>{if(e.key==='Escape'){e.preventDefault();e.stopPropagation();onCancel()}});
 update();return root;
}
