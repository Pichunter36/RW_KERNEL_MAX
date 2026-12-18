/** RW 0.7 / RC4 — bounded-latency Native DXR presentation policy.
 * Camera updates may arrive faster than DXR+IPC can return a frame. Discarding
 * every superseded frame causes a visually frozen viewport until mouse-up.
 * Present a RECENT in-flight DXR frame for small/moderate camera motion while
 * immediately scheduling the latest camera. Never switch to WebGL.
 * This is a display policy, not an alteration of the authoritative camera or
 * the GPU render-session ABI. Large jumps/preset/projection changes are dropped.
 */
export const NATIVE_SUPERSEDED_FRAME_MAX_AGE_MS = 65;
const finite=n=>typeof n==='number'&&Number.isFinite(n);
function angleDistance(a,b){return Math.abs(Math.atan2(Math.sin(a-b),Math.cos(a-b)));}
export function shouldPresentSupersededNativeFrame(submitted,current,ageMs){
 if(!submitted||!current||!finite(ageMs)||ageMs<0||ageMs>NATIVE_SUPERSEDED_FRAME_MAX_AGE_MS)return false;
 if(submitted.projection!==current.projection||submitted.width!==current.width||submitted.height!==current.height)return false;
 if(!finite(submitted.yaw)||!finite(current.yaw)||!finite(submitted.pitch)||!finite(current.pitch)||
    !finite(submitted.zoom)||!finite(current.zoom)||submitted.zoom<=0||current.zoom<=0||
    !Array.isArray(submitted.pan)||!Array.isArray(current.pan)||submitted.pan.length!==2||current.pan.length!==2||
    ![...submitted.pan,...current.pan].every(finite))return false;
 // Discontinuous preset jumps should NOT briefly render from the wrong side.
 if(Math.hypot(angleDistance(submitted.yaw,current.yaw),submitted.pitch-current.pitch)>0.85)return false;
 if(Math.abs(Math.log(submitted.zoom/current.zoom))>0.55)return false;
 if(Math.hypot(submitted.pan[0]-current.pan[0],submitted.pan[1]-current.pan[1])>0.65)return false;
 return true;
}
