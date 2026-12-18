/** Shared presentation primitives. No graph state, IPC, evaluator or history. */
import {el} from './dom.js';

/** Name otherwise unnamed form fields/groups; never replace a caller's explicit label. */
export function namePropertyControl(control,label){
 const tag=(control.tagName??control.tag??'').toLowerCase();
 if(['input','select','textarea','output'].includes(tag)&&!control.getAttribute?.('aria-label')&&!control.getAttribute?.('aria-labelledby')&&!control.labels?.length){control.setAttribute('aria-label',label);}
 else if(control.classList?.contains?.('mp-segments')){control.setAttribute('role','group');if(!control.getAttribute('aria-label')&&!control.getAttribute('aria-labelledby'))control.setAttribute('aria-label',label);}
 return control;
}


/** A compact property with optional contextual details. Caller owns all values/actions. */
export function compactProperty({label,value,unit='',linked=false,toggle=null,details=null}){
 const root=el('div','rw-compact-property'),row=el('div','rw-compact-property-row');
 const caption=el('span','rw-compact-property-label',label);caption.title=label;
 const cell=el('div','rw-compact-property-value');cell.append(namePropertyControl(value,label+(unit?` · ${unit}`:'')));
 row.append(caption,cell);
 if(unit){const suffix=el('span','rw-compact-property-unit',unit);suffix.title=unit;row.append(suffix);}
 root.append(row);
 if(toggle&&details){
  const panel=el('div','rw-compact-property-details');panel.hidden=true;
  toggle.type='button';if(!toggle.getAttribute?.('aria-label'))toggle.setAttribute('aria-label',label+' options');toggle.classList.add('rw-compact-property-toggle');toggle.classList.toggle('rw-compact-linked',linked);toggle.setAttribute('aria-expanded','false');row.append(toggle);root.append(panel);
  const show=open=>{if(open){panel.replaceChildren();details(panel);}panel.hidden=!open;toggle.setAttribute('aria-expanded',String(open));};
  toggle.addEventListener('click',()=>{if(toggle.disabled)return;const open=panel.hidden;if(open){for(const other of root.parentElement?.querySelectorAll('.rw-compact-property-toggle[aria-expanded="true"]')??[]){if(other!==toggle)other.click();}}show(open);});
  const closeOnEscape=event=>{if(event.key==='Escape'&&!panel.hidden){event.preventDefault();event.stopPropagation();show(false);toggle.focus();}};
  panel.addEventListener('keydown',closeOnEscape);toggle.addEventListener('keydown',closeOnEscape);
 }
 return root;
}
/** Optional explanatory copy, available on demand, not repeated on every row. */
export function compactHelp(label,text){const d=el('details','rw-compact-help');d.append(el('summary','',label),el('p','',text));return d;}
