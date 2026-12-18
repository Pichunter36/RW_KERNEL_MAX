/** Public adapter for the bottom-right orientation indicator.
 * The viewport camera is an interaction adapter; the ViewportGateway is the
 * only action owner when provided by the application composition root.
 */
import {createOrientationNavigator} from './orientation_navigator.js';
export function attachViewportViews(host,viewport,onView=()=>{},_controls=null,{selectCameraView=null}={}){
 const change=name=>{if(selectCameraView)selectCameraView(name);else{
  viewport.setView(name);if(name!=='persp')viewport.setProjection?.('ortho');
  else viewport.setProjection?.('persp');
 }onView(name);};
 const navigator=createOrientationNavigator({host,viewport,onSelect:change});
 return Object.freeze({...navigator,activate:change});
}
