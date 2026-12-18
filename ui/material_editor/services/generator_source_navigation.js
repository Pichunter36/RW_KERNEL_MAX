/** Read exact instance definition; never follow a mutable head by logical ID. */
import {admitPublishedSource} from '../../texture_graph/reuse.js';
import {archived,graphDocuments,matchesSavedRecipe} from '../../texture_graph/generator_authoring.js';
import {admitBuiltinCatalog} from '../../texture_graph/revisions.js';
export async function resolveGeneratorSource(invoke,definition){
 if(definition.kind==='project'){
  const id='custom_'+definition.revision;
  const [rows,receipt,work]=await Promise.all([invoke('rw_generator_recipe_list'),invoke('rw_generator_recipe_source',{id}),invoke('rw_generator_graph_catalog')]);
  const row=rows.find(r=>r.id===id&&r.recipeId===definition.id);
  const source=admitPublishedSource(receipt,row);
  const draft=graphDocuments(work).find(d=>d.recipe.id===definition.id);
  if(draft&&!archived(draft)&&matchesSavedRecipe(draft,source))return {draft,asCopy:false,exactSource:true};
  return {source,asCopy:true,configuration:{name:Array.from(source.name).slice(0,140).join('')+' · Exact Copy'},reason:'Editable source is absent, archived or differs from the pinned revision.'};
 }
 if(definition.kind==='system'){
  const {rows}=admitBuiltinCatalog(await invoke('rw_pt_builtin_catalog'));
  const row=rows.find(r=>r.id===definition.id&&r.thumbnailIdentity===definition.revision);
  if(!row)throw Error('Exact system Generator revision unavailable');
  const recipe=await invoke('rw_generator_graph_builtin',{id:row.id});
  return {source:{name:row.presentation?.name??row.id,recipe,previewAdmissionExtent:row.previewAdmissionExtent},asCopy:true,builtin:true,configuration:{name:Array.from(row.presentation?.name??row.id).slice(0,140).join('')+' · Exact Copy'},reason:'System Generator is read-only. Open an independent editable copy.'};
 }
 throw Error('Unknown Generator source kind');
}
