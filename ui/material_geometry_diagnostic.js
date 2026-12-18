// D25: Diagnostic only. All sample values and PASS/FAIL come from native.
// This panel does not create, edit, publish or replace the active scene.
export const MG_DIAGNOSTIC_VARIANTS=Object.freeze(['BASE','NORMAL','TANGENT','HANDEDNESS','UV','ATTRIBUTE','OVERRIDE']);
export const createMaterialGeometryDiagnosticState=()=>({variant:'BASE',report:null,error:'',busy:false,selected:0});
export function admitMaterialGeometryDiagnostic(report,variant){
 if(report?.schema!=='rw.materialGeometry.diagnostic/1'||report.fixture!=='MG01'||report.scope!=='CPU_REFERENCE_NOT_GPU'||report.status!=='PASS'||report.variant!==variant||report.gpuVisualStatus!=='NOT_EXECUTED'||!Array.isArray(report.samples)||report.samples.length!==6||report.instanceCount!==3||report.sharedBoxMesh!==true)throw Error('MG_DIAG_RECEIPT_INVALID');
 const keys=new Set();for(const row of report.samples){
  const key=`${row?.specimen}/${row?.region}`;
  if(!['A','B','FRAME'].includes(row?.specimen)||!['FACE','BODY'].includes(row?.region)||keys.has(key)||typeof row?.materialUid!=='string'||typeof row?.sample?.bodyUid!=='string'||typeof row?.sample?.surfaceUid!=='string'||!Number.isInteger(row?.materialSlotNumber)||!Number.isInteger(row?.globalOwnerIndex)||!row?.sample?.worldContext||!Array.isArray(row?.carrierAttributes?.['vertex-color'])||row.carrierAttributes['vertex-color'].length!==4||!row.carrierAttributes['vertex-color'].every(Number.isFinite)||!Number.isFinite(row.carrierAttributes['corner-mask']))throw Error('MG_DIAG_RECEIPT_INVALID');
  keys.add(key);
 }
 return report;
}
export function createMaterialGeometryDiagnosticPanel({document,state,invoke,refresh,clipboard}){
 const panel=document.createElement('section');panel.dataset.materialGeometryDiagnostic='';
 const make=(tag,label,cls)=>{const e=document.createElement(tag);if(label!==undefined)e.textContent=label;if(cls)e.className=cls;return e;};
 panel.append(make('h3','MATERIAL / GEOMETRY · MG01'),make('p','Isolated native reference model · no project edits. GPU visual evidence: not executed.','placeholder'));
 const row=make('div',undefined,'kv');const variant=make('select');variant.setAttribute('aria-label','Diagnostic variant');
 for(const name of MG_DIAGNOSTIC_VARIANTS){const option=make('option',name);option.value=name;variant.append(option);}
 variant.value=state.variant;variant.disabled=state.busy;variant.addEventListener('change',()=>{state.variant=variant.value;state.report=null;state.error='';state.selected=0;refresh();});
 const run=make('button',state.busy?'RUNNING…':'RUN MODEL','inspector-action');run.type='button';run.disabled=state.busy;
 run.addEventListener('click',async()=>{if(state.busy)return;state.busy=true;state.error='';state.report=null;const requested=state.variant;refresh();try{
  const report=await invoke('editor_dispatch',{command:{id:'scene.material_geometry_diagnostic',payload:{variant:requested}}});
  state.report=admitMaterialGeometryDiagnostic(report,requested);state.selected=0;
 }catch(error){state.error=String(error);}finally{state.busy=false;refresh();}});
 row.append(variant,run);panel.append(row);
 if(state.error){const error=make('p',state.error,'placeholder');error.setAttribute('role','alert');panel.append(error);}
 if(!state.report)return panel;
 const report=state.report;
 const status=make('p',`CPU PASS · ${report.instanceCount} instances / ${report.meshCount} meshes · ${report.ownerCount} owners · ${report.attributeBytes} attribute bytes`,'placeholder');status.setAttribute('role','status');panel.append(status);
 const samples=make('select');samples.setAttribute('aria-label','Diagnostic sample');report.samples.forEach((s,i)=>{const option=make('option',`${s.specimen} · ${s.region} · triangle ${s.sample.triangle}`);option.value=String(i);samples.append(option);});samples.value=String(state.selected);samples.addEventListener('change',()=>{state.selected=Number(samples.value);refresh();});panel.append(samples);
 const sample=report.samples[state.selected]??report.samples[0];
 const readout=make('pre',JSON.stringify({materialUid:sample.materialUid,slotUid:sample.sample.slotUid,slotNumber:sample.materialSlotNumber,globalOwner:sample.globalOwnerIndex,bodyUid:sample.sample.bodyUid,surfaceUid:sample.sample.surfaceUid,triangle:sample.sample.triangle,barycentric:sample.sample.barycentric,objectPositionMm:sample.sample.positionMm,objectGeometricNormal:sample.sample.geometricNormal,objectFrame:sample.sample.authoredFrame,worldContext:sample.sample.worldContext,attributes:sample.carrierAttributes,mirrorCpuOracle:report.mirrorOracle},null,2));
 readout.style.whiteSpace='pre-wrap';readout.style.overflowWrap='anywhere';readout.style.maxHeight='320px';readout.style.overflow='auto';panel.append(readout);
 const copy=make('button','COPY QA JSON','inspector-action');copy.type='button';copy.disabled=!clipboard?.writeText;copy.addEventListener('click',async()=>{try{await clipboard.writeText(JSON.stringify(report,null,2));}catch(error){state.error=String(error);refresh();}});panel.append(copy);return panel;
}
