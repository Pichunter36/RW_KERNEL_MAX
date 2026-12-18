/** VSM-01 / S20F82 — single-owner Viewport Sun Hover Modes presentation.
 * Sun click belongs to visual_settings_shortcut (WINDOWS-1). Here only the
 * ephemeral text chooser is rendered; ViewportToolbarState owns GPU mode.
 * No DOM hit plane across the canvas and no second renderer or mode store.
 */
import {VIEW_MODE_DESCRIPTORS} from './viewport_toolbar_state.js';

export function sunModeProjection(snapshot){
 return VIEW_MODE_DESCRIPTORS.map(mode=>Object.freeze({id:mode.id,label:mode.label,key:mode.key,
  selected:mode.id===snapshot?.mode,disabled:!snapshot?.nativeReady||!snapshot?.supportedModes?.includes(mode.id)}));
}
export function sunModeLayout(width,height){
 const two=height<307&&width>=370;return Object.freeze({twoColumns:two,scroll:height<307&&!two,
  maxHeight:height<307&&!two?Math.max(45,height-55):null});
}

export function mountViewportSunModes({viewport,trigger,toolbar,onMessage=()=>{},interactionDocument=document}={}){
 if(!viewport||!trigger||typeof toolbar?.setMode!=='function'||typeof toolbar?.subscribe!=='function')
  throw Error('VSM01_SUN_MODE_MOUNT_INVALID');
 const root=document.createElement('div');root.className='rw-sun-modes';root.dataset.sunModes='';
 const popup=document.createElement('div');popup.className='rw-sun-mode-options';popup.id='rw-sun-mode-options';
 popup.hidden=true;popup.setAttribute('role','menu');popup.setAttribute('aria-label','GPU view modes');
 for(const mode of VIEW_MODE_DESCRIPTORS){
  const option=document.createElement('button');option.type='button';option.className='rw-sun-mode-option';
  option.dataset.sunMode=mode.id;option.setAttribute('role','menuitemradio');
  option.setAttribute('aria-label',`${mode.label}, shortcut ${mode.key}`);
  option.setAttribute('aria-keyshortcuts',mode.key);option.setAttribute('aria-checked','false');
  const label=document.createElement('span');label.textContent=mode.label;
  const hotkey=document.createElement('span');hotkey.className='rw-sun-mode-key';hotkey.textContent=mode.key;
  hotkey.setAttribute('aria-hidden','true');option.append(label,hotkey);popup.append(option);
 }
 const previousControl=trigger.getAttribute('aria-controls');
 trigger.setAttribute('aria-controls',popup.id);trigger.setAttribute('aria-haspopup','menu');
 trigger.setAttribute('aria-expanded','false');trigger.removeAttribute('title'); // Native tooltip would obscure the quiet hover labels.
 viewport.append(root);root.append(trigger,popup);
 const options=[...popup.querySelectorAll('[data-sun-mode]')];
 let open=false,suppressHover=false,pressedOutside=false,disposed=false,lastMode=null;
 function layout(){
  if(!open)return;
  const space=viewport.getBoundingClientRect();
  const geometry=sunModeLayout(space.width,space.height);
  popup.classList.toggle('is-two-column',geometry.twoColumns);
  popup.style.maxHeight=geometry.maxHeight===null?'':`${geometry.maxHeight}px`;
  popup.style.overflowY=geometry.scroll?'auto':'';
 }
 function refresh(snapshot){
  if(lastMode!==null&&lastMode!==snapshot.mode&&open)hide(true);
  lastMode=snapshot.mode;
  for(const [index,state] of sunModeProjection(snapshot).entries()){
   const b=options[index];b.setAttribute('aria-checked',String(state.selected));
   b.disabled=state.disabled;b.title=`${state.label} · ${state.key}`;
  }
 }
 function hide(block=false){
  open=false;popup.hidden=true;root.classList.remove('is-expanded');
  trigger.setAttribute('aria-expanded','false');
  if(block)suppressHover=root.matches(':hover');
 }
 function show({force=false,focus=false}={}){
  if(disposed||open||(!force&&(suppressHover||pressedOutside)))return false;
  open=true;popup.hidden=false;root.classList.add('is-expanded');
  trigger.setAttribute('aria-expanded','true');layout();
  if(focus)options.find(b=>!b.disabled)?.focus();
  return true;
 }
 const unsubscribe=toolbar.subscribe(refresh);
 function onEnter(e){if(e.buttons||e.altKey||e.ctrlKey||e.shiftKey||e.metaKey)return;show();}
 function onLeave(){hide();suppressHover=false;}
 function onClick(e){
  const choice=e.target.closest?.('[data-sun-mode]');
  if(!choice||!root.contains(choice))return;
  e.preventDefault();e.stopPropagation();if(choice.disabled)return;
  try{toolbar.setMode(choice.dataset.sunMode);}catch(error){onMessage(String(error),true);}
  hide(true);
 }
 function onTriggerClick(){hide(true);} // The existing shortcut opens WINDOWS-1; never intercept its click.
 function onRootDown(e){e.stopPropagation();}
 function onOutsideDown(e){
  if(!root.contains(e.target)){pressedOutside=true;if(open)hide(true);}
 }
 function onOutsideUp(){pressedOutside=false;if(!root.matches(':hover'))suppressHover=false;}
 function onKeys(e){
  if(e.key==='Escape'&&open){e.preventDefault();e.stopImmediatePropagation();hide(true);trigger.focus();return;}
  if(e.target===trigger&&(e.key==='Enter'||e.key===' '||e.key==='ArrowDown')){
   e.preventDefault();e.stopImmediatePropagation();show({force:true,focus:true});return;
  }
  if(e.target===trigger&&(e.key==='ArrowUp')){
   e.preventDefault();e.stopImmediatePropagation();show({force:true});options.findLast(b=>!b.disabled)?.focus();return;
  }
  if(open&&options.includes(e.target)&&['ArrowDown','ArrowUp','Home','End'].includes(e.key)){
   e.preventDefault();e.stopPropagation();
   const active=options.filter(b=>!b.disabled);if(!active.length)return;
   const index=active.indexOf(e.target);
   const target=e.key==='Home'?active[0]:e.key==='End'?active.at(-1):
    active[(index+(e.key==='ArrowDown'?1:-1)+active.length)%active.length];
   target.focus();
  }
 }
 function onTriggerKeyUp(e){if(e.key===' '||e.key==='Enter'){e.preventDefault();e.stopPropagation();}}
 function onFocusOut(e){if(!root.contains(e.relatedTarget))hide(true);}
 function onBlur(){hide(true);}
 function onExternalKey(e){if(open&&e.key==='Escape')onKeys(e);
  else if(open&&(e.altKey||e.ctrlKey||e.metaKey)&&e.key!=='Tab')hide(true);
 }
 function onOutsideMove(e){if(e.buttons&&!root.contains(e.target))hide(true);}
 trigger.addEventListener('pointerenter',onEnter);
 trigger.addEventListener('click',onTriggerClick);
 trigger.addEventListener('keyup',onTriggerKeyUp);
 root.addEventListener('pointerleave',onLeave);
 root.addEventListener('click',onClick);
 root.addEventListener('pointerdown',onRootDown);
 root.addEventListener('pointerup',onRootDown);
 root.addEventListener('keydown',onKeys);
 root.addEventListener('focusout',onFocusOut);
 interactionDocument.addEventListener('pointerdown',onOutsideDown,true);
 interactionDocument.addEventListener('pointerup',onOutsideUp,true);
 interactionDocument.addEventListener('pointercancel',onOutsideUp,true);
 interactionDocument.addEventListener('pointermove',onOutsideMove,true);
 interactionDocument.addEventListener('keydown',onExternalKey,true);
 window.addEventListener('blur',onBlur);
 const observer=typeof ResizeObserver!=='undefined'?new ResizeObserver(layout):null;
 observer?.observe(viewport);window.addEventListener('resize',layout);
 return Object.freeze({element:root,popup,close:()=>hide(true),dispose(){
  disposed=true;hide();unsubscribe();observer?.disconnect();window.removeEventListener('resize',layout);
  window.removeEventListener('blur',onBlur);
  interactionDocument.removeEventListener('pointerdown',onOutsideDown,true);
  interactionDocument.removeEventListener('pointerup',onOutsideUp,true);
  interactionDocument.removeEventListener('pointercancel',onOutsideUp,true);
  interactionDocument.removeEventListener('pointermove',onOutsideMove,true);
  interactionDocument.removeEventListener('keydown',onExternalKey,true);
  root.remove();viewport.append(trigger);
  if(previousControl===null)trigger.removeAttribute('aria-controls');else trigger.setAttribute('aria-controls',previousControl);
  trigger.removeAttribute('aria-haspopup');trigger.setAttribute('aria-expanded','false');
  trigger.removeEventListener('pointerenter',onEnter);trigger.removeEventListener('click',onTriggerClick);
  trigger.removeEventListener('keyup',onTriggerKeyUp);
 }});
}
