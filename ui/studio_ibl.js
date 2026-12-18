/** RW_KERNEL_MAX 0.6 A1 — immutable, image-based Studio HDR environment.
 * The same offline-GGX-filtered linear RGBA16F radiance is consumed by WebGL2,
 * WebGPU, and Material Preview. No renderer owns authoring or material state.
 * An original procedural HDR *environment map*, not a photographic HDRI.
 */
import {STUDIO_ENVIRONMENT} from './studio_ibl_data.generated.js';
export const STUDIO_IBL_CONTRACT='RW_STUDIO_IBL_0.1';
const align=(n,size)=>Math.ceil(n/size)*size;
let cached=null;
function bytes(base64){
 const binary=atob(base64),out=new Uint8Array(binary.length);
 for(let i=0;i<binary.length;i++)out[i]=binary.charCodeAt(i);
 return out;
}
export function studioIBLLevels(){
 if(cached)return cached;
 const s=STUDIO_ENVIRONMENT,spec=bytes(s.spec),diff=bytes(s.diff);
 const levels=[],expected=s.specWidth*s.specHeight;
 let offset=0,w=s.specWidth,h=s.specHeight;
 for(let i=0;i<s.specLevels;i++){
  const n=w*h*8;levels.push({width:w,height:h,bytes:spec.subarray(offset,offset+n)});
  offset+=n;w=Math.max(1,w>>1);h=Math.max(1,h>>1);
 }
 if(offset!==spec.byteLength||diff.byteLength!==s.diffWidth*s.diffHeight*8||expected<1)
  throw Error('STUDIO_IBL_DATA_INVALID');
 cached=Object.freeze({specular:levels,diffuse:{width:s.diffWidth,height:s.diffHeight,bytes:diff},maxLod:levels.length-1});
 return cached;
}
/** Baked HDR data row 0 = north (+Z), and the canonical equirectangular
 * shader lookup is v=0 at north. The first TypedArray row uploaded via
 * WebGL2 texImage2D is sampled at v=0. Therefore BOTH WebGL2 and WebGPU
 * consume the canonical rows in the SAME order. Flipping the rows here (as
 * in dev.6) incorrectly maps overhead lighting to the southern hemisphere.
 * UNPACK_FLIP_Y_WEBGL is deliberately not used for TypedArray uploads.
 */
export function webGLStudioTextureRows(mip){
 const stride=mip.width*8;
 if(!Number.isInteger(mip.width)||!Number.isInteger(mip.height)||mip.width<1||mip.height<1||
    mip.bytes?.byteLength!==stride*mip.height)throw Error('STUDIO_IBL_ROW_SHAPE_INVALID');
 return mip.bytes;
}
export function createWebGLStudioIBL(gl){
 const data=studioIBLLevels(),textures=[];
 const make=(levels)=>{
  const texture=gl.createTexture();if(!texture)throw Error('STUDIO_IBL_WEBGL_TEXTURE_FAILED');
  textures.push(texture);gl.bindTexture(gl.TEXTURE_2D,texture);
  gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_WRAP_S,gl.REPEAT);
  gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_WRAP_T,gl.CLAMP_TO_EDGE);
  gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_MIN_FILTER,levels.length>1?gl.LINEAR_MIPMAP_LINEAR:gl.LINEAR);
  gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_MAG_FILTER,gl.LINEAR);
  const old=gl.getParameter(gl.UNPACK_ALIGNMENT);gl.pixelStorei(gl.UNPACK_ALIGNMENT,1);
  try{for(const [lod,mip] of levels.entries()){
   const upload=webGLStudioTextureRows(mip);
   const half=new Uint16Array(upload.buffer,upload.byteOffset,upload.byteLength/2);
   gl.texImage2D(gl.TEXTURE_2D,lod,gl.RGBA16F,mip.width,mip.height,0,gl.RGBA,gl.HALF_FLOAT,half);
   const error=gl.getError();if(error!==gl.NO_ERROR)throw Error('STUDIO_IBL_WEBGL_UPLOAD_FAILED: '+error);
  }}finally{gl.pixelStorei(gl.UNPACK_ALIGNMENT,old)}
  return texture;
 };
 try{
  const spec=make(data.specular),diff=make([data.diffuse]);
  return {available:true,maxLod:data.maxLod,bind(loc){
   gl.activeTexture(gl.TEXTURE0);gl.bindTexture(gl.TEXTURE_2D,spec);gl.uniform1i(loc.iblSpecular,0);
   gl.activeTexture(gl.TEXTURE1);gl.bindTexture(gl.TEXTURE_2D,diff);gl.uniform1i(loc.iblDiffuse,1);
   gl.uniform1i(loc.iblEnabled,1);gl.activeTexture(gl.TEXTURE0);
  },dispose(){for(const texture of textures)gl.deleteTexture(texture)}};
 }catch(err){for(const texture of textures)gl.deleteTexture(texture);throw err}
}
export function createWebGPUStudioIBL(device){
 const data=studioIBLLevels(),usage=globalThis.GPUTextureUsage;
 if(!usage)throw Error('STUDIO_IBL_WEBGPU_TEXTURE_USAGE_UNAVAILABLE');
 const textures=[];
 const make=(levels)=>{
  const first=levels[0];const texture=device.createTexture({label:'RW Studio HDR image-based lighting',
   size:[first.width,first.height,1],mipLevelCount:levels.length,format:'rgba16float',
   usage:usage.TEXTURE_BINDING|usage.COPY_DST});textures.push(texture);
  for(const [lod,mip] of levels.entries()){
   const stride=align(mip.width*8,256),bytes=new Uint8Array(stride*mip.height);
   for(let row=0;row<mip.height;row++)bytes.set(mip.bytes.subarray(row*mip.width*8,(row+1)*mip.width*8),row*stride);
   device.queue.writeTexture({texture,mipLevel:lod},bytes,{bytesPerRow:stride,rowsPerImage:mip.height},
    {width:mip.width,height:mip.height,depthOrArrayLayers:1});
  }
  return texture;
 };
 try{
  const spec=make(data.specular),diff=make([data.diffuse]);
  const sampler=device.createSampler({addressModeU:'repeat',addressModeV:'clamp-to-edge',
   magFilter:'linear',minFilter:'linear',mipmapFilter:'linear'});
  return {specularView:spec.createView(),diffuseView:diff.createView(),sampler,
   maxLod:data.maxLod,dispose(){for(const texture of textures)texture.destroy()}};
 }catch(err){for(const texture of textures)texture.destroy();throw err}
}
