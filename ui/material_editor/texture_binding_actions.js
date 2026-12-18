/** One owner of binding command payloads and validated drag/drop. */
import {compatibleAssets,isScalarMap} from './property_registry.js';
export const TEXTURE_DRAG='application/x-rw-texture-id';
export function createTextureBindingActions({guard,report,changeTexture,onAttach=()=>{}}){
 function attach(m,p,asset,channels,repeatMm){onAttach(p);if(!asset.id||!asset.workspaceSource)throw Error('RW_TEXTURE_SOURCE_ONLY_REQUIRED');return changeTexture('assignTextureAsset',{input:p.id,channels,repeatMm,assetId:asset.id});}
 function bindDrop(target,m,p,d,binding){const capture=guard();target.addEventListener('dragover',e=>{if(e.dataTransfer?.types.includes(TEXTURE_DRAG)){e.preventDefault();e.dataTransfer.dropEffect='copy';target.classList.add('mp-drop');}});target.addEventListener('dragleave',()=>target.classList.remove('mp-drop'));target.addEventListener('drop',e=>{target.classList.remove('mp-drop');if(!e.dataTransfer?.types.includes(TEXTURE_DRAG))return;e.preventDefault();try{if(!capture())throw Error('MATERIAL_EDITOR_STALE_STATE');const a=compatibleAssets(d,p.id).find(a=>a.id===e.dataTransfer.getData(TEXTURE_DRAG));if(!a)throw Error('MATERIAL_TEXTURE_INTERPRETATION_MISMATCH');void attach(m,p,a,isScalarMap(p.id)?binding?.channels??'r':'rgb',binding?.repeatMm??100);}catch(e){report(String(e),true);}});}
 return {attach,bindDrop};
}
