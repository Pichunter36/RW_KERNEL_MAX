/** Pure, renderer-independent VIEW-0B1 image transport helpers. */
export function isSdrCapture(result){
 return ((result?.contract==='RW_VIEWER_VISIBLE_SDR_0.1'&&result?.source==='VISIBLE_VIEWPORT_SDR_NOT_GPU_HDR')||
  (result?.contract==='RW_VIEWER_GPU_SDR_0.1'&&result?.source==='GPU_VIEWPORT_SDR'))&&
  Number.isInteger(result.width)&&Number.isInteger(result.height)&&
  result.width>0&&result.height>0&&result.width<=4096&&result.height<=4096&&
  result.width*result.height<=8400000&&typeof result.rgbaBase64==='string';
}
export function decodeRgbaBase64(text,width,height,decode=atob){
 const raw=decode(text);
 if(raw.length!==width*height*4)throw Error('VIEW0B_RGBA_BYTE_COUNT');
 const result=new Uint8ClampedArray(raw.length);
 for(let i=0;i<raw.length;i++)result[i]=raw.charCodeAt(i);
 return result;
}
export function imageToPngPayload(canvas){
 const data=canvas.toDataURL('image/png');
 if(!data.startsWith('data:image/png;base64,'))throw Error('VIEW0B_PNG_ENCODING_FAILED');
 return data.slice('data:image/png;base64,'.length);
}
export function checkSnapshotMeta(meta){
 if(!meta||!/^rv-[0-9-]{5,32}$/.test(meta.id)||
  !Number.isInteger(meta.width)||!Number.isInteger(meta.height)||meta.width<1||meta.height<1||
  meta.width>4096||meta.height>4096||!Number.isSafeInteger(meta.createdMs)||
  typeof meta.source!=='string')throw Error('VIEW0B_SNAPSHOT_META_INVALID');
 return meta;
}

export function isFinalHdrReceipt(r){return r?.scope==='FULL_DXR_FINAL_RAW_HDR'||r?.scope==='FULL_DXR_FINAL_DENOISED_HDR';}
/** S20F87: only genuine persisted FP32 RAW/BEAUTY receipts may enter HDR history. */
export function isValidHdrFullReceipt(r){
 return r?.contract==='RW_VIEWER_HDR_FULL_0.1'&&
  (r.scope==='FULL_INTERNAL_DXR_PROGRESSIVE_PHYSICAL_HDR'||r.scope==='FULL_INTERNAL_DXR_PROGRESSIVE_BEAUTY_HDR'||(isFinalHdrReceipt(r)&&Number.isSafeInteger(r.finalJobId)&&r.finalJobId>0&&Number.isSafeInteger(r.finalFence)&&r.finalFence>0&&Number.isInteger(r.finalDepth)&&r.finalDepth>=1&&r.finalDepth<=12))&&
  /^rvf-[0-9-]{5,32}$/.test(r.id)&&Number.isSafeInteger(r.width)&&Number.isSafeInteger(r.height)&&
  r.width>=1&&r.height>=1&&r.width<=4096&&r.height<=4096&&r.width*r.height<=8400000&&
  Number.isSafeInteger(r.createdMs)&&r.createdMs>=0&&Array.isArray(r.histogram)&&r.histogram.length===64&&
  r.colorSpace==='scene-linear-FP32'&&
  (r.scope!=='FULL_DXR_FINAL_DENOISED_HDR'||(['CPU','CUDA'].includes(r.finalDenoise?.device)&&(r.finalTiming?.denoiseDevice??'CPU')===r.finalDenoise.device&&typeof r.finalDenoise.backend==='string'&&(r.finalDenoise.rawId===undefined||(typeof r.finalDenoise.rawId==='string'&&r.finalDenoise.rawId!==r.id&&/^rvf-[0-9-]{5,32}$/.test(r.finalDenoise.rawId)))&&Number.isSafeInteger(r.finalDenoise.elapsedMs)&&r.finalDenoise.elapsedMs>=0));
}
