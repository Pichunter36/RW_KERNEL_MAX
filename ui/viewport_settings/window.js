/** WINDOWS-1 detached presentation, no direct GPU/Document mutation.
 * Interactions are forwarded to the one authoritative main editor panel.
 */
import {VIEWPORT_SETTINGS_LABEL} from './host.js';
import {VIEWPORT_SETTINGS_PROGRESS_EVENT} from './host.js';
const panel=document.getElementById('vps-panel');
const status=document.getElementById('vps-status');
const refresh=document.getElementById('vps-refresh');
const events=window.__TAURI__?.event;
let revision=-1,dragging=false,queued=null,queuedProgress=null;
const send=(name,payload)=>events?.emitTo('main',name,payload).catch(error=>{
 status.textContent='LINK ERROR';status.title=String(error);status.dataset.state='error';
});
function install(state){
 if(!state||!Number.isSafeInteger(state.revision)||typeof state.markup!=='string'||
    !state.markup.startsWith('<div')||state.markup.length>350000)return;
 if(dragging){queued=state;return}
 if(state.revision<=revision)return;
 const scroll=panel.scrollTop;
 panel.innerHTML=state.markup;
 panel.scrollTop=scroll;
 revision=state.revision;
 // A telemetry event can arrive before its matching snapshot. Apply it only
 // when the DOM revision is current, never to controls from a prior snapshot.
 if(queuedProgress){const next=queuedProgress;queuedProgress=null;installProgress(next)}
 status.textContent='LIVE';status.dataset.state='live';
}
function installProgress(payload){
 if(!payload||!Number.isSafeInteger(payload.revision)||
    typeof payload.text!=='string'||payload.text.length>160)return;
 if(payload.revision<revision)return;
 if(payload.revision>revision||dragging){queuedProgress=payload;return}
 const line=panel.querySelector('.rw-rt-quality-progress');
 if(line)line.textContent=payload.text;
 const f=payload.final,n=panel.querySelector('.rw-final-settings');
 if(n&&f&&Number.isFinite(f.value)&&Number.isFinite(f.max)&&f.max>0&&f.value>=0&&f.value<=f.max&&typeof f.text==='string'&&f.text.length<=512){const p=n.querySelector('progress'),s=n.querySelector('.rw-final-status'),c=n.querySelector('.rw-final-actions button:nth-child(2)');if(p&&s&&c){p.max=f.max;p.value=f.value;s.textContent=f.text;c.disabled=f.cancelDisabled===true;}}
}
function fire(kind,target){
 const entry=target.closest('[data-vps-control]');
 if(!entry||entry.disabled||revision<0)return;
 const payload={revision,id:entry.dataset.vpsControl,kind};
 if(kind==='input'||kind==='change'){
  payload.value=String(entry.value??'');payload.checked=entry.checked===true;
 }
 void send('rw-viewport-settings-control',payload);
}
panel.addEventListener('click',e=>{
 const node=e.target.closest('button[data-vps-control]');
 if(node){e.preventDefault();fire('click',node);}
});
panel.addEventListener('input',e=>{if(e.target.matches('[data-vps-control]'))fire('input',e.target)});
panel.addEventListener('change',e=>{if(e.target.matches('[data-vps-control]'))fire('change',e.target)});
panel.addEventListener('pointerdown',e=>{if(e.target.closest('input[type="range"]'))dragging=true});
const endDrag=()=>{if(!dragging)return;dragging=false;if(queued){const next=queued;queued=null;install(next)}
 if(queuedProgress){const next=queuedProgress;queuedProgress=null;installProgress(next)}};
window.addEventListener('pointerup',endDrag);window.addEventListener('pointercancel',endDrag);
const request=()=>{status.textContent='SYNC…';void send('rw-viewport-settings-request',{kind:'snapshot'});};
refresh.addEventListener('click',request);
document.getElementById('vps-dock').addEventListener('click',()=>{
 void send('rw-viewport-settings-request',{kind:'dock'});
});
if(events?.listen&&events?.emitTo){
 Promise.all([
  events.listen('rw-viewport-settings-state',e=>install(e.payload)),
  events.listen(VIEWPORT_SETTINGS_PROGRESS_EVENT,e=>installProgress(e.payload)),
 ]).then(()=>request()).catch(error=>{
  status.textContent='LINK ERROR';status.title=String(error);
 });
}else{status.textContent='NATIVE REQUIRED';}
// Do not request GPU frames; the main editor owns the viewport lifecycle.
void VIEWPORT_SETTINGS_LABEL;
