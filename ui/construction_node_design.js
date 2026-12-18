import {PRIMITIVE_ICON_BY_OPERATION} from './primitive_registry.generated.js';
// N1 — one presentation composition for every Construction operation.
// These helpers NEVER read/write geometry or parameter authority; existing DOM
// controls retain their data-* command bindings and pointer handlers.
import {toolbarIcon} from './toolbar_icons.js';

export function nodeOutputIcon(typeId='',portId=''){
 const type=String(typeId).toLowerCase(),port=String(portId).toLowerCase();
 if(type.includes('profile2d')||port==='profile2d')return 'polygon';
 if(type.includes('path2d')||port==='path2d')return 'draw-path';
 if(type.includes('parameter')||port==='value')return 'parameter';
 if(type.includes('body')||port==='body'||port==='bodies')return 'view-3d';
 if(type.includes('geometry')||port==='geometry')return 'primitive-box';
 return 'circle';
}
export function nodeHeaderIcon(operationId='',category=''){
 const id=String(operationId).toLowerCase();
 if(PRIMITIVE_ICON_BY_OPERATION[id])return PRIMITIVE_ICON_BY_OPERATION[id];
 if(id.includes('input.parameter'))return 'parameter';
 if(id.includes('profile.2d')||id.includes('profile2d'))return 'polygon';
 if(id.includes('path.2d')||id.includes('path2d'))return 'draw-path';
 if(id.includes('sweep'))return 'draw-path';
 if(id.includes('revolve'))return 'repeat-radial';
 if(id.includes('extrude'))return 'view-3d';
 if(id.includes('output'))return 'view-3d';
 if(category==='Assembly')return 'view-3d';
 return 'primitive-box';
}
export function compactFieldName(name=''){
 return String(name).replace(/\s*[·|]\s*(?:mm|degrees|°)\s*$/i,'').trim();
}
export function outputRowIndex(rowCount){return rowCount<=0?-1:Math.floor((rowCount-1)/2);}

export function composeCompactNode(nodeElement,op){
 if(!nodeElement)return;
 nodeElement.classList.add('rw-n1-node');
 const header=nodeElement.querySelector('.construction-node-head');
 if(header){
  const icon=document.createElement('span');icon.className='rw-n1-header-icon';icon.innerHTML=toolbarIcon(nodeHeaderIcon(op?.operationId,op?.category));
  header.prepend(icon);
 }
 const portWrap=nodeElement.querySelector('.construction-node-ports');
 const inputPorts=[...nodeElement.querySelectorAll('.construction-input-ports .construction-port.input')];
 const outputPorts=[...nodeElement.querySelectorAll('.construction-output-ports .construction-port.output')];
 const addPorts=[...nodeElement.querySelectorAll('.construction-input-ports .construction-add-port')];
 const dynamicRemoves=[...nodeElement.querySelectorAll('.construction-input-ports .construction-disconnect')];
 const numberFields=[...nodeElement.querySelectorAll(':scope > .construction-param')].filter(el=>el.querySelector('[data-parameter-id]'));
 const editorActions=[...nodeElement.querySelectorAll(':scope > [data-profile-open]')];
 const sizeModes=[...nodeElement.querySelectorAll(':scope > .rw-n1-size-mode')];
 const card=nodeElement.querySelector(':scope > .rw-param-node-card');
 const usedFields=new Set(), rows=[];
 const shell=document.createElement('div');shell.className='rw-n1-rows';
 const newRow=()=>{const row=document.createElement('div');row.className='rw-n1-row';shell.append(row);rows.push(row);return row;};
 const setPort=(port,direction)=>{
  port.classList.add('rw-n1-port','rw-n1-port-'+direction);
  port.title=`${direction==='input'?'Input':'Output'} · ${port.dataset[direction+'Port']||''}`+(port.title?' · '+port.title:'');
  port.setAttribute('aria-label',port.title);
  port.textContent='';
  return port;
 };
 const setField=(field)=>{
  field.classList.add('rw-n1-field');
  for(const child of field.childNodes)if(child.nodeType===3){const original=child.textContent;child.textContent=compactFieldName(original);field.title=original.trim();}
  return field;
 };
 // Match by canonical port ID, not by label. The port and editable local
 // parameter therefore always occupy the same physical row.
 for(const port of inputPorts){
  const row=newRow();
  row.append(setPort(port,'input'));
  const id=port.dataset.inputPort;
  const field=numberFields.find(el=>el.querySelector('[data-parameter-id]')?.dataset.parameterId===id);
  if(field){row.append(setField(field));usedFields.add(field);}
  else{
   const label=document.createElement('span');label.className='rw-n1-port-name';label.textContent=compactFieldName(port.dataset.n1Label||id);label.title=port.dataset.n1Label||id;row.append(label);
   const remove=dynamicRemoves.find(btn=>btn.dataset.removePort===id);
   if(remove){remove.classList.add('rw-n1-icon-action');remove.innerHTML=toolbarIcon('remove');remove.setAttribute('aria-label','Remove input '+label.textContent);row.append(remove);}
  }
 }
 for(const field of numberFields)if(!usedFields.has(field)){
  newRow().append(setField(field));
 }
 for(const modes of sizeModes)newRow().append(modes);
 if(card){
  const summary=card.querySelector('.rw-param-node-summary');
  if(summary){summary.classList.add('rw-n1-row','rw-n1-parameter-row');rows.push(summary);}
  const expand=card.querySelector('.rw-param-expand');if(expand){expand.classList.add('rw-n1-disclosure');expand.innerHTML=toolbarIcon('chevron-'+(expand.getAttribute('aria-expanded')==='true'?'down':'right'));expand.title='More parameter settings';expand.setAttribute('aria-label',expand.title);}
 }
 // Context-sensitive editor action belongs in header rather than another row.
 for(const button of editorActions){
  button.classList.remove('construction-param','rw-profile-edit-action');button.classList.add('rw-n1-header-action');button.innerHTML=toolbarIcon('edit');button.setAttribute('aria-label',button.title||'Open 2D editor');
  const close=header?.querySelector('[data-remove-node],[data-hide-owned-param]');if(close)header.insertBefore(button,close);else header?.append(button);
 }
 for(const button of addPorts){
  button.classList.add('rw-n1-add-port');button.innerHTML=toolbarIcon('plus')+'<span>Add input</span>';
  button.setAttribute('aria-label',button.title||'Add '+(button.dataset.portGroup||'input'));
  const row=newRow();row.classList.add('rw-n1-add-row');row.append(button);
 }
 // Outputs are docked at the end of an existing row, not in a tall separate
 // column. Multiple typed outputs get individual rows when necessary.
 const normalRows=rows.filter(r=>!r.classList.contains('rw-n1-add-row'));
 if(!normalRows.length&&rows.length)normalRows.push(rows[0]);
 for(let i=0;i<outputPorts.length;i++){
  const port=outputPorts[i];
  let target=normalRows.length?normalRows[outputRowIndex(normalRows.length)+i]:null;
  if(!target||target.querySelector('.rw-n1-output')){target=newRow();normalRows.push(target);}
  const outlet=document.createElement('span');outlet.className='rw-n1-output';
  const icon=document.createElement('span');icon.className='rw-n1-output-icon';icon.innerHTML=toolbarIcon(nodeOutputIcon(op?.outputs?.find(x=>x.id===port.dataset.outputPort)?.typeId,port.dataset.outputPort));
  icon.title=`Output · ${port.dataset.outputPort}`;
  outlet.append(icon,setPort(port,'output'));
  target.append(outlet);
 }
 if(portWrap)portWrap.replaceWith(shell);else if(header)header.after(shell);
 if(card&&card.parentElement===nodeElement)shell.after(card);
 // Hide extra text-capacity from legacy cards while retaining existing
 // typed ports, controls, and gestures; no hidden duplicate DOM fields.
}
