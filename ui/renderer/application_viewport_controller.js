/** II1-A: application-owned selection and lifetime of ONE viewport presentation.
 * Native and legacy adapters are injected; the controller owns neither GPU APIs
 * nor the editor document. A failed native request never activates legacy.
 * The compatibility adapter is permitted only for an explicit historical launch.
 */
export function createApplicationViewportController({native=null,compatibility=null}={}){
 const validate=(entry,name)=>{
  if(entry!==null&&(!entry||typeof entry.start!=='function'||
   typeof entry.schedule!=='function'||typeof entry.scheduleResize!=='function'))
   throw Error('RW08_II1_'+name+'_ADAPTER_INVALID');
 };
 validate(native,'NATIVE');validate(compatibility,'COMPATIBILITY');
 let phase='IDLE',kind=null,adapter=null,disposed=false;
 let startPromise=null,serial=0;
 const current=()=>phase==='ACTIVE'?adapter:null;
 function status(){return Object.freeze({phase,kind,active:phase==='ACTIVE',
  rendererStatus:current()?.getStatus?.()??null});}
 async function start({nativeReview=false}={}){
  if(disposed)throw Error('RW08_II1_CONTROLLER_DISPOSED');
  if(phase!=='IDLE')throw Error('RW08_II1_START_ALREADY_REQUESTED');
  const chosen=nativeReview?'NATIVE':'COMPATIBILITY';
  const candidate=nativeReview?native:compatibility;
  const attempt=++serial;
  kind=chosen;phase='STARTING';
  startPromise=(async()=>{
   try{
    // No available adapter is a legitimate headless/browser-only editor,
    // never an excuse to start the other renderer behind the user's back.
    const ready=candidate?await candidate.start():false;
    if(disposed||attempt!==serial)return false;
    if(!ready){
     phase='UNAVAILABLE';
     if(nativeReview)throw Error('RW08_II1_NATIVE_RENDERER_REQUIRED');
     return false;
    }
    adapter=candidate;phase='ACTIVE';return true;
   }catch(error){
    if(!disposed&&attempt===serial){phase='FAILED';adapter=null;}
    throw error;
   }finally{if(attempt===serial)startPromise=null;}
  })();
  return startPromise;
 }
 function schedule(){current()?.schedule();}
 // Explicit camera navigation event; adapters without temporal support render normally.
 function scheduleCamera(){const owner=current();
  if(owner?.scheduleCamera)owner.scheduleCamera();else owner?.schedule();}
 function scheduleResize(){current()?.scheduleResize();}
 function setTransformPreview(items){current()?.setTransformPreview?.(items);}
 function clearTransformPreview(){current()?.clearTransformPreview?.();}
 function setDirectFormPreview(geometry,transforms){
  if(kind!=='NATIVE'||!current()?.setDirectFormPreview)
   throw Error('RW08_II1_DIRECT_FORM_NATIVE_REQUIRED');
  return current().setDirectFormPreview(geometry,transforms);
 }
 function clearDirectFormPreview(){
  if(kind==='NATIVE')current()?.clearDirectFormPreview?.();
 }
 function setGridVisible(visible){
  if(kind!=='NATIVE'||!current()?.setGridVisible)throw Error('RW08_II3_NATIVE_GRID_UNAVAILABLE');
  current().setGridVisible(visible);
 }
 function setQualityMode(id){
  if(kind!=='COMPATIBILITY'||!current()?.setQualityMode)throw Error('RW08_II1_QUALITY_UNAVAILABLE');
  return current().setQualityMode(id);
 }
 function setMode(id){
  if(!current()?.setMode)throw Error('RW08_II1_VIEW_MODE_UNAVAILABLE');
  current().setMode(id);
 }
 async function dispose(){
  if(disposed)return;
  disposed=true;serial++;phase='DISPOSED';
  // A pending start must be allowed to complete before destroying its adapter.
  // Otherwise a native session may be created after its owner was disposed.
  const pending=startPromise;
  if(pending)try{await pending;}catch{}
  // The adapter is selected once, never both native and compatibility.
  const owner=adapter||(kind==='NATIVE'?native:kind==='COMPATIBILITY'?compatibility:null);
  adapter=null;
  if(kind==='NATIVE'&&typeof owner?.stop==='function')await owner.stop();
  else if(typeof owner?.dispose==='function')await owner.dispose();
 }
 return Object.freeze({start,schedule,scheduleCamera,scheduleResize,setTransformPreview,clearTransformPreview,
  setDirectFormPreview,clearDirectFormPreview,setMode,setGridVisible,setQualityMode,status,dispose});
}
