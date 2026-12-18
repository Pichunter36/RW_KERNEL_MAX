/** Canonical Generator authoring. Full graphs and exact records remain authority. */
import {newDraft,makeId} from './model.js';
import {admitPublishedRecipe,groupProjectRecipes} from './revisions.js';
export const canonicalAuthoring=v=>JSON.stringify(v,(_,x)=>x&&typeof x==='object'&&!Array.isArray(x)?Object.fromEntries(Object.keys(x).sort().map(k=>[k,x[k]])):x);
const copy=v=>JSON.parse(JSON.stringify(v));
export const roleOf=d=>d?.authoring?.role;
export const archived=d=>d?.authoring?.archived===true;
export function graphDocuments(receipt){
 if(receipt?.storageMode!=='SPLIT'||!receipt.documentHashes||typeof receipt.documentHashes!=='object'||Array.isArray(receipt.documentHashes)||receipt?.catalog?.schema!=='rw.generator.graphCatalog/1'||!receipt.catalog.graphs||typeof receipt.catalog.graphs!=='object'||Array.isArray(receipt.catalog.graphs))throw Error('Invalid graph catalog');
 const entries=Object.entries(receipt.catalog.graphs),hashes=receipt.documentHashes;
 // A split catalog is a one-to-one projection of verified native document bytes.
 // Do not turn a missing hash into a create-if-absent CAS for an existing graph.
 if(Object.keys(hashes).length!==entries.length||entries.some(([id,d])=>!/^graph_[a-fA-F0-9]{32}$/.test(id)||d?.recipe?.id!==id||!Object.hasOwn(hashes,id)||typeof hashes[id]!=='string'||!/^sha256:[a-f0-9]{64}$/.test(hashes[id])))throw Error('RW_TG_CATALOG_IDENTITY_INVALID');
 const rows=entries.map(([,d])=>d);if(rows.some(d=>d?.schema!=='rw.generator.graphDraft/1'||Object.keys(d).some(k=>!['schema','authoring','recipe','settings','outputPositions','autoOutputs','graphAnnotations','graphRoutes'].includes(k))||!['GENERATOR','MODULE'].includes(d?.authoring?.role)||typeof d.authoring.archived!=='boolean'||Object.keys(d.authoring).some(k=>!['role','archived','folder'].includes(k))))throw Error('Invalid generator document');return rows;
}
export function libraryDocuments(receipt,rows){
 const groups=new Map(groupProjectRecipes(rows).map(g=>[g.id,g]));
 return graphDocuments(receipt).map(d=>({draft:d,documentHash:receipt.documentHashes[d.recipe.id],id:d.recipe.id,name:d.recipe.presentation.name,folder:d.authoring?.folder??'',role:roleOf(d),archived:archived(d)||groups.get(d.recipe.id)?.archived===true,head:groups.get(d.recipe.id)?.head??null})).sort((a,b)=>a.folder.localeCompare(b.folder)||a.name.localeCompare(b.name));
}
export function matchesSavedRecipe(d,record){const r=copy(d.recipe);delete r.presentation;return record?.name===d.recipe.presentation.name.trim()&&canonicalAuthoring(r)===canonicalAuthoring(record.recipe);}
// All writes still go through existing Pilot CAS. Never retry a stale document silently.
export async function persistDraft(invoke,draft,expectedDocument,receipt=null,stillCurrent=()=>true){
 const snapshot=copy(draft),id=snapshot.recipe.id;
 const catalog=receipt??await invoke('rw_generator_graph_catalog');graphDocuments(catalog);
 if(!stillCurrent()||canonicalAuthoring(snapshot)!==canonicalAuthoring(draft))throw Error('Authoring context changed before Save.');const old=catalog.catalog.graphs[id];if((old?canonicalAuthoring(old):null)!==expectedDocument)throw Error('Graph changed on disk. Reload before saving.');
 const result=await invoke('rw_generator_graph_save',{draft:snapshot,storageMode:'SPLIT',expectedDocumentHash:old?catalog.documentHashes[id]:null});
 // The write may already have committed; never claim rollback or retry automatically.
 try{graphDocuments(result);if(canonicalAuthoring(result.catalog.graphs[id])!==canonicalAuthoring(snapshot))throw Error('document readback mismatch');}
 catch(e){throw Error('RW_TG_SAVE_UNCERTAIN: Reload before retry. '+String(e));}return result;
}
export async function admitSavedDraft(invoke,draft,stillCurrent=()=>true){
 const snapshot=copy(draft),id=snapshot.recipe.id;
 const current=()=>stillCurrent()&&canonicalAuthoring(draft)===canonicalAuthoring(snapshot);
 if(!snapshot.recipe.outputs.length||snapshot.recipe.outputs.some(o=>!o.source))return {ready:false,reason:'Connect declared outputs first.'};
 if(archived(snapshot))return {ready:false,reason:'Generator archived; restore explicitly before admission.'};
 try{
  const rows=await invoke('rw_generator_recipe_list');if(!current())return {ready:false,reason:'Authoring context changed; admission deferred.'};
  if(groupProjectRecipes(rows).some(g=>g.id===id&&g.archived))return {ready:false,reason:'Generator archived; restore explicitly before admission.'};
  const row=admitPublishedRecipe(await invoke('rw_generator_recipe_publish',{draft:snapshot,jobId:makeId('tg_publish_')}));
  if(row.recipeId!==id||row.current!==true||row.archived!==false)throw Error('RW_TG_REVISION_UNCERTAIN: Invalid revision readback. Reload exact source.');
  if(!current())return {ready:false,reason:'Revision may be committed; authoring context changed. Reload exact source.'};
  return {ready:true,row};
 }catch(e){return {ready:false,reason:String(e)};}
}
export function configuredGraphCopy(source,{name,overrides={},tile,seed=0}={}){
 const d=newDraft();d.authoring={role:'GENERATOR',archived:false};const r=copy(source.recipe);d.recipe={...r,id:d.recipe.id,presentation:{name,nodePositions:{},nodeLabels:copy(r.presentation?.nodeLabels??{}),...(r.presentation?.parameterOrder?{parameterOrder:copy(r.presentation.parameterOrder)}:{})}};
 const ids=new Set(r.parameters.filter(p=>r.schema!=='rw.texture.recipe/0.4'||p.visibility==='public').map(p=>p.id));if(Object.keys(overrides).some(id=>!ids.has(id)))throw Error('Unknown source parameter');
 d.recipe.parameters=r.parameters.map(p=>Object.hasOwn(overrides,p.id)?{...p,default:copy(overrides[p.id])}:p);
 if(tile)d.recipe.tile.defaultSizeMm=copy(tile);d.settings.seed=seed;if(source.previewAdmissionExtent===256)d.settings.width=d.settings.height=256;
 d.recipe.nodes.forEach((n,i)=>d.recipe.presentation.nodePositions[n.id]=r.presentation?.nodePositions?.[n.id]??[i%5*210,Math.floor(i/5)*155]);
 // Runtime recipes have separate node/output namespaces, but authoring selection
 // uses one namespace. Re-key only colliding output IDs in a NEW definition.
 const used=new Set([...d.recipe.nodes.map(n=>n.id),...(d.recipe.compositeExports??[]).map(o=>o.id),...(d.recipe.compositeUniformExports??[]).map(o=>o.id),...d.recipe.outputs.map(o=>o.id)]);
 const nodeIds=new Set(d.recipe.nodes.map(n=>n.id));
 d.recipe.outputs=d.recipe.outputs.map(o=>{if(!nodeIds.has(o.id))return o;let id=makeId('out_');while(used.has(id))id=makeId('out_');used.add(id);return {...o,id};});
 d.recipe.outputs.forEach((o,i)=>d.outputPositions[o.id]=[1100,i*110]);return d;
}

export function configureSavedDraft(draft,{overrides={},tile,seed}){const d=copy(draft);const ids=new Set(d.recipe.parameters.filter(p=>d.recipe.schema!=='rw.texture.recipe/0.4'||p.visibility==='public').map(p=>p.id));if(Object.keys(overrides).some(id=>!ids.has(id)))throw Error('Unknown source parameter');d.recipe.parameters=d.recipe.parameters.map(p=>Object.hasOwn(overrides,p.id)?{...p,default:copy(overrides[p.id])}:p);d.recipe.tile.defaultSizeMm=copy(tile);d.settings.seed=seed;return d;}

/** Independent authoring copy, including layout, annotations, routes and exact dependencies. */
export function duplicateGeneratorDraft(draft){if(!draft?.recipe||roleOf(draft)==='MODULE'||archived(draft))throw Error('Choose an active generator document.');const d=copy(draft);delete d.pcsEditorView;d.recipe.id=makeId('graph_');d.recipe.presentation.name=Array.from(d.recipe.presentation.name).slice(0,140).join('')+' · Copy';d.authoring={role:'GENERATOR',archived:false};return d;}

/** Virtual folder paths are metadata, never filesystem paths. Empty means Unfiled. */
export function libraryMetadata(draft,{name,folder}){const d=copy(draft);name=String(name).trim();folder=String(folder).trim();const valid=s=>!/[\u0000-\u001f\u007f-\u009f]/.test(s);if(!name||Array.from(name).length>160||!valid(name)||Array.from(folder).length>160||!valid(folder)||folder.includes('\\')||(folder&&folder.split('/').some(s=>!s.trim()||s!==s.trim()||s==='.'||s==='..'))||folder.split('/').length>8)throw Error('Invalid name or folder path.');d.recipe.presentation.name=name;d.authoring={role:roleOf(d),archived:archived(d),...d.authoring};if(folder)d.authoring.folder=folder;else delete d.authoring.folder;return d;}

/** Native-admitted lesson report; no filesystem paths, SYSTEM pins or project mutation. */
export function artistExampleRows(report){
 const rows=report?.artistExamples??[];
 if(!Array.isArray(rows)||rows.length>36)throw Error('Invalid artist examples report');
 const seen=new Set();return rows.map(row=>{
  const r=row?.recipe,id=row?.id;
  if(!/^E(?:0[1-9]|[12][0-9]|3[0-6])$/.test(id)||seen.has(id)||r?.id!=='lesson_'+id.toLowerCase()||r.schema!=='rw.texture.recipe/0.4'||r.domain!=='texture2d'||typeof r.presentation?.name!=='string'||!Array.isArray(r.nodes)||!Array.isArray(r.outputs)||Object.keys(r.dependencies??{}).length)throw Error('Invalid artist example');
  const ids=new Set();for(const item of [...r.nodes,...r.outputs,...(r.compositeExports??[]),...(r.compositeUniformExports??[])]){if(typeof item?.id!=='string'||!item.id||ids.has(item.id))throw Error('Invalid artist example: node/output ID collision');ids.add(item.id);}
  if(row.previewAdmissionExtent!==undefined&&![64,128,256,512,1024].includes(row.previewAdmissionExtent))throw Error('Invalid artist example preview extent');
  seen.add(id);return copy(row);
 });
}
export function artistExampleDraft(row){
 const [admitted]=artistExampleRows({artistExamples:[row]});const d=newDraft();
 d.recipe={...copy(admitted.recipe),id:d.recipe.id};
 d.recipe.presentation.nodePositions??={};d.recipe.presentation.nodeLabels??={};
 d.recipe.nodes.forEach((n,i)=>{d.recipe.presentation.nodePositions[n.id]??=[(i%4)*240,Math.floor(i/4)*180];});
 const right=Math.max(0,...Object.values(d.recipe.presentation.nodePositions).map(p=>p[0]))+260;
 d.recipe.outputs.forEach((o,i)=>d.outputPositions[o.id]=[right,i*120]);
 d.authoring.folder='Examples / Foundation';if(admitted.previewAdmissionExtent!==undefined)d.settings.width=d.settings.height=Math.min(512,admitted.previewAdmissionExtent);return d;
}
