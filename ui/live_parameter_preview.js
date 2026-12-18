// One in-flight native geometry evaluation per pointer gesture. Latest-value wins;
// requests never create Document Commands, Undo entries, or persisted revisions.
// Invoking code MUST restore authoritative mesh on cancellation.
export function createLiveParameterPreview({evaluate,install,onError=()=>{}}){
 let current=null,token=0;
 async function pump(session){
  if(session.busy)return session.task;
  session.busy=true;
  session.task=(async()=>{
   while(current===session&&session.pending!==null){
    const value=session.pending;session.pending=null;
    try{
     const mesh=await evaluate({objectId:session.objectId,parameterUid:session.parameterUid,value});
     if(current!==session)break;
     if(session.pending!==null)continue; // A newer pointer value supersedes this result.
     if(!mesh||mesh.objectId!==session.objectId||!Array.isArray(mesh.positions)||!Array.isArray(mesh.indices))throw Error('LIVE_PREVIEW_INVALID_MESH');
     session.lastValue=value;session.lastMesh=mesh;session.error=null;
     install(mesh,session);
    }catch(err){if(current!==session)break;session.error=String(err?.message||err);onError(session.error,session);}
   }
  })().finally(()=>{session.busy=false;session.task=null;});
  return session.task;
 }
 return {
  start({objectId,parameterUid,startValue}){
   if(!objectId||!parameterUid||!Number.isFinite(startValue))throw Error('LIVE_PREVIEW_INVALID_SESSION');
   current={token:++token,objectId,parameterUid,startValue,lastValue:startValue,lastMesh:null,pending:null,error:null,busy:false,task:null};
   return current.token;
  },
  request(value){if(!current)throw Error('LIVE_PREVIEW_NO_SESSION');if(!Number.isFinite(value))throw Error('LIVE_PREVIEW_NONFINITE');
   const s=current;s.pending=value;void pump(s);return true;},
  async finish(){const s=current;if(!s)return null;
   while(current===s&&(s.task||s.pending!==null)){if(s.task)await s.task;else await pump(s);}
   if(current!==s)return null;
   return {value:s.lastValue,mesh:s.lastMesh,error:s.error,startValue:s.startValue,objectId:s.objectId,parameterUid:s.parameterUid};
  },
  cancel(){current=null;token++;},
  get active(){return current!==null},
  get session(){return current},
 };
}
