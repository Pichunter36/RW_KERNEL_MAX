/** RC313: one contextual Library command strip, directly beneath scope tabs. */
import {el} from './property_controls.js';
import {editorAction} from '../command_registry.js';
const item=(id,caption,tooltip)=>({id:'recipe.'+id,caption,tooltip});
const refresh=item('refresh','Refresh','Reload the generator catalog and restore available previews. Does not rebuild textures.');
const history=item('revisions','History','Inspect exact published revisions.');
const remove=item('delete','Delete','Delete the selected user generator. Existing exact references and baked sets are preserved.');
export function generatorLibraryCommandGroups({scope,document=false,archived=false,recipe=false,published=false,liveUse=false,graphPick=false,example=false}={}){
 const editing=[],management=[];
 if(example)return [[item('open','Open','Open the editable example in Generator Graph.'),refresh]];
 if(graphPick)return [[...(recipe&&!archived?[item('use','Add','Add selected Generator to Material Graph without assigning it.')]:[]),refresh]];
 if(liveUse&&recipe&&!archived)editing.push(item('use','Assign','Assign Generator to active material with current preview parameters. Replaces matching material inputs; other bindings and assets remain intact.'));
 if(scope==='SYSTEM'){
  if(recipe){editing.push(item('copy','Copy','Make an independent copy in My Generators with current parameters.'),item('open','Open','Open an independent copy in Generator Graph with the current parameters.'));}
  return [[...editing,refresh]];
 }else if(scope==='MY GENERATORS'){
  if(document&&archived){management.push(item('restore','Restore','Restore this archived document.'))}
  else if(document||published){editing.push(item('edit','Edit','Open this generator in Generator Graph without changing its identity.'),item('copy','Make Copy','Make an independent copy in My Generators without opening Generator Graph.'));}
  if(document){if(!archived)management.push(item('rename','Rename','Change the generator name without changing its identity.'),item('folder','Folder','Move the generator to a virtual folder.'));management.push(item('usages','Uses','Find local incoming and outgoing dependencies.'));}
  if(published&&!archived)management.push(history);
  if(document||published)management.push(remove);
 }
 management.push(refresh);return [editing,management].filter(g=>g.length);
}
export function mountGeneratorLibraryToolbar(host,context,handlers,enabled){
 const toolbar=el('div','rw-generator-library-toolbar rw-browser-command-row'),buttons=[];toolbar.setAttribute('role','group');toolbar.setAttribute('aria-label','Generator actions');
 for(const items of generatorLibraryCommandGroups(context)){
  const row=el('div','rw-generator-library-command-group');
  for(const a of items){const handler=handlers[a.id];if(typeof handler!=='function')throw Error('Missing generator action '+a.id);const b=editorAction(a.id,handler,{caption:a.caption});b.title=a.tooltip;b.setAttribute('aria-label',a.tooltip);row.append(b);buttons.push([a.id,b]);}
  toolbar.append(row);
 }
 host.append(toolbar);const sync=()=>{for(const [id,b] of buttons)b.disabled=!enabled(id);};sync();return sync;
}
