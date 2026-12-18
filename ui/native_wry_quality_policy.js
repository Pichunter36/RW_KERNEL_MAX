/** RC18 P19. Source-independent DXR output policy; full physical viewport
 * is always preserved in DirectComposition. No document/geometry mutation.
 * Quality MODE changes can change the render target; camera movement cannot.
 */
import {nativeViewportFrameSize} from './viewport_projection.js';
export const WRY_QUALITY_MODES=Object.freeze(['auto','performance','quality']);
const MAX_GPU_PIXELS=2073600;
export function wryGpuTargetSize(viewWidth,viewHeight,{mode='auto',interactive=false,submitMs=null}={}){
 if(!WRY_QUALITY_MODES.includes(mode))throw Error('RC18_WRY_QUALITY_MODE_INVALID');
 if(!Number.isFinite(viewWidth)||!Number.isFinite(viewHeight)||viewWidth<1||viewHeight<1)throw Error('RC18_WRY_QUALITY_VIEW_INVALID');
 let budget;
 // P20: Fixed output extent per chosen quality mode. P19 flipped AUTO
 // resolution on every camera drag and restored it 280ms after mouseup,
 // causing a mismatched DComp layout and an obvious image-size snap.
 // Native hardware timing now adapts sample count, NOT swapchain dimensions.
 if(mode==='quality')budget=MAX_GPU_PIXELS;
 else if(mode==='performance')budget=518400;
 else budget=1036800;
 const result=nativeViewportFrameSize(viewWidth,viewHeight,{maxWidth:2048,maxHeight:2048,maxPixels:budget,roundDown:true});
 return {...result,mode,interactive,budgetPixels:budget,
   scaleX:viewWidth/result.width,scaleY:viewHeight/result.height};
}
/** Physical pixel mapping from native DXR content to Wry compositor root.
 * x,y are render-buffer pixel-edge coordinates; offset units are physical.
 * The pixel-center difference during upscaling is <= half output pixel.
 */
export function mapGpuPixelToPhysical(x,y,{width,height,viewWidth,viewHeight,left=0,top=0}){
 if(!(width>0&&height>0&&viewWidth>0&&viewHeight>0))throw Error('RC18_WRY_GPU_LAYOUT_INVALID');
 return [left+x*viewWidth/width,top+y*viewHeight/height];
}
