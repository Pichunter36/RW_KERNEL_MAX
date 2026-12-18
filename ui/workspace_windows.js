/** RW Workspace Window System 0.1. View-only chrome and layout, no editor semantics. */
export const WORKSPACE_WINDOWS_LAYOUT_KEY='rw.kernel.max.workspace.windows.v1';
const glyph={
 close:'<path d="M5 5l14 14M19 5 5 19"/>',
 collapse:'<path d="m5 9 7 7 7-7"/>',
 expand:'<path d="m5 15 7-7 7 7"/>',
 pin:'<path d="m8 3 8 8m-9 1 5 5m-2-7 6-6 4 4-6 6m-2 3-5 5"/>',
};
const finite=(n,fallback)=>Number.isFinite(n)?n:fallback;
const bounded=(n,lo,hi)=>Math.max(lo,Math.min(n,Math.max(lo,hi)));
export function clampWindowPosition(position,bounds,size){
 const maxX=Math.max(0,bounds.width-Math.min(size.width,bounds.width));
 const maxY=Math.max(0,bounds.height-Math.min(size.height,bounds.height));
 return {x:bounded(finite(position.x,0),0,maxX),y:bounded(finite(position.y,0),0,maxY)};
}
export function normalizeWindowLayout(raw){
 const result={};if(!raw||typeof raw!=='object'||Array.isArray(raw))return result;
 for(const [id,value] of Object.entries(raw)){
  if(!/^[a-z0-9-]{1,48}$/.test(id)||!value||typeof value!=='object')continue;
  if(!Number.isFinite(value.x)||!Number.isFinite(value.y))continue;
  result[id]={x:Math.max(0,value.x),y:Math.max(0,value.y),collapsed:value.collapsed===true,pinned:value.pinned!==false};
 }
 return result;
}
function control(action,label,handler){
 const b=document.createElement('button');b.type='button';b.className='rw-window-control';b.title=label;b.setAttribute('aria-label',label);
 b.dataset.windowAction=action;b.innerHTML=`<svg viewBox="0 0 24 24" aria-hidden="true" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">${glyph[action]}</svg>`;
 b.addEventListener('click',e=>{e.stopPropagation();handler()});return b;
}
export function createWorkspaceWindowManager(host,{storage=typeof localStorage==='undefined'?null:localStorage}={}){
 if(!host)throw Error('WINDOW_HOST_REQUIRED');
 let saved={};try{saved=normalizeWindowLayout(JSON.parse(storage?.getItem(WORKSPACE_WINDOWS_LAYOUT_KEY)||'null'))}catch{}
 const windows=new Map();let z=40;
 const save=()=>{try{storage?.setItem(WORKSPACE_WINDOWS_LAYOUT_KEY,JSON.stringify(saved))}catch{}};
 function register({id,title,content,width=330,defaultRight=12,defaultTop=52,onVisibilityChange=null}){
  if(!/^[a-z0-9-]{1,48}$/.test(id)||windows.has(id))throw Error('WORKSPACE_WINDOW_ID_INVALID_OR_DUPLICATE');
  const root=document.createElement('section');root.className='rw-workspace-window hidden';root.setAttribute('aria-label',title);root.dataset.workspaceWindow=id;
  root.style.width=`min(${width}px, calc(100% - 16px))`;
  const header=document.createElement('header');header.className='rw-window-header';
  const titleNode=document.createElement('strong');titleNode.className='rw-window-title';titleNode.textContent=title;
  const controls=document.createElement('div');controls.className='rw-window-controls';
  const body=document.createElement('div');body.className='rw-window-body';body.appendChild(content);
  header.append(titleNode,controls);root.append(header,body);host.appendChild(root);
  const initial=saved[id];let state=initial?{...initial}:{x:0,y:defaultTop,collapsed:false,pinned:true};
  let positioned=!!initial;
  const persist=()=>{saved[id]={...state};save();};
  const focus=()=>{root.style.zIndex=String(++z)};
  function position(){
   if(!positioned){state.x=Math.max(0,host.clientWidth-root.offsetWidth-defaultRight);positioned=true;}
   const next=clampWindowPosition(state,{width:host.clientWidth,height:host.clientHeight},{width:root.offsetWidth,height:header.offsetHeight+(state.collapsed?0:Math.min(body.scrollHeight,Math.max(0,host.clientHeight-header.offsetHeight-16)))});
   state.x=next.x;state.y=next.y;root.style.left=next.x+'px';root.style.top=next.y+'px';
  }
  function setCollapsed(value){state.collapsed=!!value;root.classList.toggle('is-collapsed',state.collapsed);collapse.title=state.collapsed?'Expand window':'Collapse window';collapse.setAttribute('aria-label',collapse.title);collapse.innerHTML=`<svg viewBox="0 0 24 24" aria-hidden="true" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">${glyph[state.collapsed?'collapse':'expand']}</svg>`;position();persist();}
  function setPinned(value){state.pinned=!!value;root.classList.toggle('is-unpinned',!state.pinned);pin.setAttribute('aria-pressed',String(state.pinned));pin.title=state.pinned?'Unpin window (auto-collapse)':'Pin window open';pin.setAttribute('aria-label',pin.title);persist();}
  const api={
   show(){root.classList.remove('hidden');position();focus();onVisibilityChange?.(true);return api},
   hide(){root.classList.add('hidden');onVisibilityChange?.(false);return api},
   toggle(){return root.classList.contains('hidden')?api.show():api.hide()},
   collapse(value=true){setCollapsed(value);return api},
   focus, isOpen(){return !root.classList.contains('hidden')},element:root,body,
   getLayout(){return {...state}},
  };
  const pin=control('pin','Pin window open',()=>setPinned(!state.pinned));
  const collapse=control('collapse','Collapse window',()=>setCollapsed(!state.collapsed));
  const close=control('close','Close window',()=>api.hide());
  controls.append(pin,collapse,close); // header is the only drag handle
  root.classList.toggle('is-unpinned',!state.pinned);pin.setAttribute('aria-pressed',String(state.pinned));pin.title=state.pinned?'Unpin window (auto-collapse)':'Pin window open';pin.setAttribute('aria-label',pin.title);
  root.classList.toggle('is-collapsed',state.collapsed);
  collapse.title=state.collapsed?'Expand window':'Collapse window';collapse.setAttribute('aria-label',collapse.title);collapse.innerHTML=`<svg viewBox="0 0 24 24" aria-hidden="true" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">${glyph[state.collapsed?'collapse':'expand']}</svg>`;
  // Reuse the common frame; don't forward pointer/wheel gestures to the viewport camera.
  root.addEventListener('pointerdown',e=>{e.stopPropagation();focus()});
  root.addEventListener('wheel',e=>e.stopPropagation(),{passive:true});
  header.addEventListener('pointerdown',e=>{
   if(e.button!==0||e.target.closest('button'))return;
   e.preventDefault();e.stopPropagation();focus();const start={x:e.clientX,y:e.clientY},origin={x:state.x,y:state.y};
   header.setPointerCapture(e.pointerId);
   const move=v=>{if(v.pointerId!==e.pointerId)return;state.x=origin.x+v.clientX-start.x;state.y=origin.y+v.clientY-start.y;position();};
   const end=v=>{if(v.pointerId!==e.pointerId)return;header.removeEventListener('pointermove',move);header.removeEventListener('pointerup',end);header.removeEventListener('pointercancel',end);persist();};
   header.addEventListener('pointermove',move);header.addEventListener('pointerup',end);header.addEventListener('pointercancel',end);
  });
  windows.set(id,{api,state,root,position});return api;
 }
 function onOutside(e){if(e.target.closest?.('.rw-workspace-window'))return;
  for(const entry of windows.values()){if(entry.api.isOpen()&&!entry.state.pinned&&!entry.state.collapsed)entry.api.collapse(true);}
 }
 // Layout clamp on responsive resize; each window retains its own position.
 const resize=typeof ResizeObserver!=='undefined'?new ResizeObserver(()=>{for(const entry of windows.values())if(entry.api.isOpen())entry.position()}):null;
 resize?.observe(host);document.addEventListener('pointerdown',onOutside);
 return {register,windows,dispose(){resize?.disconnect();document.removeEventListener('pointerdown',onOutside);for(const entry of windows.values())entry.root.remove();windows.clear();}};
}
