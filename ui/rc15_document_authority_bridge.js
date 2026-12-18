/** RC15: WebView2 Composition host -> Rust authoritative Document sidecar.
 * This bootstrap runs before the editor's app.js ESM module. All document
 * commands use exactly the native `editor_dispatch` implementation.
 * No preview DocumentState and no pixel transport over this channel.
 */
(function installRc15Authority(){
 'use strict';
 // Safe when the ESM source-linker inspects the UI bundle outside a browser.
 if(typeof window==='undefined')return;
 if(!window.chrome?.webview?.postMessage)throw Error('RC15_REQUIRES_WEBVIEW2_COMPOSITION_HOST');
 let nextId=0;const pending=new Map();
 const MAX_PENDING=64;
 function invoke(cmd,args={}){
  if(typeof cmd!=='string'||!cmd||cmd.length>128) return Promise.reject(Error('RC15_INVALID_COMMAND_NAME'));
  if(pending.size>=MAX_PENDING)return Promise.reject(Error('RC15_IPC_BACKPRESSURE'));
  const id=++nextId;let json;try{json=JSON.stringify({id,cmd,args});}catch(e){return Promise.reject(e)}
  if(json.length>4_000_000)return Promise.reject(Error('RC15_REQUEST_TOO_LARGE'));
  return new Promise((resolve,reject)=>{
   const timer=setTimeout(()=>{if(pending.delete(id))reject(Error('RC15_AUTHORITY_TIMEOUT:'+cmd))},30000);
   pending.set(id,{resolve,reject,timer});
   try{window.chrome.webview.postMessage('RWI15|'+json)}catch(error){clearTimeout(timer);pending.delete(id);reject(error)}
  });
 }
 window.chrome.webview.addEventListener('message',event=>{
  const response=event.data;
  if(response?.schema!=='rw.kernel.max.document-response/0.1'||!Number.isInteger(response.id))return;
  const entry=pending.get(response.id);if(!entry)return;
  pending.delete(response.id);clearTimeout(entry.timer);
  if(response.ok===true)entry.resolve(response.result);else entry.reject(Error(String(response.error||'RC15_COMMAND_FAILED')));
 });
 window.__TAURI__={core:{invoke}};
 window.__RW_RC15_RUST_AUTHORITY__=true;
 // The dedicated Rust sidecar evaluates authoritative geometry synchronously.
 // Do not ask it for Tauri's out-of-process scheduler, which it does not own.
 window.__RW_RC15_SYNC_GEOMETRY__=true;
 async function exportProject(){
  const content=await invoke('document_export_project');
  const blob=new Blob([JSON.stringify(content,null,2)+'\n'],{type:'application/json'});
  const url=URL.createObjectURL(blob),a=document.createElement('a');
  a.href=url;a.download='rw_kernel_project.rwjson';document.body.appendChild(a);a.click();a.remove();
  setTimeout(()=>URL.revokeObjectURL(url),2000);
 }
 async function importProject(){
  const chooser=document.createElement('input');chooser.type='file';chooser.accept='.rwjson,.json,application/json';
  chooser.onchange=async()=>{
   const file=chooser.files?.[0];if(!file)return;
   try{if(file.size>3*1024*1024)throw Error('RC15_PROJECT_TOO_LARGE');
    const parsed=JSON.parse(await file.text());
    await invoke('document_import_project',{document:parsed});
    window.location.reload();
   }catch(error){console.error('RC15_IMPORT_FAILED',error);window.alert('Import failed: '+String(error))}
  };
  chooser.click();
 }
 document.addEventListener('click',event=>{
  const action=event.target?.closest?.('[data-future="Save project"],[data-future="Open project"]');
  if(!action)return;event.preventDefault();event.stopImmediatePropagation();
  void (action.dataset.future==='Save project'?exportProject():importProject()).catch(error=>{
   console.error('RC15_DOCUMENT_IO',error);window.alert(String(error));
  });
 },true);
 window.addEventListener('beforeunload',()=>{for(const p of pending.values()){clearTimeout(p.timer);p.reject(Error('RC15_HOST_NAVIGATION'))}pending.clear()});
})();
