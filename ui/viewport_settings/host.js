/** WINDOWS-1 — one authoritative main lighting panel, one detached live view.
 * This module owns all cross-window transport. No renderer, document or lighting
 * implementation is imported into the detached WebView.
 */
export const VIEWPORT_SETTINGS_LABEL='viewport-settings';
const STATE_EVENT='rw-viewport-settings-state';
const REQUEST_EVENT='rw-viewport-settings-request';
const CONTROL_EVENT='rw-viewport-settings-control';
const HIDDEN_EVENT='rw-viewport-settings-hidden';
// S20F98: send changing Progressive text without cloning the whole settings DOM.
export const VIEWPORT_SETTINGS_PROGRESS_EVENT='rw-viewport-settings-progress';
export function readProgressText(panel){
 const value=panel?.querySelector?.('.rw-rt-quality-progress')?.textContent;
 return typeof value==='string'&&value.length<=160?value:null;
}

export function readFinalProgress(panel){const n=panel?.querySelector?.('.rw-final-settings');if(!n)return null;const p=n.querySelector('progress'),s=n.querySelector('.rw-final-status'),c=n.querySelector('.rw-final-actions button:nth-child(2)');return p&&s&&c?{value:p.value,max:p.max,text:s.textContent,cancelDisabled:c.disabled}:null;}

/** Copy current DOM presentation; no parallel settings state or duplicate listeners. */
export function snapshotControls(element,revision){
 if(!element||!Number.isSafeInteger(revision))throw Error('WINDOWS1_PANEL_REQUIRED');
 const original=Array.from(element.querySelectorAll('button,input,select,textarea'));
 const clone=element.cloneNode(true);
 const copies=Array.from(clone.querySelectorAll('button,input,select,textarea'));
 const controls=new Map();
 original.forEach((node,i)=>{
  const copy=copies[i];if(!copy)return;
  const id=`c${i}`;controls.set(id,node);copy.dataset.vpsControl=id;
  if('disabled' in node)copy.disabled=node.disabled;
  // File picker user activation cannot cross an asynchronous window event.
  // Keep an explicit return-to-viewport action instead of a fake import button.
  if(copy.getAttribute('aria-label')==='Import HDRI'){
   copy.disabled=true;copy.title='Use the dock button to import HDRI from the main viewport';
  }
  if(node.tagName==='INPUT'){
   // Passwords/files never cross the window boundary.
   if(node.type==='file'||node.type==='password'){
    copy.disabled=true;copy.dataset.vpsUnsupported='file';
   }else{
    copy.setAttribute('value',String(node.value));copy.value=node.value;
    copy.checked=node.checked;
    if(node.checked)copy.setAttribute('checked','');else copy.removeAttribute('checked');
   }
  }else if(node.tagName==='SELECT'){
   copy.value=node.value;
   for(const o of copy.options)o.selected=o.value===node.value;
  }else if(node.tagName==='TEXTAREA'){copy.textContent=node.value;}
 });
 // No scripts are serialized. The original DOM was created with safe textContent.
 for(const script of clone.querySelectorAll('script'))script.remove();
 return {markup:clone.outerHTML,revision,controls};
}
export function applyRemoteControl(controls,payload){
 if(!payload||typeof payload!=='object'||!/^(?:c0|c[1-9]\d{0,5})$/.test(payload.id||''))return false;
 const control=controls.get(payload.id);if(!control||!control.isConnected||control.disabled)return false;
 if(payload.kind==='click'&&control.tagName==='BUTTON'){
  control.click();return true;
 }
 if((payload.kind==='input'||payload.kind==='change')&&
     ['INPUT','SELECT','TEXTAREA'].includes(control.tagName) &&
     control.type!=='file'&&control.type!=='password'){
  if(typeof payload.value!=='string'||payload.value.length>2048)return false;
  if(control.tagName==='INPUT'&&control.type==='checkbox')control.checked=payload.checked===true;
  else control.value=payload.value;
  control.dispatchEvent(new Event(payload.kind,{bubbles:true}));return true;
 }
 return false;
}
export function createViewportSettingsHost({panel,events,invoke,onHidden=()=>{},onDock=()=>{},onError=()=>{}}){
 if(!panel||typeof events?.listen!=='function'||typeof events?.emitTo!=='function'||typeof invoke!=='function')
  throw Error('WINDOWS1_MAIN_HOST_INVALID');
 let visible=false,revision=0,controls=new Map(),timer=null,disposed=false,lastProgress=null,lastFinalProgress=null;
 const unlisteners=[];
 const schedule=(ms=55)=>{
  if(!visible||disposed)return;
  if(timer!==null)clearTimeout(timer);
  timer=setTimeout(()=>{timer=null;void publish().catch(onError)},ms);
 };
 async function publish(){
  if(disposed||!visible)return;
  const snapshot=snapshotControls(panel,++revision);
  controls=snapshot.controls;
  lastProgress=readProgressText(panel);lastFinalProgress=JSON.stringify(readFinalProgress(panel));
  await events.emitTo(VIEWPORT_SETTINGS_LABEL,STATE_EVENT,{revision:snapshot.revision,markup:snapshot.markup});
 }
 const listen=async(name,callback)=>{unlisteners.push(await events.listen(name,callback))};
 const ready=Promise.all([
  listen(REQUEST_EVENT,e=>{
   if(e?.payload?.kind==='dock'){void invoke('rw_viewport_settings_hide').then(()=>{visible=false;onHidden();onDock()}).catch(onError);return}
   if(visible)void publish().catch(onError)
  }),
  listen(CONTROL_EVENT,e=>{
   if(!visible||!e?.payload||e.payload.revision!==revision){schedule(25);return}
   const handled=applyRemoteControl(controls,e.payload);
   if(handled)schedule(e.payload.kind==='input'?450:65);
  }),
  listen(HIDDEN_EVENT,()=>{visible=false;onHidden()}),
 ]);
 return {
  async open(){
   await ready;
   await invoke('rw_viewport_settings_open');
   visible=true;
   await publish();
  },
  schedule,
  // Called only after authoritative main-panel telemetry updates. No GPU readback
  // or second renderer in the detached WebView, no full-panel snapshot at 4 Hz.
  syncProgress(){
   if(!visible||disposed||revision===0)return;
   const value=readProgressText(panel),final=readFinalProgress(panel),serialized=JSON.stringify(final);
   if(value===lastProgress&&serialized===lastFinalProgress)return;
   lastProgress=value;lastFinalProgress=serialized;
   void events.emitTo(VIEWPORT_SETTINGS_LABEL,VIEWPORT_SETTINGS_PROGRESS_EVENT,
    {revision,text:value??'',final}).catch(onError);
  },
  isOpen:()=>visible,
  async dispose(){disposed=true;if(timer!==null)clearTimeout(timer);
   await ready;for(const unlisten of unlisteners)unlisten();},
 };
}
