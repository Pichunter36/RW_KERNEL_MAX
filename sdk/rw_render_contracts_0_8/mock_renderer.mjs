/** Test-only headless implementation. Not a GPU renderer and not a UI fallback. */
import {RENDER_CONTRACT,CAPABILITIES,assertViewportState,assertSceneSnapshot,
 assertSceneDelta,assertOverlayBuffer,assertPickRequest,assertMaterialPreviewRequest} from './protocol.mjs';
export function createRecordingMockRenderer({id='rw.renderer.recording-mock',capabilities=Object.values(CAPABILITIES)}={}){
 const trace=[];
 const emit=(name,data={})=>trace.push({name,...data});
 const descriptor=Object.freeze({id,contract:RENDER_CONTRACT,priority:1,
  capabilities:Object.freeze([...capabilities]),description:'Headless contract recording provider'});
 return Object.freeze({descriptor,trace,
  async createSession(){
   const viewports=new Map();let disposed=false;
   emit('session.create');
   return {
    async createViewport(state){
     if(disposed)throw Error('RW_RENDER_SESSION_DISPOSED');
     assertViewportState(state);
     if(viewports.has(state.viewportId))throw Error('RW_RENDER_VIEWPORT_DUPLICATE');
     let viewport=state,scene=null,overlay=null,closed=false;
     const check=()=>{if(closed||disposed)throw Error('RW_RENDER_VIEWPORT_DISPOSED');};
     const handle={
      async submitScene(snapshot){check();assertSceneSnapshot(snapshot);if(snapshot.contract!==RENDER_CONTRACT)throw Error('RW_RENDER_AUTHORED_UV_EXECUTION_PENDING');scene=snapshot;emit('scene.submit',{revision:scene.revision});},
      async submitDelta(delta){check();if(!scene)throw Error('RW_RENDER_SCENE_MISSING');
       if(delta.sceneId!==scene.sceneId)throw Error('RW_RENDER_DELTA_SCENE_MISMATCH');
       assertSceneDelta(delta,scene.revision);scene={...scene,revision:delta.revision};emit('scene.delta',{revision:scene.revision});},
      async submitViewport(state){check();assertViewportState(state);
       if(state.viewportId!==viewport.viewportId||state.epoch<viewport.epoch)throw Error('RW_RENDER_VIEWPORT_STALE');
       viewport=state;emit('viewport.submit',{epoch:state.epoch});},
      async submitOverlay(buffer){check();assertOverlayBuffer(buffer);
       if(buffer.viewportId!==viewport.viewportId||buffer.epoch<viewport.epoch)throw Error('RW_RENDER_OVERLAY_STALE');
       overlay=buffer;emit('overlay.submit',{count:buffer.commands.length});},
      async setMode(mode){check();if(!mode||typeof mode!=='object'||typeof mode.id!=='string')throw Error('RW_RENDER_MODE_INVALID');
       emit('mode.set',{id:mode.id});},
      async pick(request){check();assertPickRequest(request);
       if(request.viewportId!==viewport.viewportId||request.epoch!==viewport.epoch)throw Error('RW_RENDER_PICK_STALE');
       emit('pick');return {contract:RENDER_CONTRACT,viewportId:viewport.viewportId,
        epoch:viewport.epoch,pointerEpoch:request.pointerEpoch,hit:null};},
      async present(){check();if(!scene)throw Error('RW_RENDER_SCENE_MISSING');
       emit('present',{revision:scene.revision,viewportEpoch:viewport.epoch});
       return {contract:RENDER_CONTRACT,frameRevision:scene.revision,viewportEpoch:viewport.epoch,
        output:'mock-no-image',overlayEpoch:overlay?.epoch??null};},
      async dispose(){if(closed)return;closed=true;viewports.delete(viewport.viewportId);emit('viewport.dispose');},
     };
     viewports.set(state.viewportId,handle);emit('viewport.create',{viewportId:state.viewportId});return handle;
    },
    async renderMaterialPreview(request){if(disposed)throw Error('RW_RENDER_SESSION_DISPOSED');
     assertMaterialPreviewRequest(request);emit('material.preview',{materialId:request.materialId});
     return {contract:RENDER_CONTRACT,requestId:request.requestId,output:'mock-no-image'};},
    async dispose(){if(disposed)return;disposed=true;for(const h of [...viewports.values()])await h.dispose();emit('session.dispose');},
   };
  },
 });
}
