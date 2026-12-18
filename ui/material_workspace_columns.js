/** Material Workspace column layout — user UI preference only.
 * Owns 3-pane widths and pointer/keyboard resizing; does not import any
 * material, lighting, renderer, construction or Document modules.
 */
export const MATERIAL_COLUMN_LAYOUT_KEY='rw.kernel.max.material.columns.v1';
export const DEFAULT_MATERIAL_COLUMNS=Object.freeze({library:.25,properties:.30});
export function readMaterialColumns(value,defaults=DEFAULT_MATERIAL_COLUMNS){
 if(!value||typeof value!=='object'||Array.isArray(value))return {...defaults};
 const {library,properties}=value;
 if(!Number.isFinite(library)||!Number.isFinite(properties)||library<.12||properties<.12||library>.65||properties>.65||library+properties>.83)
  return {...defaults};
 return {library,properties};
}
export function materialColumnPixels(width,ratios=DEFAULT_MATERIAL_COLUMNS){
 const area=Math.max(0,Number(width)||0)-12;
 if(area<=0)return {library:0,properties:0,preview:0};
 const minLibrary=Math.min(180,area*.24),minProperties=Math.min(210,area*.28),minPreview=Math.min(190,area*.30);
 const clamp=(n,a,b)=>Math.max(a,Math.min(b,n));
 const library=clamp(ratios.library*area,minLibrary,area-minProperties-minPreview);
 const properties=clamp(ratios.properties*area,minProperties,area-library-minPreview);
 return {library,properties,preview:area-library-properties};
}
export function resizeMaterialColumns(width,ratios,side,delta){
 const area=Math.max(0,(Number(width)||0)-12);
 const current=materialColumnPixels(width,ratios);
 if(area<=0||!Number.isFinite(delta))return readMaterialColumns(ratios);
 const next=side==='library'?{library:(current.library+delta)/area,properties:current.properties/area}:
  side==='properties'?{library:current.library/area,properties:(current.properties-delta)/area}:readMaterialColumns(ratios);
 // Let the pixel clamp handle all bounds, including narrow windows.
 const pixels=materialColumnPixels(width,next);
 return {library:pixels.library/area,properties:pixels.properties/area};
}
export function createMaterialWorkspaceColumns(container,{storage=typeof localStorage==='undefined'?null:localStorage,key:MATERIAL_KEY=MATERIAL_COLUMN_LAYOUT_KEY,defaults=DEFAULT_MATERIAL_COLUMNS}={}){
 if(!container)throw Error('MATERIAL_COLUMNS_HOST_REQUIRED');
 let ratios={...defaults};
 try{ratios=readMaterialColumns(JSON.parse(storage?.getItem(MATERIAL_KEY)||'null'),defaults)}catch{}
 let active=null,disposed=false;
 const width=()=>container.getBoundingClientRect().width;
 const update=()=>{
  if(disposed)return;
  const {library,properties}=materialColumnPixels(width(),ratios);
  if(library<=0||properties<=0)return;
  container.style.gridTemplateColumns=library+'px 6px minmax(0,1fr) 6px '+properties+'px';
 };
 const save=()=>{try{storage?.setItem(MATERIAL_KEY,JSON.stringify(ratios))}catch{}};
 function start(e){
  if(e.button!==0)return;
  const grip=e.currentTarget,side=grip.dataset.column;
  if(side!=='library'&&side!=='properties')return;
  e.preventDefault();e.stopPropagation();
  const startX=e.clientX,startRatios={...ratios};active={pointerId:e.pointerId,side,startX,startRatios,grip};
  grip.setPointerCapture?.(e.pointerId);
 }
 function move(e){if(!active||active.pointerId!==e.pointerId)return;e.preventDefault();e.stopPropagation();
  ratios=resizeMaterialColumns(width(),active.startRatios,active.side,e.clientX-active.startX);update();
 }
 function stop(e){if(!active||active.pointerId!==e.pointerId)return;active=null;save();e.stopPropagation();}
 function key(e){if(!['ArrowLeft','ArrowRight','Home'].includes(e.key))return;e.preventDefault();e.stopPropagation();
  if(e.key==='Home')ratios={...defaults};
  else ratios=resizeMaterialColumns(width(),ratios,e.currentTarget.dataset.column,(e.key==='ArrowRight'?1:-1)*(e.shiftKey?32:12));
  update();save();
 }
 function suspend(){if(!active)return;const {grip,pointerId}=active;active=null;save();if(grip.hasPointerCapture?.(pointerId))grip.releasePointerCapture(pointerId);}
 const reset=()=>{ratios={...defaults};update();save()};
 const grips=[...container.querySelectorAll('.rw-material-column-grip')];
 for(const grip of grips){
  grip.addEventListener('pointerdown',start);grip.addEventListener('pointermove',move);
  grip.addEventListener('pointerup',stop);grip.addEventListener('pointercancel',stop);grip.addEventListener('lostpointercapture',stop);
  grip.addEventListener('keydown',key);grip.addEventListener('dblclick',reset);
 }
 const observer=typeof ResizeObserver==='undefined'?null:new ResizeObserver(update);
 observer?.observe(container);
 update();
 return {refresh:update,reset,suspend,
  dispose(){if(disposed)return;suspend();disposed=true;observer?.disconnect();for(const grip of grips){
   grip.removeEventListener('pointerdown',start);grip.removeEventListener('pointermove',move);grip.removeEventListener('pointerup',stop);
   grip.removeEventListener('pointercancel',stop);grip.removeEventListener('lostpointercapture',stop);grip.removeEventListener('keydown',key);grip.removeEventListener('dblclick',reset);
  }}};
}
