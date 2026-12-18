/** Orientation Navigator 1.2. Quiet text targets around the existing XYZ axes.
 * A hovered target is a navigation action, never a scene-gesture initiation.
 * Snapshot marker positions remain fixed until the navigator is closed.
 */
import {orientationNavigatorLayout,projectNavigationAxes} from './orientation_navigator_layout.js';
const NS='http://www.w3.org/2000/svg';
const COLORS=['#b7685f','#70aa81','#73a4d9'];
function svg(name,attrs={}){const el=document.createElementNS(NS,name);for(const [key,val] of Object.entries(attrs))el.setAttribute(key,String(val));return el;}
export function createOrientationNavigator({host,viewport,onSelect,interactionDocument=document}={}){
 if(!host||!viewport?.getView||typeof onSelect!=='function')throw Error('RW_ORIENTATION_NAVIGATOR_INVALID');
 const root=document.createElement('div');root.className='rw-orientation-navigator';root.setAttribute('data-orientation-navigator','');
 const trigger=document.createElement('button');trigger.className='rw-orientation-trigger';trigger.type='button';
 trigger.setAttribute('aria-label','World orientation. Hover to choose a view');trigger.setAttribute('aria-expanded','false');
 trigger.setAttribute('aria-haspopup','true'); // aria-label replaces native title tooltip (no hover popup).
 const axes=svg('svg',{viewBox:'0 0 76 76','aria-hidden':'true',focusable:'false'});axes.classList.add('rw-axis-indicator');
 trigger.append(axes);root.append(trigger);
 // Narrow invisible spokes join the XYZ trigger to the labels; unlike the old
 // 196x196 hit plane they do not swallow Orbit/Pan over empty viewport pixels.
 const satellite=document.createElement('div');satellite.className='rw-orientation-satellite';satellite.hidden=true;
 satellite.setAttribute('aria-label','Standard camera views');root.append(satellite);host.append(root);
 let open=false,pointerHeld=false,navPress=false,leftDuringNavPress=false,blockedHover=false,inside=false,keyboardHeld=new Set(),disposed=false;
 const isIdle=e=>!pointerHeld&&!navPress&&!e?.buttons&&!e?.altKey&&!e?.ctrlKey&&!e?.metaKey&&!e?.shiftKey&&keyboardHeld.size===0;
 function drawAxes(){const projected=projectNavigationAxes(viewport.getView());axes.replaceChildren();
  for(const [index,key] of ['right','back','top'].entries()){
   const v=projected[key];axes.append(svg('line',{x1:38,y1:38,x2:38+21*v.x,y2:38+21*v.y,
    stroke:COLORS[index],'stroke-width':1.7,'stroke-linecap':'round',opacity:.78}));
  }
  axes.append(svg('circle',{cx:38,cy:38,r:1.7,fill:'#a9b0b8'}));
 }
 function hide(){if(!open)return;open=false;satellite.hidden=true;satellite.replaceChildren();
  trigger.setAttribute('aria-expanded','false');root.classList.remove('is-open');}
 function show(e,{force=false}={}){if(disposed||open||(!force&&(blockedHover||!isIdle(e))))return false;
  const layout=orientationNavigatorLayout(viewport.getView());satellite.replaceChildren();
  for(const item of layout.entries){
   if(!item.center){const bridge=document.createElement('span');bridge.className='rw-orientation-bridge';bridge.setAttribute('aria-hidden','true');
    const length=Math.hypot(item.x,item.y);
    bridge.style.left=`calc(50% + ${item.x/2}px)`;bridge.style.top=`calc(50% + ${item.y/2}px)`;
    bridge.style.width=`${length+3}px`;bridge.style.transform=`translate(-50%,-50%) rotate(${Math.atan2(item.y,item.x)}rad)`;
    satellite.append(bridge);
   }
   const btn=document.createElement('button');btn.type='button';btn.className='rw-orientation-target';
   if(item.center)btn.classList.add('is-opposite');
   btn.dataset.orientationView=item.name;btn.textContent=item.name.toUpperCase();
   btn.title='View · '+item.name.toUpperCase();btn.setAttribute('aria-label','Camera '+item.name);
   btn.style.left=`calc(50% + ${item.x}px)`;btn.style.top=`calc(50% + ${item.y}px)`;
   satellite.append(btn);
  }
  root.classList.add('is-open');satellite.hidden=false;open=true;trigger.setAttribute('aria-expanded','true');return true;
 }
 function onEnter(e){inside=true;if(!isIdle(e)){blockedHover=true;return;}show(e);}
 function onMove(e){
  // A press on a navigation label is NOT an external Orbit/Pan gesture.
  // Do not remove the pressed button before the browser dispatches click.
  if(navPress)return;
  if(!isIdle(e)){blockedHover=true;hide();return;}
  if(!open&&!blockedHover&&trigger.contains(e.target))show(e);
 }
 function onLeave(){inside=false;if(navPress){leftDuringNavPress=true;return;}hide();blockedHover=false;}
 function onPointerDown(e){
  if(root.contains(e.target)){navPress=true;leftDuringNavPress=false;return;}
  pointerHeld=true; // Outside mouse-down does not poison the NEXT clean hover.
  // Only an actual crossing while held sets blockedHover (onEnter/onMove).
  hide();
 }
 function onPointerUp(){
  if(pointerHeld){
   // If the pointer is inside when an external gesture ends, require exit/re-enter.
   // Otherwise reset stale suppression so the very first normal hover works.
   blockedHover=inside;
  }
  pointerHeld=false;navPress=false;
  if(leftDuringNavPress){leftDuringNavPress=false;blockedHover=true;hide();}
 }
 function onPointerCancel(){onPointerUp();hide();}
 function onKeyDown(e){if(e.key==='Escape'){hide();blockedHover=true;return;}keyboardHeld.add(e.code||e.key);}
 function onKeyUp(e){keyboardHeld.delete(e.code||e.key);}
 function onBlur(){pointerHeld=false;navPress=false;leftDuringNavPress=false;blockedHover=false;inside=false;keyboardHeld.clear();hide();}
 function onClick(e){const btn=e.target.closest?.('[data-orientation-view]');if(!btn)return;
  if(!root.contains(btn))return;
  e.preventDefault();e.stopPropagation();const id=btn.dataset.orientationView;
  // Prevent an immediate re-open when a central label disappears under the cursor.
  blockedHover=true;hide();onSelect(id);
 }
 function onKeyboard(e){if(e.key==='Enter'||e.key===' '){if(e.target===trigger){e.preventDefault();
    keyboardHeld.clear();show({buttons:0},{force:true});satellite.querySelector('button')?.focus();}}
 }
 function onFocusOut(e){if(!root.contains(e.relatedTarget))hide();}
 function onCamera(){if(open)hide();drawAxes();}
 trigger.addEventListener('pointerenter',onEnter);root.addEventListener('pointerenter',e=>{inside=true;
  if(!isIdle(e))blockedHover=true;});root.addEventListener('pointermove',onMove);
 root.addEventListener('pointerleave',onLeave);root.addEventListener('click',onClick);
 root.addEventListener('pointerdown',e=>e.stopPropagation());root.addEventListener('pointerup',e=>e.stopPropagation());
 trigger.addEventListener('keydown',onKeyboard);root.addEventListener('focusout',onFocusOut);
 interactionDocument.addEventListener('pointerdown',onPointerDown,true);
 interactionDocument.addEventListener('pointerup',onPointerUp,true);
 interactionDocument.addEventListener('pointercancel',onPointerCancel,true);
 interactionDocument.addEventListener('keydown',onKeyDown,true);
 interactionDocument.addEventListener('keyup',onKeyUp,true);
 window.addEventListener('blur',onBlur);
 const unsubscribe=viewport.subscribeCameraChange?.(onCamera);
 drawAxes();
 return Object.freeze({update:onCamera,close:hide,element:root,dispose(){disposed=true;hide();
  unsubscribe?.();root.remove();interactionDocument.removeEventListener('pointerdown',onPointerDown,true);
  interactionDocument.removeEventListener('pointerup',onPointerUp,true);
  interactionDocument.removeEventListener('pointercancel',onPointerCancel,true);
  interactionDocument.removeEventListener('keydown',onKeyDown,true);
  interactionDocument.removeEventListener('keyup',onKeyUp,true);window.removeEventListener('blur',onBlur);
 }});
}
