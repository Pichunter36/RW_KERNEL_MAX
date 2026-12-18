/** RW_RENDER_VIEWER VIEW-0C. Independent module: no editor or renderer internals. */
import {viewerIcon} from './icons.js';
import {isSdrCapture,decodeRgbaBase64,imageToPngPayload,checkSnapshotMeta,isValidHdrFullReceipt,isFinalHdrReceipt} from './codec.js';
import {RenderCompareCanvas,matchingResolution} from './compare.js';
import {SdrImageScope,imagePoint,drawHistogram} from './scopes.js';
import {formatElapsed,finalMetadataRows} from './final_metadata.js';
const $=id=>document.getElementById(id);
const root=$('rv-root'),history=$('rv-history'),inspector=$('rv-inspector');
const historyToggle=$('rv-history-toggle'),inspectorToggle=$('rv-inspector-toggle');
const status=$('rv-status'),footer=$('rv-status-right'),empty=$('rv-empty-state');
const strip=$('rv-history-strip'),capture=$('rv-capture'),screen=$('rv-screen'),copy=$('rv-copy'),save=$('rv-save');
const importButton=$('rv-import'),importFile=$('rv-file'),fit=document.querySelector('[data-icon="rv-fit"]');
const one=document.querySelector('[data-icon="rv-one"]'),assignA=$('rv-assign-a'),assignB=$('rv-assign-b');
const menu=$('rv-thumb-menu'),deleteConfirm=$('rv-delete-confirm');
const canvas=$('rv-image-canvas'),view=new RenderCompareCanvas(canvas);
const liveCanvas=$('rv-final-live-canvas'),liveView=new RenderCompareCanvas(liveCanvas);
const liveBar=$('rv-final-live-bar'),liveLabel=$('rv-final-live-label'),liveProgress=$('rv-final-live-progress'),liveCancel=$('rv-final-live-cancel');
let liveActive=false,livePolling=false,liveSerial=0,liveSample=0,liveJob=0,liveTerminal=0,liveCancelPending=false,lastFinalId=null,lastFinalJob=0,liveNoise=null,liveMean=null,liveConverged=null;

const pixelScope=new SdrImageScope(),hdrButton=$('rv-hdr-roi'),scopeButton=$('rv-inspector-toggle');
let pendingFinal=null;
const hdrExport=$('rv-export-exr'),hdrFullButton=$('rv-hdr-full'),hdrBeautyButton=$('rv-hdr-beauty');let hdrReceipt=null,hdrFullReceipt=null,hdrArmed=false,roiSize=128;
let pinnedPixel=null,pixelPoint=null;
const exposureControl=$('rv-hdr-exposure'),exposureLabel=$('rv-hdr-exposure-value');
let exposureEv=0,exposureTimer=null;
const modeButtons=new Map([['wipe','rv-wipe'],['split','view-split'],['blink','rv-blink'],['overlay','rv-overlay'],['difference','rv-diff']].map(([mode,icon])=>[mode,document.querySelector(`[data-icon="${icon}"]`)]));
const invoke=window.__TAURI__?.core?.invoke;
for(const button of document.querySelectorAll('button[data-icon]'))button.innerHTML=viewerIcon(button.dataset.icon);
for(const node of document.querySelectorAll('[data-empty-icon]'))node.innerHTML=viewerIcon(node.dataset.emptyIcon);
const prefsKey='rw.kernel.max.render.viewer.layout.v1',pairKey='rw.kernel.max.render.viewer.compare.v1';
let stored={},pairSaved={};try{stored=JSON.parse(localStorage.getItem(prefsKey)||'{}')||{}}catch{}
try{pairSaved=JSON.parse(localStorage.getItem(pairKey)||'{}')||{}}catch{}
let inspectorOpen=stored.inspectorOpen===true,historyOpen=stored.historyOpen!==false;
let frames=[],selected=null,pngDataUrl=null,busy=false,showGeneration=0;
let pairA=typeof pairSaved.a==='string'?pairSaved.a:null,pairB=typeof pairSaved.b==='string'?pairSaved.b:null;
let mode='single',menuId=null,restoredPending=true;
const restoredMode=['wipe','split','blink','overlay','difference'].includes(pairSaved.mode)?pairSaved.mode:'single';
const imageCache=new Map(),thumbnailCache=new Map();
function tell(message,error=false){status.textContent=message;status.parentElement.dataset.error=String(error)}
function layout(){
 inspector.hidden=!inspectorOpen;history.hidden=!historyOpen;
 scopeButton.setAttribute('aria-pressed',String(inspectorOpen));
 root.classList.toggle('rv-hide-history',!historyOpen);root.classList.toggle('rv-show-inspector',inspectorOpen);
 inspectorToggle.setAttribute('aria-pressed',String(inspectorOpen));historyToggle.setAttribute('aria-pressed',String(historyOpen));
 try{localStorage.setItem(prefsKey,JSON.stringify({inspectorOpen,historyOpen}))}catch{}
 view.draw();
}
function persistPair(){try{localStorage.setItem(pairKey,JSON.stringify({a:pairA,b:pairB,mode}))}catch{}}
function frame(id){return frames.find(f=>f.id===id)||null}
function isHdr(meta){return meta?.source==='HDR_FULL_FP32'}
function isBeauty(meta){return isHdr(meta)&&meta.hdr?.scope==='FULL_INTERNAL_DXR_PROGRESSIVE_BEAUTY_HDR'}
function isFinal(meta){return isHdr(meta)&&isFinalHdrReceipt(meta.hdr)}
function hdrLabel(meta){return isFinal(meta)?(meta.hdr.finalDenoise?'FINAL OIDN':'FINAL RAW')+(meta.hdr.finalSampling?(meta.hdr.finalSampling.adaptive?' · ADAPTIVE':' · UNIFORM'):''):isBeauty(meta)?'HDR BEAUTY':'HDR RAW'}
function compareReady(){return !!pairA&&!!pairB&&pairA!==pairB&&matchingResolution(frame(pairA),frame(pairB))}
function compareHasHdr(){return compareReady()&&(isHdr(frame(pairA))||isHdr(frame(pairB)))}
function updateFinalMetadata(){
 const panel=$('rv-final-metadata'),rows=$('rv-final-metadata-rows');
 const compare=mode!=='single'&&compareReady();
 const a=compare?frame(pairA)?.hdr:selected?.hdr,b=compare?frame(pairB)?.hdr:null;
 panel.hidden=liveActive||(!isFinalHdrReceipt(a)&&!isFinalHdrReceipt(b));
 if(panel.hidden){rows.replaceChildren();return;}
 rows.replaceChildren();rows.classList.toggle('rv-meta-compare',compare);
 for(const [name,av,bv] of finalMetadataRows(a,b,compare)){
  const row=document.createElement('div');row.className='rv-meta-row';
  for(const [i,value] of [name,av,...(compare?[bv]:[])].entries()){
   const cell=document.createElement(i?'strong':'span');cell.textContent=value;cell.title=value;row.append(cell);
  }rows.append(row);
 }
}
function updateButtons(){
 updateFinalMetadata();
 capture.disabled=busy||typeof invoke!=='function';screen.disabled=busy||typeof invoke!=='function';importButton.disabled=busy;
 copy.disabled=!selected||busy;save.disabled=!selected||busy;assignA.disabled=!selected||busy;assignB.disabled=!selected||busy;
 save.title=mode!=='single'&&compareReady()?'Save visible A/B comparison as PNG':isHdr(selected)?'Save original FP32 EXR':'Save original PNG';
 one.title=mode!=='single'&&compareHasHdr()?'1:1 native extent; HDR is a bounded display preview, not exact EXR pixels':'Preview 1:1';
 fit.disabled=!selected;one.disabled=!selected;
 hdrFullButton.disabled=busy||typeof invoke!=='function';
 hdrBeautyButton.disabled=busy||typeof invoke!=='function';
 hdrButton.disabled=busy||!selected||selected.source!=='GPU_VIEWPORT_SDR'||mode!=='single'||typeof invoke!=='function';
 exposureControl.disabled=busy||!(isHdr(selected)||compareHasHdr());
 hdrButton.setAttribute('aria-pressed',String(hdrArmed));hdrExport.disabled=busy||!hdrReceipt;
 fit.setAttribute('aria-pressed',String(view.scale===null&&!!selected));
 one.setAttribute('aria-pressed',String(view.scale===1&&!!selected));
 assignA.setAttribute('aria-pressed',String(pairA===selected?.id));assignB.setAttribute('aria-pressed',String(pairB===selected?.id));
 const ready=compareReady();for(const [name,button] of modeButtons){button.disabled=!ready||busy;button.setAttribute('aria-pressed',String(mode===name));}
 $('rv-compare-state').textContent=ready?`A/B · ${mode.toUpperCase()}${compareHasHdr()?' · HDR PREVIEW':''}`:pairA||pairB?'A/B · ASSIGN BOTH / MATCH SIZE':'—';
 canvas.classList.toggle('rv-wipe',mode==='wipe');
 for(const thumb of strip.querySelectorAll('button[data-id]')){
  thumb.toggleAttribute('data-compare',false);
  if(thumb.dataset.id===pairA)thumb.dataset.compare='a';
  else if(thumb.dataset.id===pairB)thumb.dataset.compare='b';
  thumb.setAttribute('aria-pressed',String(thumb.dataset.id===selected?.id));
 }
 if(liveActive){for(const b of [capture,screen,importButton,copy,save,assignA,assignB,hdrFullButton,hdrBeautyButton,hdrButton,hdrExport,exposureControl,inspectorToggle,...modeButtons.values()])b.disabled=true;
  fit.disabled=one.disabled=!liveView.active();
 }else inspectorToggle.disabled=false;
}
async function call(command,args={}){
 if(typeof invoke!=='function')throw Error('VIEW0B_NATIVE_APPLICATION_REQUIRED');
 return invoke(command,args);
}
function layoutFrame(){canvas.hidden=!selected;empty.hidden=!!selected;footer.textContent=selected?(mode!=='single'&&compareReady()?
  `A/B · ${frame(pairA).width} × ${frame(pairA).height} · SDR DISPLAY PREVIEW${compareHasHdr()?` · HDR EV ${exposureEv}`:''}`:
  isHdr(selected)?`${selected.width} × ${selected.height} · ${hdrLabel(selected)} FP32 EXR · PREVIEW EV ${exposureEv}`:
  `${selected.width} × ${selected.height} · SDR IMAGE`):'NO IMAGE · — × — · SDR'}
async function loadImage(id){
 const itemMeta=frame(id);if(!itemMeta)throw Error('VIEW0C_SNAPSHOT_NOT_IN_HISTORY');
 const cacheKey=isHdr(itemMeta)?`${id}:ev=${exposureEv}`:id;
 if(imageCache.has(cacheKey))return imageCache.get(cacheKey);
 if(isHdr(itemMeta)){
  const receipt=await call('rw_render_viewer_preview_hdr_full',{id,exposure:exposureEv});
  if(receipt.contract!=='RW_VIEWER_HDR_PREVIEW_0.1'||receipt.id!==id||
   receipt.width!==itemMeta.width||receipt.height!==itemMeta.height||
   !Number.isInteger(receipt.previewWidth)||!Number.isInteger(receipt.previewHeight)||
   receipt.previewWidth<1||receipt.previewHeight<1||receipt.previewWidth*receipt.previewHeight>1600000)
   throw Error('VIEW0D2_PREVIEW_CONTRACT_INVALID');
  const rgba=decodeRgbaBase64(receipt.rgbaBase64,receipt.previewWidth,receipt.previewHeight);
  const surface=document.createElement('canvas');surface.width=receipt.previewWidth;surface.height=receipt.previewHeight;
  const context=surface.getContext('2d',{alpha:false});if(!context)throw Error('VIEW0D2_PREVIEW_CANVAS_FAILED');
  context.putImageData(new ImageData(rgba,receipt.previewWidth,receipt.previewHeight),0,0);
  const url='data:image/png;base64,'+imageToPngPayload(surface);
  const img=new Image();img.src=url;await img.decode();
  const item={img,url,meta:itemMeta,previewWidth:receipt.previewWidth,previewHeight:receipt.previewHeight};
  imageCache.set(cacheKey,item);
  while(imageCache.size>4)imageCache.delete(imageCache.keys().next().value);
  return item;
 }
 const data=await call('rw_render_viewer_load_png',{id});const meta=checkSnapshotMeta(data.meta);
 if(meta.id!==id||typeof data.pngBase64!=='string')throw Error('VIEW0C_IMAGE_ID_OR_PAYLOAD_INVALID');
 const url='data:image/png;base64,'+data.pngBase64;
 const img=new Image();img.src=url;await img.decode();
 if(img.naturalWidth!==meta.width||img.naturalHeight!==meta.height)throw Error('VIEW0C_IMAGE_DIMENSIONS_INVALID');
 const item={img,url,meta};imageCache.set(cacheKey,item);
 while(imageCache.size>4)imageCache.delete(imageCache.keys().next().value);
 return item;
}
async function hdrThumbnail(id){
 if(thumbnailCache.has(id))return thumbnailCache.get(id);
 const result=await call('rw_render_viewer_preview_hdr_full',{id,exposure:0,thumbnail:true});
 if(result.contract!=='RW_VIEWER_HDR_PREVIEW_0.1'||result.id!==id||result.previewWidth*result.previewHeight>16000)
  throw Error('VIEW0D2_THUMB_CONTRACT_INVALID');
 const bytes=decodeRgbaBase64(result.rgbaBase64,result.previewWidth,result.previewHeight);
 const surface=document.createElement('canvas');surface.width=result.previewWidth;surface.height=result.previewHeight;
 surface.getContext('2d',{alpha:false}).putImageData(new ImageData(bytes,result.previewWidth,result.previewHeight),0,0);
 const url='data:image/png;base64,'+imageToPngPayload(surface);
 thumbnailCache.set(id,url);while(thumbnailCache.size>64)thumbnailCache.delete(thumbnailCache.keys().next().value);
 return url;
}
async function display(){
 const generation=++showGeneration;
 try{
  if(!selected){view.setSingle(null);pixelScope.setImage(null);layoutFrame();return;}
  const single=await loadImage(selected.id);if(generation!==showGeneration)return;
  pngDataUrl=single.url;view.setSingle(single.img);
  pixelScope.setImage(isHdr(selected)?null:single.img);pinnedPixel=null;pixelPoint=null;
  $('rv-pixel-pos').textContent='—';$('rv-pixel-rgba').textContent='—';$('rv-sdr-stat').textContent=isHdr(selected)?'HDR (inspect EXR)':'—';
  if(mode!=='single'&&compareReady()){
   const [a,b]=await Promise.all([loadImage(pairA),loadImage(pairB)]);if(generation!==showGeneration)return;
   // HDR EXR previews are bounded and may have fewer pixels than the source.
   // Compare in the common native image extent, not each preview bitmap extent.
   view.setPair(a.img,b.img,{width:a.meta.width,height:a.meta.height});view.setMode(mode);
  }else{mode='single';view.setMode('single');}
  layoutFrame();view.draw();
  $('rv-sdr-scope-section').hidden=isHdr(selected)||mode!=='single';
  if(!isHdr(selected)&&hdrReceipt?.contract==='RW_VIEWER_HDR_FULL_0.1')clearHdrPanel();
  if(isHdr(selected)){
   if(mode==='single')footer.textContent=`${selected.width} × ${selected.height} · EXR FP32 · PREVIEW ${single.previewWidth} × ${single.previewHeight} · EV ${exposureEv}`;
   showHdr(selected.hdr);$('rv-full-pixel').textContent=mode==='single'?'Click preview · native EXR FP32':'Switch to Single for exact EXR pixel';}
  else updateScope(pinnedPixel);
  $('rv-source').textContent=isHdr(selected)?hdrLabel(selected)+' FP32':selected.source==='IMPORTED_SDR'?'IMPORTED SDR':selected.source==='GPU_VIEWPORT_SDR'?'GPU VIEWPORT SDR':selected.source==='VIEWER_COMPARISON_SDR'?'COMPARISON SDR':'SCREEN SDR';
  $('rv-dimensions').textContent=`${selected.width} × ${selected.height}`;
  updateButtons();tell(mode!=='single'?`COMPARE · ${mode.toUpperCase()} · SDR DISPLAY PREVIEW${compareHasHdr()?` · HDR EV ${exposureEv>=0?'+':''}${exposureEv}`:''}`:
   isHdr(selected)?`${hdrLabel(selected)} · PREVIEW · ${selected.width} × ${selected.height} · EV ${exposureEv>=0?'+':''}${exposureEv}`:'VIEWER · IMAGE READY');
 }catch(error){if(generation===showGeneration){view.setPair(null,null);view.setMode('single');mode='single';persistPair();updateButtons();tell('VIEWER · '+String(error),true)}}
}
async function selectFrame(id){if(liveActive)return;const next=frame(id);if(!next)return;
 selected=next;hdrArmed=false;canvas.classList.remove('rv-hdr-pick');
 // Selecting a source must not discard a valid, independently assigned A/B pair.
 updateButtons();await display();
}
async function setPair(slot,id){if(!frame(id))throw Error('VIEW0C_ASSIGN_SOURCE_MISSING');
 if(slot==='a')pairA=id;else pairB=id;
 if(!compareReady()&&mode!=='single'){mode='single';view.setMode('single')}
 persistPair();updateButtons();await display();tell(`COMPARE · ${slot.toUpperCase()} ASSIGNED`);
}
async function setMode(next){if(next!=='single'&&!compareReady()){tell('COMPARE · A/B NEED MATCHING RESOLUTION',true);return;}
 if(next!==mode){mode=next;view.fit();hdrArmed=false;canvas.classList.remove('rv-hdr-pick');} // Keep identical transform for both images.
 persistPair();await display();updateButtons();tell(next==='single'?'VIEWER · SINGLE IMAGE':`COMPARE · ${next.toUpperCase()} · A/B · SDR DISPLAY PREVIEW`);
}
for(const [name,button] of modeButtons)button.addEventListener('click',()=>{void setMode(mode===name?'single':name)});
assignA.addEventListener('click',()=>{if(selected)void setPair('a',selected.id)});
assignB.addEventListener('click',()=>{if(selected)void setPair('b',selected.id)});
fit.addEventListener('click',()=>{(liveActive?liveView:view).fit();updateButtons()});one.addEventListener('click',()=>{(liveActive?liveView:view).one();updateButtons()});
function updateScope(point){
 if(!selected||!point||isHdr(selected)){return;}
 const {x,y}=point;const roi=pixelScope.inspect(x,y,roiSize);if(!roi)return;
 pixelPoint=point;
 $('rv-pixel-pos').textContent=`${x}, ${y}`;
 $('rv-pixel-rgba').textContent=roi.center.join(' / ');
 $('rv-sdr-stat').textContent=`avg ${roi.mean.toFixed(1)} · p95 ${roi.p95}`;
 drawHistogram($('rv-sdr-histogram'),roi.bins);
}
function clearHdrPanel(){
 hdrReceipt=null;hdrExport.disabled=true;hdrExport.textContent='EXPORT ROI EXR';
 for(const id of ['rv-hdr-range','rv-hdr-percentiles','rv-hdr-invalid','rv-hdr-source','rv-full-pixel'])$(id).textContent='—';
 $('rv-hdr-status').textContent='Not captured';
 drawHistogram($('rv-hdr-histogram'),new Array(64).fill(0),'hdr');
}
function showHdr(report){
 hdrReceipt=report;
 $('rv-hdr-status').textContent=`${isFinalHdrReceipt(report)?'FINAL · ':''}${report.contract==='RW_VIEWER_HDR_FULL_0.1'?(report.finalDenoise?'OIDN · ':report.scope==='FULL_INTERNAL_DXR_PROGRESSIVE_BEAUTY_HDR'?'BEAUTY · ':'RAW · '):''}${report.finalSampling?`SPP AVG ${(report.finalSampling.sampleTotal/(report.width*report.height)).toFixed(1)} / ${report.spp}`:`SPP ${report.spp}`} · ${report.width} × ${report.height}`;
 $('rv-hdr-range').textContent=`${report.mean.toPrecision(4)} / ${report.maximum.toPrecision(4)}`;
 $('rv-hdr-percentiles').textContent=`${report.p95.toPrecision(4)} / ${report.p99.toPrecision(4)}`;
 $('rv-hdr-invalid').textContent=`${report.nonfinite} / ${report.aboveOne}`;
 $('rv-hdr-source').textContent=isFinalHdrReceipt(report)?`FINAL #${report.finalJobId} · FP32 · depth ${report.finalDepth}`:`QA${report.qa} · FP32 · ${report.contract==='RW_VIEWER_HDR_FULL_0.1'?(report.scope==='FULL_INTERNAL_DXR_PROGRESSIVE_BEAUTY_HDR'?'BEAUTY':'RAW'):'ROI'}`;
 hdrExport.textContent=report.contract==='RW_VIEWER_HDR_FULL_0.1'?'EXPORT FULL EXR':'EXPORT ROI EXR';
 drawHistogram($('rv-hdr-histogram'),report.histogram,'hdr');
 hdrExport.disabled=false;
}
function pointFromEvent(e){
 const box=canvas.getBoundingClientRect();return imagePoint(view,e.clientX-box.left,e.clientY-box.top);
}
canvas.addEventListener('pointermove',e=>{
 if(e.buttons||hdrArmed||pinnedPixel||!inspectorOpen||!selected||isHdr(selected)||mode!=='single')return;
 const point=pointFromEvent(e);if(point)updateScope(point);
});
canvas.addEventListener('click',e=>{
 if(e.button!==0||!selected||mode!=='single')return;
 const point=pointFromEvent(e);if(!point)return;
 if(hdrArmed){
  hdrArmed=false;canvas.classList.remove('rv-hdr-pick');updateButtons();
  void withBusy(async()=>{
   tell('HDR ROI · LIVE PROGRESSIVE GPU FENCE…');
   const report=await call('rw_render_viewer_capture_hdr_roi',{centerU:point.u,centerV:point.v,size:roiSize});
   if(report.contract!=='RW_VIEWER_HDR_ROI_0.1'||report.scope!=='LIVE_PROGRESSIVE_ROI_NOT_FULL_FRAME')throw Error('VIEW0D_HDR_CONTRACT_INVALID');
   showHdr(report);tell('HDR ROI · STORED · SCENE LINEAR FP32');
  });
 }else{
  pinnedPixel=point;updateScope(point);
  if(isHdr(selected)&&mode==='single'){
   const x=Math.min(selected.width-1,Math.max(0,Math.floor(point.u*selected.width)));
   const y=Math.min(selected.height-1,Math.max(0,Math.floor(point.v*selected.height)));
   call('rw_render_viewer_inspect_hdr_full',{id:selected.id,x,y})
    .then(rgba=>{$('rv-full-pixel').textContent=`${x},${y} · ${rgba.map(v=>Number(v).toPrecision(4)).join('/')}`;})
    .catch(err=>tell('HDR PIXEL · '+String(err),true));
  }
 }
});
hdrFullButton.addEventListener('click',()=>{void withBusy(async()=>{
 tell('HDR RAW · GPU-FENCED PROGRESSIVE FP32…');
 const report=await call('rw_render_viewer_capture_hdr_full');
 if(report.contract!=='RW_VIEWER_HDR_FULL_0.1'||report.scope!=='FULL_INTERNAL_DXR_PROGRESSIVE_PHYSICAL_HDR'){
  throw Error('VIEW0D2_HDR_FULL_CONTRACT_INVALID');
 }
 hdrFullReceipt=report;exposureEv=0;exposureControl.value='0';exposureLabel.textContent='0.0 EV';
 inspectorOpen=true;layout();await refreshHistory(report.id);
 tell(`HDR RAW · DISPLAYED · ${report.width} × ${report.height} · FP32 EXR`);
})});
hdrBeautyButton.addEventListener('click',()=>{void withBusy(async()=>{
 tell('HDR BEAUTY · GPU-FENCED POST-RELAX LINEAR FP32…');
 const report=await call('rw_render_viewer_capture_hdr_beauty');
 if(report.contract!=='RW_VIEWER_HDR_FULL_0.1'||report.scope!=='FULL_INTERNAL_DXR_PROGRESSIVE_BEAUTY_HDR')
  throw Error('VIEW0D3_HDR_BEAUTY_CONTRACT_INVALID');
 hdrFullReceipt=report;exposureEv=0;exposureControl.value='0';exposureLabel.textContent='0.0 EV';
 inspectorOpen=true;layout();await refreshHistory(report.id);
 tell(`HDR BEAUTY · DISPLAYED · ${report.width} × ${report.height} · FP32 EXR`);
})});
hdrButton.addEventListener('click',()=>{
 if(!selected||busy)return;
 hdrArmed=!hdrArmed;canvas.classList.toggle('rv-hdr-pick',hdrArmed);
 if(hdrArmed){inspectorOpen=true;layout();tell('HDR ROI · CLICK A PIXEL · LIVE PROGRESSIVE ONLY');}
 updateButtons();
});
exposureControl.addEventListener('input',()=>{
 exposureEv=Number(exposureControl.value);exposureLabel.textContent=`${exposureEv>=0?'+':''}${exposureEv.toFixed(1)} EV`;
 if(!isHdr(selected)&&!compareHasHdr())return;
 clearTimeout(exposureTimer);exposureTimer=setTimeout(()=>{
  if(isHdr(selected)||compareHasHdr())void display();
 },130);
});
for(const button of document.querySelectorAll('[data-roi-size]'))button.addEventListener('click',()=>{
 roiSize=Number(button.dataset.roiSize);
 for(const el of document.querySelectorAll('[data-roi-size]'))el.setAttribute('aria-pressed',String(Number(el.dataset.roiSize)===roiSize));
 updateScope(pinnedPixel||pixelPoint);
});
hdrExport.addEventListener('click',()=>{if(!hdrReceipt)return;void withBusy(async()=>{
 const full=hdrReceipt.contract==='RW_VIEWER_HDR_FULL_0.1';
 const path=await call(full?'rw_render_viewer_export_hdr_full':'rw_render_viewer_export_hdr_roi',{id:hdrReceipt.id});tell(full?'HDR EXR · '+path:'HDR ROI EXR · '+path);
})});
function closeMenu(){menu.hidden=true;menuId=null;deleteConfirm.hidden=true;for(const el of menu.querySelectorAll('[data-action]'))el.hidden=false;}
function openMenu(id,x,y){if(liveActive||!frame(id))return;menuId=id;deleteConfirm.hidden=true;
 const hdr=isHdr(frame(id));
 menu.querySelector('[data-action="save"]').textContent=hdr?'Save original EXR':'Save PNG';
 menu.querySelector('[data-action="copy"]').textContent=hdr?'Copy preview PNG':'Copy PNG';
 for(const el of menu.querySelectorAll('[data-action]'))el.hidden=false;
 menu.hidden=false;menu.style.left='0px';menu.style.top='0px';
 const width=menu.offsetWidth,height=menu.offsetHeight;
 menu.style.left=Math.max(4,Math.min(x,window.innerWidth-width-6))+'px';
 menu.style.top=Math.max(4,Math.min(y,window.innerHeight-height-6))+'px';
}
async function refreshHistory(prefer,preferNewFinal=false){
 const oldIds=new Set(frames.map(f=>f.id));
 const [sdr,hdr]=await Promise.all([call('rw_render_viewer_list'),call('rw_render_viewer_list_hdr_full')]);
 frames=[...sdr.map(checkSnapshotMeta),...hdr.filter(isValidHdrFullReceipt).map(r=>({id:r.id,width:r.width,height:r.height,
    createdMs:r.createdMs,source:'HDR_FULL_FP32',hdr:r}))].sort((a,b)=>b.createdMs-a.createdMs);
 $('rv-history-count').textContent=String(frames.length);strip.replaceChildren();
 if(pairA&&!frame(pairA))pairA=null;if(pairB&&!frame(pairB))pairB=null;
 if(restoredPending){restoredPending=false;if(compareReady())mode=restoredMode;}
 if(!compareReady())mode='single';
 if(preferNewFinal){const fresh=frames.find(f=>isFinal(f)&&!oldIds.has(f.id));if(fresh){prefer=fresh.id;mode='single';view.setMode('single');exposureEv=0;exposureControl.value='0';exposureLabel.textContent='0.0 EV';}}
 persistPair();
 if(!frames.length){selected=null;pngDataUrl=null;mode='single';view.setSingle(null);view.setPair(null,null);view.setMode('single');
  $('rv-sdr-scope-section').hidden=false;
  const notice=document.createElement('div');notice.className='rv-history-empty';notice.textContent='No captured frames';strip.append(notice);
  clearHdrPanel();
  layoutFrame();updateButtons();return;
 }
 for(const meta of frames.slice(0,24)){
  const button=document.createElement('button');button.type='button';button.className='rv-history-thumb';
  button.dataset.id=meta.id;button.title=`${meta.width} × ${meta.height} · ${isHdr(meta)?hdrLabel(meta)+' · FP32 EXR / SDR preview':meta.source}`;
  if(isHdr(meta)){button.dataset.hdr='true';button.setAttribute('aria-label','HDR EXR '+meta.id);}
  button.setAttribute('aria-label','Select '+meta.id);
  const thumb=document.createElement('img');thumb.alt='';thumb.loading='lazy';
  const caption=document.createElement('small');caption.textContent=(isHdr(meta)?(isFinal(meta)?'FINAL · ':isBeauty(meta)?'BEAUTY · ':'RAW · '):'')+new Date(meta.createdMs).toLocaleTimeString();
  button.append(thumb,caption);button.addEventListener('click',()=>{closeMenu();void selectFrame(meta.id)});
  button.addEventListener('contextmenu',e=>{e.preventDefault();openMenu(meta.id,e.clientX,e.clientY)});
  strip.append(button);
  (isHdr(meta)?hdrThumbnail(meta.id):loadImage(meta.id).then(data=>data.url))
   .then(url=>{if(button.isConnected)thumb.src=url}).catch(()=>{});
 }
 updateButtons();await selectFrame(prefer&&frame(prefer)?prefer:(selected&&frame(selected.id)?selected.id:frames[0].id));
}
function pngBytes(url){const raw=atob(url.split(',')[1]);const bytes=new Uint8Array(raw.length);
 for(let i=0;i<raw.length;i++)bytes[i]=raw.charCodeAt(i);return bytes}
async function copyPng(id,rendered=false){if(!navigator.clipboard?.write||typeof ClipboardItem==='undefined')throw Error('VIEW0C_CLIPBOARD_UNAVAILABLE');
 const url=rendered&&mode!=='single'&&id===selected?.id?'data:image/png;base64,'+imageToPngPayload(canvas):(await loadImage(id)).url;
 await navigator.clipboard.write([new ClipboardItem({'image/png':new Blob([pngBytes(url)],{type:'image/png'})})]);
}
async function withBusy(run){if(busy||liveActive)return;busy=true;updateButtons();
 try{await run()}catch(error){tell('VIEWER · '+String(error),true)}
 finally{busy=false;updateButtons();if(pendingFinal)void receiveFinal(pendingFinal);}
}
// Native completion notification carries only a persisted image receipt.
async function receiveFinal(result){
 if(!isValidHdrFullReceipt(result)||!isFinalHdrReceipt(result)||result.id===lastFinalId)return;
 if(liveActive&&liveJob&&result.finalJobId!==liveJob)return;
 if(liveActive)endLive();
 pendingFinal=result;if(busy)return;
 const finalResult=pendingFinal;pendingFinal=null;lastFinalId=finalResult.id;lastFinalJob=finalResult.finalJobId;
 await withBusy(async()=>{mode='single';view.setMode('single');persistPair();exposureEv=0;exposureControl.value='0';exposureLabel.textContent='0.0 EV';
  inspectorOpen=true;layout();await refreshHistory(finalResult.id);tell(finalResult.finalDenoiseError?`RAW COMPLETE · ${finalResult.finalDenoiseError}`:`FINAL · ${finalResult.finalDenoise?`OIDN HIGH · ${finalResult.finalDenoise.device} · `:''}${finalResult.width} × ${finalResult.height} · ${finalResult.finalSampling?`${(finalResult.finalSampling.sampleTotal/(finalResult.width*finalResult.height)).toFixed(1)} AVG SPP / ${finalResult.spp} PASSES`:`${finalResult.spp} SPP`} · ${formatElapsed(finalResult.finalTiming?.renderElapsedMs)} · FP32 EXR`,!!finalResult.finalDenoiseError);
 });
}
function endLive(){liveActive=false;liveCancelPending=false;root.classList.remove('rv-final-live');liveBar.hidden=true;liveCanvas.hidden=true;liveView.setSingle(null);layoutFrame();updateButtons();view.draw();}
function beginLive(serial){liveSerial=serial;liveSample=0;liveNoise=null;liveMean=null;liveConverged=null;liveJob=0;liveCancelPending=false;liveActive=true;closeMenu();root.classList.add('rv-final-live');liveBar.hidden=false;liveCanvas.hidden=false;liveView.setSingle(null);liveView.fit();updateButtons();}
async function pollFinalLive(){
 if(livePolling||document.hidden)return;livePolling=true;
 try{
  const r=await call('rw_render_viewer_final_live',{serial:liveSerial,afterSample:liveSample});
  if(!r||!Number.isSafeInteger(r.serial)||r.serial===0||r.serial<liveSerial)return;
  if(['complete','cancelled','failed'].includes(r.phase)){
   if(r.serial===liveTerminal)return;liveTerminal=r.serial;liveSerial=r.serial;liveSample=0;
   if(liveActive)endLive();
   if(r.phase==='complete'){if(r.receipt)void receiveFinal(r.receipt);}
   else tell(r.phase==='cancelled'?'FINAL · CANCELLED':'FINAL · '+String(r.error||'FAILED'),r.phase==='failed');return;
  }
  if(!['queued','rendering','saving','denoising','cancelling','failing'].includes(r.phase)||r.serial===liveTerminal||(r.jobId&&r.jobId===lastFinalJob))return;
  if(!liveActive||r.serial!==liveSerial)beginLive(r.serial);
  liveJob=r.jobId;liveProgress.max=Math.max(1,r.targetSpp);liveProgress.value=r.samples;
  const p=r.preview;if(p&&Number.isInteger(p.samples)&&p.samples>liveSample&&p.samples<=r.samples&&Number.isInteger(p.width)&&Number.isInteger(p.height)&&p.width>=1&&p.height>=1&&p.width<=960&&p.height<=960){
   const surface=document.createElement('canvas');surface.width=p.width;surface.height=p.height;
   surface.getContext('2d',{alpha:false}).putImageData(new ImageData(decodeRgbaBase64(p.rgbaBase64,p.width,p.height),p.width,p.height),0,0);
   liveView.setSingle(surface);liveSample=p.samples;liveNoise=Number.isFinite(p.noiseProxy)?p.noiseProxy:null;liveMean=Number.isFinite(p.meanSpp)?p.meanSpp:null;liveConverged=Number.isFinite(p.convergedFraction)?p.convergedFraction:null;
  }
  liveCancel.disabled=liveCancelPending||!liveJob||!['queued','rendering'].includes(r.phase);
  liveLabel.textContent=`${liveCancelPending?'CANCELLING':r.phase.toUpperCase()} · ${formatElapsed(r.elapsedMs)} · ${r.samples}/${r.targetSpp} PASSES${liveMean===null?'':` · AVG ${liveMean.toFixed(1)} SPP · ${((liveConverged||0)*100).toFixed(0)}% CONVERGED`}${liveNoise===null?'':` · NOISE PROXY ${(liveNoise*100).toFixed(1)}%`}`;
  footer.textContent=`${r.width} × ${r.height} · LIVE SDR PREVIEW · ${liveSample||'—'} PASS`;
  tell('FINAL · '+(r.phase==='denoising'?`OIDN HIGH · ${r.denoiseDevice??'CPU'} POSTPROCESS`:r.phase==='saving'?'SAVING EXR':r.previewError?String(r.previewError):liveSample?'LIVE · FENCED HDR PREVIEW':'WAITING FOR FIRST SAMPLE'),!!r.previewError);updateButtons();
 }catch(e){if(liveActive)tell('FINAL LIVE · '+String(e),true);}finally{livePolling=false;}
}
liveCancel.addEventListener('click',async()=>{if(!liveActive||!liveJob||liveCancelPending)return;liveCancelPending=true;liveCancel.disabled=true;const job=liveJob;
 try{await call('rw_render_viewer_final_cancel',{jobId:job});}catch(e){if(liveJob===job&&liveActive){liveCancelPending=false;tell('FINAL CANCEL · '+String(e),true);}}
});
menu.addEventListener('click',e=>{const action=e.target.closest('button[data-action]')?.dataset.action;
 if(!action||!menuId||busy)return;
 const id=menuId;
 if(action==='delete'){
  deleteConfirm.hidden=false;for(const el of menu.querySelectorAll('[data-action]'))el.hidden=true;return;
 }
 closeMenu();void withBusy(async()=>{
  if(action==='select')await selectFrame(id);
  if(action==='a')await setPair('a',id);
  if(action==='b')await setPair('b',id);
  if(action==='copy'){await copyPng(id);tell('COPY · PNG IN CLIPBOARD')}
  if(action==='save'){const path=await call(isHdr(frame(id))?'rw_render_viewer_export_hdr_full':'rw_render_viewer_export_png',{id});tell('SAVED · '+path)}
 });
});
$('rv-cancel-delete').addEventListener('click',closeMenu);
$('rv-confirm-delete').addEventListener('click',()=>{const id=menuId;closeMenu();if(!id)return;
 void withBusy(async()=>{
  await call(isHdr(frame(id))?'rw_render_viewer_delete_hdr_full':'rw_render_viewer_delete',{id});
  for(const key of [...imageCache.keys()])if(key===id||key.startsWith(id+':'))imageCache.delete(key);
  thumbnailCache.delete(id);
  if(hdrReceipt?.id===id)clearHdrPanel();
  if(pairA===id)pairA=null;if(pairB===id)pairB=null;persistPair();
  if(mode!=='single'&&!compareReady()){mode='single';view.setPair(null,null);view.setMode('single')}
  const next=selected?.id===id?null:selected?.id;
  if(!next)selected=null;
  await refreshHistory(next);tell('HISTORY · IMAGE DELETED');
 });
});
document.addEventListener('pointerdown',e=>{if(!menu.hidden&&!menu.contains(e.target))closeMenu()});
window.addEventListener('blur',closeMenu);strip.addEventListener('scroll',closeMenu);
inspectorToggle.addEventListener('click',()=>{inspectorOpen=!inspectorOpen;layout()});
historyToggle.addEventListener('click',()=>{historyOpen=!historyOpen;layout()});
window.addEventListener('keydown',event=>{
 if(liveActive)return;
 if(event.key==='Escape'){if(hdrArmed){hdrArmed=false;canvas.classList.remove('rv-hdr-pick');updateButtons();return;}if(!menu.hidden){closeMenu();return;}if(mode!=='single'){void setMode('single');return;}if(inspectorOpen){inspectorOpen=false;layout();return;}}
 if(event.target.closest('input,textarea'))return;
 if((event.key==='Delete'||event.key==='Backspace')&&selected&&!busy){openMenu(selected.id,window.innerWidth/2,window.innerHeight/2);menu.querySelector('[data-action="delete"]').click();event.preventDefault();return;}
 if(!frames.length)return;
 if(event.key==='ArrowRight'||event.key==='ArrowLeft'){
  const idx=frames.findIndex(f=>f.id===selected?.id);
  const next=frames[Math.min(frames.length-1,Math.max(0,idx+(event.key==='ArrowRight'?-1:1)))];
  if(next){void selectFrame(next.id);event.preventDefault()}
 }
});
layout();
function boundedComparisonCanvas(){
 const scale=Math.max(1,canvas.width/4096,canvas.height/4096,Math.sqrt(canvas.width*canvas.height/8400000));
 if(scale===1)return canvas;
 const out=document.createElement('canvas');out.width=Math.max(1,Math.floor(canvas.width/scale));
 out.height=Math.max(1,Math.floor(canvas.height/scale));
 const ctx=out.getContext('2d',{alpha:false});if(!ctx)throw Error('VIEW0C_COMPARE_EXPORT_CANVAS_FAILED');
 ctx.drawImage(canvas,0,0,out.width,out.height);return out;
}
async function storeCanvas(surface,source,{selectStored=true}={}){
 if(!surface.width||!surface.height||surface.width>4096||surface.height>4096||surface.width*surface.height>8400000)throw Error('VIEW0B_IMAGE_TOO_LARGE');
 const meta=checkSnapshotMeta(await call('rw_render_viewer_store_png',{
  pngBase64:imageToPngPayload(surface),width:surface.width,height:surface.height,source}));
 await refreshHistory(selectStored?meta.id:null);return meta;
}
async function storeCapturedRgba(result,expected){
 if(result.contract!==expected||!isSdrCapture(result))throw Error('VIEW0B_CAPTURE_CONTRACT_INVALID');
 const buffer=document.createElement('canvas');buffer.width=result.width;buffer.height=result.height;
 const ctx=buffer.getContext('2d',{alpha:false});if(!ctx)throw Error('VIEW0B_2D_CANVAS_FAILED');
 ctx.putImageData(new ImageData(decodeRgbaBase64(result.rgbaBase64,result.width,result.height),result.width,result.height),0,0);
 await storeCanvas(buffer,result.source);
}
capture.addEventListener('click',()=>{void withBusy(async()=>{
 tell('CAPTURE · GPU VIEWPORT SDR…');const result=await call('rw_render_viewer_capture_gpu_viewport');
 await storeCapturedRgba(result,'RW_VIEWER_GPU_SDR_0.1');tell('CAPTURE · STORED · GPU SDR');
})});
screen.addEventListener('click',()=>{void withBusy(async()=>{
 tell('CAPTURE · VISIBLE SCREEN SDR…');const result=await call('rw_render_viewer_capture_visible_viewport');
 await storeCapturedRgba(result,'RW_VIEWER_VISIBLE_SDR_0.1');tell('CAPTURE · STORED · SCREEN SDR');
})});
importButton.addEventListener('click',()=>importFile.click());
importFile.addEventListener('change',()=>{const file=importFile.files?.[0];importFile.value='';
 if(!file)return;void withBusy(async()=>{
  if(!['image/png','image/jpeg','image/webp'].includes(file.type)||file.size>12*1024*1024)throw Error('VIEW0B_IMPORT_TYPE_OR_SIZE');
  const bitmap=await createImageBitmap(file);
  try{if(bitmap.width>4096||bitmap.height>4096||bitmap.width*bitmap.height>8400000)throw Error('VIEW0B_IMPORT_IMAGE_TOO_LARGE');
   const surface=document.createElement('canvas');surface.width=bitmap.width;surface.height=bitmap.height;
   const ctx=surface.getContext('2d',{alpha:false});if(!ctx)throw Error('VIEW0B_IMPORT_CANVAS_FAILED');
   ctx.drawImage(bitmap,0,0);await storeCanvas(surface,'IMPORTED_SDR');tell('IMPORT · STORED');
  }finally{bitmap.close()}
 })
});
copy.addEventListener('click',()=>{void withBusy(async()=>{if(!selected)return;
 await copyPng(selected.id,true);tell(mode!=='single'&&compareReady()?'COPY · A/B SDR DISPLAY PREVIEW PNG':isHdr(selected)?'COPY · HDR DISPLAY PREVIEW PNG':'COPY · PNG IN CLIPBOARD');
})});
save.addEventListener('click',()=>{void withBusy(async()=>{if(!selected)return;
 // In comparison mode Save exports the visible, display-encoded A/B composition as PNG,
 // even when the selected image is HDR. Original FP32 EXR stays available in the context menu.
 if(mode!=='single'&&compareReady()){
  const surface=boundedComparisonCanvas();
  const meta=await storeCanvas(surface,'VIEWER_COMPARISON_SDR',{selectStored:false});
  const path=await call('rw_render_viewer_export_png',{id:meta.id});
  tell('SAVED · A/B SDR DISPLAY PREVIEW PNG · '+path);return;
 }
 const id=selected.id;
 if(isHdr(selected)){const path=await call('rw_render_viewer_export_hdr_full',{id});tell('SAVED · ORIGINAL FP32 EXR · '+path);return;}
 const path=await call('rw_render_viewer_export_png',{id});tell('SAVED · '+path);
})});
updateButtons();
if(typeof invoke==='function'){
 void (async()=>{try{await window.__TAURI__?.event?.listen('rw-final-render-complete',e=>{void receiveFinal(e.payload)});}catch(e){tell('FINAL NOTIFICATION · '+String(e),true);}
  await withBusy(()=>refreshHistory());})();
 setInterval(()=>{void pollFinalLive()},350);
 window.addEventListener('focus',()=>{void pollFinalLive();if(!busy&&!liveActive)void withBusy(()=>refreshHistory(undefined,true));});
 void pollFinalLive();
 call('rw_render_viewer_list_hdr_rois').then(roi=>{
  if(roi?.length&&!isHdr(selected))showHdr(roi[0]);
 }).catch(()=>{});
}
else tell('VIEWER · NATIVE HOST REQUIRED',true);
