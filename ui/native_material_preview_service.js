import {materialBaseColorLinear} from "./material_definition.js";
/** VS2-MP: bounded material preview over native RW_KERNEL_GPU, never WebGL.
 * RGBA readback is intentionally restricted to <=256px material swatches.
 * It is not the primary native viewport presentation path.
 */
import {hexToLinear} from './preview_materials.js';
import {nativeTextureTransport} from './renderer/native_base_color_input.js';
import {validWorkspaceReference} from './material_editor/workspace_textures.js';
export const PREVIEW_DEFERRED='RW08_MP_SCHEDULER_DEFERRED';
export const isPreviewDeferred=error=>error===PREVIEW_DEFERRED||error?.message===PREVIEW_DEFERRED;
const between=(v,a,b)=>typeof v==='number'&&Number.isFinite(v)&&v>=a&&v<=b;
export function nativePreviewRequest({material,lighting,shape='sphere',width=128,height=128,angle=.42,pitch=.28,zoom=1,textures=null,requestClass="interactive",previewMapping=null,sampleSizeMm=null}={}){
 if(material?.opticalProfile&&!textures?.compositionPreview&&(shape!=="sphere"||lighting?.mode!=="HDRI"||width>256||height>256||previewMapping!==null||sampleSizeMm!==null))throw Error("RW_PBR_OPTICAL_PREVIEW_REQUIRES_SPHERE_HDRI_UNIFORM");
 if(!['interactive','thumbnail'].includes(requestClass)||
    !['sphere','box','cylinder','plane','slab','relay'].includes(shape)||
    (previewMapping!==null&&!['single','repeat'].includes(previewMapping))||
    (sampleSizeMm!==null&&!between(sampleSizeMm,1,10000))||
    !Number.isInteger(width)||!Number.isInteger(height)||width<32||height<32||width>768||height>768||
    width*height>768*768||
    !between(angle,-1000,1000)||!between(pitch,-1.41,1.41)||!between(zoom,.35,2.8)||
    !material||!/^#[0-9a-f]{6}$/i.test(material.color)||
    !between(material.metallic,0,1)||!between(material.roughness,.04,1)||!between(material.clearcoat,0,1)||
    !between(material.emissionStrength??0,0,16)||(material.emissionColor!=null&&!/^#[0-9a-f]{6}$/i.test(material.emissionColor))||
    !lighting||!['STUDIO','STUDIO_HDRI','HDRI','LIGHTS'].includes(lighting.mode)||
    !between(lighting.exposure,.25,4)||!between(lighting.ambient,0,2)||
    !between(lighting.environment,0,3)||
    !between(lighting.environmentRotationDeg??0,0,360)||
    !/^(?:rwib_[a-f0-9]{16})?$/.test(lighting.environmentAssetId??'')||
    !['key','fill','rim'].every(k=>between(lighting[k],0,8)))
   throw Error('RW08_MP_INPUT_INVALID');
 if(material.opticalProfile&&(textures?.bindings?.length||textures?.generatorSources))throw Error("RW_PBR_OPTICAL_PREVIEW_REQUIRES_UNIFORM");
 const textureTransport=nativeTextureTransport(textures);
 return {width,height,shape,angle,pitch,zoom,requestClass,baseColorLinear:materialBaseColorLinear(material),
   metallic:material.metallic,roughness:material.roughness,clearcoat:material.clearcoat,
   ...(material.emissionStrength?{emissionStrength:material.emissionStrength}:{}),
   ...(material.emissionColor?{emissionColorLinear:hexToLinear(material.emissionColor)}:{}),
   ...(material.opticalProfile?{opticalProfile:structuredClone(material.opticalProfile)}:{}),
   ...textureTransport,
   ...(previewMapping!==null?{previewMapping}:{}),
   ...(sampleSizeMm!==null?{sampleSizeMm}:{}),
   lighting:{mode:lighting.mode,exposure:lighting.exposure,ambient:lighting.ambient,
     environment:lighting.environment,environmentRotationDeg:lighting.environmentRotationDeg??0,
     environmentAssetId:lighting.environmentAssetId??'',
     key:lighting.key,fill:lighting.fill,rim:lighting.rim}};
}
export function assertNativePreviewFrame(frame,expected){
 if(!frame||frame.contract!=='rw.material-preview/0.1'||
    (expected.opticalProfile&&!expected.compositionPreview&&frame.sourceRepresentation!=="RAW107_OPTICAL")||
    frame.width!==expected.width||frame.height!==expected.height||
    typeof frame.rgbaBase64!=='string'||
    frame.rgbaBase64.length>(4*Math.ceil(768*768*4/3))||
    !/^[A-Za-z0-9+/]*={0,2}$/.test(frame.rgbaBase64))
   throw Error('RW08_MP_RESPONSE_INVALID');
 return frame;
}
export function decodeNativePreviewFrame(frame,expected){
 assertNativePreviewFrame(frame,expected);
 if(typeof atob!=='function')throw Error('RW08_MP_BASE64_UNAVAILABLE');
 const decoded=atob(frame.rgbaBase64),bytes=expected.width*expected.height*4;
 if(decoded.length!==bytes)throw Error('RW08_MP_RESPONSE_SIZE_MISMATCH');
 const rgba=new Uint8ClampedArray(bytes);
 for(let i=0;i<bytes;i++)rgba[i]=decoded.charCodeAt(i);
 return rgba;
}
export function assertPublishedPreviewReceipt(frame,profile){
 const r=frame?.compiledTexture;
 if(!r||(profile==='RUNTIME'?!['HIGH','BALANCED'].includes(r.profile):r.profile!==profile)||!['HIT','PUBLISHED','REUSED'].includes(r.cacheStatus)||!/^([a-f0-9]{64})$/.test(r.compileKey)||!/^([a-f0-9]{64})$/.test(r.payloadSha256)||!Number.isSafeInteger(r.payloadBytes)||r.payloadBytes<1||r.payloadBytes>96*1024*1024||!Number.isInteger(r.mipCount)||r.mipCount<1||r.mipCount>13||!Number.isFinite(r.elapsedMs)||r.elapsedMs<0)throw Error('RW_TX_PUBLISHED_PREVIEW_RECEIPT_INVALID');
 return frame;
}
export function createNativeMaterialPreviewService(invoke){
 if(typeof invoke!=='function')throw Error('RW08_MP_NATIVE_INVOKE_REQUIRED');
 return Object.freeze({
  async renderRaw(input){const validated=nativePreviewRequest(input);
   if(input.publishedBaseColor){if(validated.opticalProfile)throw Error("RW_PBR_OPTICAL_PREVIEW_REQUIRES_UNIFORM");const {reference,profile}=input.publishedBaseColor;
    if(validated.generatorSources||validated.workspaceTextures||validated.requestClass!=='interactive'||!validWorkspaceReference(reference)||profile!=='RUNTIME')throw Error('PT_WORKSPACE_PREVIEW_SCOPE');
    const frame=assertNativePreviewFrame(await invoke('rw08_material_preview_workspace_frame',{input:validated,reference}),validated);return assertPublishedPreviewReceipt(frame,profile);
   }
   return assertNativePreviewFrame(await invoke('rw08_material_preview_frame',{input:validated}),validated);
  },
  async render(input){if(input.publishedBaseColor)throw Error('RW_TX_PUBLISHED_PREVIEW_SCOPE');const validated=nativePreviewRequest(input);
   const response=await invoke('rw08_material_preview_frame',{input:validated});
   return {width:validated.width,height:validated.height,
    rgba:decodeNativePreviewFrame(response,validated)};
  },
  close(){return invoke('rw08_material_preview_close');},
 });
}
