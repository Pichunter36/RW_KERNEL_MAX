/** II3-TOOLBAR: quiet icon-first controls. DOM is only a projection of the
 * ViewportGateway-owned state, never a second renderer/mode authority.
 */
const ICON={
 'solid':'<rect x="4.5" y="4.5" width="15" height="15" rx="2"/><path d="M7 15V9l5-2 5 2v6l-5 2Z"/>',
 'solid-feature':'<path d="M4 4h16v16H4z"/><path d="m7 17 5-10 5 10" stroke-width="2.3"/>',
 'hidden-line':'<rect x="4" y="4" width="16" height="16" rx="1"/><path d="M5 19 19 5"/><path d="M5 5 19 19" stroke-dasharray="1.4 2.6"/>',
 'x-ray':'<circle cx="12" cy="12" r="8"/><path d="M4 12h16 M12 4v16" stroke-dasharray="2 2.5"/><circle cx="12" cy="12" r="2"/>',
 'clay':'<path d="M5 18Q2 10 9 5q6-5 10 3 5 10-4 12Q8 22 5 18Z"/><path d="M8 16q1-7 8-8"/>',
 'beauty':'<path d="M12 2a10 10 0 1 0 10 10"/><path d="M12 2v20 M5 5l14 14"/><circle cx="16" cy="8" r="2"/>',
 'beauty-progressive':'<path d="M12 2a10 10 0 1 0 10 10"/><path d="M12 2v20 M5 5l14 14"/><circle cx="16" cy="8" r="2"/><path d="M7 19h10" stroke-dasharray="1.4 1.8"/>',
 'wire':'<path d="m12 3 8 4.5v9L12 21l-8-4.5v-9Z M4 7.5l8 4.5 8-4.5 M12 12v9 M4 16.5l8-4.5 8 4.5"/>',
 'solid-wire':'<path d="m12 3 8 4.5v9L12 21l-8-4.5v-9Z M4 7.5l8 4.5 8-4.5 M12 12v9 M4 7.5l16 9M20 7.5l-16 9"/>',
 'ghost':'<path d="M5 17V9a7 7 0 0 1 14 0v8l-3-2-4 3-4-3-3 2Z"/><path d="M9 10h1m4 0h1"/>',
 'more':'<circle cx="5" cy="12" r="1.1"/><circle cx="12" cy="12" r="1.1"/><circle cx="19" cy="12" r="1.1"/>',
 'grid':'<path d="M4 4h16v16H4Z M9.3 4v16M14.7 4v16 M4 9.3h16M4 14.7h16"/>',
 'snap':'<path d="M5 5v10a7 7 0 0 0 14 0V5h-5v10a2 2 0 0 1-4 0V5Z"/><path d="M5 10h5 M14 10h5"/>',
 'cad-snap':'<path d="M5 5v10a7 7 0 0 0 14 0V5h-5v10a2 2 0 0 1-4 0V5Z"/><circle cx="12" cy="13" r="2.4"/>',
 'space':'<path d="M12 3v18 M3 12h18 M12 3l-3 3m3-3 3 3 M21 12l-3-3m3 3-3 3"/><circle cx="12" cy="12" r="2.4"/>',
 'pivot':'<path d="M4 4h16v16H4Z"/><path d="M12 7v10 M7 12h10"/><circle cx="12" cy="12" r="2"/>',
 'camera':'<path d="m12 3 8 5v9l-8 4-8-4V8Z M4 8l8 5 8-5"/>',
 'projection':'<path d="M4 6h11v11H4Z M4 6l6-3h10v11l-5 3 M15 6l5-3"/>',
 'lens':'<circle cx="12" cy="12" r="8"/><circle cx="12" cy="12" r="3"/><path d="M4 12h5 M15 12h5"/>',
 'graph':'<rect x="2.5" y="7.5" width="7" height="9" rx="1"/><rect x="14.5" y="7.5" width="7" height="9" rx="1"/><path d="M9.5 12h5"/>',
 };
const icon=name=>`<svg viewBox="0 0 24 24" aria-hidden="true" focusable="false">${ICON[name]}</svg>`;
const by=(root,selector)=>[...root.querySelectorAll(selector)];
export function mountNativeViewportToolbar({root,toolbar,onTool=null,onConstruction=null,onMessage=()=>{}}={}){
 if(!root||!toolbar)throw Error('RW08_II3_TOOLBAR_MOUNT_INVALID');
 const actions=root.querySelector('#rw-native-actions');
 if(!actions)throw Error('RW08_II3_TOOLBAR_SLOTS_MISSING');
 function button({attr,value='',name,title,label=title}){
  const element=document.createElement('button');element.type='button';element.className='tool icon-button rw-quiet-button';
  element.setAttribute(attr,value);element.title=title;element.setAttribute('aria-label',label);
  element.setAttribute('aria-pressed','false');element.innerHTML=icon(name);return element;
 }
 const grid=button({attr:'data-native-grid',name:'grid',title:'Scene Grid · G'});
 const snap=button({attr:'data-native-snap',name:'snap',title:'Step/Grid Snap (cycle)'});
 const cadSnap=button({attr:'data-native-cad-snap',name:'cad-snap',title:'CAD point Snap'});
 const space=button({attr:'data-native-space',name:'space',title:'World / Local axes'});
 const pivot=button({attr:'data-native-pivot',name:'pivot',title:'Object pivot / Local origin'});
 const projection=button({attr:'data-native-projection',name:'projection',title:'Perspective / Orthographic'});
 const lens=button({attr:'data-native-lens',name:'lens',title:'Perspective FOV · 40°'});
 const graph=button({attr:'data-construction-open',name:'graph',title:'Construction Graph'});
 actions.append(grid,snap,cadSnap,space,pivot,projection,lens,graph);
 function render(s){
  for(const b of by(root,'[data-cad-mode]')){
   const selected=b.dataset.cadMode===s.cadMode;b.classList.toggle('active',selected);
   b.setAttribute('aria-pressed',String(selected));b.disabled=!s.nativeReady&&b.dataset.cadMode!=='OBJECT';
  }
  const toggle=(b,active,title,disabled=false)=>{b.classList.toggle('active',Boolean(active));b.setAttribute('aria-pressed',String(Boolean(active)));b.title=title;b.setAttribute('aria-label',title);b.disabled=disabled;};
  toggle(grid,s.gridVisible,'Scene Grid · '+(s.gridVisible?'On':'Off')+' · G',!s.nativeReady);
  toggle(snap,s.snapMode!=='OFF','Snap: '+s.snapMode+' · cycle OFF / STEP / GRID');
  toggle(cadSnap,s.cadSnap,'CAD Snap · '+(s.cadSnap?'On':'Off'),!s.nativeReady);
  toggle(space,s.space==='local','Axes: '+s.space.toUpperCase()+' · click to switch');
  toggle(pivot,s.pivot==='origin','Pivot: '+s.pivot.toUpperCase()+' · click to switch');
  toggle(projection,s.projection==='ortho',s.projection==='ortho'?'Orthographic · switch to Perspective':'Perspective · switch to Orthographic');
  lens.hidden=s.projection==='ortho';lens.disabled=s.projection==='ortho';
  lens.title=`Perspective lens · ${s.perspectiveFovDeg}° · cycle 35/40/50/62`;
  lens.setAttribute('aria-label',lens.title);
 }
 const unsubscribe=toolbar.subscribe(render);
 function invokeAction(run){try{run();}catch(error){onMessage(String(error),true);}}
 const handleClick=e=>{
  const selection=e.target.closest('[data-cad-mode]');if(selection){invokeAction(()=>{
   toolbar.setCadMode(selection.dataset.cadMode);if(selection.dataset.cadMode!=='OBJECT')onTool?.('select');});return;}
  if(e.target.closest('[data-native-grid]')){invokeAction(()=>toolbar.setGridVisible(!toolbar.snapshot().gridVisible));return;}
  if(e.target.closest('[data-native-snap]')){invokeAction(()=>{const modes=['OFF','STEP','GRID'],current=toolbar.snapshot().snapMode;
   toolbar.setSnapMode(modes[(modes.indexOf(current)+1)%modes.length]);});return;}
  if(e.target.closest('[data-native-cad-snap]')){invokeAction(()=>toolbar.setCadSnapEnabled(!toolbar.snapshot().cadSnap));return;}
  if(e.target.closest('[data-native-space]')){invokeAction(()=>toolbar.setSpace(toolbar.snapshot().space==='world'?'local':'world'));return;}
  if(e.target.closest('[data-native-pivot]')){invokeAction(()=>toolbar.setPivot(toolbar.snapshot().pivot==='object'?'origin':'object'));return;}
  if(e.target.closest('[data-native-projection]')){invokeAction(()=>toolbar.setProjection(toolbar.snapshot().projection==='ortho'?'persp':'ortho'));return;}
  if(e.target.closest('[data-native-lens]')){invokeAction(()=>{const presets=[35,40,50,62];const current=toolbar.snapshot().perspectiveFovDeg;toolbar.setPerspectiveFov(presets[(presets.indexOf(current)+1)%presets.length]);});return;}
  if(e.target.closest('[data-construction-open]')){onConstruction?.();return;}
 };
 // Only our controls use this handler. Existing Q/W/E/R/D registry remains in app.
 actions.addEventListener('click',handleClick);
 const selectionGroup=root.querySelector('.rw-cad-pick-tools');selectionGroup?.addEventListener('click',handleClick);
 return Object.freeze({syncTool(tool){for(const b of by(root,'[data-tool]')){
  const active=b.dataset.tool===tool;b.classList.toggle('active',active);b.setAttribute('aria-pressed',String(active));}},
  dispose(){unsubscribe();actions.removeEventListener('click',handleClick);
   selectionGroup?.removeEventListener('click',handleClick);}});
}
