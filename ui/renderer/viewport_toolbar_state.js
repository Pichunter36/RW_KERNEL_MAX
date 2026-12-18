/** II3-TOOLBAR: renderer-neutral, single-owner viewport presentation controls.
 * Renderer mode and grid are read from the ACTIVE provider, never a local
 * duplicate. Interaction preferences are confined to the derived viewport.
 * These controls never mutate RW_KERNEL Document or start a second renderer.
 */
export const VIEW_MODE_DESCRIPTORS=Object.freeze([
 {id:'solid',label:'Solid',key:'1',primary:true},
 {id:'solid-feature',label:'Solid + Crease',key:'2',primary:true},
 {id:'solid-wire',label:'Solid + Triangle Wire',key:'3',primary:true},
 {id:'wire',label:'Wireframe',key:'4',primary:true},
 {id:'hidden-line',label:'Hidden Line',key:'5',primary:true},
 {id:'x-ray',label:'X-Ray',key:'6',primary:true},
 {id:'ghost',label:'Ghost',key:'7',primary:true},
 {id:'clay',label:'Clay',key:'8',primary:true},
 {id:'beauty',label:'Beauty Interactive',key:'9',primary:true},
 {id:'beauty-progressive',label:'Ray Traced',key:'0',primary:false},
]);
const KNOWN_MODES=new Set(VIEW_MODE_DESCRIPTORS.map(mode=>mode.id));
const STORAGE_KEY='rw.kernel.max.viewport.toolbar/1';
const SNAP_MODES=['OFF','STEP','GRID'];
const CAD_MODES=['OBJECT','FACE','EDGE'];
const CAMERA_VIEWS=['persp','front','back','left','right','top','bottom'];
const FOV_PRESETS=[35,40,50,62];
function preferencesFrom(storage){
 try{const p=JSON.parse(storage?.getItem(STORAGE_KEY)||'null');if(!p||p.schema!==STORAGE_KEY)return {};
  return {mode:KNOWN_MODES.has(p.mode)?p.mode:undefined,gridVisible:typeof p.gridVisible==='boolean'?p.gridVisible:undefined,
   snapMode:SNAP_MODES.includes(p.snapMode)?p.snapMode:undefined,space:['world','local'].includes(p.space)?p.space:undefined,
   perspectiveFovDeg:FOV_PRESETS.includes(p.perspectiveFovDeg)?p.perspectiveFovDeg:undefined};
 }catch{return {};}
}
export function createViewportToolbarState({getStatus,setNativeMode,setNativeGridVisible,interaction,storage=null}={}){
 if(typeof getStatus!=='function'||typeof setNativeMode!=='function'||typeof setNativeGridVisible!=='function'||
    !interaction||typeof interaction.setSnap!=='function'||typeof interaction.setCadSelectionMode!=='function')
  throw Error('RW08_II3_TOOLBAR_OWNER_INVALID');
 const pref=preferencesFrom(storage),listeners=new Set();
 let preferredMode=pref.mode||'solid',preferredGrid=pref.gridVisible??true;
 let snapMode=pref.snapMode||'OFF',cadMode='OBJECT',cadSnap=false,space=pref.space||'world',pivot='object';
 let cameraView='persp',hydrated=false,lastNotifyKey='';
 if(pref.perspectiveFovDeg&&typeof interaction.setPerspectiveFov==='function')interaction.setPerspectiveFov(pref.perspectiveFovDeg);
 const activeStatus=()=>getStatus();
 const nativeReady=()=>{const s=activeStatus();return s.active===true&&s.kind==='NATIVE'&&s.rendererStatus?.enabled===true;};
 const supported=()=>{const s=activeStatus(),ids=s.rendererStatus?.viewModes;
  return s.active===true&&s.kind==='NATIVE'&&Array.isArray(ids)?ids.filter(id=>KNOWN_MODES.has(id)):[];};
 function snapshot(){const status=activeStatus(),native=nativeReady(),support=supported();
  return Object.freeze({nativeReady:native,providerKind:status.kind,providerPhase:status.phase,
   supportedModes:Object.freeze(support),mode:native?status.rendererStatus.mode:preferredMode,
   gridVisible:native?status.rendererStatus.gridVisible:preferredGrid,
   snapMode,cadMode,cadSnap,space,pivot,cameraView,projection:interaction.getProjection?.()||'persp',
   perspectiveFovDeg:interaction.getPerspectiveFov?.()??40});
 }
 function notify(){const state=snapshot(),key=JSON.stringify(state);if(key===lastNotifyKey)return state;
  lastNotifyKey=key;for(const handler of listeners)handler(state);return state;}
 function persist(){try{storage?.setItem(STORAGE_KEY,JSON.stringify({schema:STORAGE_KEY,mode:preferredMode,
   gridVisible:preferredGrid,snapMode,space,perspectiveFovDeg:interaction.getPerspectiveFov?.()??40}));}catch{/* Browser privacy/no storage is acceptable. */}}
 function requireNative(){if(!nativeReady())throw Error('RW08_II3_TOOLBAR_NATIVE_UNAVAILABLE');}
 function setMode(mode){requireNative();if(!supported().includes(mode))throw Error('RW08_II3_TOOLBAR_MODE_UNAVAILABLE');
  setNativeMode(mode);preferredMode=mode;persist();return notify();}
 function setGridVisible(value){requireNative();if(typeof value!=='boolean')throw Error('RW08_II3_TOOLBAR_GRID_INVALID');
  setNativeGridVisible(value);preferredGrid=value;persist();return notify();}
 function setSnapMode(mode){if(!SNAP_MODES.includes(mode))throw Error('RW08_II3_TOOLBAR_SNAP_INVALID');
  interaction.setSnap({mode,enabled:mode!=='OFF',spacingMM:1,rotate:15});snapMode=mode;persist();return notify();}
 function setCadMode(mode){if(!CAD_MODES.includes(mode))throw Error('RW08_II3_TOOLBAR_CAD_MODE_INVALID');
  if(mode!=='OBJECT')requireNative();interaction.setCadSelectionMode(mode);cadMode=mode;return notify();}
 function setCadSnapEnabled(value){requireNative();if(typeof value!=='boolean')throw Error('RW08_II3_TOOLBAR_CAD_SNAP_INVALID');
  interaction.setCadSnapEnabled(value);cadSnap=value;return notify();}
 function setSpace(value){if(!['world','local'].includes(value))throw Error('RW08_II3_TOOLBAR_SPACE_INVALID');
  interaction.setSpace(value);space=value;persist();return notify();}
 function setPivot(value){if(!['object','origin'].includes(value))throw Error('RW08_II3_TOOLBAR_PIVOT_INVALID');
  interaction.setPivot(value);pivot=value;return notify();}
 function setProjection(value){if(!['ortho','persp'].includes(value))throw Error('RW08_II3_TOOLBAR_PROJECTION_INVALID');
  interaction.setProjection(value);cameraView='custom';return notify();}
 function setPerspectiveFov(value){if(!FOV_PRESETS.includes(value)||typeof interaction.setPerspectiveFov!=='function')
  throw Error('RW08_II3_TOOLBAR_FOV_INVALID');interaction.setPerspectiveFov(value);persist();return notify();}
 function setCameraView(value){if(!CAMERA_VIEWS.includes(value))throw Error('RW08_II3_TOOLBAR_CAMERA_INVALID');
  if(value==='persp'){interaction.setProjection('persp');}else{interaction.setProjection('ortho');}
  interaction.setView(value);cameraView=value;return notify();}
 function refreshCamera(){const view=interaction.getView?.();
  const poses={persp:[.62,.55],front:[0,0],back:[Math.PI,0],left:[Math.PI/2,0],right:[-Math.PI/2,0],top:[0,Math.PI/2],bottom:[0,-Math.PI/2]};
  if(view&&poses[cameraView]&&(!Number.isFinite(view.yaw)||!Number.isFinite(view.pitch)||
    Math.abs(view.yaw-poses[cameraView][0])>1e-5||Math.abs(view.pitch-poses[cameraView][1])>1e-5))cameraView='custom';
  return notify();}

 function hydrateNative(){requireNative();if(hydrated)return notify();
  // Restore only valid provider-supported settings; never claim a mode that
  // the active native provider did not advertise.
  const startup=activeStatus().rendererStatus?.startupMode;
  const effective=supported().includes(startup)?startup:(supported().includes(preferredMode)?preferredMode:'solid');
  setNativeMode(effective);setNativeGridVisible(preferredGrid);
  preferredMode=effective;hydrated=true;interaction.setSnap({mode:snapMode,enabled:snapMode!=='OFF',spacingMM:1,rotate:15});
  interaction.setSpace(space);persist();return notify();
 }
 function subscribe(handler){if(typeof handler!=='function')throw Error('RW08_II3_TOOLBAR_SUBSCRIBER_INVALID');
  listeners.add(handler);handler(snapshot());return ()=>listeners.delete(handler);}
 return Object.freeze({snapshot,subscribe,refresh:notify,hydrateNative,setMode,setGridVisible,
  setSnapMode,setCadMode,setCadSnapEnabled,setSpace,setPivot,setProjection,setPerspectiveFov,setCameraView,refreshCamera});
}
