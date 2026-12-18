/** Local action panel; settings can anchor to a toolbar button without blocking the editor. */
import {el,btn} from './property_controls.js';
const active=new WeakMap(),closers=new WeakMap();
/** Place the anchored panel in its own workspace, including a toolbar near the bottom. */
export function anchoredPanelGeometry(owner,anchor){
 const gap=4,margin=6,height=Math.max(0,owner.height??owner.bottom-owner.top),width=Math.max(0,owner.width??owner.right-owner.left);
 const panelWidth=Math.max(0,Math.min(340,width-margin*2));
 const below=Math.max(0,owner.bottom-anchor.bottom-gap-margin),above=Math.max(0,anchor.top-owner.top-gap-margin);
 const openAbove=below<160&&above>below;
 const right=Math.max(margin,Math.min(width-panelWidth-margin,owner.right-anchor.right));
 const maxHeight=Math.min(Math.max(0,height-margin*2),openAbove?above:below);
 return {right,maxHeight,top:openAbove?null:Math.max(margin,anchor.bottom-owner.top+gap),bottom:openAbove?Math.max(margin,owner.bottom-anchor.top+gap):null};
}
export function closeEditorDialog(owner){active.get(owner)?.();for(const panel of owner.querySelectorAll?.('.rw-me-inline-panel')??[])closers.get(panel)?.();}
export function openEditorDialog(owner,title,build,{onClose=()=>{},anchor=null}={}){
 closeEditorDialog(owner);
 const previous=document.activeElement,dialog=el('section','rw-me-inline-panel'),head=el('header','rw-me-dialog-head'),body=el('div','rw-me-dialog-body'),actions=el('div','rw-me-dialog-actions');
 dialog.open=true;dialog.tabIndex=-1;
 const events=new AbortController();
 const close=()=>{if(!dialog.open)return;dialog.open=false;events.abort();anchor?.setAttribute('aria-expanded','false');if(active.get(owner)===close)active.delete(owner);closers.delete(dialog);dialog.remove();onClose();if(anchor?.isConnected)anchor.focus();else if(previous?.isConnected)previous.focus();};
 head.append(el('strong','',title),btn('Close panel',close,false,'close'));dialog.setAttribute('aria-label',title);dialog.setAttribute('role','region');dialog.append(head,body,actions);
 const nav=owner.classList.contains('rw-material-workspace')?owner.querySelector('.rw-material-workspace-nav'):null;
 if(anchor){
  dialog.classList.add('rw-me-anchored-settings');dialog.setAttribute('role','dialog');dialog.setAttribute('aria-modal','false');owner.append(dialog);anchor.setAttribute('aria-expanded','true');
  const position=()=>{if(!anchor.isConnected||!owner.isConnected)return close();const a=anchor.getBoundingClientRect(),o=owner.getBoundingClientRect();const g=anchoredPanelGeometry(o,a);dialog.style.top=g.top===null?'auto':g.top+'px';dialog.style.bottom=g.bottom===null?'auto':g.bottom+'px';dialog.style.right=g.right+'px';dialog.style.maxHeight=g.maxHeight+'px';};
  position();window.addEventListener('resize',position,{signal:events.signal});
  document.addEventListener('pointerdown',e=>{if(!dialog.contains(e.target)&&!anchor.contains(e.target))close();},{capture:true,signal:events.signal});
  // Let an inner editor consume Escape first (cancel expression, scrub or disclosure).
  document.addEventListener('keydown',e=>{if(e.key==='Escape'&&!e.defaultPrevented&&!dialog.contains(e.target)&&(anchor.contains(e.target)||owner.contains(e.target))){e.preventDefault();e.stopPropagation();close();}},{signal:events.signal});
 }else if(nav)nav.after(dialog);else owner.append(dialog);
 active.set(owner,close);closers.set(dialog,close);
 dialog.addEventListener('keydown',e=>{if(e.key==='Escape'&&!e.defaultPrevented){e.preventDefault();e.stopPropagation();close();}});
 try{build({dialog,body,actions,close});}catch(e){close();throw e;}
 // Move focus only after mount; callbacks may have closed/replaced the panel.
 if(dialog.open&&dialog.isConnected&&!dialog.contains(document.activeElement))dialog.focus({preventScroll:true});
 return dialog;
}
