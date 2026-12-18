/** Stage A rendering-space contract. viewport.view().depth is scene-ward
 * (projection positive depth). PBR V must point from a surface toward the eye.
 * All shading backends consume this same direction convention. */
export function eyeDirectionFromViewDepth(depth){
 if(!depth||depth.length!==3||!depth.every(Number.isFinite))throw Error('VIEW_DEPTH_INVALID');
 const len=Math.hypot(...depth);
 if(len<1e-8)throw Error('VIEW_DEPTH_ZERO');
 return depth.map(v=>v===0?0:-v/len);
}
