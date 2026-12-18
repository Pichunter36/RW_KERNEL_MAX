/** VS2-MP HF1: responsive native D3D12 preview, Canvas2D presentation only.
 * The material/shape identity is separate from the interactive camera revision:
 * intermediate orbit frames are useful and must not be discarded while dragging.
 * Preview readback is bounded and independent of main DComp zero-readback.
 */
import {createNativeMaterialPreviewService,decodeNativePreviewFrame,isPreviewDeferred} from './native_material_preview_service.js';
const SHAPES=Object.freeze(['sphere','box','cylinder','plane','slab','relay']);
const MAX_STILL=768,MAX_INTERACTIVE=384,MAX_THUMBNAIL=128;
export const previewZoomWheel=(zoom,deltaY)=>
 Math.max(.35,Math.min(2.8,zoom*Math.exp(-Math.max(-250,Math.min(250,deltaY))*.0015)));
export function previewOrbitDrag(start,deltaX,deltaY){
 // A point on the object's camera-facing +Z side must follow a RIGHT drag
 // towards +screen X. This matches visual turntable manipulation.
 // Positive model X rotation moves a camera-facing +Z surface point DOWN
 // (native matrix model[9] = -sin(pitch)); a DOWN drag must add pitch.
 return {angle:start.angle+deltaX*.008,pitch:Math.max(-1.4,Math.min(1.4,start.pitch+deltaY*.008))};
}
export const supportedPreviewShape=shape=>SHAPES.includes(shape);
export function previewPixelSize(width,height,dpr=1,{thumbnail=false,interactive=false}={}){
 if(!Number.isFinite(width)||!Number.isFinite(height)||width<2||height<2)return null;
 const ratio=thumbnail?1:Math.min(2,Math.max(1,Number.isFinite(dpr)?dpr:1));
 const bound=thumbnail?MAX_THUMBNAIL:interactive?MAX_INTERACTIVE:MAX_STILL;
 const w=width*ratio,h=height*ratio,factor=Math.min(1,bound/Math.max(w,h));
 return {width:Math.min(bound,Math.max(32,Math.round(w*factor))),
   height:Math.min(bound,Math.max(32,Math.round(h*factor)))};
}
export function createMaterialPreviewRenderer(canvas,{invoke=null,getLighting=()=>null,getTextures=()=>null,getPublished=()=>null,getMapping=()=>null,onError=()=>{},onSuccess=()=>{},onInteraction=()=>{},fixedSize=null,setTimer=setTimeout,clearTimer=clearTimeout}={}){
 const available=typeof invoke==='function';
 const service=available?createNativeMaterialPreviewService(invoke):null;
 const ctx=canvas.getContext('2d',{alpha:false});
 let material=null,shape='sphere',angle=.42,pitch=.28,zoom=1,sampleSizeMm=null,
     revision=0,contentEpoch=0,pending=false,rendering=false,disposed=false,observer=null;
 let drag=null,interactive=false,materialInteractive=false,visible=true,retryTimer=null;
 const clearRetry=()=>{if(retryTimer!==null){clearTimer(retryTimer);retryTimer=null;}};
 if(!available||!ctx)onError(available?'2D canvas unavailable':'Native GPU preview requires Windows viewport');
 function dimensions(composition=false){
   const size=previewPixelSize(fixedSize?.width??canvas.clientWidth??0,
     fixedSize?.height??canvas.clientHeight??0,
     typeof window!=='undefined'?(window.devicePixelRatio||1):1,
     {thumbnail:!!fixedSize,interactive:(interactive||materialInteractive)&&!fixedSize});
   if(!size||!material?.opticalProfile&&!composition)return size;const f=Math.min(1,256/Math.max(size.width,size.height));return {width:Math.max(32,Math.round(size.width*f)),height:Math.max(32,Math.round(size.height*f))};
 }
 function paint(frame,target=canvas,context=ctx){
   if(target.width!==frame.width||target.height!==frame.height){
       target.width=frame.width;target.height=frame.height;
   }
   context.putImageData(new ImageData(frame.rgba,frame.width,frame.height),0,0);
 }
 function render(){if(disposed||!visible||!available||!ctx||!material)return;
   pending=true;revision++;if(!rendering&&retryTimer===null)void drain();
 }
 async function drain(){
   rendering=true;
   try{while(pending&&!disposed&&visible){
      pending=false;const epoch=contentEpoch;
      try{
       const textures=getTextures(material),view=dimensions(!!textures?.compositionPreview&&!textures?.canonicalStandalone);if(!view)continue;
       const started=performance.now();
       const frame=await service.renderRaw({material,lighting:getLighting(),textures,publishedBaseColor:getPublished(material),shape,angle,pitch,zoom,previewMapping:getMapping(),sampleSizeMm,...view});
       const transportMs=performance.now()-started;
       // Material and shape changes must never paint obsolete content. Camera
       // changes MAY paint intermediate frames, otherwise continuous orbit
       // cancels every frame and appears frozen until pointerup.
       if(!disposed&&visible&&epoch===contentEpoch){const decodeStart=performance.now();paint({...frame,rgba:decodeNativePreviewFrame(frame,view)});onSuccess(frame,{transportMs,decodePaintMs:performance.now()-decodeStart,totalMs:performance.now()-started});}
      }catch(error){
       if(!disposed&&visible&&isPreviewDeferred(error)){
        // No GPU job was queued. Retain only current material/camera, retry later.
        pending=true;
        retryTimer=setTimer(()=>{retryTimer=null;if(pending&&!disposed&&visible&&!rendering)void drain();},32);
        break;
       }
       if(!disposed&&visible&&epoch===contentEpoch){if(material?.opticalProfile||material)ctx.clearRect?.(0,0,canvas.width,canvas.height);onError(String(error));}
      }
   }}finally{rendering=false;}
 }
 function signalInteraction(){onInteraction();}
 canvas.addEventListener('pointerdown',e=>{
   if(e.button!==0||!available||!visible||disposed)return;
   e.stopPropagation();drag={pointerId:e.pointerId,x:e.clientX,y:e.clientY,angle,pitch};
   interactive=true;signalInteraction();canvas.setPointerCapture?.(e.pointerId);
 });
 canvas.addEventListener('pointermove',e=>{if(drag?.pointerId!==e.pointerId)return;
   e.stopPropagation();({angle,pitch}=previewOrbitDrag(drag,e.clientX-drag.x,e.clientY-drag.y));signalInteraction();render();});
 function endDrag(e){if(drag?.pointerId!==e.pointerId)return;
   drag=null;interactive=false;signalInteraction();render(); // high-resolution settled frame
 }
 canvas.addEventListener('pointerup',endDrag);
 canvas.addEventListener('pointercancel',endDrag);
 canvas.addEventListener('lostpointercapture',endDrag);
 canvas.addEventListener('wheel',e=>{if(!available)return;e.preventDefault();e.stopPropagation();
   zoom=previewZoomWheel(zoom,e.deltaY);signalInteraction();render()},{passive:false});
 canvas.addEventListener('dblclick',e=>{e.preventDefault();e.stopPropagation();
   angle=.42;pitch=.28;zoom=1;signalInteraction();render()});
 if(typeof ResizeObserver!=='undefined'&&!fixedSize){
   observer=new ResizeObserver(()=>render());observer.observe(canvas);
 }
 return {
  available:available&&!!ctx,canvas,render,
  clearFrame(){ctx?.clearRect?.(0,0,canvas.width,canvas.height);},
  async snapshot(m,source=null){
   if(disposed||!available||!ctx)return null;
   const view=dimensions();if(!view)return null;
   // Native sphere radius 83, projection scale 0.81/105: 1.48 fills ~95% of a square.
   const thumbnailShape=source?source.shape:shape;
   const frame=await service.render({requestClass:"thumbnail",material:m,lighting:source?source.lighting:getLighting(),textures:source?source.textures:getTextures(m),shape:thumbnailShape,angle,pitch,zoom:fixedSize&&thumbnailShape==='sphere'?1.48:zoom,...view});
   if(disposed)return null;
   paint(frame);return canvas.toDataURL('image/png');
  },
  setVisible(value){visible=!!value;if(!visible){clearRetry();contentEpoch++;pending=false;const pointerId=drag?.pointerId;drag=null;interactive=false;materialInteractive=false;if(pointerId!==undefined&&canvas.hasPointerCapture?.(pointerId))canvas.releasePointerCapture(pointerId);}},
  setMaterial(m,{interactive=false}={}){if(m?.opticalProfile||material?.opticalProfile)ctx?.clearRect?.(0,0,canvas.width,canvas.height);material=m;if(!interactive||!materialInteractive)contentEpoch++;materialInteractive=interactive;render()},
  setShape(s){if(!supportedPreviewShape(s))throw Error('MATERIAL_PREVIEW_SHAPE_UNKNOWN');
      shape=s;zoom=1;contentEpoch++;render()},
  setSampleSizeMm(v){if(v!==null&&(!Number.isFinite(v)||v<1||v>10000))throw Error("RW08_MP_SAMPLE_EXTENT");if(v===sampleSizeMm)return;sampleSizeMm=v;contentEpoch++;render();},
  mappingChanged(){contentEpoch++;render();},
  resetView(){angle=.42;pitch=.28;zoom=1;signalInteraction();render()},
  dispose(){disposed=true;clearRetry();contentEpoch++;revision++;pending=false;observer?.disconnect();},
 };
}
