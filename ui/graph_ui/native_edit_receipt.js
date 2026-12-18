/** Native-first candidate transaction façade. No graph math, history or IO.
 * The domain adapter owns monotonic session/revision/context fencing and the
 * existing atomic commit. Digests originate in the native snapshot/receipt.
 * Not wired to production editors until the coordinated PCS format cutover.
 */
const digest=v=>typeof v==='string'&&/^[0-9a-f]{64}$/.test(v);
function snapshot(read){
 const s=read();
 if(!s||typeof s.scope!=='string'||!s.scope||!Number.isSafeInteger(s.revision)||s.revision<0||
    typeof s.contextKey!=='string'||!s.contextKey||typeof s.documentJson!=='string'||!digest(s.documentSha256))
  throw Error('PCS_EDIT_SNAPSHOT');
 return Object.freeze({scope:s.scope,revision:s.revision,contextKey:s.contextKey,documentJson:s.documentJson,documentSha256:s.documentSha256});
}
const same=(a,b)=>a.scope===b.scope&&a.revision===b.revision&&a.contextKey===b.contextKey&&a.documentJson===b.documentJson&&a.documentSha256===b.documentSha256;
/** Prepare one native candidate. Never auto-commit an async response. The caller
 * must explicitly commit after reviewing retained references. commitExact is a
 * synchronous domain history transaction with its own CAS, not a save request.
 */
export async function prepareNativeEdit({readSnapshot,requestNative,commitExact},command){
 const before=snapshot(readSnapshot);
 const request=JSON.stringify({expectedDocumentSha256:before.documentSha256,command});
 const receipt=await requestNative(before,request);
 if(!same(before,snapshot(readSnapshot)))throw Error('PCS_EDIT_STALE');
 if(!receipt||receipt.beforeSha256!==before.documentSha256||!digest(receipt.afterSha256)||
    !digest(receipt.effectiveBeforeSha256)||!digest(receipt.effectiveAfterSha256)||typeof receipt.documentJson!=='string'||
    !Array.isArray(receipt.retainedReferences)||receipt.retainedReferences.some(v=>typeof v!=='string'))throw Error('PCS_EDIT_RECEIPT');
 // Native receipts must arrive from the trusted existing domain adapter. UI
 // checks transport shape and stale fences, not native mathematical validity.
 const after=Object.freeze({beforeSha256:receipt.beforeSha256,afterSha256:receipt.afterSha256,
  documentJson:receipt.documentJson,effectiveBeforeSha256:receipt.effectiveBeforeSha256,
  effectiveAfterSha256:receipt.effectiveAfterSha256,retainedReferences:Object.freeze([...receipt.retainedReferences])});
 let consumed=false;
 return Object.freeze({receipt:after,commit(){
  if(consumed||!same(before,snapshot(readSnapshot)))throw Error('PCS_EDIT_STALE');
  consumed=true;
  // No asynchronous gap between the local fence and synchronous domain CAS.
  return commitExact(before,after);
 }});
}
