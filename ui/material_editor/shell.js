/** Shared window chrome, workspace navigation and panel composition. */
import {createWorkspaceRegistry} from './workspace_registry.js';
import {createMaterialWorkspaceColumns,MATERIAL_COLUMN_LAYOUT_KEY} from '../material_workspace_columns.js';
import {editorAction} from './command_registry.js';
import {PROPERTY_ICONS} from './components/property_controls.js';
import {closeEditorDialog} from './components/editor_dialog.js';
import {materialIconButton as button} from './components/material_editor_controls.js';
export const MATERIAL_WORKSPACES=Object.freeze([
 {id:'parameters',icon:'param',label:'MATERIAL',titles:['MATERIAL LIBRARY','REALTIME PREVIEW','PROPERTIES'],ratios:{library:.25,properties:.30}},
 {id:'textures',icon:'slot',label:'TEXTURES',titles:['TEXTURES','TEXTURE VIEWER','TEXTURE PROPERTIES'],ratios:{library:.25,properties:.27}},
 {id:'tools',icon:'tools',label:'TOOLS',titles:['IMAGE TOOLS','TEXTURE VIEWER','TOOL PROPERTIES'],ratios:{library:.22,properties:.28}},
 {id:'procedural',icon:'procedural',label:'GENERATORS',titles:['GENERATORS','TEXTURE VIEWER','GENERATOR PROPERTIES'],ratios:{library:.25,properties:.27}},
 {id:'textureGraph',icon:'graph',label:'GENERATOR GRAPH',titles:['OPERATOR LIBRARY','GENERATOR GRAPH','NODE PROPERTIES'],ratios:{library:.20,properties:.24}},
 {id:'graph',icon:'graph',label:'MATERIAL GRAPH',titles:['SCENE','MATERIAL GRAPH','PROPERTIES'],ratios:{library:.22,properties:.28}}
]);
const grip=(side,title)=>`<div class="rw-material-column-grip" role="separator" tabindex="0" aria-orientation="vertical" aria-label="Resize ${title.toLowerCase()} column" data-column="${side}"></div>`;
export function createMaterialEditorShell({onClose=()=>{},workspaces,onHistory=null,onSettings=null,beforeActivate=null,storage=typeof localStorage==='undefined'?null:localStorage}){
 const root=document.createElement('section');root.className='rw-material-workspace hidden';root.setAttribute('aria-label','Material Editor');
 root.innerHTML='<div class="rw-dock-resize" role="separator" aria-label="Resize Material Workspace" tabindex="0"></div><header class="rw-material-head"><strong>MATERIAL EDITOR</strong><div class="rw-material-head-actions"></div></header><nav class="rw-material-workspace-nav" role="group" aria-label="Material workspaces"></nav><div class="rw-material-workspace-body"></div>';
 const head=root.querySelector('.rw-material-head-actions'),historyButtons=new Map();
 if(onHistory)for(const [kind,label] of [['undoOptical','Undo material operation'],['redoOptical','Redo material operation']]){const b=document.createElement('button');b.type='button';b.className='rw-material-history-button';b.innerHTML=`<svg viewBox="0 0 24 24" aria-hidden="true">${PROPERTY_ICONS[kind==='undoOptical'?'undo':'redo']}</svg>`;b.title=label;b.setAttribute('aria-label',label);b.disabled=true;b.addEventListener('click',()=>{if(shown==='tools'||shown==='textureGraph')contents.get(shown)?.historyCommand(kind);else onHistory(kind);});head.append(b);historyButtons.set(kind,b);}
 head.append(button('Close Material Workspace','close',onClose));
 const nav=root.querySelector('.rw-material-workspace-nav'),body=root.querySelector('.rw-material-workspace-body'),tabs=new Map(),panels=new Map(),contents=new Map();
 const navigation=MATERIAL_WORKSPACES;
 for(const def of navigation){const tab=document.createElement('button');tab.type='button';tab.innerHTML=`<svg viewBox="0 0 24 24" aria-hidden="true">${PROPERTY_ICONS[def.icon]}</svg><span>${def.label}</span>`;tab.setAttribute('aria-label',def.label);tab.setAttribute('aria-pressed','false');tab.addEventListener('click',()=>activate(def.id));nav.append(tab);tabs.set(def.id,tab);}
 if(onSettings){const gear=editorAction('editor.settings',()=>{if(root.querySelector(':scope > .rw-me-inline-panel'))closeEditorDialog(root);else onSettings(root,gear);});gear.classList.add('rw-me-settings');gear.setAttribute('aria-haspopup','dialog');gear.setAttribute('aria-expanded','false');nav.append(gear);}
 function create(def){
  const panel=document.createElement('div');panel.className='rw-material-columns hidden';panel.dataset.workspace=def.id;panel.setAttribute('aria-label',def.label+' workspace');
  if(def.id==='parameters')panel.innerHTML='<section class="rw-material-library"></section>'+grip('library','material library')+'<section class="rw-material-preview"></section>'+grip('properties','material properties')+'<section class="rw-material-properties"></section>';
  else panel.innerHTML=def.titles.map((title,i)=>`<section>${i===0&&['textures','procedural','graph'].includes(def.id)?'':`<header><strong>${title}</strong></header>`}<div class="rw-material-aux-pane" data-pane="${['library','center','properties'][i]}"></div></section>`+(i===0?grip('library',title):i===1?grip('properties',def.titles[2]):'')).join('');
  body.append(panel);panels.set(def.id,panel);
  const layout=createMaterialWorkspaceColumns(panel,{storage,key:def.id==='parameters'?MATERIAL_COLUMN_LAYOUT_KEY:`rw.kernel.max.material.columns.${def.id}.v1`,defaults:def.ratios});
  const content=workspaces[def.id](panel);contents.set(def.id,content);
  return {resume(){layout.refresh();content.resume?.();},suspend(){layout.suspend();content.suspend?.();},dispose(){layout.dispose();content.dispose?.();panel.remove();}};
 }
 let shown='parameters',globalHistory={},globalBusy=false;
 function updateHistory(){const local=shown==='tools'||shown==='textureGraph',h=local?contents.get(shown)?.historyState?.()??{}:globalHistory;for(const [kind,b] of historyButtons){const undo=kind==='undoOptical';b.hidden=shown==='textureGraph'||shown==='procedural';b.disabled=globalBusy||!h[undo?'undo':'redo'];b.title=local?`${undo?'Undo':'Redo'} ${shown==='tools'?'image':'graph'} operation`:(undo?'Undo material operation':'Redo material operation');b.setAttribute('aria-label',b.title);}}
 function syncTabs(){for(const [key,tab] of tabs){tab.classList.toggle('active',key===shown);tab.setAttribute('aria-pressed',String(key===shown));}}
 const registry=createWorkspaceRegistry(MATERIAL_WORKSPACES.map(def=>({id:def.id,create:()=>create(def)})),{onActivate(id){
  shown=id;for(const [key,panel] of panels)panel.classList.toggle('hidden',key!==id);syncTabs();updateHistory();
 }});
 function activate(id,after=null,{bypass=false}={}){const origin=shown;let completed=false;const go=()=>{if(completed)return false;completed=true;const current=shown;if(current!==origin)return false;const ok=registry.activate(id);if(ok)after?.();return ok;};if(!bypass&&origin!==id&&beforeActivate){beforeActivate(origin,id,go);return completed;}return go();}
 return {element:root,activate,isRunning:registry.isRunning,get active(){return shown;},
  setHistory(history={},busy=false){globalHistory=history;globalBusy=busy;updateHistory();},updateHistory,
  refreshAuxiliary(){if(registry.active!=='parameters'&&registry.isRunning(registry.active))contents.get(registry.active)?.refresh?.();},setAuxiliaryBusy(value){if(registry.active!=='parameters')contents.get(registry.active)?.setBusy?.(value);},
  show(){root.classList.remove('hidden');registry.show();},hide(){closeEditorDialog(root);root.classList.add('hidden');registry.hide();},dispose(){closeEditorDialog(root);registry.dispose();}};
}
