// HISTORICAL RC243: not imported or mounted by RC244. Registry commands retired.
/** Read-only typed candidate picker. Does not persist a binding or copy image bytes. */
import {el,btn,note,segments,labelled} from './property_controls.js';
import {parseImageRows,parsePublishedImage,compatiblePublishedImage,imageReference,imageOpenArgs,imageKey,revisionBindingCandidate,validateBindingCheck,publishedPreviewAllowed} from '../image_resources.js';
let serial=0;
export function createPublishedImagePicker({invoke,input,guard,isMounted,report,previewPublished=()=>false}){
 const root=el('div','mp-inline'),body=el('div','mp-inline'),status=note(''),results=el('div','mp-inline'),details=el('div','mp-inline');
 const capture=guard(),prefix='pt-picker-'+Date.now()+'-'+(++serial)+'-';let epoch=0,disposed=false,expanded=false,rows=[],scope='ALL',query='',url=null,job=null,selected=null,loading=false,previewActive=false;
 const valid=token=>!disposed&&expanded&&token===epoch&&capture()&&isMounted();
 function clear(){if(previewActive){previewActive=false;previewPublished(null);}if(url)URL.revokeObjectURL(url);url=null;selected=null;details.replaceChildren();}
 function cancel(){++epoch;if(job){void invoke('rw_pt_cancel',{jobId:job}).catch(()=>{});job=null;}loading=false;clear();}
 const toggle=btn('BROWSE PUBLISHED IMAGES',()=>{if(expanded){expanded=false;cancel();body.hidden=true;toggle.setAttribute('aria-expanded','false');}else{expanded=true;body.hidden=false;toggle.setAttribute('aria-expanded','true');void list();}});
 toggle.setAttribute('aria-expanded','false');body.hidden=true;
 const search=el('input');search.type='search';search.placeholder='Search published images…';search.setAttribute('aria-label','Search published images');search.addEventListener('input',()=>{query=search.value.trim().toLowerCase();render();});
 const scopes=segments(['ALL','SELF','LIBRARY'],scope,value=>{scope=value;for(const b of scopes.querySelectorAll('button')){b.classList.toggle('active',b.textContent===value);b.setAttribute('aria-pressed',String(b.textContent===value));}render();});
 const refresh=btn('REFRESH PUBLISHED IMAGES',()=>void list());
 function render(){results.replaceChildren();refresh.disabled=loading;const list=rows.filter(r=>compatiblePublishedImage(r,input)&&(scope==='ALL'||scope===imageReference(r).scope)&&(!query||`${r.name} ${r.catalog.semantic} ${r.libraryUid??'SELF'} ${r.catalog.width}x${r.catalog.height}`.toLowerCase().includes(query)));
 for(const r of list){const b=btn(`${r.name} · r${r.revision} · ${imageReference(r).scope}`,()=>void open(r),loading);b.title=(r.libraryUid??'SELF')+' · '+r.uid;b.classList.toggle('active',selected!==null&&imageKey(selected)===imageKey(r));results.append(b);}if(!list.length&&!loading)results.append(note('No matching published images.'));}
 async function list(){if(disposed||!expanded||!capture())return;cancel();const token=epoch;loading=true;rows=[];status.textContent='Reading Pilot catalog…';render();try{const data=await invoke('rw_pt_image_list');if(!valid(token))return;rows=parseImageRows(data);status.textContent='Choose a typed image to verify its exact revision.';}catch(e){if(valid(token)){status.textContent=String(e);report('IMAGE PICKER · '+String(e),true);}}finally{if(valid(token)){loading=false;render();}}}
 async function open(row){if(loading||disposed||!expanded||!capture())return;cancel();const token=epoch,jobId=prefix+token;job=jobId;loading=true;status.textContent='Verifying image revision…';render();try{const raw=await invoke('rw_pt_image_open',imageOpenArgs(row,jobId));if(!valid(token))return;const result=parsePublishedImage(raw,row);if(!compatiblePublishedImage(result.row,input))throw Error('PT_IMAGE_INPUT_MISMATCH');selected=result.row;const c=selected.catalog;url=URL.createObjectURL(new Blob([result.png],{type:'image/png'}));const image=el('img','mp-published-image-preview');image.alt='Verified published image';image.src=url;image.draggable=false;details.append(image,note(selected.name+' · r'+selected.revision),labelled('Semantic',note(c.semantic)),labelled('Encoding',note(c.encoding)),labelled('Resolution',note(c.width+' × '+c.height)),labelled('Tile · mm',note(c.tileSizeMm.join(' × '))),note(JSON.stringify(imageReference(selected))),note('Verified source candidate · persistent material assignment not available yet.'));appendBindingCheck(selected);status.textContent='Exact revision verified';}catch(e){if(valid(token)){status.textContent=String(e);report('IMAGE PICKER · '+String(e),true);}}finally{if(job===jobId)job=null;if(valid(token)){loading=false;render();}}}
 function appendBindingCheck(row){
  const controls=el('div','mp-inline'),receipt=note('CPU input preparation · no material changes'),packed=row.catalog.encoding==='data8.rgb';let channels=packed||row.catalog.encoding==='data8.r'?'r':'rgb';
  let channelControls=null;
  if(packed){channelControls=segments(['r','g','b'],channels,value=>{if(loading)return;channels=value;for(const b of channelControls.querySelectorAll('button')){b.classList.toggle('active',b.textContent===value);b.setAttribute('aria-pressed',String(b.textContent===value));}receipt.textContent='Channel changed · check again.';});controls.append(labelled('Channel',channelControls));}
  const check=btn('CHECK MATERIAL INPUT',()=>void verify());controls.append(check,receipt);details.append(controls);
  if(input==='base_color'){
   const candidate=revisionBindingCandidate(row,input,channels);
   const hint=note('GPU candidate preview only · HIGH / BALANCED (RW Reference) · no material assignment');
   const choose=profile=>{if(!valid(epoch)||loading||selected!==row)return;if(previewPublished({binding:candidate,profile})){previewActive=true;hint.textContent=profile+' · candidate requested in REALTIME PREVIEW · not assigned';}};
   controls.append(hint,btn('PREVIEW HIGH',()=>choose('HIGH'),!publishedPreviewAllowed(candidate,'HIGH')),btn('PREVIEW BALANCED',()=>choose('BALANCED'),!publishedPreviewAllowed(candidate,'BALANCED')),btn('CLEAR CANDIDATE PREVIEW',()=>{if(previewActive){previewActive=false;previewPublished(null);}hint.textContent='GPU candidate preview cleared · not assigned';}));
   if(!publishedPreviewAllowed(candidate,'HIGH'))controls.append(note('Preview requires opaque RGB, ≤2048 px per axis and 1–10000 mm repeat.'));
  }
  async function verify(){
   if(loading||disposed||!expanded||!capture()||selected!==row)return;
   const token=++epoch,jobId=prefix+token;job=jobId;loading=true;check.disabled=true;const buttons=channelControls?[...channelControls.querySelectorAll('button')]:[];for(const b of buttons)b.disabled=true;
   receipt.textContent='Preparing exact revision in Rust…';render();
   try{const binding=revisionBindingCandidate(row,input,channels),result=validateBindingCheck(await invoke('rw_pt_image_check_binding',{jobId,binding}),binding);if(!valid(token))return;receipt.textContent=`CPU INPUT READY · ${result.mipCount} mips · ${(result.retainedMipBytes/1048576).toFixed(2)} MiB · ${result.fingerprint.slice(0,12)}… · not assigned`;}
   catch(e){if(valid(token)){receipt.textContent=String(e);report('MATERIAL INPUT CHECK · '+String(e),true);}}
   finally{if(job===jobId)job=null;if(valid(token)){loading=false;check.disabled=false;for(const b of buttons)b.disabled=false;render();}}
  }
 }
 body.append(note('Published images · read-only candidate selection'),scopes,search,refresh,status,results,details);root.append(toggle,body);
 return {element:root,dispose(){if(disposed)return;disposed=true;cancel();}};
}
