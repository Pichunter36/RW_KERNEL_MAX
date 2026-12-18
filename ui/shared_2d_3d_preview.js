// V1 — one focused 2D workspace, one EXISTING 3D WebGL canvas and renderer.
// The 3D viewport is temporarily reparented, never cloned/recreated. The
// native Construction evaluation and Document Authority remain unchanged.
const MODES=Object.freeze(['2d','3d','split']);
export const previewModes=MODES;
export const normalizePreviewMode=value=>MODES.includes(value)?value:'2d';
export const clampPreviewSplit=value=>Math.max(25,Math.min(75,Number.isFinite(value)?value:50));

export function createShared2D3DPreview({pane,body,svg,note,viewport,renderer,on2DResize=()=>{}}){
 if(!pane||!body||!svg||!viewport||!renderer)throw Error('V1_PREVIEW_HOST_REQUIRED');
 const doc=body.ownerDocument;
 const surface2D=doc.createElement('div');surface2D.className='rw-v1-surface rw-v1-surface-2d';
 const surface3D=doc.createElement('div');surface3D.className='rw-v1-surface rw-v1-surface-3d';
 const divider=doc.createElement('div');divider.className='rw-v1-divider';divider.setAttribute('role','separator');divider.setAttribute('aria-label','Resize 2D / 3D preview');divider.setAttribute('aria-orientation','vertical');divider.tabIndex=0;
 // Move only the editor's SVG and its note; preserve the exact same SVG and
 // event handlers across Profile2D, Path2D, Toggle and Split.
 surface2D.appendChild(svg);if(note)surface2D.appendChild(note);
 body.append(surface2D,divider,surface3D);
 let active=false,anchor=null,mode='2d',width=50,kind='profile',objectId=null,resizeGesture=null;
 const stored={profile:'2d',path:'2d'};
 function paint(){
  body.dataset.previewMode=mode;
  surface2D.hidden=mode==='3d';surface3D.hidden=mode==='2d';divider.hidden=mode!=='split';
  surface2D.style.flexBasis=mode==='split'?`calc((100% - 6px) * ${width/100})`:'100%';
  surface3D.style.flexBasis=mode==='split'?`calc((100% - 6px) * ${(100-width)/100})`:'100%';
  divider.setAttribute('aria-valuenow',String(width));divider.setAttribute('aria-valuemin','25');divider.setAttribute('aria-valuemax','75');
  for(const button of pane.querySelectorAll('[data-preview-mode]')){
   const pressed=button.dataset.previewMode===mode;
   button.setAttribute('aria-pressed',String(pressed));button.classList.toggle('active',pressed);
  }
  if(!active)return;
  // The same renderer holds the live Construction mesh delta. It must resize
  // after its already-existing WebGL host becomes visible in the new slot.
  if(mode!=='2d')renderer.render();
  if(mode!=='3d')on2DResize();
  if(typeof requestAnimationFrame==='function')requestAnimationFrame(()=>{
   if(!active)return;
   if(mode!=='2d')renderer.render();
   if(mode!=='3d')on2DResize();
  });
 }
 function setMode(value){mode=normalizePreviewMode(value);stored[kind]=mode;paint();return mode;}
 function setSplit(value){width=clampPreviewSplit(value);paint();return width;}
 function attach(nextKind='profile',id=null){
  if(active)throw Error('V1_PREVIEW_ALREADY_ATTACHED');
  if(!viewport.parentNode)throw Error('V1_VIEWPORT_ORPHANED');
  kind=nextKind==='path'?'path':'profile';objectId=id;
  anchor=doc.createComment('V1 original 3D viewport position');viewport.parentNode.insertBefore(anchor,viewport);
  surface3D.appendChild(viewport);active=true;mode=stored[kind];
  renderer.setPreviewOnly(true,objectId);
  paint();
 }
 function detach(){
  if(!active)return false;
  resizeGesture=null;
  if(anchor?.parentNode)anchor.parentNode.insertBefore(viewport,anchor);
  anchor?.remove();anchor=null;active=false;objectId=null;
  renderer.setPreviewOnly(false,null);
  body.dataset.previewMode='2d';surface2D.hidden=false;surface3D.hidden=true;divider.hidden=true;
  if(typeof requestAnimationFrame==='function')requestAnimationFrame(()=>renderer.render());
  return true;
 }
 function frame3D(){if(active&&mode!=='2d')renderer.framePreviewObject(objectId);}
 divider.addEventListener('pointerdown',e=>{
  if(!active||mode!=='split'||e.button!==0)return;
  e.preventDefault();const rect=body.getBoundingClientRect();resizeGesture={id:e.pointerId,left:rect.left,width:rect.width};
  divider.setPointerCapture(e.pointerId);
 });
 divider.addEventListener('pointermove',e=>{
  if(!resizeGesture||resizeGesture.id!==e.pointerId)return;
  setSplit((e.clientX-resizeGesture.left)/Math.max(1,resizeGesture.width)*100);
 });
 const release=()=>{resizeGesture=null};
 divider.addEventListener('pointerup',release);divider.addEventListener('pointercancel',release);
 divider.addEventListener('lostpointercapture',release);
 divider.addEventListener('keydown',e=>{
  if(!active||mode!=='split'||!['ArrowLeft','ArrowRight','Home','End'].includes(e.key))return;
  e.preventDefault();setSplit(e.key==='Home'?25:e.key==='End'?75:width+(e.key==='ArrowLeft'?-5:5));
 });
 for(const button of pane.querySelectorAll('[data-preview-mode]'))button.addEventListener('click',()=>{if(active)setMode(button.dataset.previewMode)});
 paint();
 return {attach,detach,setMode,setSplit,frame3D,get active(){return active},get mode(){return mode},get split(){return width}};
}
