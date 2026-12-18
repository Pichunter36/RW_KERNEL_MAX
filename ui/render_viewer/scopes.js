/** VIEW-0D1: local SDR sampling and bounded ROI statistics. Never claim SDR == linear HDR. */
export function imagePoint(view,x,y){
 const img=view.active();if(!img)return null;
 const w=view.canvas.clientWidth,h=view.canvas.clientHeight;
 const paneX=view.mode==='split'&&x>=w/2?w/2:0;
 const paneW=view.mode==='split'?w/2:w;
 const cx=paneX+paneW/2+view.panX,cy=h/2+view.panY;
 const scale=view.currentScale();
 const ix=(x-cx)/scale+img.width/2,iy=(y-cy)/scale+img.height/2;
 if(!Number.isFinite(ix)||!Number.isFinite(iy)||ix<0||iy<0||ix>=img.width||iy>=img.height)return null;
 return {x:Math.floor(ix),y:Math.floor(iy),u:(Math.floor(ix)+0.5)/img.width,v:(Math.floor(iy)+0.5)/img.height};
}
export function sdrStats(data,width,height,cx,cy,size){
 if(!Number.isSafeInteger(width)||!Number.isSafeInteger(height)||width<=0||height<=0||
  !Number.isSafeInteger(cx)||!Number.isSafeInteger(cy)||!Number.isSafeInteger(size)||
  size<1||size>256||cx<0||cy<0||cx>=width||cy>=height||data.length!==width*height*4)
  throw Error('VIEW0D_SDR_ROI_INVALID');
 const x0=Math.max(0,Math.min(width-size,Math.floor(cx-size/2)));
 const y0=Math.max(0,Math.min(height-size,Math.floor(cy-size/2)));
 const x1=Math.min(width,x0+size),y1=Math.min(height,y0+size);
 const bins=new Array(64).fill(0),values=[];
 const pixel=(x,y)=>[...data.slice((y*width+x)*4,(y*width+x)*4+4)];
 for(let y=y0;y<y1;y++)for(let x=x0;x<x1;x++){
  const i=(y*width+x)*4;
  const l=Math.max(0,Math.min(255,Math.round(0.2126*data[i]+0.7152*data[i+1]+0.0722*data[i+2])));
  bins[Math.min(63,Math.floor(l/4))]++;values.push(l);
 }
 values.sort((a,b)=>a-b);const n=values.length,mean=values.reduce((a,b)=>a+b,0)/n;
 return {kind:'SDR_RGBA8',center:pixel(cx,cy),x:x0,y:y0,width:x1-x0,height:y1-y0,count:n,
  bins,mean,p95:values[Math.round((n-1)*0.95)],minimum:values[0],maximum:values[n-1],
  clipped:values.filter(v=>v>=254).length};
}
export function drawHistogram(canvas,bins,domain='sdr'){
 if(!canvas)return;const w=canvas.width,h=canvas.height,ctx=canvas.getContext('2d');if(!ctx)return;
 ctx.clearRect(0,0,w,h);ctx.fillStyle='#141516';ctx.fillRect(0,0,w,h);
 const m=Math.max(1,...bins);
 ctx.strokeStyle='#34363a';ctx.beginPath();ctx.moveTo(0,h-1);ctx.lineTo(w,h-1);ctx.stroke();
 for(let i=0;i<bins.length;i++){
  const left=Math.floor(i*w/bins.length),right=Math.ceil((i+1)*w/bins.length);
  const fraction=Math.log1p(bins[i])/Math.log1p(m);
  const bar=Math.max(0,Math.floor((h-5)*fraction));
  ctx.fillStyle=domain==='hdr'?'#ae7969':'#85888d';ctx.fillRect(left,h-2-bar,Math.max(1,right-left-1),bar);
 }
}
export class SdrImageScope{
 constructor(){this.image=null;this.ctx=null;this.width=0;this.height=0;}
 setImage(image){
  if(!image){this.image=null;this.ctx=null;this.width=this.height=0;return;}
  if(this.image===image)return;
  const c=document.createElement('canvas');c.width=image.naturalWidth||image.width;c.height=image.naturalHeight||image.height;
  const ctx=c.getContext('2d',{willReadFrequently:true});if(!ctx)throw Error('VIEW0D_PIXEL_CONTEXT_UNAVAILABLE');
  ctx.drawImage(image,0,0);this.image=image;this.ctx=ctx;this.width=c.width;this.height=c.height;
 }
 inspect(x,y,size){
  if(!this.ctx||x<0||y<0||x>=this.width||y>=this.height)return null;
  // Crop before extracting; never allocate the entire full-screen ImageData for one pixel/ROI.
  const sx=Math.max(0,Math.min(this.width-size,Math.floor(x-size/2)));
  const sy=Math.max(0,Math.min(this.height-size,Math.floor(y-size/2)));
  const w=Math.min(size,this.width),h=Math.min(size,this.height);
  const roi=this.ctx.getImageData(sx,sy,w,h);
  return sdrStats(roi.data,w,h,x-sx,y-sy,size);
 }
}
