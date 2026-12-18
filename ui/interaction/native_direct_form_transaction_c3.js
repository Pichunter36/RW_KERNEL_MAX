/** I6-C/C3: editor-only identity guard for asynchronous Direct FORM commits.
 * Keeping COMMIT pending blocks a second FORM gesture until the Document
 * authority has settled. Late callbacks never own a later preview session.
 * This gate does not edit or persist any document, geometry or GPU state.
 */
export function createNativeDirectFormTransactionC3(){
 let active=null,serial=0;
 const owns=session=>Boolean(active&&session&&active.serial===session.serial);
 return Object.freeze({
  get current(){return active;},
  owns,
  start({objectId,baseRevision,parameterUid}={}){
   if(active||typeof objectId!=='string'||!objectId||typeof parameterUid!=='string'||!parameterUid||
      !Number.isSafeInteger(baseRevision)||baseRevision<0)return null;
   active=Object.freeze({objectId,parameterUid,baseRevision,serial:++serial,phase:'DRAG'});
   return active;
  },
  beginCommit(session){
   if(!owns(session)||active.phase!=='DRAG')return false;
   active=Object.freeze({...active,phase:'COMMIT'});
   return true;
  },
  cancelDrag(objectId){
   if(active?.phase!=='DRAG'||active.objectId!==objectId)return false;
   active=null;return true;
  },
  finishCommit(session){
   if(!owns(session)||active.phase!=='COMMIT')return false;
   active=null;return true;
  },
 });
}
