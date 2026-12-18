/** RC14: renderer-neutral, one-way composition-host snapshot protocol.
 * This is test-host-only transport for authored meshes and camera, not a new
 * document authority or a replacement for Tauri's production IPC.
 */
import {worldMatrices} from './transform_math.js';
import {computeViewportProjection} from './viewport_projection.js';
const finite=x=>typeof x==='number' && Number.isFinite(x);
const number=x=>{if(!finite(x) || Math.abs(x)>1e8)throw Error('RC14_SCENE_NONFINITE');return String(+x.toFixed(5));};
export function rc14CameraWire(view, generation){
 const {info}=computeViewportProjection(view);
 return ['RWC14',generation, ...info.origin.map(number), ...info.focus.map(number), ...info.up.map(number),view.projection==='ortho'?1:0,number(info.verticalHalfSpan)].join('|');
}
export function rc14SceneWire(objects,getMesh,generation){
 const active=objects.filter(o=>o.visible!==false&&o.providerAvailable!==false&&!['group','unavailable'].includes(o.kind));
 if(active.length>32)throw Error('RC14_SCENE_MAX_INSTANCES');
 const matrices=worldMatrices(objects);
 const fields=['RWS14',generation,active.length];
 let vertexBudget=0,triangleBudget=0;
 for(const object of active){
  const mesh=getMesh(object.id);
  if(!mesh||!mesh.positions||!mesh.indices)throw Error(`RC14_SCENE_MESH_UNAVAILABLE:${object.id}`);
  const positions=[...mesh.positions],indices=[...mesh.indices];
  if(positions.length%3!==0||indices.length%3!==0||positions.length<9||indices.length<3)throw Error('RC14_SCENE_MESH_INVALID');
  vertexBudget+=positions.length/3;triangleBudget+=indices.length/3;
  if(vertexBudget>12000||triangleBudget>24000)throw Error('RC14_SCENE_GEOMETRY_LIMIT');
  if(indices.some(i=>!Number.isInteger(i)||i<0||i>=positions.length/3))throw Error('RC14_SCENE_INDEX_INVALID');
  const m=matrices.get(object.id), color=object.displayColor||[.58,.60,.63];
  if(!m||!Array.isArray(color)||color.length!==3)throw Error('RC14_SCENE_TRANSFORM_INVALID');
  // Column-major 4x4 WebGL -> row-major 3x4 DXR TLAS instance transform.
  const transform=[m[0],m[4],m[8],m[12],m[1],m[5],m[9],m[13],m[2],m[6],m[10],m[14]];
  fields.push(positions.length/3,indices.length,...transform.map(number),...color.map(number),
   ...positions.map(number),...indices);
 }
 const result=fields.join('|');
 if(result.length>1_000_000)throw Error('RC14_SCENE_WIRE_LIMIT');
 return result;
}
/** RC14-HF2: the native composition visual cannot attach until it knows
 * the editor's viewport rectangle. This is the same RWV1 wire used by the
 * hardware-accepted RC11 composition probe; no pixel data crosses it.
 */
export function rc14ViewportLayoutWire(rect,windowWidth,windowHeight,generation){
 const values=[rect.left,rect.top,rect.width,rect.height,windowWidth,windowHeight];
 if(!Number.isInteger(generation)||generation<1||values.some(v=>!finite(v))||
    rect.width<1||rect.height<1||windowWidth<1||windowHeight<1)
   throw Error('RC14_VIEWPORT_LAYOUT_INVALID');
 return ['RWV1',generation,...values.map(v=>Number(v).toFixed(3))].join('|');
}
export function createRc14EditorBridge({viewport,readObjects,postMessage,layoutElement=null,layoutWindow=null}){
 if(typeof postMessage!=='function')return null;
 let cameraEpoch=0,sceneEpoch=0,layoutEpoch=0,lastScene='',lastCamera='',lastLayout='',timer=null;
 const hostWindow=layoutWindow??(typeof window!=='undefined'?window:null);
 const hostViewport=layoutElement??(typeof document!=='undefined'?document.querySelector('#viewport'):null);
 let layoutScheduled=false,layoutDisposed=false;
 const sendLayout=()=>{
  if(!hostWindow||!hostViewport||layoutDisposed)return false;
  const rect=hostViewport.getBoundingClientRect();
  if(!rect||rect.width<1||rect.height<1)return false;
  let wire;
  try{wire=rc14ViewportLayoutWire(rect,hostWindow.innerWidth,hostWindow.innerHeight,layoutEpoch+1);}
  catch{return false;}
  const body=wire.slice(wire.indexOf('|',wire.indexOf('|')+1));
  if(body===lastLayout)return false;
  layoutEpoch++;lastLayout=body;postMessage(wire);return true;
 };
 const scheduleLayout=()=>{
  if(layoutDisposed||layoutScheduled||!hostWindow)return;
  layoutScheduled=true;
  hostWindow.requestAnimationFrame(()=>{layoutScheduled=false;sendLayout();});
 };
 const observeLayout=typeof ResizeObserver!=='undefined'&&hostViewport?
  new ResizeObserver(scheduleLayout):null;
 observeLayout?.observe(hostViewport);
 if(hostViewport?.parentElement)observeLayout?.observe(hostViewport.parentElement);
 hostWindow?.addEventListener?.('resize',scheduleLayout);
 hostWindow?.addEventListener?.('scroll',scheduleLayout,true);
 hostWindow?.visualViewport?.addEventListener?.('resize',scheduleLayout);
 hostWindow?.visualViewport?.addEventListener?.('scroll',scheduleLayout);
 // The live editor doesn't run the RC11 probe. Publish its first viewport
 // rect here; repeat after CSS/layout settles via rAF and ResizeObserver.
 sendLayout();scheduleLayout();
 const sendCamera=()=>{
  const wire=rc14CameraWire(viewport.getView(),++cameraEpoch);
  const body=wire.slice(wire.indexOf('|',wire.indexOf('|')+1));
  if(body!==lastCamera){lastCamera=body;postMessage(wire);}
 };
 const sendScene=()=>{
  try{const wire=rc14SceneWire(readObjects(),id=>viewport.getMeshGeometry(id),++sceneEpoch);
   const body=wire.slice(wire.indexOf('|',wire.indexOf('|')+1));
   if(body!==lastScene){lastScene=body;postMessage(wire);}
  }catch(error){console.warn('RC14_SCENE_BRIDGE',error);}
 };
 const scheduleScene=()=>{if(timer!==null)clearTimeout(timer);timer=setTimeout(()=>{timer=null;sendScene();},45);};
 const unlisten=viewport.subscribeCameraChange(sendCamera);
 return {sendCamera,sendScene,scheduleScene,sendLayout,scheduleLayout,dispose(){
  layoutDisposed=true;unlisten?.();if(timer!==null)clearTimeout(timer);
  observeLayout?.disconnect();
  hostWindow?.removeEventListener?.('resize',scheduleLayout);
  hostWindow?.removeEventListener?.('scroll',scheduleLayout,true);
  hostWindow?.visualViewport?.removeEventListener?.('resize',scheduleLayout);
  hostWindow?.visualViewport?.removeEventListener?.('scroll',scheduleLayout);
 }};
}
