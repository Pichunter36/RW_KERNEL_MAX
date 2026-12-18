/** PROG-SPP-2: presentation-only state for native DComp accumulation receipts.
 *  `epoch` and `presentSequence` belong to the native renderer, NEVER JS UI
 *  update epochs. Only an actual native progress receipt can replace the text.
 *  No synthetic GPU status, no dispatch counter, no reconstruction convergence.
 */
const STATES=new Set(['UNAVAILABLE','PENDING','ACCUMULATING','COMPLETE','FAILED']);
const CONFIRMED=new Set(['ACCUMULATING','COMPLETE']);
export function createProgressiveProgress(){
 let receipt=null;
 // Preserve high-water confirmation across native PENDING/UNAVAILABLE so a
 // delayed old Present cannot restore completed work after a real reset.
 let confirmed=null;
 return Object.freeze({
  invalidate(){receipt=null;confirmed=null;},
  accept(next){
   // A missing response is NOT a GPU reset or a GPU failure.
   if(!next||!STATES.has(next.state))return false;
   const {epoch,presentSequence:seq,presentedSpp:n,targetSpp:target,state}=next;
   if(!Number.isSafeInteger(epoch)||epoch<0||
      !Number.isSafeInteger(seq)||seq<0||
      !Number.isInteger(target)||target<0||target>65535||
      !Number.isInteger(n)||n<0||n>65535)return false;
   if(CONFIRMED.has(state)&&(!epoch||!seq||!target||!n))return false;
   if(!CONFIRMED.has(state)&&(seq!==0||n!==0))return false;
   if(confirmed && epoch<confirmed.epoch)return false;
   if(receipt&&epoch<receipt.epoch)return false;
   if(CONFIRMED.has(state)){
    if(confirmed&&epoch===confirmed.epoch&&
       (seq<confirmed.seq||n<confirmed.n||
        (receipt?.state==='PENDING'&&seq<=confirmed.seq)))return false;
    confirmed={epoch,seq,n};
   }
   receipt={state,epoch,presentSequence:seq,targetSpp:target,presentedSpp:n};
   return true;
  },
  snapshot(){return receipt?{...receipt}:null;}
 });
}
/** Only three useful progress states; an error is explicit, not a random label.
 *  An unavailable or pending native frame displays zero for the requested
 *  target instead of asserting an obsolete SPP count or fake GPU availability.
 */
export function progressiveProgressText(progress,requestedTarget){
 const target=progress?.targetSpp||requestedTarget;
 if(progress?.state==='FAILED')return `0 / ${target} SPP · Render error`;
 if(!progress||!CONFIRMED.has(progress.state))return `0 / ${target} SPP · Starting`;
 return `${progress.presentedSpp} / ${target} SPP · ${progress.state==='COMPLETE'?'Complete':'Accumulating'}`;
}
