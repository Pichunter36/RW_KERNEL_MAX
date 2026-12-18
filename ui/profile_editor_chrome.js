// R4 RC6: Profile2D shell markup only. No Document state, DOM listeners or geometry.
import {toolbarIcon} from './toolbar_icons.js';
export function profileEditorShellMarkup(){
 // Each button has a single SVG glyph; captions remain only for actions that need them.
 const toolButton=(attr,value,icon,label,title,caption='')=>`<button type="button" class="rw-profile-tool-button" ${attr}="${value}" title="${title}" aria-label="${label}">${toolbarIcon(icon)}${caption?`<span class="rw-profile-tool-caption">${caption}</span>`:''}</button>`;
 return `<header class="rw-profile-header"><strong>Profile 2D</strong><span class="rw-profile-label"></span><span class="rw-v1-modes" role="group" aria-label="2D / 3D workspace preview">${toolButton('data-preview-mode','2d','view-2d','2D view','2D only')}${toolButton('data-preview-mode','3d','view-3d','3D view','3D only')}${toolButton('data-preview-mode','split','view-split','Split 2D and 3D','Split 2D / 3D')}</span>${toolButton('data-profile-frame','', 'frame','Frame All','Frame All (F)')}<button type="button" data-profile-back title="Return to 3D workspace" aria-label="Return to 3D">Return to 3D</button></header>
  <div class="rw-profile-toolbar" role="toolbar" aria-label="Profile2D tools">
   ${toolButton('data-profile-tool','select','select','Select loops','Select complete loops')}
   ${toolButton('data-profile-tool','vertex','vertex','Edit vertices','Select and move vertices')}
   ${toolButton('data-profile-visual-edit','','dimension','Visual Edit','Show dimensions and relationships on canvas')}
   <span class="rw-profile-tool-sep" aria-hidden="true"></span>
   ${toolButton('data-profile-operation','ADD','boolean-add','Add shape','Create a positive shape')}
   ${toolButton('data-profile-operation','SUBTRACT','boolean-subtract','Subtract shape','Create a subtracting shape')}
   <span class="rw-profile-tool-sep" aria-hidden="true"></span>
   ${toolButton('data-profile-tool','polygon','polygon','Draw polygon','Draw editable polygon')}
   ${toolButton('data-profile-tool','rectangle','rectangle','Draw rectangle','Draw semantic rectangle')}
   ${toolButton('data-profile-tool','circle','circle','Draw circle','Draw semantic circle from center and radius')}
   ${toolButton('data-profile-tool','ellipse','ellipse','Draw ellipse','Draw semantic ellipse')}
   ${toolButton('data-profile-tool','regularPolygon','regular-polygon','Draw regular polygon','Draw parametric N-sided polygon')}
   ${toolButton('data-profile-tool','insert','insert','Insert vertex','Insert vertex on polygon edge')}
   <span class="rw-profile-tool-sep" aria-hidden="true"></span>
   <span class="rw-profile-tool-sep" aria-hidden="true"></span>
   ${toolButton('data-profile-align','u','align-u','Align U','Align selected vertices to shared U')}
   ${toolButton('data-profile-align','v','align-v','Align V','Align selected vertices to shared V')}
   ${toolButton('data-profile-distribute','u','distribute-u','Distribute U','Distribute vertices evenly along U')}
   ${toolButton('data-profile-distribute','v','distribute-v','Distribute V','Distribute vertices evenly along V')}
   <span class="rw-profile-tool-sep" aria-hidden="true"></span>
   <button type="button" class="rw-profile-tool-button" data-profile-snap title="Snap to step, independent of visible grid" aria-label="Snap to step" aria-pressed="false">${toolbarIcon('snap')}</button>
   <label class="rw-profile-step">Step <input data-profile-step type="number" min=".001" step="1" value="1" aria-label="Snap step mm">mm</label>
   ${toolButton('data-profile-finish','','finish','Finish polygon','Finish polygon (Enter)','Finish')}
  </div>
  <div class="rw-profile-2d-body"><svg class="rw-profile-svg" tabindex="0" aria-label="Profile2D orthographic canvas"></svg><div class="rw-profile-note hidden" role="status"></div></div>
  <footer class="rw-profile-status">Wheel: zoom · Right drag: pan · Esc: cancel <span class="rw-profile-status-text"></span></footer>`;
}

/** Pure UI ownership: creates the Profile2D shell and manages toolbar overflow.
 * Does not own model, graph, commands or Undo.
 */
export function createProfileEditorChrome(){
 const pane=document.createElement('section');pane.className='rw-profile-2d rw-profile-workspace hidden';
 pane.innerHTML=profileEditorShellMarkup();
 // Each region is created independently; the Host places them in physical Shell slots.
 const outlinePanel=document.createElement('aside');
 outlinePanel.className='rw-profile-outline';outlinePanel.setAttribute('aria-label','Profile outline');
 outlinePanel.innerHTML='<div class="rw-profile-side-head">Outline</div><div class="rw-profile-coordinate-head"><span>Point</span><span>U</span><span>V</span></div><div class="rw-profile-loops"></div>';
 const propertiesPanel=document.createElement('aside');
 propertiesPanel.className='rw-profile-properties';propertiesPanel.setAttribute('aria-label','Profile tool properties');
 propertiesPanel.innerHTML='<div class="rw-profile-side-head">Tool properties</div><div class="rw-profile-property-content"></div>';
 pane.tabIndex=-1;
 // Horizontal single-row toolbar: arrows reveal overflow without a second row.
 const toolbar=pane.querySelector('.rw-profile-toolbar');
 const rail=document.createElement('div');rail.className='rw-profile-toolbar-rail';
 const prev=document.createElement('button'),next=document.createElement('button');
 for(const [button,direction,label] of [[prev,-1,'Previous tools'],[next,1,'Next tools']]){
  button.type='button';button.className='rw-profile-toolbar-scroll';button.innerHTML=toolbarIcon(direction<0?'chevron-left':'chevron-right');
  button.setAttribute('aria-label',label);button.title=label;
  button.addEventListener('click',()=>toolbar.scrollBy({left:direction*220,behavior:'smooth'}));
 }
 pane.insertBefore(rail,toolbar);rail.append(prev,toolbar,next);
 const updateToolbarOverflow=()=>{
  const overflow=toolbar.scrollWidth>rail.clientWidth+2;
  rail.classList.toggle('has-overflow',overflow);
  prev.disabled=toolbar.scrollLeft<=1;
  next.disabled=toolbar.scrollLeft+toolbar.clientWidth>=toolbar.scrollWidth-2;
 };
 toolbar.addEventListener('scroll',updateToolbarOverflow,{passive:true});

 return {pane,outlinePanel,propertiesPanel,rail,updateToolbarOverflow};
}
