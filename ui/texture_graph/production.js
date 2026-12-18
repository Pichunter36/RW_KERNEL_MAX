/** Shared native production receipt validation. */
const keyOf=r=>typeof r?.contentHash==='string'&&/^sha256:[a-f0-9]{64}$/.test(r.contentHash)?r.contentHash.slice(7):null;
export function admitStageReceipt(r,draft,jobId){
 const key=keyOf(r);if(!key||r.schema!=='rw.pt.productionReceipt/0.1'||r.stageId!==jobId||r.recipeId!==draft.recipe.id||r.width!==draft.settings.width||r.height!==draft.settings.height||r.count!==draft.recipe.outputs.length||r.path!==`textures/production/${key}.rwptset`||!Number.isSafeInteger(r.byteLength)||r.byteLength<5||r.byteLength>240*1024*1024||!['HIGH','BALANCED'].includes(r.gpuProfile)||!/^[a-f0-9]{64}$/.test(r.generationSha256))throw Error('RW_TG_STAGE_RECEIPT_INVALID');return key;
}
export function admitSaveReceipt(r,stage){if(r?.saved!==true||r.stageId!==stage.stageId||r.path!==stage.path||r.contentHash!==stage.contentHash||r.generationSha256!==stage.generationSha256||r.byteLength!==stage.byteLength)throw Error('PT_SAVE_UNCERTAIN: receipt mismatch');return keyOf(r);}
