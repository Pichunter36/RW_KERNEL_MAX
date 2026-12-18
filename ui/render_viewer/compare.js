/** VIEW-0C: Render Viewer-owned, SDR canvas comparison. No scene/GPU dependency. */
export const MODES=Object.freeze(['single','wipe','split','blink','overlay','difference']);
export const clamp=(v,min,max)=>Math.max(min,Math.min(max,v));
export function zoomForWheel(scale,delta){return clamp(scale*Math.exp(-delta*0.0014),0.025,32);}
export function validExtent(v){return !!v&&Number.isSafeInteger(v.width)&&Number.isSafeInteger(v.height)&&v.width>0&&v.height>0;}
export function matchingResolution(a,b){return validExtent(a)&&validExtent(b)&&a.width===b.width&&a.height===b.height;}

export class RenderCompareCanvas {
 constructor(canvas){
  this.canvas=canvas;this.ctx=canvas.getContext('2d',{alpha:false});
  if(!this.ctx)throw Error('VIEW0C_CANVAS_CONTEXT_FAILED');
  this.single=null;this.a=null;this.b=null;this.pairExtent=null;this.mode='single';
  this.scale=null;this.panX=0;this.panY=0;this.wipe=0.5;this.blinkB=false;this.drag=null;
  this.blinkTimer=null;
  this.resizeObserver=typeof ResizeObserver!=='undefined'?new ResizeObserver(()=>this.draw()):null;
  this.resizeObserver?.observe(canvas);
  canvas.addEventListener('contextmenu',e=>{if(e.target===canvas)e.preventDefault()});
  canvas.addEventListener('auxclick',e=>{if(e.button===1)e.preventDefault()});
  canvas.addEventListener('wheel',e=>{
   if(!this.active())return;
   e.preventDefault();const rect=canvas.getBoundingClientRect();const x=e.clientX-rect.left,y=e.clientY-rect.top;
   const before=this.currentScale(),after=zoomForWheel(before,e.deltaY);
   const mid=this.midpoint(x);this.panX=(x-mid.x)-(x-mid.x-this.panX)*(after/before);
   this.panY=(y-mid.y)-(y-mid.y-this.panY)*(after/before);
   this.scale=after;this.draw();
  },{passive:false});
  canvas.addEventListener('pointerdown',e=>{
   if(e.button===1&&this.active()){
    e.preventDefault();this.drag={type:'pan',x:e.clientX,y:e.clientY};canvas.setPointerCapture(e.pointerId);
   }else if(e.button===0&&this.mode==='wipe'&&this.a&&this.b){
    const rect=canvas.getBoundingClientRect();const pointerX=e.clientX-rect.left;
    if(Math.abs(pointerX-this.wipe*rect.width)<=20){this.drag={type:'wipe'};canvas.setPointerCapture(e.pointerId);e.preventDefault();}
   }
  });
  canvas.addEventListener('pointermove',e=>{
   if(!this.drag)return;
   if(this.drag.type==='pan'){
    this.panX+=e.clientX-this.drag.x;this.panY+=e.clientY-this.drag.y;
    this.drag.x=e.clientX;this.drag.y=e.clientY;
   }else{
    const rect=canvas.getBoundingClientRect();this.wipe=clamp((e.clientX-rect.left)/rect.width,0,1);
   }
   this.draw();
  });
  const end=()=>{this.drag=null};
  canvas.addEventListener('pointerup',end);canvas.addEventListener('pointercancel',end);canvas.addEventListener('lostpointercapture',end);
  document.addEventListener('visibilitychange',()=>this.updateBlink());
 }
 pairReady(){return !!this.a&&!!this.b&&(this.pairExtent?validExtent(this.pairExtent):matchingResolution(this.a,this.b));}
 active(){return this.mode==='single'?this.single:this.pairReady()?this.a:null}
 activeExtent(){return this.mode==='single'?this.single:(this.pairReady()?this.pairExtent||this.a:null)}
 midpoint(x){const w=this.canvas.clientWidth,h=this.canvas.clientHeight;
  if(this.mode==='split')return {x:x<w/2?w/4:3*w/4,y:h/2};
  return {x:w/2,y:h/2};
 }
 fitScale(){const img=this.activeExtent();if(!img)return 1;
  const w=this.canvas.clientWidth/(this.mode==='split'?2:1),h=this.canvas.clientHeight;
  return Math.max(0.001,Math.min(Math.max(1,w-20)/img.width,Math.max(1,h-20)/img.height));
 }
 currentScale(){return this.scale??this.fitScale()}
 setSingle(img){this.single=img;this.draw()}
 setPair(a,b,nativeExtent=null){
  if(nativeExtent!==null&&!validExtent(nativeExtent))throw Error('VIEW0C_COMPARE_EXTENT_INVALID');
  this.a=a;this.b=b;this.pairExtent=nativeExtent;
  if(this.mode!=='single'&&!this.pairReady())this.mode='single';
  this.updateBlink();this.draw();
 }
 setMode(mode){if(!MODES.includes(mode))throw Error('VIEW0C_COMPARE_MODE_INVALID');
  if(mode!=='single'&&!this.pairReady())return false;
  if(this.mode!==mode){this.mode=mode;this.scale=null;this.panX=0;this.panY=0;this.updateBlink();}
  this.draw();return true;
 }
 fit(){this.scale=null;this.panX=this.panY=0;this.draw()}
 one(){this.scale=1;this.panX=this.panY=0;this.draw()}
 updateBlink(){if(this.blinkTimer!==null){clearInterval(this.blinkTimer);this.blinkTimer=null;}
  this.blinkB=false;
  if(this.mode==='blink'&&!document.hidden&&this.pairReady()){
   this.blinkTimer=setInterval(()=>{this.blinkB=!this.blinkB;this.draw()},800);
  }
 }
 draw(){const rect=this.canvas.getBoundingClientRect(),w=Math.round(rect.width),h=Math.round(rect.height);
  if(w<1||h<1)return;
  const dpr=Math.min(window.devicePixelRatio||1,2),pxW=Math.round(w*dpr),pxH=Math.round(h*dpr);
  if(this.canvas.width!==pxW||this.canvas.height!==pxH){this.canvas.width=pxW;this.canvas.height=pxH;}
  const c=this.ctx;c.setTransform(dpr,0,0,dpr,0,0);c.globalAlpha=1;c.globalCompositeOperation='source-over';
  c.fillStyle='#141516';c.fillRect(0,0,w,h);
  const img=this.active();if(!img)return;
  const scale=this.currentScale();
  const drawImage=(source,paneX=0,paneW=w)=>{
   if(!source)return;
   // Preserve EXR image-space alignment even when native HDR previews are downsampled.
   const extent=this.mode==='single'?source:this.pairExtent||source;
   const cx=paneX+paneW/2+this.panX,cy=h/2+this.panY;
   c.drawImage(source,cx-extent.width*scale/2,cy-extent.height*scale/2,extent.width*scale,extent.height*scale);
  };
  if(this.mode==='single'){drawImage(this.single);return;}
  if(this.mode==='blink'){drawImage(this.blinkB?this.b:this.a);return;}
  if(this.mode==='split'){
   c.save();c.beginPath();c.rect(0,0,w/2,h);c.clip();drawImage(this.a,0,w/2);c.restore();
   c.save();c.beginPath();c.rect(w/2,0,w/2,h);c.clip();drawImage(this.b,w/2,w/2);c.restore();
   c.fillStyle='#a64e3d';c.fillRect(Math.round(w/2),0,1,h);return;
  }
  if(this.mode==='difference'){
   drawImage(this.a);c.save();c.globalCompositeOperation='difference';drawImage(this.b);c.restore();return;
  }
  drawImage(this.a);
  if(this.mode==='overlay'){
   c.save();c.globalAlpha=0.5;drawImage(this.b);c.restore();return;
  }
  c.save();c.beginPath();c.rect(this.wipe*w,0,w*(1-this.wipe),h);c.clip();drawImage(this.b);c.restore();
  c.fillStyle='#c4b5a4';c.fillRect(Math.round(this.wipe*w)-1,0,2,h);
  c.fillStyle='#a64e3d';c.fillRect(Math.round(this.wipe*w)-4,Math.round(h/2)-18,8,36);
 }
 dispose(){if(this.blinkTimer!==null)clearInterval(this.blinkTimer);this.resizeObserver?.disconnect();}
}
