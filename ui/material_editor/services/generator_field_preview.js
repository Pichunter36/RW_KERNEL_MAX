/** Read-only projection of an exact native instance interface to existing map preview IPC.
 * No PCS evaluation, source substitution, texture asset or graph mutation. */
import {generatorInterface} from './material_graph_view.js';
import {generatorPreviewInvocation} from '../../texture_graph/revisions.js';
import {previewDimensions,validatePreviewPng} from './preview_contract.js';
import {physicalPreviewRange,validatePhysicalPreview,validatePhysicalComparison} from './physical_field_preview.js';
const formats=Object.freeze({'srgb8.rgb':[8,2],'srgb8.rgba':[8,6],'data8.r':[8,0],'data16.r':[16,0],'data8.rgb':[8,2],'normal8.rgb':[8,2]});
export function generatorFieldPreviewRequest(instance,receipt,outputId,jobId,maxExtent=512){
 const outputs=generatorInterface(receipt,instance),output=outputs.find(o=>o.id===outputId);
 if(!output||!Object.hasOwn(formats,output.encoding))throw Error('PT_OUTPUT_MISSING');
 const effective=receipt.effectiveOverrides;
 if(!effective||typeof effective!=='object'||Array.isArray(effective))throw Error('USS_EFFECTIVE_OVERRIDES_MISSING');
 const def=instance.definition;
 if(!/^[a-f0-9]{64}$/.test(def.revision)||!['system','project'].includes(def.kind))throw Error('USS_DEFINITION_INVALID');
 const recipeId=def.kind==='project'?'custom_'+def.revision:def.id,[width,height]=previewDimensions(instance.tileSizeMm,maxExtent);
 const requestJson=JSON.stringify({recipeId,overrides:effective,seed:instance.seed,tileSizeMm:instance.tileSizeMm,width,height,output:output.id});
 return {invocation:generatorPreviewInvocation({id:recipeId},jobId,requestJson,false),output,width,height};
}
export function validateGeneratorFieldPreview(raw,request){
 const bytes=validatePreviewPng(raw,request.width,request.height),format=formats[request.output.encoding];
 if(!format||bytes[24]!==format[0]||bytes[25]!==format[1])throw Error('PT_PREVIEW_INVALID_FORMAT');
 return bytes;
}
// Shared lease ordering for selected-output Inspector instances. A previous
// Inspector may be disposed while its native cancellation is still unwinding.
let mapTail=Promise.resolve();
function enqueueMap(work){const run=mapTail.then(work);mapTail=run.catch(()=>{});return run;}
/** Only one running request per Inspector; drop stale results before decoding. */
export function createGeneratorFieldPreviewLoader({invoke,isCurrent=()=>true,onLoading=()=>{},onFrame=()=>{},onError=()=>{},newJob=()=> 'mg-field-'+Array.from(crypto.getRandomValues(new Uint8Array(16)),b=>b.toString(16).padStart(2,'0')).join('')}){
 let disposed=false,epoch=0,job=null;
 const cancel=()=>{epoch++;if(job){const id=job;job=null;void Promise.resolve().then(()=>invoke('rw_pt_cancel',{jobId:id})).catch(()=>{});}};
 async function load(instance,project,outputId){
  cancel();if(disposed||!isCurrent())return;const token=epoch,alive=()=>!disposed&&epoch===token&&isCurrent();onLoading();
  try{
   const receipt=await invoke('rw_uss_instance_interface',{instance,...(project?{project}:{})});if(!alive())return;
   await enqueueMap(async()=>{
    if(!alive())return;const id=newJob(),request=generatorFieldPreviewRequest(instance,receipt,outputId,id);job=id;
    let raw;try{raw=await invoke(...request.invocation);}finally{if(job===id)job=null;}
    if(!alive())return;onFrame(validateGeneratorFieldPreview(raw,request),request);
   });
  }catch(e){if(alive())onError(e);}
 }
 return {load,cancel,dispose(){disposed=true;cancel();}};
}

// Same foreground scheduling and stale fence for Material metric-plane images.
export function materialFieldPreviewRequest(projection,extent,mm,jobId,physical=null){
 const project=projection?.drafts?.compositionProject,kind=projection?.kind;
 if(!['V.scalar','V.mask','V.color3','V.normalTS'].includes(kind)||projection.material?.id!=='user:mg-value-preview'||!project?.userMaterials?.some(m=>m.id===projection.material.id)||!Array.isArray(project.assignments)||project.assignments.length||![64,128,256,512].includes(extent)||!Number.isFinite(mm)||mm<1||mm>10000)throw Error('MAT_FIELD_PREVIEW_ENVELOPE');
 const authored=projection.authoredPhysicalRange;
 // A saved range is authoritative for this projection; the caller can change
 // only the diagnostic route/mip. Native independently checks the exact graph.
 const physicalRange=authored?physicalPreviewRange(kind,{...authored,mode:physical?.mode??'postSample',mip:physical?.mip??0}):physical===null?null:physicalPreviewRange(kind,physical);
 return {invocation:['rw_material_field_preview',{jobId,project,kind,extent,planeMm:[mm,mm],...(physicalRange?{physicalRange}:{}),...(authored?{authoredRangeNode:projection.authoredRangeNode}:{})}],kind,extent,mm,physicalRange};
}
export function validateMaterialFieldPreview(raw,request){
 const bytes=validatePreviewPng(raw,request.extent,request.extent);
 if(bytes[24]!==8||bytes[25]!==(['V.scalar','V.mask'].includes(request.kind)?0:2))throw Error('MAT_FIELD_PREVIEW_ENCODING');return bytes;
}
export function createMaterialFieldPreviewLoader({invoke,isCurrent=()=>true,onLoading=()=>{},onFrame=()=>{},onPhysicalFrame=()=>{},onPhysicalComparison=()=>{},onError=()=>{},newJob=()=> 'mg-material-field-'+Array.from(crypto.getRandomValues(new Uint8Array(16)),b=>b.toString(16).padStart(2,'0')).join('')}){
 let disposed=false,epoch=0,job=null;
 const cancel=()=>{epoch++;if(job){const id=job;job=null;void Promise.resolve().then(()=>invoke('rw_pt_cancel',{jobId:id})).catch(()=>{});}};
 async function load(projection,extent,mm,physical=null){
  cancel();if(disposed||!isCurrent())return;const token=epoch,alive=()=>!disposed&&epoch===token&&isCurrent();onLoading();
  try{await enqueueMap(async()=>{if(!alive())return;const id=newJob(),request=materialFieldPreviewRequest(projection,extent,mm,id,physical);job=id;
   let raw;try{raw=await invoke(...request.invocation);}finally{if(job===id)job=null;}
   if(alive()){if(request.physicalRange?.mode==='compare')onPhysicalComparison(validatePhysicalComparison(raw,request),request);else if(request.physicalRange)onPhysicalFrame(validatePhysicalPreview(raw,request),request);else onFrame(validateMaterialFieldPreview(raw,request),request);}
  });}catch(e){if(alive())onError(e);}
 }
 return {load,cancel,dispose(){disposed=true;cancel();}};
}
