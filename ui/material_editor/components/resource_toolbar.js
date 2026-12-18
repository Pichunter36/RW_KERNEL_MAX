/** Stable core commands and context-sensitive extensions. No action drawer. */
import {el,btn} from './property_controls.js';
export const RESOURCE_SLOTS=Object.freeze([
 ['Rename','edit',['texture.rename']],
 ['Move to Folder','folderMove',['texture.folderPlace']],
 ['Replace Source','replace',['texture.replaceSource','texture.libraryReplace']],
 ['Relink','link',['texture.relink']],
 ['Embed Source','package',['texture.embed']],
 ['Make External','external',['texture.makeExternal']],
 ['Link Identical File','link',['texture.linkIdentical']],
 ['Refresh External Source','refresh',['texture.refreshSource']],
 ['Move to Library','library',['texture.libraryPublish']],
 ['Use in Scene','add',['texture.libraryUse','texture.recover']],
 ['Make Local Copy','copy',['texture.makeLocal']],
 ['Follow / Pin Library','pin',['texture.followLibrary','texture.pinLibrary']],
 ['Sync Library Followers','refresh',['texture.syncLibrary']],
 ['Update Scene Revision','refresh',['texture.libraryUpdateScene']],
 ['New Library Revision','save',['texture.libraryAdvance']],
 ['Revision History','history',['texture.libraryRevisions','texture.libraryActivate']],
 ['Restore hidden source','archive',['texture.archive']],
 ['Assign Map','slot',['texture.assignMap']],
 ['Apply Texture Set','layers',['texture.applySet']],
 ['Edit Image','tools',['image.openTools']],
 ['Edit Generator','procedural',['texture.editGenerator']],
 ['Delete','trash',['texture.delete','texture.libraryRemove']],
]);
// Ordinary texture actions are independent of storage; legacy maintenance is opt-in.
export const ORDINARY_TEXTURE_COMMANDS=Object.freeze(['texture.rename','texture.folderPlace','texture.replaceSource','texture.assignMap','image.openTools','image.restoreParent','texture.delete','texture.applySet','texture.editGenerator','texture.exportHeight']);
export function resourceToolbar(host,raw,{selected=false,material=false,recovery=false,keyHost=host,maintenance=true,prefix=[]}={}){
 const allowed=id=>maintenance||ORDINARY_TEXTURE_COMMANDS.includes(id);
 const bar=el('div','rw-me-resource-toolbar'),dialogs=el('div','rw-me-resource-dialogs');
 bar.setAttribute('role','group');bar.setAttribute('aria-label','Texture actions');bar.append(...prefix);const targets=new Map(),core=new Set(['texture.rename','texture.folderPlace','texture.delete','texture.libraryRemove']);for(const [label,icon,ids] of RESOURCE_SLOTS){if(!ids.some(allowed)||ids.includes('texture.archive')&&!recovery)continue;const slot=el('span','rw-me-resource-slot');const caption=material&&icon==='trash'?'Unassign maps':label;const placeholder=btn(caption,null,true,icon);placeholder.title=selected?caption+' · not available for this resource':'Select a texture';placeholder.setAttribute('aria-label',placeholder.title);slot.title=placeholder.title;slot.dataset.core=String(ids.some(id=>core.has(id)));slot.hidden=slot.dataset.core!=='true';slot.append(placeholder);for(const id of ids)targets.set(id,slot);if(icon==='trash')slot.classList.add('rw-me-resource-delete');bar.append(slot);}
 host.append(bar,dialogs);
 function place(node){const id=node.dataset?.commandId;if(id&&!allowed(id)){node.remove();return;}const slot=targets.get(id);if(slot){node.classList.remove('rw-me-action-row');for(const span of node.querySelectorAll('span'))span.remove();if(node.disabled)node.title+=' · not available in current context';slot.title=node.title;slot.replaceChildren(node);slot.hidden=slot.dataset.core!=='true'&&node.disabled;}
  else if(node.classList?.contains('rw-me-inline-panel'))dialogs.append(node);
  else if(node.tagName==='BUTTON'){
   // Defensive admission for future commands: always before Delete, never hidden.
   const extra=el('span','rw-me-resource-slot rw-me-resource-extra');extra.hidden=node.disabled;extra.append(node);bar.insertBefore(extra,targets.get('texture.delete'));
  }else if(node.tagName==='SMALL'){node.remove();} // explanatory copy belongs to the invoked action, not the toolbar
 }
 function drain(){for(const node of [...raw.children]){if(!node.dataset?.commandId&&node.classList?.contains('rw-me-resource-actions')){for(const child of [...node.children])place(child);}else place(node);}}
 drain();const observer=new MutationObserver(drain);observer.observe(raw,{childList:true,subtree:true});
 const keydown=e=>{if(e.defaultPrevented||e.ctrlKey||e.altKey||e.metaKey||e.target.closest?.('input,textarea,select,[contenteditable=true],.rw-me-inline-panel'))return;const id=e.key==='F2'?'texture.rename':e.key==='Delete'?'texture.delete':null;if(!id)return;const button=targets.get(id)?.querySelector('button');if(button&&!button.disabled){e.preventDefault();button.click();}};
 keyHost.addEventListener('keydown',keydown);return ()=>{observer.disconnect();keyHost.removeEventListener('keydown',keydown);};
}
