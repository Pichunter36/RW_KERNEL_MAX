// J1: browser/WebView file transfer. Rust is the only import authority / GLB builder.
export const FILE_CONTRACT='RW_CONSTRUCTION_JSON_1.0';
export function safeConstructionFileName(name,ext){
 const stem=String(name||'Construction').replace(/[<>:"/\\|?*\x00-\x1f]/g,'_').trim().replace(/[. ]+$/g,'').slice(0,88)||'Construction';
 return stem+'.'+ext;
}
export function assertConstructionFile(value){
 if(!value||Array.isArray(value)||typeof value!=='object'||value.contract!==FILE_CONTRACT||!value.construction||!value.source?.objectTypeId||!value.source?.providerId||!value.parameterValues||typeof value.parameterValues!=='object'||Array.isArray(value.parameterValues)){throw Error('J1_FILE_CONTRACT_INVALID')}
 return value;
}
export async function readConstructionFile(file){
 if(!file||file.size>4*1024*1024)throw Error('J1_FILE_TOO_LARGE');
 const text=await file.text();let value;
 try{value=JSON.parse(text);}catch{throw Error('J1_JSON_SYNTAX_INVALID')}
 return assertConstructionFile(value);
}
export function requestConstructionSaveTarget(name){
 if(typeof window.showSaveFilePicker!=='function')return null;
 // Must run synchronously from the original menu click, before Rust evaluation/IPC.
 const request=window.showSaveFilePicker({suggestedName:name});
 request.catch(()=>{}); // prevent unhandled rejection if user cancels before Rust finishes
 return request;
}
export async function saveConstructionFile(name,bytes,mime='application/octet-stream',handleOrPromise=null){
 const payload=bytes instanceof Uint8Array?bytes:typeof bytes==='string'?bytes:Uint8Array.from(bytes);
 const blob=new Blob([payload],{type:mime});
 if(handleOrPromise){
  try{const handle=await handleOrPromise;
    const writer=await handle.createWritable();await writer.write(blob);await writer.close();return 'saved';
  }catch(e){if(e?.name==='AbortError')return 'cancelled';throw e}
 }
 // Chromium / WebView2 download fallback; the final file location is controlled by the Host.
 const url=URL.createObjectURL(blob);
 try{const a=document.createElement('a');a.href=url;a.download=name;a.style.display='none';document.body.append(a);a.click();a.remove();return 'requested';}
 finally{setTimeout(()=>URL.revokeObjectURL(url),60000)}
}
export async function chooseConstructionJson(){
 return new Promise(resolve=>{const input=document.createElement('input');input.type='file';input.accept='.json,application/json';input.style.display='none';document.body.append(input);
  let finished=false;const end=file=>{if(finished)return;finished=true;input.remove();resolve(file)};
  input.addEventListener('change',()=>end(input.files?.[0]||null),{once:true});
  // Some hosts do not dispatch change on cancellation; prevent persistent orphan DOM.
  input.addEventListener('cancel',()=>end(null),{once:true});input.click();
 });
}

/** Non-authoritative review of the proposed replacement, before native strict preflight. */
export function reviewConstructionImport(root,objectName,document){
 return new Promise(resolve=>{
  root.querySelector('.construction-import-review')?.remove();
  const overlay=window.document.createElement('div');overlay.className='construction-import-review';overlay.setAttribute('role','dialog');overlay.setAttribute('aria-modal','true');overlay.setAttribute('aria-label','Review Construction JSON import');
  const title=window.document.createElement('div');title.className='construction-import-review-title';title.textContent='IMPORT CONSTRUCTION JSON';
  const description=window.document.createElement('p');description.textContent=`Replace the Construction of “${objectName}”? Imported: ${document.construction.nodes?.length??0} nodes, ${document.construction.connections?.length??0} connections, ${document.construction.interfaceParameters?.length??0} parameters. Native validation runs before replacement; one Undo restores the previous graph.`;
  const source=window.document.createElement('p');source.className='construction-import-review-source';source.textContent=`Source: ${document.source.objectTypeId} · ${document.source.providerId}`;
  const actions=window.document.createElement('div');actions.className='construction-import-review-actions';
  const cancel=window.document.createElement('button');cancel.type='button';cancel.textContent='CANCEL';
  const apply=window.document.createElement('button');apply.type='button';apply.textContent='IMPORT JSON';apply.className='primary';
  const finish=accepted=>{overlay.remove();resolve(accepted)};
  cancel.addEventListener('click',()=>finish(false));apply.addEventListener('click',()=>finish(true));
  overlay.addEventListener('keydown',e=>{if(e.key==='Escape'){e.preventDefault();e.stopPropagation();finish(false)}});
  actions.append(cancel,apply);overlay.append(title,description,source,actions);root.append(overlay);cancel.focus();
 });
}
