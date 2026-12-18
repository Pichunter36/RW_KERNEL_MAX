import {AUTHORING_SCHEMA} from '../artist_semantics.js';
/** Explicit authoring copies of exact native-verified published recipes.
 * These are ordinary editable nodes, NOT recipe.call@1 or linked composite instances. */
import {admitPublishedRecipe} from './revisions.js';
import {newDraft,copySelection,pasteSelection,pruneDependencies,portType,linkCompatible} from './model.js';
import {outputDefinition} from './outputs.js';
import {admitCompositeInterface,nodeSignature,declaredInputs,declaredExports,declaredUniformExports} from './composite_interface.js';
const copy=v=>JSON.parse(JSON.stringify(v));
const canonical=v=>JSON.stringify(v,(_,x)=>x&&typeof x==='object'&&!Array.isArray(x)?Object.fromEntries(Object.keys(x).sort().map(k=>[k,x[k]])):x);
export function admitPublishedSource(receipt,row){
 admitPublishedRecipe(row);const record=receipt?.record,r=record?.recipe;
 if(receipt?.schema!=='rw.generator.recipeSourceReceipt/1'||receipt.revisionKey!==row.revisionKey||record?.schema!=='rw.texture.recipeRevision/1'||record.name!==row.presentation.name||!['rw.texture.recipe/0.2',AUTHORING_SCHEMA,'rw.texture.recipe/0.4'].includes(r?.schema)||r.domain!=='texture2d'||r.id!==row.recipeId||r.presentation!==undefined||!Array.isArray(r.nodes)||!r.nodes.length||r.nodes.length>256||!r.dependencies||typeof r.dependencies!=='object'||Array.isArray(r.dependencies)||Object.keys(r.dependencies).length>64||canonical(r.tile)!==canonical(row.tile)||canonical(r.schema==='rw.texture.recipe/0.4'?r.parameters.filter(p=>p.visibility==='public'):r.parameters)!==canonical(row.parameters)||canonical(r.outputs)!==canonical(row.outputs)||canonical(declaredInputs(r))!==canonical(declaredInputs(row))||canonical(declaredExports(r))!==canonical(declaredExports(row))||canonical(declaredUniformExports(r))!==canonical(declaredUniformExports(row)))throw Error('RW_TG_RECIPE_SOURCE_RECEIPT_INVALID');
 if(r.schema==='rw.texture.recipe/0.4'){
  if(row.recipeSchema!==r.schema||!admitCompositeInterface(receipt)||receipt.generatorInterface?.recipeId!==r.id)throw Error('RW_TG_RECIPE_SOURCE_RECEIPT_INVALID');
 }else admitCompositeInterface(receipt);
 return copy(record);
}
export function publishedGraphCopy(record,registry){
 const d=newDraft();d.recipe={...copy(record.recipe),id:d.recipe.id,presentation:{name:Array.from(record.name).slice(0,140).join('')+' · Recipe Copy',nodePositions:{},nodeLabels:{}}};
 const ids=new Set();for(const [i,n] of d.recipe.nodes.entries()){if(ids.has(n.id)||!nodeSignature(d,registry,n))throw Error('Unavailable or duplicate recipe node');ids.add(n.id);d.recipe.presentation.nodePositions[n.id]=[i%5*210,Math.floor(i/5)*155];}
 for(const [i,o] of d.recipe.outputs.entries()){if(ids.has(o.id)||!o.source||!outputDefinition(o.semantic)||!linkCompatible(d,registry,o.source,outputDefinition(o.semantic).type))throw Error('Invalid recipe output');ids.add(o.id);d.outputPositions[o.id]=[1100,i*110];}
 return d;
}
export function insertPublishedCopy(d,record,registry,origin){
 const source=publishedGraphCopy(record,registry);
 if(canonical(d.recipe.tile)!==canonical(source.recipe.tile))throw Error('Recipe Tile or Boundary differs. Match Graph Settings or open as copy.');
 // Session edit commits the entire copy in one Undo transaction; parameters have independent identities.
 const ids=[...source.recipe.nodes,...source.recipe.outputs].map(n=>n.id),clip=copySelection(source,ids);
 const inserted=pasteSelection(d,clip,origin,true);pruneDependencies(d);return inserted;
}
