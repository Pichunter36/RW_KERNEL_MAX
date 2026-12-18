/** SAL-C: one editor-owned production slot, independent of Library/Construction views.
 * Native code owns bytes, admission, exact dependencies, compiler and persistence. */
import {canonicalAuthoring} from './generator_authoring.js';
import {pcsDraft,pcsPersistentDraft,pcsMissingSpatial} from './pcs_editor.js';
import {makeId} from './model.js';
import {parseSavedImage} from '../material_editor/components/saved_image_wire.js';
import {admitStageReceipt,admitSaveReceipt} from './production.js';
import {generatorBakeInvocation,productionReceiptRecipe,admitGeneratorReceipt} from './revisions.js';
import {actionRow,note,labelled,segments,el} from '../material_editor/components/property_controls.js';
import {canApplyPbrOutputs} from './outputs.js';
const SIZES=['64','128','256','512','1024','2048','4096'];
const validName=s=>typeof s==='string'&&s.trim().length>0&&Array.from(s.trim()).length<=160&&!/[\x00-\x1f\x7f-\x9f]/.test(s);
export function graphOutputSource(draft){
 const d=pcsDraft(draft)?pcsPersistentDraft(draft):structuredClone(draft),r=structuredClone(d.recipe);delete r.presentation;
 return {id:d.recipe.id,key:canonicalAuthoring({recipe:r,settings:d.settings}),name:d.recipe.presentation.name,
  outputs:d.recipe.outputs,tile:d.recipe.tile.defaultSizeMm,draft:d,incomplete:pcsMissingSpatial(draft).length>0};
}
export function generatorOutputSource(recipe,config,instanceId){
 return {id:recipe.id,key:canonicalAuthoring({id:recipe.id,overrides:config.overrides,seed:config.seed,tile:config.tile}),
  name:recipe.presentation.name,outputs:recipe.outputs,tile:config.tile,recipe,config:structuredClone(config),instanceId};
}
export function outputDimensions(source,max){
 const limit=pcsDraft(source.draft)?1024:4096;
 if(max!=='DOCUMENT'&&Number(max)>limit)throw Error('Output resolution exceeds admitted source limit.');
 if(max==='DOCUMENT'&&source.draft){const {width,height}=source.draft.settings;if([width,height].every(x=>Number.isSafeInteger(x)&&x>=1&&x<=limit))return [width,height];throw Error('Invalid document output dimensions.');}
 if(!SIZES.includes(String(max)))throw Error('Invalid output dimension.');
 const [x,y]=source.tile,n=Number(max);if(![x,y].every(v=>Number.isFinite(v)&&v>=.1&&v<=100000))throw Error('Invalid tile dimensions.');
 return [x>=y?n:Math.max(1,Math.round(n*x/y)),y>=x?n:Math.max(1,Math.round(n*y/x))];
}
function pendingReceipt(r){
 if(r===null||r===undefined)return null;
 if(r.schema!=='rw.pt.productionReceipt/0.1'||typeof r.stageId!=='string'||!r.stageId.length||r.stageId.length>96||!/^sha256:[a-f0-9]{64}$/.test(r.contentHash??'')||r.path!==`textures/production/${r.contentHash.slice(7)}.rwptset`)throw Error('PT_PENDING_RECEIPT_INVALID');
 return r;
}
export function createUnifiedOutput(invoke){
 let result=null,orphan=null,phase='',job=null,status='No production set.',disposed=false,checked=false,cancelled=false;
 const listeners=new Set(),settings=new Map();
 const notify=()=>{for(const fn of [...listeners])try{fn();}catch(e){console.error('SAL OUTPUT VIEW',e);}};
 const state=()=>({result,orphan,phase,status,checked});
 const run=async(kind,text,fn)=>{
  if(phase||disposed)return false;phase=kind;status=text;notify();
  try{await fn();return true;}catch(e){status=String(e);return false;}finally{phase='';job=null;notify();}
 };
 const getPending=async()=>pendingReceipt(await invoke('rw_pt_production_pending'));
 const controller={
  state,subscribe(fn){listeners.add(fn);return ()=>listeners.delete(fn);},
  settings(source){
   // Settings belong to a document/recipe, not to every transient combination of parameters.
   const old=settings.get(source.id);if(old){settings.delete(source.id);settings.set(source.id,old);return old;}
   if(settings.size>=64)settings.delete(settings.keys().next().value);
   const value={name:source.name,profile:'DEFAULT',max:source.draft?'DOCUMENT':'2048'};settings.set(source.id,value);return value;
  },
  checkPending(){if(checked||result||orphan||phase||disposed)return false;return run('CHECKING','Checking native stage…',async()=>{orphan=await getPending();checked=true;status=orphan?'Previous native stage found. Discard explicitly before a new Bake.':'No production set.';});},
  discard(){if(!result&&!orphan)return false;return run('DISCARDING','Discarding result…',async()=>{if(orphan)await invoke('rw_pt_production_discard',{stageId:orphan.stageId});else if(!result.saved)await invoke('rw_pt_production_discard',{stageId:result.receipt.stageId});result=null;orphan=null;status='Result cleared.';});},
  bake(source,options,valid=()=>true,beforeBake=async()=>{}){
   if(phase||disposed||result||orphan||!valid()||!validName(options.name)||source.incomplete||!source.outputs.length||source.draft&&source.outputs.some(o=>!o.source))return false;
   const chosen={...options,name:options.name.trim()};cancelled=false;
   return run('BAKING','Preparing production…',async()=>{
    await beforeBake();if(cancelled||!valid()||disposed)throw Error('Production cancelled or context changed.');
    const [width,height]=outputDimensions(source,chosen.max),id=makeId('sal_bake_');job=id;status=`Baking ${width} × ${height} · all declared outputs…`;notify();
    try{
     let receipt;
     if(source.draft){
      const d=structuredClone(source.draft);d.settings.width=width;d.settings.height=height;d.recipe.presentation.name=chosen.name;
      receipt=await invoke('rw_generator_graph_bake',{jobId:id,draft:d,gpuProfile:chosen.profile});admitStageReceipt(receipt,d,id);
     }else{
      const r=source.recipe,q=JSON.stringify({recipeId:r.id,overrides:source.config.overrides,seed:source.config.seed,tileSizeMm:source.tile,width,height,output:r.outputs[0].id});
      receipt=await invoke(...generatorBakeInvocation(r,id,q,chosen.name,chosen.profile,source.instanceId));
      const expected=productionReceiptRecipe(r);admitStageReceipt(receipt,{recipe:{id:expected.id,outputs:expected.outputs},settings:{width,height}},id);admitGeneratorReceipt(receipt,r,source.instanceId);
     }
     if(cancelled||!valid()||disposed)throw Error('Production cancelled or context changed.');
     result={sourceKey:source.key,sourceName:source.name,sourceId:source.id,outputs:structuredClone(source.outputs),receipt,saved:false,member:false,applied:false,options:chosen};
     status=`BAKED · ${width} × ${height} · ${receipt.count} maps · not saved`;
    }catch(e){
     // Discard only the job we issued; never erase a stage belonging to a previous session.
     await invoke('rw_pt_production_discard',{stageId:id}).catch(()=>{});
     if(String(e).includes('PT_STAGE_OCCUPIED')){orphan=await getPending();checked=true;}
     throw e;
    }
   });
  },
  cancel(){if(phase!=='BAKING')return;cancelled=true;if(job)void invoke('rw_pt_cancel',{jobId:job}).catch(()=>{});},
  save(valid=()=>true){
   if(!result||result.saved||!valid())return false;
   return run('SAVING','Compiling and saving project DDS…',async()=>{
    const r=result;try{
     const receipt=await invoke('rw_pt_production_save',{stageId:r.receipt.stageId});admitSaveReceipt(receipt,r.receipt);
     if(receipt.recipeRevisionKey!==r.receipt.recipeRevisionKey||receipt.instanceId!==r.receipt.instanceId)throw Error('PT_SAVE_UNCERTAIN: source mismatch');
     result={...r,saved:true};status='SOURCE SAVED · Add to Scene or Apply explicitly.';
    }catch(e){
     // PT_BUSY and other pre-admission failures leave the native stage intact. Retain it for retry.
     let pending;try{pending=await getPending();}catch{checked=false;}
     if(pending?.stageId===r.receipt.stageId&&pending.contentHash===r.receipt.contentHash){status=String(e)+' · stage retained; retry Save.';throw Error(status);}
     result=null;if(pending)orphan=pending;
     throw Error(String(e)+' · '+r.receipt.path+' · reconcile in TEXTURES / RECOVERY before retry.');
    }
   });
  },
  add(command,valid=()=>true){if(!result?.saved||!command||!valid())return false;return run('ADDING','Adding saved set to scene…',async()=>{if(!await command(result.receipt.contentHash.slice(7)))throw Error('Source retained · scene membership not committed.');result={...result,member:true};status='ADDED TO SCENE';});},
  apply(command,valid=()=>true){if(!result?.saved||!command||!valid()||!canApplyPbrOutputs(result.outputs))return false;return run('APPLYING','Applying saved set…',async()=>{if(!await command(result.receipt.contentHash.slice(7)))throw Error('Apply not committed · source retained.');result={...result,applied:true};status='APPLIED TO MATERIAL';});},
  inspect(output,show,valid=()=>true){
   if(!result||!valid()||!result.outputs.some(o=>o.id===output))return false;
   return run('READING','Reading production map…',async()=>{
    const r=result,key=r.receipt.contentHash.slice(7),raw=r.saved?await invoke('rw_pt_production_open',{jobId:makeId('sal_read_'),key,output}):await invoke('rw_pt_production_inspect',{stageId:r.receipt.stageId,output});
    const image=parseSavedImage(raw,key,output),receipt=image.receipt;if(receipt.width!==r.receipt.width||receipt.height!==r.receipt.height||receipt.identity.generationSha256!==r.receipt.generationSha256)throw Error('PT_PRODUCTION_INSPECT_MISMATCH');
    if(valid()&&!disposed)show(image.png,receipt.width,receipt.height,output);status=`INSPECT · ${output} · ${receipt.width} × ${receipt.height}`;
   });
  },
  dispose(){disposed=true;listeners.clear();if(phase==='BAKING')controller.cancel();if(result&&!result.saved&&phase!=='SAVING')void invoke('rw_pt_production_discard',{stageId:result.receipt.stageId}).catch(()=>{});result=null;orphan=null;settings.clear();}
 };
 return controller;
}
/** Stateless panel projection: closing it never cancels or destroys the stage. */
export function mountUnifiedOutput(host,controller,{source,current,valid=()=>true,beforeBake,showImage,onAdd,onApply,blocked=()=>false,onState=()=>{}}){
 const render=()=>{
  if(!host.isConnected)return;
  const s=source(),{result,orphan,phase,status,checked}=controller.state(),busy=!!phase||blocked(),matches=!!s&&result?.sourceKey===s.key,usable=()=>valid()&&!blocked(),opts=s?controller.settings(s):null;
  host.replaceChildren(note('PRODUCTION'),note(status));
  if(s){
   const locked=busy||!!result||!!orphan,name=el('input');name.value=opts.name;name.maxLength=160;name.disabled=locked;
   let dims;try{dims=outputDimensions(s,opts.max);}catch(e){host.append(note(String(e)));}const allowed=pcsDraft(s.draft)?SIZES.filter(x=>Number(x)<=1024):SIZES;const sizes=s.draft?['DOCUMENT',...allowed]:allowed;
   host.append(labelled('Texture set name',name),labelled('GPU profile',segments(['DEFAULT','HIGH','BALANCED'],opts.profile,v=>{opts.profile=v;render();},locked)),labelled('Output size',segments(sizes,String(opts.max),v=>{opts.max=v;render();},locked)),note(dims?`${dims[0]} × ${dims[1]} px`:'Invalid output dimensions'));
   for(const o of s.outputs)host.append(note(o.semantic+' · '+o.encoding));
   if(s.incomplete)host.append(note('Connect required spatial inputs before Bake.'));
   const ready=!!dims&&!s.incomplete&&s.outputs.length>0&&(!s.draft||s.outputs.every(o=>o.source));
   const bake=actionRow('Bake all outputs',()=>void controller.bake(s,{...opts},()=>usable()&&source()?.key===s.key,beforeBake),locked||!ready||!validName(opts.name),'procedural');
   name.addEventListener('input',()=>{opts.name=name.value;bake.disabled=locked||!ready||!validName(opts.name);});host.append(bake);
  }
  if(!checked&&!phase&&!result&&!orphan)host.append(actionRow('Check native stage',()=>void controller.checkPending(),blocked(),'refresh'));
  if(phase==='BAKING')host.append(actionRow('Cancel Bake',controller.cancel,false,'close'));
  if(orphan)host.append(note('Previous native stage · '+orphan.width+' × '+orphan.height+' · '+orphan.count+' maps'),actionRow('Discard previous native stage',()=>void controller.discard(),busy,'trash'));
  if(result){
   host.append(note(matches?'CURRENT SOURCE':'OTHER / PREVIOUS SOURCE · '+result.sourceName),note(result.options.name+' · '+result.receipt.width+' × '+result.receipt.height+' · '+result.receipt.count+' maps'));
   for(const o of result.outputs)host.append(actionRow('Inspect '+o.id,()=>void controller.inspect(o.id,showImage,usable),busy,'eye'));
   host.append(actionRow('Save Texture Set',()=>void controller.save(usable),busy||result.saved,'save'));
   if(result.saved){
    host.append(actionRow('Add to Scene',()=>void controller.add(onAdd,usable),busy||!onAdd,'add'));
    const target=current()?.id;host.append(note('Apply target · '+(current()?.name??target??'None')),actionRow('Apply to Material',()=>void controller.apply(onApply,()=>usable()&&source()?.key===result.sourceKey&&current()?.id===target),busy||!matches||!onApply||!target?.startsWith('user:')||!canApplyPbrOutputs(result.outputs),'layers'));
   }
   host.append(actionRow(result.saved?'Clear result':'Discard baked result',()=>void controller.discard(),busy,'trash'));
  }
 };
 const unsubscribe=controller.subscribe(()=>{render();onState(controller.state());});render();return {render,dispose:unsubscribe};
}
