/** RW_KERNEL_GPU binary presentation protocol 0.1, transport-neutral decoder.
 * Accepts only ArrayBuffer from native Tauri ipc::Response. No scene/mesh data
 * or GPU handles pass through this protocol; pixels are a zero-copy JS view.
 */
export const GPU_BINARY_FRAME_CONTRACT='rw.kernel.gpu.frame-binary/1';
export const GPU_BINARY_FRAME_MAGIC='RWGPFRM1';
export const GPU_BINARY_META_MAX=16384;
export const GPU_BINARY_PIXELS_MAX=8294400;
const decoder=new TextDecoder('utf-8',{fatal:true});
const isUInt=(n,min=0)=>Number.isSafeInteger(n)&&n>=min;

export function decodeNativeGpuBinaryFrame(packet){
 if(!(packet instanceof ArrayBuffer))throw Error('RW_GPU_BINARY_FRAME_ARRAYBUFFER_REQUIRED');
 if(packet.byteLength<16)throw Error('RW_GPU_BINARY_FRAME_HEADER_INVALID');
 const header=new DataView(packet);
 for(let i=0;i<8;i++)if(header.getUint8(i)!==GPU_BINARY_FRAME_MAGIC.charCodeAt(i))
  throw Error('RW_GPU_BINARY_FRAME_MAGIC_INVALID');
 const metadataLength=header.getUint32(8,true),pixelLength=header.getUint32(12,true);
 if(metadataLength<1||metadataLength>GPU_BINARY_META_MAX||pixelLength<4||
    pixelLength>GPU_BINARY_PIXELS_MAX||16+metadataLength+pixelLength!==packet.byteLength)
  throw Error('RW_GPU_BINARY_FRAME_LENGTH_INVALID');
 let meta;
 try{meta=JSON.parse(decoder.decode(new Uint8Array(packet,16,metadataLength)));}
 catch{throw Error('RW_GPU_BINARY_FRAME_METADATA_DECODE');}
 if(meta?.contract!==GPU_BINARY_FRAME_CONTRACT||meta.frameContract!=='rw.kernel.gpu.session-frame/1'||
    typeof meta.backendId!=='string'||!/^[a-z0-9-]{1,64}$/.test(meta.backendId)||
    !isUInt(meta.generation,1)||!isUInt(meta.documentRevision)||
    !isUInt(meta.width,1)||!isUInt(meta.height,1)||
    meta.width>2048||meta.height>2048||meta.width*meta.height>2073600||
    meta.width*meta.height*4!==pixelLength||
    !isUInt(meta.samples,1)||!isUInt(meta.targetSamples,1)||
    meta.samples>meta.targetSamples||meta.targetSamples>32||typeof meta.completed!=='boolean'||
    !isUInt(meta.fenceCompletedValue,1)||!isUInt(meta.sceneBuilds,1)||
    !isUInt(meta.blasBuilt,1)||!isUInt(meta.tlasBuilds,1)||
    !['debug','pbr-studio-hdr','pbr-lights'].includes(meta.shadingMode)||
    typeof meta.diagnostic!=='string'||meta.diagnostic.length>8192||
    !meta.trace||typeof meta.trace!=='object')
  throw Error('RW_GPU_BINARY_FRAME_METADATA_INVALID');
 // Typed-array view, no Array.from or JS pixel-array serialization.
 return {...meta,contract:meta.frameContract,binaryContract:GPU_BINARY_FRAME_CONTRACT,
  rgba8:new Uint8ClampedArray(packet,16+metadataLength,pixelLength),binaryFrameBytes:packet.byteLength};
}
