// RW_KERNEL_MAX — Focused Workspace Host 1.0.
// Owns physical Shell slots only; never owns a document, profile or Undo stack.
// Any editor (Profile2D, future UV, Marking) may lease the same three regions.
const clamp=(v,a,b)=>Math.max(a,Math.min(b,v));
const DEFAULT={left:280,right:352};
const BOUNDS={left:[210,480],right:[280,570]};
const safeId=id=>typeof id==='string'&&/^[A-Z][A-Z0-9_]*$/.test(id);
export function clampFocusedLayout(layout){return {
 left:clamp(Number.isFinite(layout?.left)?layout.left:DEFAULT.left,...BOUNDS.left),
 right:clamp(Number.isFinite(layout?.right)?layout.right:DEFAULT.right,...BOUNDS.right)
};}

export function createFocusedWorkspaceService({workspace,storage=null,onLayoutChange=()=>{}}){
 if(!workspace)throw Error('FOCUSED_WORKSPACE_ROOT_REQUIRED');
 const regions={left:workspace.querySelector(':scope > .left'),center:workspace.querySelector(':scope > .center'),right:workspace.querySelector(':scope > .right')};
 if(Object.values(regions).some(v=>!v))throw Error('FOCUSED_WORKSPACE_REGIONS_REQUIRED');
 let active=null;
 const layouts=new Map();
 const key=id=>'rw_kernel_max.focused-layout.1.'+id;
 const read=id=>{
  if(!layouts.has(id)){
   let value=null;
   try{value=JSON.parse(storage?.getItem?.(key(id))||'null')}catch{}
   layouts.set(id,clampFocusedLayout(value));
  }
  return layouts.get(id);
 };
 function updateLayout(id,updates){
  const next=clampFocusedLayout({...read(id),...updates});layouts.set(id,next);
  try{storage?.setItem?.(key(id),JSON.stringify(next))}catch{}
  if(active?.editorId===id)onLayoutChange();
  return {...next};
 }
 function closeLease(lease){
  if(active!==lease)return false;
  active=null;
  // Detach each editor's content. Its own editor object remains reusable.
  for(const slot of Object.values(lease.slots))slot.remove();
  delete workspace.dataset.focusedEditor;
  onLayoutChange();
  const prior=lease.previousFocus;
  if(prior?.isConnected&&typeof prior.focus==='function'){
   try{prior.focus({preventScroll:true})}catch{prior.focus()}
  }
  return true;
 }
 return {
  open(editorId){
   if(!safeId(editorId))throw Error('FOCUSED_EDITOR_ID_INVALID');
   if(active)throw Error('FOCUSED_EDITOR_ALREADY_OPEN');
   const slots={};
   const previousFocus=workspace.ownerDocument?.activeElement||null;
   try{
    for(const [name,region] of Object.entries(regions)){
     const slot=workspace.ownerDocument.createElement('div');
     slot.className='rw-focused-slot rw-focused-slot-'+name;
     slot.dataset.focusedSlot=name;
     region.appendChild(slot);
     slots[name]=slot;
    }
    const lease={editorId,slots,previousFocus,close(){return closeLease(lease)}};
    active=lease;
    workspace.dataset.focusedEditor=editorId;
    read(editorId);onLayoutChange();
    return lease;
   }catch(err){
    Object.values(slots).forEach(slot=>slot.remove());
    active=null;delete workspace.dataset.focusedEditor;onLayoutChange();throw err;
   }
  },
  getActiveEditor(){return active?.editorId||null},
  getActiveLease(){return active},
  getLayout(editorId=active?.editorId){return editorId?{...read(editorId)}:null},
  setLayout(editorId,updates){if(!safeId(editorId))throw Error('FOCUSED_EDITOR_ID_INVALID');return updateLayout(editorId,updates)},
  close(){return active?.close()||false}
 };
}
