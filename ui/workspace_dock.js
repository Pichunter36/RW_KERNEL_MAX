/** RW Workspace Dock Host 0.1 — geometry/editor agnostic.
 * Owns bottom-pane visibility, one-active-editor policy and resize/layout only.
 * Editor state, Document commands and rendering are never owned by this host.
 */
export const WORKSPACE_DOCK_LAYOUT_KEY='rw.kernel.max.workspace.dock.v1';
const isId=id=>typeof id==='string'&&/^[a-z][a-z0-9-]{0,47}$/.test(id);
export const clampDockHeight=(height,available)=>{
 const max=Math.max(170,Math.floor(Number.isFinite(available)?available*.8:400));
 return Math.min(max,Math.max(170,Number.isFinite(height)?height:300));
};
export function readDockHeights(raw){
 if(!raw||typeof raw!=='object'||Array.isArray(raw))return {};
 const result={};for(const [key,value] of Object.entries(raw))if(isId(key)&&Number.isFinite(value)&&value>=170&&value<=10000)result[key]=value;
 return result;
}
export function createWorkspaceDock(host,{storage=typeof localStorage==='undefined'?null:localStorage,onChange=()=>{}}={}){
 if(!host)throw Error('WORKSPACE_DOCK_HOST_REQUIRED');
 let saved={};try{saved=readDockHeights(JSON.parse(storage?.getItem(WORKSPACE_DOCK_LAYOUT_KEY)||'null'))}catch{}
 const editors=new Map();let current=null;
 const save=()=>{try{storage?.setItem(WORKSPACE_DOCK_LAYOUT_KEY,JSON.stringify(saved))}catch{}};
 const bounds=()=>host.clientHeight||window.innerHeight||720;
 const onResize=()=>{if(current){const item=editors.get(current);if(item)applyHeight(current,item)}};
 function applyHeight(id,item){const height=clampDockHeight(saved[id]??item.defaultHeight,bounds());item.root.style.height=height+'px';}
 function register({id,root,defaultHeight=300,gripSelector='.construction-resize',onShow=()=>{},onHide=()=>{}}){
  if(!isId(id)||editors.has(id)||!root||root.parentElement!==host)throw Error('WORKSPACE_DOCK_REGISTRATION_INVALID');
  root.classList.add('rw-dock-editor','hidden');root.dataset.dockEditor=id;
  const item={root,defaultHeight,onShow,onHide};editors.set(id,item);
  const grip=root.querySelector(gripSelector);
  if(grip){grip.addEventListener('pointerdown',e=>{
    if(e.button!==0)return;e.preventDefault();e.stopPropagation();
    grip.setPointerCapture?.(e.pointerId);const start=e.clientY,begin=root.getBoundingClientRect().height;
    const move=ev=>{if(ev.pointerId!==e.pointerId)return;root.style.height=clampDockHeight(begin+start-ev.clientY,bounds())+'px';onChange();};
    const end=ev=>{if(ev.pointerId!==e.pointerId)return;grip.removeEventListener('pointermove',move);grip.removeEventListener('pointerup',end);grip.removeEventListener('pointercancel',end);
      saved[id]=root.getBoundingClientRect().height;save();onChange();};
    grip.addEventListener('pointermove',move);grip.addEventListener('pointerup',end);grip.addEventListener('pointercancel',end);
  });
   grip.addEventListener('keydown',e=>{if(!['ArrowUp','ArrowDown'].includes(e.key))return;e.preventDefault();
    const step=e.shiftKey?30:10,old=root.getBoundingClientRect().height;
    const height=clampDockHeight(old+(e.key==='ArrowUp'?step:-step),bounds());root.style.height=height+'px';saved[id]=height;save();onChange();});
  }
  return {open:()=>open(id),close:()=>close(id),toggle:()=>toggle(id),isOpen:()=>current===id};
 }
 function open(id){const item=editors.get(id);if(!item)throw Error('WORKSPACE_DOCK_EDITOR_UNKNOWN');
  if(current===id)return true;
  if(current){const previous=editors.get(current);previous.root.classList.add('hidden');previous.onHide();}
  current=id;applyHeight(id,item);item.root.classList.remove('hidden');item.onShow();onChange();return true;
 }
 function close(id=current){if(!id||current!==id)return false;const item=editors.get(id);item.root.classList.add('hidden');item.onHide();current=null;onChange();return true;}
 function toggle(id){return current===id?close(id):open(id);}
 window.addEventListener?.('resize',onResize);
 return {register,open,close,toggle,isOpen:id=>current===id,active:()=>current,
  dispose(){window.removeEventListener?.('resize',onResize);for(const item of editors.values())item.root.classList.remove('rw-dock-editor');editors.clear();current=null;}};
}
