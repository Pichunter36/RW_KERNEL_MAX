/** One flat gallery for project outputs and existing scene images. No project mutation here. */
import {el,btn,note,statusNote,img,segments} from './property_controls.js';
import {readWorkspacePng} from './workspace_source_image.js';
import {parseSavedImage} from './saved_production.js';
import {parseWorkspaceCatalog,matchesInput,canPreview,workspaceReference,workspaceSceneChannels,sceneAssignmentIssue,compiledLabel,sourceOwnership} from '../workspace_textures.js';
let serial=0;
export function createWorkspaceTexturePicker({invoke,input,label=input,guard,isMounted,report,sceneAssets=[],sceneSets=[],binding=null,onAssignScene,onAssignWorkspace,onImport,onClose,allowPreview=false,previewPublished=()=>false}){
 const root=el('div','mp-texture-picker'),head=el('div','mp-picker-head'),tabs=el('div','mp-picker-tabs'),grid=el('div','mp-picker-grid'),footer=el('div','mp-picker-footer'),status=statusNote(''),pager=el('div','mp-picker-pager'),selection=el('div','mp-picker-selection');
 const capture=guard(),prefix='pt-pick-'+Date.now()+'-'+(++serial)+'-';
 let source='SCENE',disposed=false,epoch=0,page=null,selected=null,channel=binding?.channels??'r',busy=false,job=null,running=null,preview=false,error='',submitted=false;
 const thumbs=new Map(),failed=new Set(),tiles=new Map();
 const valid=t=>!disposed&&t===epoch&&capture()&&isMounted();
 const key=(r,o)=>r.key+':'+o.id;
 const clearPreview=()=>{if(preview){preview=false;previewPublished(null);}};
 const clearThumbs=()=>{for(const u of thumbs.values())URL.revokeObjectURL(u);thumbs.clear();failed.clear();};
 function cancel(){++epoch;if(job)void invoke('rw_pt_cancel',{jobId:job}).catch(()=>{});job=null;clearPreview();clearThumbs();selected=null;}
 function allowedChannels(s){if(!s)return [];if(s.row)return workspaceSceneChannels(s.output,input);if(s.asset.workspaceSource)return workspaceSceneChannels(s.asset.workspaceSource,input);if(['base_color','geometry_normal','emission_color'].includes(input))return ['rgb'];return s.asset.descriptor.channels===1?['r']:s.asset.descriptor.channels===2?['r','a']:s.asset.descriptor.channels===3?['r','g','b']:['r','g','b','a'];}
 function choose(s){if(submitted||!valid(epoch))return;clearPreview();selected=s;const channels=allowedChannels(s);if(!channels.includes(channel))channel=channels[0]??'r';for(const [id,b] of tiles){const active=id===s.id;b.classList.toggle('active',active);b.setAttribute('aria-pressed',String(active));}renderSelection();}
 function assignSelected(s){if(!valid(epoch)||selected!==s||submitted)return;if(s.row&&sceneAssignmentIssue(s.row,s.output,input,!!binding))return;if(!allowedChannels(s).includes(channel))return;submitted=true;clearPreview();if(s.row){const args=[workspaceReference(s.row,s.output),channel];if(s.row.libraryPublished&&s.row.libraryId)args.push(s.row.libraryId);onAssignWorkspace(...args);}else onAssignScene(s.asset,channel);}
 function renderSelection(){selection.replaceChildren();if(!selected){selection.append(note('Select a map.'));return;}
  const s=selected,issue=s.row?sceneAssignmentIssue(s.row,s.output,input,!!binding):'',channels=allowedChannels(s);
  selection.append(el('div','mp-picker-selected-name',s.label),note(s.row?`${s.row.width} × ${s.row.height} · ${s.output.id} · ${binding?'Keep current mapping':s.row.tileSizeMm.join(' × ')+' mm'}`:`${s.asset.descriptor.width} × ${s.asset.descriptor.height} · ${binding?'Keep current mapping':'100 mm initial repeat'}`));
  if(channels.length>1)selection.append(segments(channels.map(c=>c.toUpperCase()),channel.toUpperCase(),v=>{channel=v.toLowerCase();renderSelection();}));
  if(issue)selection.append(note(issue));
  const actions=el('div','mp-picker-actions');
  const assign=btn(binding?'REPLACE MAP':'ASSIGN MAP',()=>assignSelected(s),!!issue||!channels.length||submitted);
  if(s.row||s.asset?.workspaceSource){assign.title='Assign an exact saved workspace map';selection.append(note(s.row?.libraryPublished?'Follow Library · exact revision retained for offline use.':'Workspace reference · original set stays unchanged.'));}actions.append(assign);
  if(s.row&&allowPreview&&input==='base_color'&&canPreview(s.row,s.output))actions.append(btn(preview?'CLEAR PREVIEW':'PREVIEW',()=>{if(!valid(epoch))return;if(preview)clearPreview();else preview=previewPublished({reference:workspaceReference(s.row,s.output),profile:'RUNTIME'});renderSelection();}));
  selection.append(actions);
 }
 function markCurrent(tile,s){if((s.asset&&s.asset.id===binding?.assetId)||(s.row&&sceneAssets.some(a=>a.id===binding?.assetId&&a.workspaceSource?.bundleKey===s.row.key&&a.workspaceSource?.output===s.output.id)))tile.append(el('span','mp-picker-current','CURRENT'));}
 function card(s){const token=epoch,b=btn('',()=>{if(valid(token))choose(s);});b.classList.add('mp-picker-tile');b.addEventListener('dblclick',e=>{e.preventDefault();if(!valid(token)||submitted||selected?.id!==s.id)return;assignSelected(selected);});b.setAttribute('aria-label',s.label+' '+s.meta);b.title=s.label+' · '+s.meta+' · Double-click to assign';b.setAttribute('aria-pressed',String(selected?.id===s.id));b.classList.toggle('active',selected?.id===s.id);const tile=el('div','mp-picker-image');
  if(s.asset)tile.append(img(s.asset,invoke));else{const u=thumbs.get(s.id);if(u){const image=el('img');image.src=u;image.alt=s.label;tile.append(image);}else tile.append(note(failed.has(s.id)?'Unavailable':'Loading…'));}
  markCurrent(tile,s);
  b.append(tile,el('span','mp-picker-name',s.label),el('span','mp-picker-meta',s.meta));tiles.set(s.id,b);return b;
 }
 function projectMaps(){return (page?.rows??[]).filter(r=>!r.archived||sceneAssets.some(a=>a.id===binding?.assetId&&a.workspaceSource?.bundleKey===r.key)).flatMap(r=>r.outputs.filter(o=>matchesInput(o,input)).map(o=>({id:key(r,o),row:r,output:o,label:r.name,meta:`${o.id} · ${r.width} × ${r.height} · ${r.libraryPublished?'LIB · ':''}${sourceOwnership(r)} · ${compiledLabel(r,o.id,input)}`})));}
 function render(){if(disposed)return;tabs.replaceChildren();for(const name of ['SCENE','LIBRARY']){const b=btn(name,()=>switchSource(name),name!=='SCENE'&&!invoke);b.classList.toggle('active',source===name);b.setAttribute('aria-pressed',String(source===name));tabs.append(b);}grid.replaceChildren();tiles.clear();pager.replaceChildren();
  const maps=[...projectMaps(),...(source==='SCENE'?sceneAssets.map((a,i)=>({id:a.id,asset:a,label:a.displayName??`${a.descriptor.colorEncoding==='srgb'?'Color':'Data'} map ${String(i+1).padStart(2,'0')}`,meta:`${a.descriptor.width} × ${a.descriptor.height}`})):[])];
  for(const s of maps)grid.append(card(s));
  if(!maps.length)grid.append(note(source!=='SCENE'?(busy?'Reading saved sources…':'No compatible maps on this page.'):'No compatible scene maps.'));
  status.textContent=error||(source!=='SCENE'&&page?.errors.length?`${page.errors.length} unreadable set(s)`:'');
  if(page&&page.total>12){const previous=btn('Previous page',()=>void list(Math.max(0,page.offset-12)),page.offset===0,'left'),next=btn('Next page',()=>void list(page.next),page.next===null,'right');pager.append(previous,note(`${page.total? page.offset+1:0}–${Math.min(page.offset+12,page.total)} / ${page.total} sources`),next);}
  renderSelection();
 }
 async function thumbnail(s,token){const id=prefix+token+'-'+s.row.key.slice(0,8)+'-'+s.row.outputs.indexOf(s.output);job=id;
  try{const raw=await readWorkspacePng(invoke,{jobId:id,key:s.row.key,output:s.output.id},()=>valid(token));if(!valid(token))return;const result=parseSavedImage(raw,s.row.key,s.output.id),entry=result.receipt.outputs.find(x=>x.id===s.output.id);if(entry.sha256!==s.output.sha256)throw Error('PT_WORKSPACE_SOURCE_MISMATCH');
   const k=Math.min(1,128/Math.max(result.receipt.width,result.receipt.height)),bm=await createImageBitmap(new Blob([result.png],{type:'image/png'}),{resizeWidth:Math.max(1,Math.round(result.receipt.width*k)),resizeHeight:Math.max(1,Math.round(result.receipt.height*k)),resizeQuality:'medium'});
   try{if(!valid(token))return;const c=el('canvas');c.width=bm.width;c.height=bm.height;c.getContext('2d').drawImage(bm,0,0);const blob=await new Promise(resolve=>c.toBlob(resolve,'image/png'));if(!blob)throw Error('Thumbnail unavailable');if(!valid(token))return;thumbs.set(s.id,URL.createObjectURL(blob));}finally{bm.close();}
  }catch(e){if(valid(token)){failed.add(s.id);error='Some thumbnails could not be loaded. Refresh to retry.';status.textContent=error;report('PROJECT TEXTURE · '+String(e),true);}}finally{if(job===id)job=null;}
  if(valid(token)){const tile=tiles.get(s.id)?.querySelector('.mp-picker-image');if(tile){tile.replaceChildren();const u=thumbs.get(s.id);if(u){const image=el('img');image.src=u;image.alt=s.label;tile.append(image);}else tile.append(note('Unavailable'));markCurrent(tile,s);}}
 }
 async function list(offset=0){if(!invoke||disposed)return;cancel();const token=epoch,prior=running;page=null;busy=true;error='';render();if(prior)await prior.catch(()=>{});if(!valid(token))return;
  const task=(async()=>{try{const raw=await invoke('rw_pt_workspace_catalog',{offset,scope:source,sceneKeys:sceneSets});if(!valid(token))return;page=parseWorkspaceCatalog(raw,offset);busy=false;render();for(const s of projectMaps()){if(!valid(token))break;await thumbnail(s,token);}}catch(e){if(valid(token)){error=String(e);report('PROJECT TEXTURES · '+error,true);}}finally{if(valid(token)){busy=false;status.textContent=error||(page?.errors.length?`${page.errors.length} unreadable set(s)`:'');if(!page)render();}}})();running=task;await task;if(running===task)running=null;
 }
 function switchSource(name){if(name===source)return;source=name;cancel();page=null;error='';busy=false;render();if(invoke)void list();}
 head.append(el('strong','','TEXTURE PICKER · '+label.toUpperCase()),btn('Close texture picker',onClose,false,'close'));footer.append(btn('Add texture',onImport,false,'add'),btn('Refresh saved sources',()=>{if(invoke)void list(page?.offset??0);},!invoke,'refresh'));
 root.append(head,tabs,status,grid,pager,selection,footer);render();if(invoke)queueMicrotask(()=>{if(valid(epoch))void list();});
 return {element:root,dispose(){if(disposed)return;disposed=true;cancel();}};
}
