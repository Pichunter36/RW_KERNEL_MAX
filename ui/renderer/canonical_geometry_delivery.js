/** II2-B2: pure source-revision gate for a canonical RW_KERNEL geometry batch.
 * Evaluator delivery revision and authoring document revision are different
 * clocks. Neither is allowed to redefine the other or mutate DocumentState.
 */
export function classifyCanonicalGeometryBatch(batch,{requestSerial,currentSerial,documentRevision}){
 if(!Number.isSafeInteger(requestSerial)||!Number.isSafeInteger(currentSerial)||
    !Number.isSafeInteger(documentRevision)||documentRevision<0)
  throw Error('RW08_II2B2_DELIVERY_CONTEXT_INVALID');
 if(requestSerial!==currentSerial)return 'SUPERSEDED';
 if(!batch||!Array.isArray(batch.meshes)||!Array.isArray(batch.removed)||
    !Number.isSafeInteger(batch.revision)||batch.revision<1||
    !Number.isSafeInteger(batch.documentRevision)||batch.documentRevision<0)
  throw Error('RW08_II2B2_DELIVERY_BATCH_INVALID');
 return batch.documentRevision===documentRevision?'CURRENT':'STALE_DOCUMENT';
}
