/** GEOM-SMOOTH-1: viewer-only shading policy, independent of Quality and Lighting. */
import {appendRWSlider} from '../../appearance_controls.js';
export const SMOOTH_ANGLE_KEY='rw.kernel.max.viewport.shading.smoothAngle.v1';
export function readSmoothAnglePreference(storage){
 let angle=25;
 try{const n=Number(storage?.getItem(SMOOTH_ANGLE_KEY));if(Number.isInteger(n)&&n>=1&&n<=89)angle=n;}catch{}
 return angle;
}
export function createSmoothAngleControl({host,storage,onChange=()=>{}}={}){
 if(!host)throw Error('RW_GEOM_SMOOTH_HOST_MISSING');
 let angle=25;
 try{const x=Number(storage?.getItem(SMOOTH_ANGLE_KEY));
   if(Number.isInteger(x)&&x>=1&&x<=89)angle=x;}catch{}
 const row=document.createElement('div');row.className='rw-geom-smooth-row';
 const input=appendRWSlider(row,'Smooth angle',angle,1,89,1,value=>{
   const next=Math.round(value);if(next===angle)return;
   angle=next;try{storage?.setItem(SMOOTH_ANGLE_KEY,String(angle));}catch{}
   onChange();
 });
 input.dataset.smoothAngle='true';input.title='Viewport shading normals crease threshold (1..89 degrees). 25° = original. Does not alter geometry topology.';
 host.append(row);
 const caption=document.createElement('p');caption.className='rw-lighting-help';
 caption.textContent='View shading only · 25° default · mesh silhouette unchanged';host.append(caption);
 return Object.freeze({getAngle:()=>angle});
}
