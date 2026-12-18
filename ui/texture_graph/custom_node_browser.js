/** Read-only catalog projection. The exact source receipt is rechecked on insert. */
import {admitPublishedRecipe,groupProjectRecipes} from './revisions.js';
import {expectedCompositePorts,sameTile,compositeSignature,validSystemPolicy,compositeContextCompatible} from './composite_interface.js';
import {bindPaletteActivation} from '../graph_ui/palette_gestures.js';
import {el,btn,note,PROPERTY_ICONS} from '../material_editor/components/property_controls.js';
export function customNodeRows(rows,query='',tile=null,fromType=null,accepts=(from,to)=>from===to,schema=null){
 if(!Array.isArray(rows))throw Error('Invalid project generator catalog');
 const admitted=rows.map(admitPublishedRecipe);if(new Set(admitted.map(r=>r.id)).size!==admitted.length)throw Error('Duplicate project generator revision');
 const q=query.trim().toLowerCase();return groupProjectRecipes(admitted).filter(g=>!g.archived).map(g=>g.representative).filter(r=>schema?r.recipeSchema===schema:r.recipeSchema!=='rw.texture.recipe/0.4').filter(r=>{
  const ports=expectedCompositePorts(r);return (!fromType||ports.inputs.some(p=>p.id.startsWith('f.')&&accepts(fromType,p.type)))&&`${r.presentation.name} ${r.id} ${ports.inputs.map(p=>p.type+' '+p.id).join(' ')} ${ports.outputs.map(p=>p.type+' '+p.id).join(' ')} custom nodes composite`.toLowerCase().includes(q);
 }).map(r=>({row:r,compatible:!tile||sameTile(r.tile,tile)}));
}
export function customNodeCard(row,compatible,onInsert,visual=false,onSelect=()=>{}){
 const b=btn('',null,!compatible);bindPaletteActivation(b,{select:()=>onSelect(b,row),activate:()=>{if(compatible)onInsert(row);}});b.classList.add('rw-tg-library-node','rw-sc-custom-card');b.dataset.customRecipe=row.id;
 const name=row.presentation.name,ports=expectedCompositePorts(row);b.title=`${name} · ${row.revisionKey.slice(0,12)} · ${ports.inputs.length-1} inputs / ${ports.outputs.length} outputs${compatible?'':' · Tile / Boundary differs'}`;b.setAttribute('aria-label',b.title);
 const thumb=el('span','rw-sc-recipe-thumb');thumb.innerHTML=`<svg viewBox="0 0 24 24" aria-hidden="true">${PROPERTY_ICONS.graph}</svg>`;b.append(thumb,el('span','rw-sc-custom-name',name));if(visual)b.append(note(ports.inputs.length-1+' IN · '+ports.outputs.length+' OUT'));return b;
}
export function syncCustomNodeCards(host,rows,cache){
 const byId=new Map(rows.map(r=>[r.id,r]));for(const b of host.querySelectorAll('[data-custom-recipe]')){const row=byId.get(b.dataset.customRecipe),box=b.querySelector('.rw-sc-recipe-thumb');if(!row||!box)continue;const entry=cache.get(row),url=entry.url??'';if(box.dataset.source!==url){box.dataset.source=url;box.replaceChildren();if(url){const img=el('img');img.src=url;img.alt='Canonical Recipe preview';box.append(img);}else box.innerHTML=`<svg viewBox="0 0 24 24" aria-hidden="true">${PROPERTY_ICONS.graph}</svg>`;}box.title=entry.error??entry.status;}
}

/** System definitions are native exact receipts, not project publication rows. */
export function systemNodeRows(rows,query='',tile=null,fromType=null,accepts=(from,to)=>from===to){
 if(!Array.isArray(rows)||rows.length>1024)throw Error('Invalid system module catalog');const seen=new Set(),q=query.trim().toLowerCase();return rows.map(r=>{if(!/^system_[a-f0-9]{64}$/.test(r?.id)||r.revisionKey!==r.id.slice(7)||!/^sys_[a-z0-9_]+$/.test(r.recipeId)||!validSystemPolicy(r.contextPolicy,r.tile)||!Array.isArray(r.parameters)||!Array.isArray(r.outputs)||r.outputs.length!==0||typeof r.presentation?.name!=='string'||seen.has(r.id))throw Error('Invalid system module row');seen.add(r.id);const ports=expectedCompositePorts(r);return {row:r,ports,compatible:!tile||compositeContextCompatible(tile,{system:true,contextPolicy:r.contextPolicy,tile:r.tile})};}).filter(({row:r,ports})=>(!fromType||ports.inputs.some(p=>p.id.startsWith('f.')&&accepts(fromType,p.type)))&&`${r.presentation.name} ${r.recipeId} ${ports.outputs.map(p=>p.type).join(' ')} system modules`.toLowerCase().includes(q));
}
export function admitSystemSource(receipt,row){systemNodeRows([row]);const sig=compositeSignature(receipt),canonical=v=>JSON.stringify(v,(_,x)=>x&&typeof x==='object'&&!Array.isArray(x)?Object.fromEntries(Object.keys(x).sort().map(k=>[k,x[k]])):x),r=receipt.record.recipe;if(!sig.system||sig.contextPolicy!==row.contextPolicy||sig.revisionKey!==row.revisionKey||sig.recipeId!==row.recipeId||sig.name!==row.presentation.name||canonical(r.tile)!==canonical(row.tile)||canonical(r.parameters)!==canonical(row.parameters)||canonical(expectedCompositePorts(r))!==canonical(expectedCompositePorts(row)))throw Error('System revision receipt mismatch');return sig;}
