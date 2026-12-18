/** Managed image admission. Ownership is a project policy, interpretation remains explicit. */
import {openEditorDialog} from './editor_dialog.js';
import {el,actionRow,note} from './property_controls.js';
import {importSelectedTexture} from '../../material_texture_drafts.js';

// Native picker is the only authority for this temporary path. No project write,
// no source record, and no compilation before explicit confirmation.
export function parsePickedImage(raw){
 const bytes=raw instanceof ArrayBuffer?new Uint8Array(raw):raw instanceof Uint8Array?raw:null;
 const fail=()=>{throw Error('Invalid image selection');};
 if(!bytes)fail();if(!bytes.length)return null;
 if(bytes.length<39||bytes.length>80*1024*1024+262148)fail();
 const n=new DataView(bytes.buffer,bytes.byteOffset,bytes.byteLength).getUint32(0,true);
 if(n<2||n>262144||4+n+33>bytes.length)fail();
 let header;try{header=JSON.parse(new TextDecoder('utf-8',{fatal:true}).decode(bytes.subarray(4,4+n)));}catch{fail();}
 const png=bytes.subarray(4+n);
 if(!header||typeof header.path!=='string'||!header.path.trim()||header.path.length>32767||!/^sha256:[0-9a-f]{64}$/.test(header.sha256)||!Number.isInteger(header.byteLength)||header.byteLength<18||header.byteLength>80*1024*1024||header.previewLength!==png.length||!['PNG','JPEG','TGA','TIFF'].includes(header.format)||(header.format==='PNG'&&header.byteLength!==png.length)||png.length>80*1024*1024||![137,80,78,71,13,10,26,10].every((v,i)=>png[i]===v))fail();
 const d=new DataView(png.buffer,png.byteOffset,png.byteLength),width=d.getUint32(16),height=d.getUint32(20);
 if(d.getUint32(8)!==13||d.getUint32(12)!==0x49484452||width<1||width>4096||height<1||height>4096)fail();
 const name=header.path.split(/[\\/]/).pop();if(!name||[...name].length>160)fail();
 return {path:header.path,sha256:header.sha256,name,width,height,png,format:header.format};
}
export function openTextureImport(owner,{invoke,guard,report,onImported,input=null,channels=null,onClose=()=>{},replace=false,impact=0,libraryReplace=false,detachesLibrary=false}){
 const capture=guard();let previewUrl=null;
 const release=()=>{if(previewUrl){URL.revokeObjectURL(previewUrl);previewUrl=null;}};
 return openEditorDialog(owner,libraryReplace?'REPLACE LIBRARY SOURCE':replace?'REPLACE TEXTURE':'IMPORT TEXTURE',({dialog,body,actions,close})=>{
  dialog.classList.add('rw-me-compact-import');
  let encoding='COLOR',busy=false,picking=false,selection=null,ready=false;
  const live=()=>capture()&&dialog.open&&dialog.isConnected;
  const preview=el('img','rw-me-import-preview');preview.alt='';preview.hidden=true;preview.draggable=false;
  const placeholder=el('div','rw-me-import-placeholder','IMAGE');
  const previewBox=el('div','rw-me-import-preview-box');previewBox.append(placeholder,preview);
  const name=el('span','rw-me-import-name','No file selected'),dimensions=note('PNG / JPEG / TGA / TIFF · up to 4096 px');
  const status=note('');status.classList.add('rw-me-import-status');status.setAttribute('role','status');status.hidden=true;
  function message(text){status.textContent=text;status.hidden=!text;}
  const pick=actionRow('Choose file',async()=>{
   if(picking||busy||!live())return;picking=true;update();message(libraryReplace?'New Library revision · followers update.':detachesLibrary?'Replace stops following Library.':'');
   try{
    const next=parsePickedImage(await invoke('rw_texture_pick_import_image'));
    if(!live()||!next)return;
    preview.onload=preview.onerror=null;preview.removeAttribute('src');release();selection=next;ready=false;preview.hidden=true;placeholder.hidden=false;
    name.textContent=next.name;name.title=next.path;dimensions.textContent=next.width+' × '+next.height+' · '+next.format;
    const url=URL.createObjectURL(new Blob([next.png],{type:'image/png'}));previewUrl=url;
    preview.onload=()=>{if(selection!==next)return;release();if(!live())return;ready=preview.naturalWidth===next.width&&preview.naturalHeight===next.height;preview.hidden=!ready;placeholder.hidden=ready;if(!ready)message('Image dimensions do not match PNG header.');update();};
    preview.onerror=()=>{if(selection!==next)return;release();ready=false;preview.hidden=true;placeholder.hidden=false;message('Cannot display selected image. Choose another file.');update();};
    preview.src=url;
   }catch(e){if(live()){selection=null;ready=false;preview.onload=preview.onerror=null;preview.removeAttribute('src');release();preview.hidden=true;placeholder.hidden=false;name.textContent='No valid file selected';name.removeAttribute('title');dimensions.textContent='PNG / JPEG / TGA / TIFF · up to 4096 px';message(String(e));}report('TEXTURE PICK · '+String(e),true);}
   finally{picking=false;update();}
  },false,'folder');
  const submit=actionRow('Import',async()=>{
   if(busy||picking||!ready||!selection||!capture()||!dialog.open||!dialog.isConnected)return;
   const selected=selection;
   busy=true;dialog.inert=true;message('Compiling and saving…');update();report(status.textContent,false);
   const slot=input??(encoding==='COLOR'?'base_color':'specular_roughness'),lane=channels??(encoding==='COLOR'?'rgb':'r');
   try{
    const ref=await importSelectedTexture(selected.path,invoke,slot,lane,true,selected.sha256);
    if(!capture()||!dialog.open||!dialog.isConnected)throw Error('MATERIAL_EDITOR_STALE_STATE');
    await onImported(ref,slot,lane,selected.name);close();
   }catch(e){if(live())message(String(e));report('TEXTURE IMPORT · '+String(e),true);}
   finally{busy=false;dialog.inert=false;update();}
  },true,'addImage');
  const submitLabel=submit.querySelector('span');
  const groups=[];
  function choices(label,items,get,set){const row=el('div','rw-me-import-choice'),group=el('div','rw-me-import-segments');row.append(el('span','rw-me-import-label',label),group);
   const buttons=items.map(([value,caption,icon,tip])=>{const b=actionRow(caption,()=>{set(value);update();},false,icon);b.title=tip??caption;group.append(b);return [value,b];});groups.push({get,buttons});return row;}
  const detail=el('div','rw-me-import-detail');detail.append(name,dimensions,pick);
  if(!input)detail.append(choices('As',[['COLOR','Color','view2d','sRGB color image'],['DATA','Data','param','Linear data image']],()=>encoding,v=>encoding=v));
  else detail.append(note(input+' / '+channels));
  function update(){for(const {get,buttons} of groups)for(const [v,b] of buttons){b.classList.toggle('active',v===get());b.setAttribute('aria-pressed',String(v===get()));b.disabled=busy||picking;}
   pick.disabled=busy||picking;submit.disabled=busy||picking||!ready;const caption=replace?'Replace':'Import';submitLabel.textContent=caption;submit.title=caption;submit.setAttribute('aria-label',caption);}
  if(libraryReplace)dialog.title='New Library revision; followers update, pinned sources stay unchanged.';else if(replace)dialog.title='Replace '+impact+' current-scene bindings; mapping and ID stay unchanged.'+(detachesLibrary?' Stops following Library.':'');
  const layout=el('div','rw-me-import-layout');layout.append(previewBox,detail);body.append(layout);actions.append(status,submit);if(libraryReplace)message('New Library revision · followers update.');else if(detachesLibrary)message('Replace stops following Library.');update();
 },{onClose:()=>{release();onClose();}});
}
