/** WS.2A — source-image presentation, not image processing or material evaluation. */
import {workspaceSourceBlob} from './workspace_source_image.js';
import {el,btn,note,textureImageSource,segments} from './property_controls.js';
const CHANNELS=['RGB','R','G','B','A'];
let nextId=0;
export function fitTextureScale(width,height,imageWidth,imageHeight,tiled=false){
 const n=tiled?3:1;
 return Math.max(.001,Math.min(Math.max(1,width-20)/(imageWidth*n),Math.max(1,height-20)/(imageHeight*n)));
}
export function textureViewRect(width,height,imageWidth,imageHeight,scale,panX=0,panY=0,tiled=false){
 const w=imageWidth*scale,h=imageHeight*scale,n=tiled?3:1;
 return {x:(width-w*n)/2+panX,y:(height-h*n)/2+panY,w,h,n};
}
export function texturePixelAt(rect,x,y,imageWidth,imageHeight){
 const u=(x-rect.x)/rect.w,v=(y-rect.y)/rect.h;
 if(!Number.isFinite(u)||!Number.isFinite(v)||u<0||v<0||u>=rect.n||v>=rect.n)return null;
 return {x:Math.min(imageWidth-1,Math.floor((u-Math.floor(u))*imageWidth)),y:Math.min(imageHeight-1,Math.floor((v-Math.floor(v))*imageHeight)),tileX:Math.floor(u)-(rect.n===3?1:0),tileY:Math.floor(v)-(rect.n===3?1:0)};
}
export function zoomTextureAt(scale,after,panX,panY,x,y,width,height){
 const dx=x-width/2,dy=y-height/2;
 return {scale:after,panX:dx-(dx-panX)*after/scale,panY:dy-(dy-panY)*after/scale};
}
// SVG color matrices are DISPLAY filters only. No transformed image is stored or exported.
export function textureChannelMatrix(channel){
 const i=CHANNELS.indexOf(channel)-1;if(i<0||i>3)return null;
 const row=Array.from({length:5},(_,j)=>j===i?1:0).join(' ');
 return `${row} ${row} ${row} 0 0 0 0 1`;
}
export function createTextureViewer(host,invoke){
 const root=el('div','rw-texture-viewer'),tools=el('div','rw-texture-viewer-tools'),surface=el('div','rw-texture-viewer-surface'),stage=el('div','rw-texture-viewer-stage'),imageLayer=el('div','rw-texture-viewer-image'),grid=el('div','rw-texture-viewer-grid'),outline=el('div','rw-texture-viewer-central'),message=note('Select a texture to view its source image.'),status=el('div','rw-texture-viewer-status'),coords=el('span'),zoom=el('span');
 const compareLayer=el('div','rw-tv-compare-layer'),compareImage=el('div','rw-texture-viewer-image'),compareLine=el('div','rw-tv-compare-line');compareLayer.append(compareImage);compareLayer.hidden=compareLine.hidden=true;
 const taskTools=el('div','rw-me-viewer-task-tools'),taskStatus=el('div','rw-me-viewer-task-status');taskTools.hidden=taskStatus.hidden=true;
 const filterId='rw-texture-channel-'+(++nextId),defs=el('div','rw-texture-viewer-filters');
 defs.innerHTML='<svg width="0" height="0" aria-hidden="true"><defs>'+CHANNELS.slice(1).map(c=>`<filter id="${filterId}-${c}" x="0%" y="0%" width="100%" height="100%" color-interpolation-filters="sRGB"><feColorMatrix type="matrix" values="${textureChannelMatrix(c)}"/></filter>`).join('')+'</defs></svg>';
 const state={scale:null,actualPixels:false,panX:0,panY:0,tiled:false,channel:'RGB'};
 let liveControl=null,previewControl=null,pbrMode=false,pbrTools=null,pbrSurface=null,overlay=null,compareAsset=null,compareUrl=null,compareEpoch=0,compareSplit=.5;
 let running=false,busy=false,asset=null,lastId=null,source=null,loaded=false,epoch=0,drag=null,rect=null,sampler=null,loadError=false,ownedUrl=null;
 const ready=()=>running&&!busy&&loaded&&!!asset;
 function resetCamera(actualPixels=false){state.actualPixels=actualPixels;state.scale=null;state.panX=state.panY=0;}
 function stopDrag(){const id=drag?.id;drag=null;surface.classList.remove('dragging');if(id!=null&&surface.hasPointerCapture?.(id))surface.releasePointerCapture(id);}
 const fit=btn('Fit',()=>{if(ready()){resetCamera();draw();}}),one=btn('1:1',()=>{if(ready()){resetCamera(true);draw();}});
 const channels=segments(CHANNELS,state.channel,v=>{if(ready()){state.channel=v;draw();}}),tiles=segments(['SINGLE','TILED'], 'SINGLE',v=>{if(ready()){if(!overlay&&!compareAsset)state.tiled=v==='TILED';draw();}});
 const liveButton=btn('Live update',()=>liveControl?.toggle(),false,'live');liveButton.classList.add('rw-tv-live');liveButton.hidden=true;const mapMode=btn('2D source image',()=>previewControl?.change(false),false,'view2d'),modelMode=btn('3D PBR preview',()=>previewControl?.change(true),false,'view3d');tools.append(mapMode,modelMode,liveButton,fit,one,channels,tiles);stage.append(imageLayer,compareLayer,compareLine,grid,outline);surface.append(stage,message);coords.title='Browser display sample, RGBA8; not raw PNG16 or linear data.';status.append(zoom,coords);root.append(defs,tools,taskTools,surface,status,taskStatus);host.append(root);
 surface.tabIndex=0;surface.setAttribute('aria-label','Texture source viewer. Wheel zoom, drag pan, F fit, 1 actual pixels.');
 function selected(group,value){for(const b of group.querySelectorAll('button')){b.classList.toggle('active',b.textContent===value);b.setAttribute('aria-pressed',String(b.textContent===value));}}
 function draw(){
  const available=running&&loaded&&!!asset;
  for(const b of [fit,one,...channels.querySelectorAll('button'),...tiles.querySelectorAll('button')])b.disabled=!available||busy||pbrMode;
  for(const n of [fit,one,channels,tiles])n.hidden=pbrMode;tiles.hidden=pbrMode||!!overlay||!!compareAsset;compareLayer.hidden=compareLine.hidden=true;
  liveButton.disabled=!running||busy;
  for(const [b,v] of [[mapMode,false],[modelMode,true]]){b.hidden=!previewControl;b.disabled=!running||busy||(v&&!previewControl?.available);b.classList.toggle('active',pbrMode===v);b.setAttribute('aria-pressed',String(pbrMode===v));}
  surface.hidden=pbrMode;status.hidden=pbrMode;if(pbrTools)pbrTools.hidden=!pbrMode;if(pbrSurface)pbrSurface.hidden=!pbrMode;
  liveButton.hidden=!liveControl;liveButton.classList.toggle('active',!!liveControl?.enabled);liveButton.setAttribute('aria-pressed',String(!!liveControl?.enabled));liveButton.title=liveControl?.enabled?'LIVE · auto update on (click to disable)':'LIVE · auto update off (click to enable)';
  selected(channels,state.channel);selected(tiles,state.tiled?'TILED':'SINGLE');
  stage.hidden=!available;message.hidden=available;coords.textContent='';rect=null;overlay?.update(null);
  if(!available){zoom.textContent='';message.textContent=loadError?'Source image cannot be displayed.':asset?'Loading source image…':'Select a texture to view its source image.';return;}
  const {width,height}=asset.descriptor,w=surface.clientWidth,h=surface.clientHeight;if(!w||!h)return;
  const scale=state.actualPixels?1/(globalThis.devicePixelRatio||1):state.scale??fitTextureScale(w,h,width,height,state.tiled);
  rect=textureViewRect(w,h,width,height,scale,state.panX,state.panY,state.tiled);
  Object.assign(stage.style,{left:rect.x+'px',top:rect.y+'px',width:rect.w*rect.n+'px',height:rect.h*rect.n+'px'});
  const left=Math.max(0,-rect.x),top=Math.max(0,-rect.y),right=Math.min(rect.w*rect.n,w-rect.x),bottom=Math.min(rect.h*rect.n,h-rect.y);
  // Bound filtered raster to visible pixels even at extreme zoom.
  Object.assign(imageLayer.style,{left:left+'px',top:top+'px',width:Math.max(0,right-left)+'px',height:Math.max(0,bottom-top)+'px',backgroundPosition:`${-left}px ${-top}px`,backgroundSize:`${rect.w}px ${rect.h}px`,filter:state.channel==='RGB'?'none':`url(#${filterId}-${state.channel})`,imageRendering:scale>=2?'pixelated':'auto'});
  if(compareAsset&&compareUrl&&!overlay&&!pbrMode&&!state.tiled&&compareAsset.descriptor.width===width&&compareAsset.descriptor.height===height){
   const edge=rect.w*compareSplit,clipRight=Math.min(right,edge);compareLayer.hidden=clipRight<=left||bottom<=top;Object.assign(compareLayer.style,{left:left+'px',top:top+'px',width:Math.max(0,clipRight-left)+'px',height:Math.max(0,bottom-top)+'px',backgroundPosition:`${-left}px ${-top}px`});
   Object.assign(compareImage.style,{left:'0px',top:'0px',width:'100%',height:'100%',backgroundImage:`url("${compareUrl}")`,backgroundPosition:`${-left}px ${-top}px`,backgroundSize:`${rect.w}px ${rect.h}px`,filter:state.channel==='RGB'?'none':`url(#${filterId}-${state.channel})`,imageRendering:scale>=2?'pixelated':'auto'});
   compareLine.hidden=edge<left||edge>right;Object.assign(compareLine.style,{left:edge+'px',top:top+'px',height:Math.max(0,bottom-top)+'px'});
  }
  grid.hidden=scale<8;grid.style.backgroundSize=`${scale}px ${scale}px`;
  outline.hidden=!state.tiled;Object.assign(outline.style,{left:rect.w+'px',top:rect.h+'px',width:rect.w+'px',height:rect.h+'px'});
  overlay?.update(!pbrMode?{...rect,imageWidth:width,imageHeight:height}:null);
  zoom.textContent=`${width} × ${height} · ${Math.round(scale*(globalThis.devicePixelRatio||1)*100)}%${state.actualPixels?' 1:1':state.scale===null?' FIT':''} · ${state.channel}`;
 }
 function clearSource(){++epoch;stopDrag();loaded=false;loadError=false;sampler=null;if(source){source.onload=source.onerror=null;source.removeAttribute('src');source=null;}imageLayer.style.backgroundImage='none';if(ownedUrl){URL.revokeObjectURL(ownedUrl);ownedUrl=null;}}
 function load(){clearSource();if(!running||!asset){draw();return;}const capture=epoch;
  // Attach handlers before setting src (including cached images).
  const n=el('img');n.alt='Source texture';n.draggable=false;source=n;
  n.onload=()=>{if(!running||capture!==epoch||source!==n)return;if(n.naturalWidth!==asset.descriptor.width||n.naturalHeight!==asset.descriptor.height){loadError=true;draw();return;}loaded=true;imageLayer.style.backgroundImage=`url("${n.src}")`;draw();};
  n.onerror=()=>{if(running&&capture===epoch&&source===n){loadError=true;draw();}};
  if(asset.workspaceSource){const current=asset;void workspaceSourceBlob(current,invoke,()=>running&&capture===epoch&&source===n).then(blob=>{if(!running||capture!==epoch||source!==n)return;ownedUrl=URL.createObjectURL(blob);n.src=ownedUrl;}).catch(()=>{if(running&&capture===epoch&&source===n){loadError=true;draw();}});}else n.src=textureImageSource(asset);draw();
 }
 function clearCompare(){++compareEpoch;compareAsset=null;if(compareUrl)URL.revokeObjectURL(compareUrl);compareUrl=null;compareImage.style.backgroundImage='none';}
 async function setCompareAsset(value){clearCompare();if(!value){draw();return false;}if(!running||!value.workspaceSource)throw Error('Compare requires an exact saved source');compareAsset=value;state.tiled=false;const capture=compareEpoch;draw();try{const blob=await workspaceSourceBlob(value,invoke,()=>running&&capture===compareEpoch);if(!running||capture!==compareEpoch)return false;compareUrl=URL.createObjectURL(blob);draw();return true;}catch(e){if(capture!==compareEpoch)return false;clearCompare();draw();throw e;}}
 function setAsset(value){const same=value?.id===asset?.id&&value?.dataBase64===asset?.dataBase64&&value?.sourceUrl===asset?.sourceUrl&&value?.imageSha256===asset?.imageSha256&&JSON.stringify(value?.workspaceSource)===JSON.stringify(asset?.workspaceSource);asset=value??null;
  if(asset&&lastId!==asset.id){lastId=asset.id;resetCamera();}
  if(running&&!same)load();else draw();
 }
 function point(e){const r=surface.getBoundingClientRect();return {x:e.clientX-r.left,y:e.clientY-r.top};}
 function pixel(e){if(!ready()||!rect)return;const p=point(e),hit=texturePixelAt(rect,p.x,p.y,asset.descriptor.width,asset.descriptor.height);if(!hit){coords.textContent='';return;}
  let value='';try{if(!sampler){const c=el('canvas');c.width=c.height=1;sampler=c.getContext('2d',{willReadFrequently:true});}if(sampler){sampler.clearRect(0,0,1,1);sampler.drawImage(source,hit.x,hit.y,1,1,0,0,1,1);value=' · Display RGBA8 '+Array.from(sampler.getImageData(0,0,1,1).data).join('/');}}catch{value=' · Display sample unavailable';}
  coords.textContent=`X ${hit.x} Y ${hit.y}${state.tiled?` · Tile ${hit.tileX},${hit.tileY}`:''}${value}`;
 }
 surface.addEventListener('wheel',e=>{if(!ready()||!rect)return;e.preventDefault();const p=point(e),scale=rect.w/asset.descriptor.width,delta=e.deltaY*(e.deltaMode===1?16:e.deltaMode===2?surface.clientHeight:1);
  if(!Number.isFinite(delta))return;const maxScale=Math.max(32,fitTextureScale(surface.clientWidth,surface.clientHeight,asset.descriptor.width,asset.descriptor.height,state.tiled)*4);const after=Math.min(maxScale,Math.max(.001,scale*Math.exp(-delta*.0014))); state.actualPixels=false;Object.assign(state,zoomTextureAt(scale,after,state.panX,state.panY,p.x,p.y,surface.clientWidth,surface.clientHeight));draw();pixel(e);
 },{passive:false});
 surface.addEventListener('pointerdown',e=>{if(!ready()||drag||![0,1].includes(e.button))return;e.preventDefault();surface.focus();drag={id:e.pointerId,x:e.clientX,y:e.clientY};surface.setPointerCapture?.(e.pointerId);surface.classList.add('dragging');});
 surface.addEventListener('pointermove',e=>{if(!ready())return;if(drag?.id===e.pointerId){state.panX+=e.clientX-drag.x;state.panY+=e.clientY-drag.y;drag.x=e.clientX;drag.y=e.clientY;draw();}pixel(e);});
 for(const event of ['pointerup','pointercancel','lostpointercapture'])surface.addEventListener(event,e=>{if(drag?.id===e.pointerId)stopDrag();});
 surface.addEventListener('pointerleave',()=>{coords.textContent='';});surface.addEventListener('auxclick',e=>{if(e.button===1)e.preventDefault();});
 surface.addEventListener('keydown',e=>{if(!ready())return;if(e.key.toLowerCase()==='f')resetCamera();else if(e.key==='1')resetCamera(true);else return;e.preventDefault();draw();});
 const observer=typeof ResizeObserver==='undefined'?null:new ResizeObserver(()=>{if(running)draw();});
 return {setAsset,setCompareAsset,setCompareSplit(value){compareSplit=Math.max(0,Math.min(1,Number(value)||0));draw();},setOverlay(value){if(overlay===value){draw();return;}overlay?.element.remove();overlay=value;if(overlay){state.tiled=false;surface.append(overlay.element);}draw();},setTaskControls(controls=[],details=[]){taskTools.replaceChildren(...controls);taskStatus.replaceChildren(...details);taskTools.hidden=!controls.length;taskStatus.hidden=!details.length;},attachPbr(panel,controls){pbrSurface=panel;pbrTools=controls;tools.append(controls);root.insertBefore(panel,status);draw();},setPreviewControl(control){previewControl=control;draw();},setPreviewMode(value){pbrMode=!!value;stopDrag();draw();},setLiveControl(control){liveControl=control;draw();},resume(){if(running)return;running=true;observer?.observe(surface);load();},suspend(){running=false;observer?.disconnect();clearCompare();clearSource();draw();},setBusy(value){busy=value;if(value)stopDrag();draw();},dispose(){running=false;observer?.disconnect();clearCompare();clearSource();overlay?.element.remove();overlay=null;asset=null;root.remove();}};
}
