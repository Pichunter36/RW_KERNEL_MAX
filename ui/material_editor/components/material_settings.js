/** Project settings: no selection/material mutation and no implicit recompile. */
import {openEditorDialog} from './editor_dialog.js';
import {btn,note,statusNote,labelled,segments,el} from './property_controls.js';
export function openMaterialSettings(owner,{invoke,remote,report=()=>{},anchor}){
 return openEditorDialog(owner,'MATERIAL EDITOR SETTINGS',({dialog,body,actions,close})=>{
  const group=el('div','rw-me-form-field'),status=statusNote('');body.append(note('PROJECT / TEXTURES'),group,note('Default applies to newly created sources. Existing compiled textures are unchanged.'),status);actions.append(btn('CLOSE',close));
  if(!remote||!invoke){group.append(note('Project settings require a managed Workspace.'));return;}
  async function load(value=null){group.replaceChildren(note(value?'Saving…':'Loading…'));try{const r=await invoke('rw_texture_project_settings',{defaultProfile:value});if(!dialog.open||!dialog.isConnected)return;if(!['HIGH','BALANCED'].includes(r?.defaultProfile))throw Error('RW_TX_SETTINGS_RECEIPT_INVALID');group.replaceChildren(labelled('Default profile',segments(['HIGH','BALANCED'],r.defaultProfile,v=>{if(v!==r.defaultProfile)void load(v);})));status.textContent=value?'Project default saved.':'';}catch(e){if(dialog.open&&dialog.isConnected){status.textContent=String(e);group.replaceChildren(btn('RETRY',()=>void load()));}report('TEXTURE SETTINGS · '+String(e),true);}}
  queueMicrotask(()=>{if(dialog.open&&dialog.isConnected)void load();});
 },{anchor});
}
