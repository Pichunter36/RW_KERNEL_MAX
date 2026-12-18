// Read-only geometry + explicitly supplied reference EDF. Never scene lighting.
const finite=v=>typeof v==='number'&&Number.isFinite(v);
const nonnegative=v=>finite(v)&&v>=0;
const vec3=v=>Array.isArray(v)&&v.length===3&&v.every(finite);
const close=(a,b)=>Math.abs(a-b)<=1e-10*Math.max(Math.abs(a),Math.abs(b),Number.MIN_VALUE);
export const createPhotometricDiagnosticState=()=>({open:false,busy:false,error:'',capture:null,report:null,surfaceReport:null,sceneKey:null,materialUid:'',luminance:1000,white:1000,receiver:[0,0,1000],direct:false,receiverNormal:[0,0,-1],sampleCount:128,seed:42,compareMis:false});
export function photometricSceneRequest(scene,materials,assignments){
 return {expectedRevision:scene.revision,knownMaterials:materials.map(m=>m.id).sort(),objectDefaults:Object.fromEntries([...assignments].sort((a,b)=>a.objectId.localeCompare(b.objectId)).map(a=>[a.objectId,a.materialId]))};
}
export function admitPhotometricReceipt(r,request){
 const bad=()=>{throw Error('RW_PHOTO_RECEIPT_INVALID')};
 const resolved=request.resolved===true;
 if(r?.schema!=='rw.photometricEmitterPlan/1'||r.scope!==(resolved?'RESOLVED_UNIFORM_PHYSICAL_REFERENCE_NOT_SCENE_LIGHTING':'EXPLICIT_UNIFORM_REFERENCE_NOT_SCENE_LIGHTING')||r.sceneCalibration!=='UNDEFINED'||r.targetAdmission!=='UNQUALIFIED'||r.sidePolicy!=='ONE_SIDED_TRANSFORMED_WINDING'||r.documentRevision!==request.scene.expectedRevision||r.scale?.whiteCdM2!==request.scale.whiteCdM2||!Array.isArray(r.owners)||r.owners.length>256||!Number.isInteger(r.emitterTriangleCount)||r.emitterTriangleCount<0||r.emitterTriangleCount>262144||!nonnegative(r.totalReferenceFluxLm))bad();
 const refs=resolved?r.resolvedReferences:request.references;
 if(!refs||typeof refs!=='object'||Array.isArray(refs))bad();
 const unqualified=resolved?r.unqualifiedOwners:{};
 if(resolved&&(!/^[a-f0-9]{64}$/.test(r.projectSha256??'')||!unqualified||typeof unqualified!=='object'||Array.isArray(unqualified)))bad();
 const seen=new Set(),wanted=new Set(Object.keys(refs)),unknown=new Set(Object.keys(unqualified));let total=0,triangles=0,eligible=0;
 for(const [i,o] of r.owners.entries()){
  if(o?.ownerIndex!==i||!(o.materialUid===null||request.scene.knownMaterials.includes(o.materialUid))||seen.has(o.materialUid)||!nonnegative(o.areaM2)||!Number.isInteger(o.triangleCount)||o.triangleCount<=0||!Number.isInteger(o.degenerateCount)||o.degenerateCount<0||o.degenerateCount>o.triangleCount)bad();
  seen.add(o.materialUid);triangles+=o.triangleCount;
  if(wanted.has(o.materialUid)){
   if(o.explicitReference!==true||!nonnegative(o.referenceExitanceLmM2)||!nonnegative(o.referenceFluxLm)||!close(o.referenceFluxLm,o.areaM2*o.referenceExitanceLmM2))bad();
   const e=refs[o.materialUid];if(!e||!nonnegative(e.luminanceCdM2)||!vec3(e.color)||e.color.some(v=>v<0)||!finite(e.coatWeight)||e.coatWeight<0||e.coatWeight>1||!finite(e.coatIor)||e.coatIor<1||e.coatIor>3||!vec3(e.coatColor)||e.coatColor.some(v=>v<0||v>1)||unknown.has(o.materialUid))bad();
   wanted.delete(o.materialUid);total+=o.referenceFluxLm;if(o.referenceExitanceLmM2>0)eligible+=o.triangleCount-o.degenerateCount;
  }else{
   if(o.explicitReference!==false||o.referenceExitanceLmM2!==null||o.referenceFluxLm!==null)bad();
   if(resolved&&o.materialUid!==null){if(!unknown.has(o.materialUid)||typeof unqualified[o.materialUid]!=='string'||!unqualified[o.materialUid])bad();unknown.delete(o.materialUid);}
  }
 }
 if(wanted.size||unknown.size||triangles>2000000||eligible!==r.emitterTriangleCount||!finite(total)||!close(total,r.totalReferenceFluxLm))bad();
 const s=r.sample;
 if(!request.sample||r.emitterTriangleCount===0){if(s!==null)bad();}
 else{
  const owner=r.owners[s?.ownerIndex];
  if(!s||!owner?.explicitReference||s.materialUid!==owner.materialUid||typeof s.instanceUid!=='string'||!s.instanceUid||!Number.isInteger(s.triangle)||s.triangle<0||!vec3(s.barycentric)||s.barycentric.some(x=>x<0||x>1)||!close(s.barycentric.reduce((a,b)=>a+b,0),1)||!vec3(s.positionMm)||!vec3(s.geometricNormal)||!close(Math.hypot(...s.geometricNormal),1)||!finite(s.triangleProbability)||s.triangleProbability<=0||s.triangleProbability>1||!finite(s.areaPdfM2)||s.areaPdfM2<=0||!finite(s.distanceM)||s.distanceM<=0||!finite(s.exitCosine)||Math.abs(s.exitCosine)>1||!vec3(s.outgoingRgbCdM2)||!vec3(s.relativeRgb)||s.outgoingRgbCdM2.some((v,i)=>v<0||!close(v/request.scale.whiteCdM2,s.relativeRgb[i])))bad();
  if(s.exitCosine>0){if(!finite(s.solidAnglePdf)||s.solidAnglePdf<=0||!close(s.solidAnglePdf,s.areaPdfM2*s.distanceM*s.distanceM/s.exitCosine))bad();}
  else if(s.solidAnglePdf!==null||s.outgoingRgbCdM2.some(v=>v!==0))bad();
 }
 admitDirectReceipt(r.direct,request.direct,r);
 return r;
}
function admitDirectReceipt(d,q,r){
 const bad=()=>{throw Error('RW_PHOTO_DIRECT_RECEIPT_INVALID')};
 if(!q){if(d!=null)bad();return;}
 const n=Math.hypot(...q.receiverNormal),normal=q.receiverNormal.map(x=>x/n);
 if(!d||d.scope!=='STAGED_SUBSET_DIRECT_ILLUMINANCE_REFERENCE'||d.visibilityPolicy!=='ALL_TRIANGLES_TWO_SIDED_OPAQUE_GEOMETRY_ONLY'||d.endpointEpsilonMm!==0.00001||!finite(n)||n<=0||!vec3(d.unitReceiverNormal)||!close(Math.hypot(...d.unitReceiverNormal),1)||d.unitReceiverNormal.some((v,i)=>!close(v,normal[i]))||!vec3(d.request?.receiverMm)||!vec3(d.request?.receiverNormal)||d.request.receiverMm.some((v,i)=>v!==q.receiverMm[i])||d.request.receiverNormal.some((v,i)=>v!==q.receiverNormal[i])||d.request.sampleCount!==q.sampleCount||d.request.seed!==q.seed||(d.request.compareMis??false)!==(q.compareMis??false)||!Number.isInteger(q.sampleCount)||q.sampleCount<2||q.sampleCount>1024||!Number.isInteger(q.seed)||q.seed<0||q.seed>4294967295)bad();
 const counts=[d.emitterBackface,d.receiverBackface,d.blocked,d.visible,d.noEmitter];
 const possible=r.owners.reduce((a,o)=>a+o.triangleCount-o.degenerateCount,0);
 if(counts.some(v=>!Number.isInteger(v)||v<0)||counts.reduce((a,b)=>a+b,0)!==q.sampleCount||d.noEmitter!==(r.emitterTriangleCount===0?q.sampleCount:0)||!Number.isInteger(d.occluderTriangles)||d.occluderTriangles!==(r.emitterTriangleCount===0?0:possible)||!Number.isInteger(d.triangleTests)||d.triangleTests<0||d.triangleTests>Math.min(8000000,(d.blocked+d.visible+(q.compareMis?q.sampleCount:0))*d.occluderTriangles))bad();
 if(q.compareMis){const m=d.mis;if(!m||m.policy!=='ONE_LIGHT_ONE_COSINE_POWER_HEURISTIC_BETA2'||[m.emitterHits,m.otherHits,m.misses,m.noEmitter].some(v=>!Number.isInteger(v)||v<0)||m.emitterHits+m.otherHits+m.misses+m.noEmitter!==q.sampleCount||m.noEmitter!==(r.emitterTriangleCount===0?q.sampleCount:0))bad();}
 else if(d.mis!=null)bad();
 for(const a of [d.unoccluded,d.geometricVisible,...(q.compareMis?[d.mis.statistics]:[])]){
  if(!a||!vec3(a.meanRgbLux)||!vec3(a.standardErrorRgbLux)||!a.meanRgbLux.every(nonnegative)||!a.standardErrorRgbLux.every(nonnegative)||!nonnegative(a.meanYLux)||!nonnegative(a.standardErrorYLux)||!close(a.meanYLux,a.meanRgbLux[0]*0.2126+a.meanRgbLux[1]*0.7152+a.meanRgbLux[2]*0.0722))bad();
 }
 if(d.geometricVisible.meanRgbLux.some((v,i)=>v>d.unoccluded.meanRgbLux[i]&&!close(v,d.unoccluded.meanRgbLux[i])))bad();
 if(d.blocked===0&&d.geometricVisible.meanRgbLux.some((v,i)=>!close(v,d.unoccluded.meanRgbLux[i])))bad();
 if(d.visible===0&&(d.geometricVisible.meanRgbLux.some(v=>v!==0)||d.geometricVisible.standardErrorRgbLux.some(v=>v!==0)||d.geometricVisible.standardErrorYLux!==0))bad();
 if(q.compareMis&&d.visible+d.mis.emitterHits===0&&(d.mis.statistics.meanRgbLux.some(v=>v!==0)||d.mis.statistics.standardErrorRgbLux.some(v=>v!==0)||d.mis.statistics.standardErrorYLux!==0))bad();
 if(d.visible+d.blocked===0&&(d.unoccluded.meanRgbLux.some(v=>v!==0)||d.unoccluded.standardErrorRgbLux.some(v=>v!==0)||d.unoccluded.standardErrorYLux!==0))bad();
}
// A separate receipt for the selected-owner area proposal; never import it
// into the Uniform flux CDF or pretend the stochastic flux is exact.
export function admitPhotometricSurfaceReceipt(r,request,owner){
 const bad=()=>{throw Error('RW_PHOTO_SURFACE_RECEIPT_INVALID')};
 const q=request.direct,e=r?.estimate,p=e?.probe;
 if(r?.schema!=='rw.photometricSurfaceReference/1'||r.scope!=='SELECTED_OWNER_AUTHORED_UV_CPU_REFERENCE'||r.proposal!=='WORLD_AREA_ONLY'||r.visibilityPolicy!=='ALL_TRIANGLES_TWO_SIDED_OPAQUE_GEOMETRY_ONLY'||r.targetAdmission!=='UNQUALIFIED'||r.sceneCalibration!=='UNDEFINED'||r.documentRevision!==request.expectedRevision||!/^[a-f0-9]{64}$/.test(r.projectSha256??''))bad();
 if(!e||!owner||owner.materialUid!==request.materialUid||e.materialUid!==request.materialUid||!finite(e.areaM2)||e.areaM2<=0||!close(e.areaM2,owner.areaM2)||e.sampleCount!==q.sampleCount||!Number.isInteger(e.sampleCount)||e.sampleCount<2||e.sampleCount>1024||!Number.isInteger(e.visibleCount)||e.visibleCount<0||e.visibleCount>e.sampleCount||!Number.isInteger(e.triangleTests)||e.triangleTests<0||e.triangleTests>8000000||!nonnegative(e.fluxLm)||!nonnegative(e.fluxStandardErrorLm))bad();
 const same=(a,b)=>vec3(a)&&vec3(b)&&a.every((v,i)=>v===b[i]);
 if(!same(e.request?.receiverMm,q.receiverMm)||!same(e.request?.receiverNormal,q.receiverNormal)||e.request.sampleCount!==q.sampleCount||e.request.seed!==q.seed||e.request.compareMis!==false||q.compareMis!==false)bad();
 for(const a of [e.unoccluded,e.geometricVisible])if(!a||!vec3(a.meanRgbLux)||!vec3(a.standardErrorRgbLux)||!a.meanRgbLux.every(nonnegative)||!a.standardErrorRgbLux.every(nonnegative)||!nonnegative(a.meanYLux)||!nonnegative(a.standardErrorYLux)||!close(a.meanYLux,a.meanRgbLux[0]*.2126+a.meanRgbLux[1]*.7152+a.meanRgbLux[2]*.0722))bad();
 if(e.geometricVisible.meanRgbLux.some((v,i)=>v>e.unoccluded.meanRgbLux[i]&&!close(v,e.unoccluded.meanRgbLux[i])))bad();
 if(e.visibleCount===0&&[...e.geometricVisible.meanRgbLux,...e.geometricVisible.standardErrorRgbLux,e.geometricVisible.meanYLux,e.geometricVisible.standardErrorYLux].some(v=>v!==0))bad();
 if(!p||typeof p.instanceUid!=='string'||!p.instanceUid||!Number.isInteger(p.triangle)||p.triangle<0||!vec3(p.positionMm)||!vec3(p.geometricNormal)||!close(Math.hypot(...p.geometricNormal),1)||!vec3(p.barycentric)||p.barycentric.some(v=>v<0||v>1)||!close(p.barycentric.reduce((a,b)=>a+b,0),1)||!Array.isArray(p.metricMm)||p.metricMm.length!==2||!p.metricMm.every(finite)||!finite(p.areaPdfM2)||p.areaPdfM2<=0||!finite(p.triangleProbability)||p.triangleProbability<=0||p.triangleProbability>1||!finite(p.triangleAreaM2)||p.triangleAreaM2<=0||p.triangleAreaM2>e.areaM2||!close(p.areaPdfM2,p.triangleProbability/p.triangleAreaM2)||!finite(p.exitCosine)||Math.abs(p.exitCosine)>1||!finite(p.receiverCosine)||Math.abs(p.receiverCosine)>1||typeof p.visible!=='boolean'||(p.visible&&(p.exitCosine<=0||p.receiverCosine<=0)))bad();
 const d=Math.hypot(...p.positionMm.map((v,i)=>v-q.receiverMm[i]))*.001;
 if(!finite(d)||d<=0||(p.exitCosine>0?(!finite(p.solidAnglePdf)||p.solidAnglePdf<=0||!close(p.solidAnglePdf,p.areaPdfM2*d*d/p.exitCosine)):p.solidAnglePdf!==null))bad();
 const v=e.probeEmitter;if(!v||!nonnegative(v.luminanceCdM2)||!vec3(v.color)||!v.color.every(nonnegative)||!finite(v.coatWeight)||v.coatWeight<0||v.coatWeight>1||!finite(v.coatIor)||v.coatIor<1||v.coatIor>3||!vec3(v.coatColor)||v.coatColor.some(x=>x<0||x>1)||!nonnegative(e.probeExitanceLmM2)||!vec3(e.probeOutgoingRgbCdM2)||!e.probeOutgoingRgbCdM2.every(nonnegative)||(p.exitCosine<=0&&e.probeOutgoingRgbCdM2.some(v=>v!==0)))bad();
 const keys=['emission_luminance','emission_color','coat_weight','coat_color','coat_ior'];
 if(!Array.isArray(r.sources)||r.sources.length!==keys.length||r.sources.some((s,i)=>s.semantic!==keys[i]||s.entry?.semantic!==keys[i]||!['UNIFORM','PHYSICAL_FIXED_BASE_MIP','PHYSICAL_POST_SAMPLE','NORMALIZED_METRIC_BASE_REFERENCE'].includes(s.reference?.route)))bad();
 return r;
}
export function createPhotometricDiagnosticPanel({document,state,getSceneRequest,getProject,getProjectRevision,invoke,refresh}){
 const make=(tag,label,cls)=>{const e=document.createElement(tag);if(label!==undefined)e.textContent=label;if(cls)e.className=cls;return e;};
 const panel=make('details');panel.dataset.photometricSceneDiagnostic='';panel.open=state.open;panel.addEventListener('toggle',()=>{state.open=panel.open;});
 panel.append(make('summary','PHOTOMETRIC SOURCE STAGING'));
 const scene=getSceneRequest();const sceneStamp=()=>JSON.stringify([getSceneRequest(),getProjectRevision?.()??null]);const key=sceneStamp();
 if(state.sceneKey!==key&&!state.busy){state.capture=null;state.report=null;state.surfaceReport=null;state.materialUid='';state.sceneKey=key;}
 panel.append(make('p','Actual mesh area by MAS owner. Compare an explicit EDF or resolve uniform material sources through Pilot. No renderer lighting.','placeholder'));
 const button=(label,fn)=>{const b=make('button',label,'inspector-action');b.type='button';b.disabled=state.busy;b.addEventListener('click',fn);return b;};
 const run=async(reference,resolved=false)=>{
  if(state.busy)return;state.busy=true;state.error='';state.report=null;state.surfaceReport=null;const snapshot=getSceneRequest(),stamp=sceneStamp();state.sceneKey=stamp;refresh();
  try{
   const request={scene:snapshot,references:reference?{[state.materialUid]:{luminanceCdM2:state.luminance,color:[1,1,1],coatWeight:0,coatIor:1.5,coatColor:[1,1,1]}}:{},scale:{whiteCdM2:state.white},sample:reference?{random:[0.5,0.25,0.5],receiverMm:[...state.receiver]}:null};
   if(resolved){request.resolved=true;request.sample={random:[0.5,0.25,0.5],receiverMm:[...state.receiver]};}
   if(state.direct&&(reference||resolved))request.direct={receiverMm:[...state.receiver],receiverNormal:[...state.receiverNormal],sampleCount:state.sampleCount,seed:state.seed,...(state.compareMis?{compareMis:true}:{})};
   const raw=resolved?await invoke('rw_scene_photometric_stage',{project:getProject(),expectedRevision:snapshot.expectedRevision,scale:request.scale,sample:request.sample,direct:request.direct??null}):await invoke('editor_dispatch',{command:{id:'scene.photometric_reference',payload:request}});
   if(sceneStamp()!==stamp)throw Error('RW_PHOTO_STALE_SCENE');
   const receipt=admitPhotometricReceipt(raw,request);state.capture=receipt;state.report=reference||resolved?receipt:null;
  }catch(e){state.error=String(e);state.capture=null;state.report=null;state.surfaceReport=null;}finally{state.busy=false;refresh();}
 };
 panel.append(button(state.busy?'RUNNING…':'MEASURE OWNER AREAS',()=>run(false)));
 if(state.error)panel.append(make('p',state.error,'placeholder'));
 if(!state.capture)return panel;
 const format=v=>v.toLocaleString(undefined,{maximumSignificantDigits:7});
 for(const o of state.capture.owners){panel.append(make('p',`${o.materialUid??'Default Neutral (implicit)'} · ${format(o.areaM2)} m² · ${o.triangleCount} triangles${o.degenerateCount?` · ${o.degenerateCount} degenerate`:''}`,'placeholder'));}
 const available=state.capture.owners.filter(o=>o.materialUid!==null&&o.areaM2>0);
 if(!available.length)return panel;
 if(!available.some(o=>o.materialUid===state.materialUid))state.materialUid=available[0].materialUid;
 const select=make('select');select.disabled=state.busy;select.setAttribute('aria-label','Reference material owner');for(const o of available){const option=make('option',o.materialUid);option.value=o.materialUid;select.append(option);}select.value=state.materialUid;select.addEventListener('change',()=>{state.materialUid=select.value;state.report=null;state.surfaceReport=null;refresh();});panel.append(select);
 const number=(name,value,update,min)=>{const row=make('label',undefined,'kv');const input=make('input');input.type='number';input.step='any';if(min!==undefined)input.min=String(min);input.value=String(value);input.disabled=state.busy;input.setAttribute('aria-label',name);input.addEventListener('change',()=>{if(input.value.trim()===''||!finite(Number(input.value))||(min!==undefined&&Number(input.value)<min)){input.value=String(value);return;}update(Number(input.value));state.report=null;state.surfaceReport=null;refresh();});row.append(make('span',name),input);panel.append(row);};
 number('Reference luminance · cd/m²',state.luminance,v=>state.luminance=v,0);number('Reference white · cd/m²',state.white,v=>state.white=v,0.000001);
 for(const [i,axis] of ['X','Y','Z'].entries())number(`Receiver ${axis} · mm`,state.receiver[i],v=>state.receiver[i]=v);
 const directRow=make('label',undefined,'kv'),toggle=make('input');toggle.type='checkbox';toggle.checked=state.direct;toggle.disabled=state.busy;toggle.addEventListener('change',()=>{state.direct=toggle.checked;state.report=null;state.surfaceReport=null;refresh();});directRow.append(make('span','Direct illuminance reference'),toggle);panel.append(directRow);
 if(state.direct){
  for(const [i,axis] of ['X','Y','Z'].entries())number(`Receiver normal ${axis}`,state.receiverNormal[i],v=>state.receiverNormal[i]=v);
  const integer=(name,value,min,max,update)=>{const row=make('label',undefined,'kv'),input=make('input');input.type='number';input.min=String(min);input.max=String(max);input.step='1';input.value=String(value);input.disabled=state.busy;input.setAttribute('aria-label',name);input.addEventListener('change',()=>{const v=Number(input.value);if(!input.value.trim()||!Number.isInteger(v)||v<min||v>max){input.value=String(value);return;}update(v);state.report=null;state.surfaceReport=null;refresh();});row.append(make('span',name),input);panel.append(row);};
  integer('Monte Carlo samples',state.sampleCount,2,1024,v=>state.sampleCount=v);integer('Deterministic seed',state.seed,0,4294967295,v=>state.seed=v);
  const misRow=make('label',undefined,'kv'),misToggle=make('input');misToggle.type='checkbox';misToggle.checked=state.compareMis;misToggle.disabled=state.busy;misToggle.addEventListener('change',()=>{state.compareMis=misToggle.checked;state.report=null;state.surfaceReport=null;refresh();});misRow.append(make('span','Compare cosine MIS (2 proposals)'),misToggle);panel.append(misRow);
  panel.append(make('p','Staged subset only. All mesh triangles are two-sided opaque geometric blockers, independent of material opacity. 8 million worst-case triangle tests; optional power-heuristic MIS with cosine proposal, not a material BSDF. No scene calibration.','placeholder'));
 }
 panel.append(make('p','One-sided white uncoated reference. Single deterministic probe is separate from optional direct estimate.','placeholder'),button('STAGE & SAMPLE',()=>run(true)));
 if(getProject)panel.append(button('RESOLVE UNIFORM MATERIAL EMITTERS',()=>run(false,true)));
 if(getProject&&state.direct){
  panel.append(make('p','Selected owner · explicit per-corner authored UV required. Area-proposal spatial flux and direct estimate; base mip, opaque geometry, no MIS or renderer admission.','placeholder'));
  panel.append(button('SAMPLE SELECTED MATERIAL SURFACE',async()=>{
   if(state.busy)return;state.busy=true;state.error='';state.report=null;state.surfaceReport=null;const snapshot=getSceneRequest(),stamp=sceneStamp();state.sceneKey=stamp;refresh();
   try{
    const request={project:getProject(),expectedRevision:snapshot.expectedRevision,materialUid:state.materialUid,direct:{receiverMm:[...state.receiver],receiverNormal:[...state.receiverNormal],sampleCount:state.sampleCount,seed:state.seed,compareMis:false}};
    const owner=state.capture?.owners.find(o=>o.materialUid===request.materialUid);
    const raw=await invoke('rw_scene_photometric_surface',request);
    if(sceneStamp()!==stamp)throw Error('RW_PHOTO_STALE_SCENE');
    state.surfaceReport=admitPhotometricSurfaceReceipt(raw,request,owner);
   }catch(e){state.error=String(e);state.capture=null;state.surfaceReport=null;}finally{state.busy=false;refresh();}
  }));
 }
 if(state.surfaceReport){const r=state.surfaceReport,e=r.estimate;
  panel.append(make('p',`Selected owner · ${e.materialUid} · ${format(e.areaM2)} m² · ${e.sampleCount} area samples`,'placeholder'),make('p',`Estimated flux ${format(e.fluxLm)} ± ${format(e.fluxStandardErrorLm)} lm (SE)`,'placeholder'),make('p',`Unoccluded ${format(e.unoccluded.meanYLux)} ± ${format(e.unoccluded.standardErrorYLux)} lx (SE)`,'placeholder'),make('p',`Opaque geometry ${format(e.geometricVisible.meanYLux)} ± ${format(e.geometricVisible.standardErrorYLux)} lx (SE) · ${e.visibleCount} visible`,'placeholder'));
  for(const s of r.sources)panel.append(make('p',`${s.semantic} · ${s.reference.route}`,'placeholder'));
  const probe=make('pre',JSON.stringify({point:e.probe,emitter:e.probeEmitter,exitanceLmM2:e.probeExitanceLmM2,outgoingRgbCdM2:e.probeOutgoingRgbCdM2},null,2));probe.style.whiteSpace='pre-wrap';probe.style.overflowWrap='anywhere';panel.append(probe);
 }

 if(state.report){const resolved=state.report.scope.startsWith('RESOLVED_');panel.append(make('p',`${resolved?'Resolved uniform subset':'Explicit reference'} flux ${format(state.report.totalReferenceFluxLm)} lm · ${state.report.emitterTriangleCount} emitter triangles`,'placeholder'));if(resolved)for(const [id,reason] of Object.entries(state.report.unqualifiedOwners))panel.append(make('p',`${id} · not qualified: ${reason}`,'placeholder'));const d=state.report.direct;if(d){panel.append(make('p',`Direct subset · unoccluded ${format(d.unoccluded.meanYLux)} ± ${format(d.unoccluded.standardErrorYLux)} lx (SE)`,'placeholder'),make('p',`Opaque geometry · ${format(d.geometricVisible.meanYLux)} ± ${format(d.geometricVisible.standardErrorYLux)} lx (SE)`,'placeholder'),make('p',`${d.visible} visible · ${d.blocked} blocked · ${d.emitterBackface} emitter backface · ${d.receiverBackface} receiver backface · ${d.noEmitter} no source · ${d.triangleTests} triangle tests`,'placeholder'));if(d.mis)panel.append(make('p',`MIS · ${format(d.mis.statistics.meanYLux)} ± ${format(d.mis.statistics.standardErrorYLux)} lx (SE) · ${d.mis.emitterHits} cosine emitter hits`,'placeholder'));}const probe=make('pre',JSON.stringify(state.report.sample,null,2));probe.style.whiteSpace='pre-wrap';probe.style.overflowWrap='anywhere';panel.append(probe);}
 return panel;
}
