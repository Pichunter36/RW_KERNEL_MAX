/** Read-only projection of an exact project Recipe Revision. No local persistence. */
export const isPublishedRecipe=r=>typeof r?.id==='string'&&/^custom_[a-f0-9]{64}$/.test(r.id);
// /0.4 catalog rows are a public interface, not the complete authored recipe.
// A private or duplicate parameter in a native receipt is a contract error.
export function validPublicCatalogParameters(row){
 if(!Array.isArray(row?.parameters)||row.parameters.length>128)return false;
 const ids=new Set();return row.parameters.every(p=>p?.visibility==='public'&&typeof p.id==='string'&&/^[a-zA-Z][a-zA-Z0-9_.-]{0,63}$/.test(p.id)&&!ids.has(p.id)&&!!ids.add(p.id));
}
export function admitPublishedRecipe(r){
 if(!isPublishedRecipe(r)||r.revisionKey!==r.id.slice(7)||!/^graph_[a-fA-F0-9]{32}$/.test(r.recipeId)||r.revision!==1||!Array.isArray(r.outputs)||!r.outputs.length||r.outputs.length>16||!Array.isArray(r.parameters)||r.parameters.length>128||!Array.isArray(r.tile?.defaultSizeMm)||r.tile.defaultSizeMm.length!==2||typeof r.presentation?.name!=='string')throw Error('RW_TG_RECIPE_RECEIPT_INVALID');
 if(r.recipeSchema==='rw.texture.recipe/0.4'&&!validPublicCatalogParameters(r))throw Error('RW_TG_RECIPE_RECEIPT_INVALID');
 return r;
}
export function mergeRecipeCatalog(builtin,published){
 if(!Array.isArray(builtin)||!Array.isArray(published))throw Error('PT_CATALOG_INVALID');
 const result=[...builtin,...published.map(admitPublishedRecipe)];if(new Set(result.map(r=>r.id)).size!==result.length)throw Error('PT_CATALOG_DUPLICATE');groupProjectRecipes(result);return result;
}
export function generatorPreviewInvocation(recipe,jobId,requestJson,all){return isPublishedRecipe(recipe)?['rw_generator_recipe_preview',{jobId,requestJson,all}]:[all?'rw_pt_bake_draft':'rw_pt_preview',{jobId,requestJson}];}
export function generatorBakeInvocation(recipe,jobId,requestJson,name,gpuProfile,instanceId){const custom=isPublishedRecipe(recipe);return [custom?'rw_generator_recipe_bake':'rw_pt_production_bake',{jobId,requestJson,name,gpuProfile,...(custom?{instanceId}:{})}];}
export function productionReceiptRecipe(recipe){return isPublishedRecipe(recipe)?{...recipe,id:recipe.recipeId}:recipe;}

export function admitGeneratorReceipt(receipt,recipe,instanceId){if(isPublishedRecipe(recipe)&&(receipt?.recipeRevisionKey!==recipe.revisionKey||receipt?.instanceId!==instanceId))throw Error('RW_TG_INSTANCE_RECEIPT_INVALID');return receipt;}

/** Group presentation only. Exact execution IDs remain immutable revision keys.
 * RC274 records have no chronology: use a deterministic representative, not a claimed latest. */
export function groupProjectRecipes(catalog){
 const groups=new Map();for(const r of catalog??[]){if(!isPublishedRecipe(r))continue;const rows=groups.get(r.recipeId)??[];rows.push(r);groups.set(r.recipeId,rows);}
 return [...groups].map(([id,rows])=>{rows.sort((a,b)=>a.revisionKey.localeCompare(b.revisionKey));const heads=rows.filter(r=>r.current===true), archiveStates=new Set(rows.filter(r=>typeof r.archived==='boolean').map(r=>r.archived));if(heads.length>1||archiveStates.size>1||new Set(rows.map(r=>r.revisionKey)).size!==rows.length)throw Error('RW_TG_RECIPE_CATALOG_CONFLICT');const head=heads[0]??null;return {id,rows,head,representative:head??rows[0],archived:archiveStates.has(true)};});
}
export function visibleRecipeRows(catalog,selectedId){
 const builtin=(catalog??[]).filter(r=>!isPublishedRecipe(r)&&r.catalogVisibility!=='legacy');return [...builtin,...groupProjectRecipes(catalog).filter(g=>!g.archived).map(g=>g.rows.find(r=>r.id===selectedId)??g.representative)];
}

/** Native checked rows and per-entry diagnostics; rejected entries are not selectable. */
export function admitBuiltinCatalog(report){
 if(report?.schema!=='rw.pt.builtinCatalogReport/1'||!Array.isArray(report.recipes)||!Array.isArray(report.rejected)||report.recipes.length+report.rejected.length>2048||!report.recipes.length&&!report.rejected.length)throw Error('PT_CATALOG_INVALID');
 const ids=new Set();for(const r of [...report.recipes,...report.rejected]){if(typeof r?.id!=='string'||!r.id||ids.has(r.id))throw Error('PT_CATALOG_INVALID');ids.add(r.id);}
 for(const r of report.recipes){if(!Array.isArray(r.outputs)||!r.outputs.length||!Array.isArray(r.parameters)||!Array.isArray(r.tile?.defaultSizeMm)||r.tile.defaultSizeMm.length!==2||r.previewAdmissionExtent!==undefined&&![64,128,256,512,1024].includes(r.previewAdmissionExtent))throw Error('PT_CATALOG_INVALID');}
 for(const r of report.recipes)if(r.authoringSchema==='rw.texture.recipe/0.4'&&!validPublicCatalogParameters(r))throw Error('PT_CATALOG_PUBLIC_INTERFACE');
 for(const r of report.rejected){if(typeof r.diagnostic?.code!=='string'||typeof r.diagnostic?.path!=='string'||typeof r.diagnostic?.message!=='string')throw Error('PT_CATALOG_INVALID');}
 return {rows:report.recipes,warnings:report.rejected.map(r=>`${r.id} · ${r.diagnostic.code} ${r.diagnostic.path}: ${r.diagnostic.message}`)};
}
export async function fetchRecipeCatalog(invoke){
 let builtin=[],published=[],warnings=[];
 const [a,b]=await Promise.allSettled([Promise.resolve().then(()=>invoke('rw_pt_builtin_catalog')),Promise.resolve().then(()=>invoke('rw_generator_recipe_list'))]);
 try{if(a.status==='rejected')throw a.reason;const result=admitBuiltinCatalog(a.value);builtin=result.rows;warnings.push(...result.warnings);}catch(e){warnings.push('BUILT-IN RECIPES · '+String(e));}
 try{if(b.status==='rejected')throw b.reason;published=mergeRecipeCatalog([],b.value);if(published.some(r=>builtin.some(x=>x.id===r.id)))throw Error('PT_CATALOG_DUPLICATE');}catch(e){published=[];warnings.push('PROJECT GENERATORS · '+String(e));}
 return {rows:mergeRecipeCatalog(builtin,published),warnings};
}
