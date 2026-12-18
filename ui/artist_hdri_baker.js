/** VS2-L2B2 — bounded, browser-independent Radiance RGBE -> native RWIB v1.
 * Pure CPU derived viewer asset; execute inside a Worker for responsive UI.
 * Built-in Studio source and RW_KERNEL authoring data never change.
 */
export const RWIB_BYTES=353656;
const SW=256,SH=128,DW=32,DH=16,LEVELS=9,PI=Math.PI,TAU=2*Math.PI;
const hdrError=code=>{throw Error('RW_HDRI_'+code)};
const read32=(b,i)=>(b[i]|b[i+1]<<8|b[i+2]<<16|b[i+3]<<24)>>>0;
export function validateRWIB(bytes){
 const b=bytes instanceof Uint8Array?bytes:new Uint8Array(bytes);
 if(b.length!==RWIB_BYTES||String.fromCharCode(...b.subarray(0,4))!=='RWIB'||
   read32(b,4)!==1||read32(b,8)!==SW||read32(b,12)!==SH||read32(b,16)!==LEVELS||
   read32(b,20)!==DW||read32(b,24)!==DH||read32(b,28)!==349528)
   hdrError('RWIB_INVALID');
 return b;
}
// Native renderer always consumes a fixed 256 x 128 RWIB. Source dimensions
// are an independent import concern: 16K equirectangular maps are accepted,
// but we NEVER allocate width * height * RGB floats.
export const HDRI_SOURCE_LIMITS=Object.freeze({
 maxWidth:16384,maxHeight:8192,maxPixels:16384*8192,
 intermediateWidth:1024,intermediateHeight:512,
 headerBytes:80*1024,readWindowBytes:1024*1024,
 // The upper bound follows the maximum supported RGBE pixels, not a 64 MiB
 // arbitrary file cap. Plain RGBE uses four bytes/pixel; 5 leaves room for
 // per-scanline RLE framing. The header and extensions have a separate budget.
 maxEncodedBytes:16384*8192*5+65536,
});
function checkSourceBytes(size){
 if(!Number.isSafeInteger(size)||size<32)hdrError('INPUT_SIZE_INVALID');
 if(size>HDRI_SOURCE_LIMITS.maxEncodedBytes)hdrError('SOURCE_BUDGET_EXCEEDED');
}
function parseHeader(b){
 let pos=0;
 function line(){
  const start=pos;
  while(pos<b.length&&b[pos]!==10&&pos-start<1024)pos++;
  if(pos>=b.length||pos-start>=1024)hdrError('HEADER_INVALID');
  let end=pos++;if(end>start&&b[end-1]===13)end--;
  return new TextDecoder('ascii',{fatal:true}).decode(b.subarray(start,end));
 }
 const signature=line();if(!['#?RADIANCE','#?RGBE'].includes(signature))hdrError('HEADER_UNSUPPORTED');
 let found=false,terminated=false;
 for(let i=0;i<64;i++){
  const s=line();if(!s){terminated=true;break;}
  if(s==='FORMAT=32-bit_rle_rgbe')found=true;
 }
 if(!terminated||!found)hdrError('FORMAT_UNSUPPORTED');
 const size=line().trim().match(/^([+-]Y)\s+(\d+)\s+([+-]X)\s+(\d+)$/);
 if(!size)hdrError('ORIENTATION_UNSUPPORTED');
 const h=Number(size[2]),w=Number(size[4]);
 if(!Number.isSafeInteger(w)||!Number.isSafeInteger(h)||w<8||h<1||
    w>HDRI_SOURCE_LIMITS.maxWidth||h>HDRI_SOURCE_LIMITS.maxHeight||
    w*h>HDRI_SOURCE_LIMITS.maxPixels)hdrError('DIMENSIONS_INVALID');
 return {width:w,height:h,flipY:size[1]==='+Y',flipX:size[3]==='-X',start:pos};
}
function checkSourceDensity(header,fileBytes){
 // The encoded input limit is derived from *actual* source dimensions.
 // This bounds pathological data or embedded junk while permitting 16K RGBE.
 if(fileBytes>header.width*header.height*5+65536)hdrError('SOURCE_BUDGET_EXCEEDED');
}
function decodeScanline(b,pos,w,scan){
 if(pos+4>b.length)hdrError('RLE_TRUNCATED');
 const rle=w>=8&&w<=32767&&b[pos]===2&&b[pos+1]===2&&b[pos+2]<128;
 if(rle){
  if((b[pos+2]<<8|b[pos+3])!==w)hdrError('RLE_WIDTH_MISMATCH');pos+=4;
  for(let c=0;c<4;c++){
   let x=0;
   while(x<w){
    if(pos>=b.length)hdrError('RLE_TRUNCATED');
    const count=b[pos++];if(!count)hdrError('RLE_INVALID');
    if(count>128){
     const len=count-128;
     if(pos>=b.length||x+len>w)hdrError('RLE_INVALID');
     const value=b[pos++];for(let k=0;k<len;k++)scan[(x+k)*4+c]=value;
     x+=len;
    }else{
     if(pos+count>b.length)hdrError('RLE_TRUNCATED');
     if(x+count>w)hdrError('RLE_INVALID');
     for(let k=0;k<count;k++)scan[(x+k)*4+c]=b[pos++];
     x+=count;
    }
   }
  }
 }else{
  if(b[pos]===1&&b[pos+1]===1&&b[pos+2]===1)hdrError('LEGACY_RUN_UNSUPPORTED');
  if(pos+w*4>b.length)hdrError('RGBE_TRUNCATED');
  scan.set(b.subarray(pos,pos+w*4));pos+=w*4;
 }
 return pos;
}
function createScaledSource(header){
 const {width:w,height:h,flipX,flipY}=header;
 const width=Math.min(w,HDRI_SOURCE_LIMITS.intermediateWidth);
 const height=Math.min(h,HDRI_SOURCE_LIMITS.intermediateHeight);
 const accum=new Float64Array(width*height*3);
 const counts=new Uint32Array(width*height);
 const xBins=new Uint16Array(w),yBins=new Uint16Array(h);
 for(let x=0;x<w;x++)xBins[x]=Math.floor((flipX?w-1-x:x)*width/w);
 for(let y=0;y<h;y++)yBins[y]=Math.floor((flipY?h-1-y:y)*height/h);
 return {
  putRow(row,scan){
   const base=yBins[row]*width;
   for(let x=0;x<w;x++){
    const si=x*4,idx=base+xBins[x],di=idx*3;
    const exponent=scan[si+3],scale=exponent?2**(exponent-136):0;
    accum[di]+=Math.min(65504,scan[si]*scale);
    accum[di+1]+=Math.min(65504,scan[si+1]*scale);
    accum[di+2]+=Math.min(65504,scan[si+2]*scale);
    counts[idx]++;
   }
  },
  finish(){
   const pixels=new Float32Array(width*height*3);
   for(let i=0;i<counts.length;i++){
    const count=counts[i];if(!count)hdrError('DOWNSAMPLE_INVALID');
    for(let c=0;c<3;c++)pixels[i*3+c]=accum[i*3+c]/count;
   }
   return {pixels,width,height};
  },
 };
}
function parseRGBE(input){
 const b=input instanceof Uint8Array?input:new Uint8Array(input);
 checkSourceBytes(b.byteLength);
 const head=parseHeader(b);checkSourceDensity(head,b.byteLength);
 const scaled=createScaledSource(head),scan=new Uint8Array(head.width*4);
 let pos=head.start;
 for(let row=0;row<head.height;row++){
  pos=decodeScanline(b,pos,head.width,scan);
  scaled.putRow(row,scan);
 }
 return scaled.finish();
}
// Only one scanline is decoded at a time. File.slice() is invoked INSIDE the
// Worker; the main/UI thread never materializes the whole 8K/16K file.
class FileScanlineWindow{
 constructor(file,start){this.file=file;this.position=start;
  this.start=0;this.bytes=new Uint8Array(0);}
 async decode(width,scan){
  // Worst-case legal channel-literal RLE framing is <= 8 bytes/pixel.
  // Refill only when we cannot safely decode an entire scanline. The decoder
  // remains synchronous within the bounded 1 MiB window.
  const required=width*8+4;
  const remaining=this.start+this.bytes.length-this.position;
  if(remaining<required){
   const end=Math.min(this.file.size,this.position+Math.max(HDRI_SOURCE_LIMITS.readWindowBytes,required));
   this.bytes=new Uint8Array(await this.file.slice(this.position,end).arrayBuffer());
   this.start=this.position;
  }
  const offset=this.position-this.start;
  this.position=this.start+decodeScanline(this.bytes,offset,width,scan);
 }
}
export async function decodeArtistHDRIFile(file){
 if(!file||typeof file.slice!=='function')hdrError('INPUT_INVALID');
 checkSourceBytes(file.size);
 const headerData=new Uint8Array(await file.slice(0,Math.min(file.size,HDRI_SOURCE_LIMITS.headerBytes)).arrayBuffer());
 const header=parseHeader(headerData);checkSourceDensity(header,file.size);
 const scaled=createScaledSource(header),scan=new Uint8Array(header.width*4);
 const reader=new FileScanlineWindow(file,header.start);
 for(let row=0;row<header.height;row++){
  await reader.decode(header.width,scan);
  scaled.putRow(row,scan);
 }
 return scaled.finish();
}
function sample(img,x,y,z,acc){
 const norm=Math.hypot(x,y,z)||1;x/=norm;y/=norm;z/=norm;
 const u=Math.atan2(y,x)/TAU+.5,v=Math.acos(Math.max(-1,Math.min(1,z)))/PI;
 const fx=u*img.width-.5,fy=v*img.height-.5;
 const x0=Math.floor(fx),y0=Math.floor(fy),tx=fx-x0,ty=fy-y0;
 const i0=((x0%img.width)+img.width)%img.width,i1=(i0+1)%img.width;
 const j0=Math.max(0,Math.min(img.height-1,y0)),j1=Math.max(0,Math.min(img.height-1,y0+1));
 const a=(j0*img.width+i0)*3,b=(j0*img.width+i1)*3,c=(j1*img.width+i0)*3,d=(j1*img.width+i1)*3;
 for(let q=0;q<3;q++)acc[q]=((img.pixels[a+q]*(1-tx)+img.pixels[b+q]*tx)*(1-ty)+
   (img.pixels[c+q]*(1-tx)+img.pixels[d+q]*tx)*ty);
}
function halfBits(value){
 const v=Math.max(0,Math.min(65504,value));
 if(v<2**-24)return 0;
 if(v<2**-14)return Math.min(1023,Math.round(v*2**24));
 let e=Math.floor(Math.log2(v)),frac=Math.round((v/2**e-1)*1024);
 if(frac===1024){frac=0;e++;}
 return ((e+15)<<10)|frac;
}
const normal=(w,h,x,y)=>{
 const az=((x+.5)/w-.5)*TAU,el=(.5-(y+.5)/h)*PI,co=Math.cos(el);
 return [co*Math.cos(az),co*Math.sin(az),Math.sin(el)];
};
function frame(n){const axis=Math.abs(n[2])<.999?[0,0,1]:[0,1,0];
 const tx=axis[1]*n[2]-axis[2]*n[1],ty=axis[2]*n[0]-axis[0]*n[2],tz=axis[0]*n[1]-axis[1]*n[0];
 const k=1/Math.hypot(tx,ty,tz),t=[tx*k,ty*k,tz*k];
 return [t,[n[1]*t[2]-n[2]*t[1],n[2]*t[0]-n[0]*t[2],n[0]*t[1]-n[1]*t[0]]];
}
function hammersley(i,count){let v=i,rev=0,unit=.5;while(v){if(v&1)rev+=unit;v>>=1;unit*=.5;}return [i/count,rev];}
function bakeFromImage(img,samples){
 const out=new Uint8Array(RWIB_BYTES),view=new DataView(out.buffer);
 for(const [off,n] of [[4,1],[8,SW],[12,SH],[16,LEVELS],[20,DW],[24,DH],[28,349528]])view.setUint32(off,n,true);
 out.set([82,87,73,66]);
 const acc=new Float64Array(3),sampleRGB=new Float64Array(3);
 const hseq=Array.from({length:Math.max(samples,128)},(_,i)=>hammersley(i,Math.max(samples,128)));
 let pos=32;
 for(let level=0;level<LEVELS+1;level++){
  const diff=level===LEVELS,w=diff?DW:Math.max(1,SW>>level),h=diff?DH:Math.max(1,SH>>level);
  const rough=diff?0:level/(LEVELS-1),a=Math.max(.001,rough*rough),a2=a*a,count=diff?128:rough===0?1:samples;
  for(let y=0;y<h;y++)for(let x=0;x<w;x++){
   const n=normal(w,h,x,y),[t,bt]=frame(n);acc.fill(0);let weight=0;
   for(let i=0;i<count;i++){
    let dx,dy,dz,nl=1;
    if(!diff&&rough===0){[dx,dy,dz]=n;}
    else{
     const [u,v]=diff?hseq[i]:hammersley(i,count),phi=TAU*u;
     const cos=diff?Math.sqrt(1-v):Math.sqrt((1-v)/(1+(a2-1)*v));
     const sin=Math.sqrt(Math.max(0,1-cos*cos));
     const hx=t[0]*Math.cos(phi)*sin+bt[0]*Math.sin(phi)*sin+n[0]*cos;
     const hy=t[1]*Math.cos(phi)*sin+bt[1]*Math.sin(phi)*sin+n[1]*cos;
     const hz=t[2]*Math.cos(phi)*sin+bt[2]*Math.sin(phi)*sin+n[2]*cos;
     if(diff){dx=hx;dy=hy;dz=hz;}
     else{const dot=n[0]*hx+n[1]*hy+n[2]*hz;
      dx=2*dot*hx-n[0];dy=2*dot*hy-n[1];dz=2*dot*hz-n[2];
      nl=Math.max(0,n[0]*dx+n[1]*dy+n[2]*dz);}
    }
    if(nl>0){sample(img,dx,dy,dz,sampleRGB);
     for(let c=0;c<3;c++)acc[c]+=sampleRGB[c]*nl;weight+=nl;}
   }
   for(let c=0;c<3;c++){view.setUint16(pos,halfBits(acc[c]/Math.max(weight,1e-6)),true);pos+=2;}
   view.setUint16(pos,0x3c00,true);pos+=2;
  }
 }
 if(pos!==RWIB_BYTES)hdrError('RWIB_LAYOUT_MISMATCH');
 return validateRWIB(out);
}

export function bakeArtistHDRI(input,{samples=48}={}){
 if(!Number.isInteger(samples)||samples<16||samples>128)hdrError('SAMPLES_INVALID');
 return bakeFromImage(parseRGBE(input),samples);
}
export async function bakeArtistHDRIFile(file,{samples=48}={}){
 if(!Number.isInteger(samples)||samples<16||samples>128)hdrError('SAMPLES_INVALID');
 return bakeFromImage(await decodeArtistHDRIFile(file),samples);
}
