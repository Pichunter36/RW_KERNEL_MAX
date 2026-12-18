// D25 MG02: read-only native optical reference, not GPU AOV or render acceptance.
export const OPTICAL_DIAGNOSTIC_VARIANTS=Object.freeze(['CLEAR','CUTOUT','COVERAGE','ABSORPTION','TIR','THIN_SHEET','MATCHED_IOR']);
export const createOpticalDiagnosticState=()=>({variant:'CLEAR',report:null,error:'',busy:false});
const unit=v=>typeof v==='number'&&Number.isFinite(v)&&v>=0&&v<=1;
const triple=(v,valid)=>Array.isArray(v)&&v.length===3&&v.every(valid);
const near=(a,b)=>Math.abs(a-b)<=1e-8;
// The thin-sheet proof is a delta power mixture, not a continuous BSDF PDF.
function admitSheetMixProof(report,bad){
 const proof=report.closureMixProof,m=proof?.mixture,branches=m?.branches;
 const expected=[0.3,0.6*2/26+0.4*0.25*0.2,0.6*24/26+0.4*0.25*0.8];
 const same=(a,b)=>triple(a,Number.isFinite)&&a.every((v,i)=>near(v,b[i]));
 if(proof?.scope!=='CPU_DELTA_MIX_NOT_SCENE'||!Array.isArray(branches)||branches.length!==2||!same(m?.eventMasses,expected)||!same(proof?.expectedMasses,expected)||!same(m?.forward,[0,0,-1])||!same(m?.reflected,[0,0,1]))bad();
 const parts=[[0,2/26,24/26],[0.75,0.05,0.2]];
 for(let i=0;i<2;i++){
  const b=branches[i],s=b?.sample;
  if(!/^[a-f0-9]{64}$/.test(b?.identity??'')||!unit(b?.weight)||!near(b.weight,[0.6,0.4][i])||s?.thinWalled!==true||s.actualPathMm!==0||s.interface?.etaIncident!==1||s.interface?.etaTransmitted!==[1.5,2][i]||s.interface?.cosineIncident!==1||!same([s.holePower,s.reflectedPower,s.transmittedPower],parts[i])||!same(s.mediumAttenuation,[1,1,1])||!same(s.holeDirection,m.forward)||!same(s.reflectedDirection,m.reflected)||!same(s.transmittedDirection,m.forward))bad();
 }
 if(branches[0].identity!==report.bundleIdentity||branches[0].identity===branches[1].identity||!near(report.sample.reflectedPower,parts[0][1])||!near(report.sample.transmittedPower,parts[0][2])||report.sample.holePower!==0)bad();
 if(!Array.isArray(proof.events)||proof.events.length!==3)bad();
 for(let i=0;i<3;i++){
  const e=proof.events[i],j=i===0?0:1,k=[1,0,2][i],b=branches[j],conditional=parts[j][k];
  if(e?.branchIndex!==j||e.branchIdentity!==b.identity||e.kind!==['REFLECT','HOLE','TRANSMIT'][i]||!same(e.direction,k===1?m.reflected:m.forward)||![e.conditionalEventMass,e.jointEventMass,e.marginalEventMass,e.directionMass].every(unit)||!near(e.conditionalEventMass,conditional)||!near(e.jointEventMass,b.weight*conditional)||!near(e.marginalEventMass,expected[k])||!near(e.directionMass,k===1?expected[1]:expected[0]+expected[2]))bad();
 }
}
export function admitOpticalDiagnostic(report,variant){
 const bad=()=>{throw Error('MG02_RECEIPT_INVALID')};
 if(!OPTICAL_DIAGNOSTIC_VARIANTS.includes(variant)||report?.schema!=='rw.material.opticalDiagnostic/1'||report.fixture!=='MG02'||report.variant!==variant||report.scope!=='CPU_REFERENCE_NOT_GPU'||report.status!=='PASS'||report.gpuVisualStatus!=='NOT_EXECUTED'||report.energyConserved!==true||report.propertyCount!==41||!Array.isArray(report.descriptors)||report.descriptors.length!==41||!/^[a-f0-9]{64}$/.test(report.bundleIdentity??''))bad();
 const ids=new Set();let existing=0;for(const row of report.descriptors){const d=row?.descriptor;if(typeof d?.id!=='string'||!d.id||ids.has(d.id)||typeof d?.group!=='string'||typeof d?.kind!=='string'||d.rate!=='U'||typeof row.existingSixSlot!=='boolean')bad();ids.add(d.id);if(row.existingSixSlot)existing++;}if(existing!==6)bad();
 const s=report.sample,e=report.expected;
 if(!s||!e||![s.coverage,s.holePower,s.reflectedPower,s.transmittedPower,s.interface?.fresnel,e.reflectedPower,e.holePower].every(unit)||!triple(s.mediumAttenuation,unit)||!triple(s.transmittedAfterPath,unit)||!triple(s.absorbedAfterPath,unit)||!triple(e.mediumAttenuation,unit)||!near(s.coverage+s.holePower,1)||!near(s.reflectedPower+s.transmittedPower,s.coverage)||!near(s.reflectedPower,e.reflectedPower)||!near(s.holePower,e.holePower))bad();
 for(let i=0;i<3;i++){if(!near(s.mediumAttenuation[i],e.mediumAttenuation[i])||!near(s.holePower+s.reflectedPower+s.transmittedAfterPath[i]+s.absorbedAfterPath[i],1)||!near(s.transmittedPower*s.mediumAttenuation[i],s.transmittedAfterPath[i]))bad();}
 if(!Array.isArray(report.events)||report.events.length!==3||report.events.some(x=>!['HOLE','REFLECT','TRANSMIT'].includes(x?.kind)||!unit(x.eventProbability)||!triple(x.conditionalPower,unit)||!triple(x.direction,Number.isFinite)))bad();
 const packet=report.propertyTransport,path=report.pathProof;
 if(packet?.abi!==0x00010001||packet.propertyCount!==41||packet.rowBytes!==672||packet.owners!==1||packet.scope!=='UNIFORM_CANDIDATE_NOT_SCENE'||!/^[a-f0-9]{64}$/.test(packet.packetSha256??'')||!Array.isArray(packet.semanticIdentities)||packet.semanticIdentities.length!==1||packet.semanticIdentities[0]!==report.bundleIdentity)bad();
 if(path?.scope!=='CPU_DELTA_PATH_NOT_SCENE'||path.fixture!=='NESTED_MEDIA'||path.finalDepth!==0||!triple(path.radianceWeight,v=>Number.isFinite(v)&&v>=0)||!triple(path.expectedRadianceWeight,unit)||!Array.isArray(path.steps)||path.steps.length!==4)bad();
 const depths=[0,1,2,1,0];let weight=[1,1,1];for(let i=0;i<4;i++){const t=path.steps[i];
  if(t?.kind!=='TRANSMIT'||t.delta!==true||t.depthBefore!==depths[i]||t.depthAfter!==depths[i+1]||!unit(t.eventProbability)||t.eventProbability<=0||![t.etaIncident,t.etaTransmitted,t.radianceEtaFactor].every(v=>Number.isFinite(v)&&v>0)||!near(t.radianceEtaFactor,(t.etaIncident/t.etaTransmitted)**2)||!triple(t.segmentAttenuation,unit)||!triple(t.direction,Number.isFinite)||!near(t.direction.reduce((a,v)=>a+v*v,0),1)||!triple(t.radianceWeight,v=>Number.isFinite(v)&&v>=0))bad();
  weight=weight.map((v,k)=>v*t.segmentAttenuation[k]*t.radianceEtaFactor);if(!weight.every((v,k)=>near(v,t.radianceWeight[k])))bad();
 }
 for(let k=0;k<3;k++)if(!near(weight[k],path.radianceWeight[k])||!near(path.radianceWeight[k],path.expectedRadianceWeight[k])||!near(path.radianceWeight[k],[.25,.64,1][k]))bad();
 if(variant==='THIN_SHEET')admitSheetMixProof(report,bad);else if(report.closureMixProof!==undefined)bad();
 return report;
}
export function createOpticalDiagnosticPanel({document,state,invoke,refresh,clipboard}){
 const panel=document.createElement('section');panel.dataset.materialOpticalDiagnostic='';
 const make=(tag,label,cls)=>{const e=document.createElement(tag);if(label!==undefined)e.textContent=label;if(cls)e.className=cls;return e;};
 panel.append(make('h3','OPTICAL REFERENCE · MG02'),make('p','CPU reference + delta-path fixture · no scene edits · GPU: not executed.','placeholder'));
 const row=make('div',undefined,'kv'),select=make('select');select.setAttribute('aria-label','Optical diagnostic variant');
 for(const name of OPTICAL_DIAGNOSTIC_VARIANTS){const option=make('option',name);option.value=name;select.append(option);}select.value=state.variant;select.disabled=state.busy;
 select.addEventListener('change',()=>{if(state.busy)return;state.variant=select.value;state.report=null;state.error='';refresh();});
 const run=make('button',state.busy?'RUNNING…':'RUN OPTICAL REFERENCE','inspector-action');run.type='button';run.disabled=state.busy;
 run.addEventListener('click',async()=>{if(state.busy)return;const requested=state.variant;state.busy=true;state.report=null;state.error='';refresh();try{const report=await invoke('editor_dispatch',{command:{id:'scene.material_optical_diagnostic',payload:{variant:requested}}});if(state.variant!==requested)throw Error('MG02_STALE_RECEIPT');state.report=admitOpticalDiagnostic(report,requested);}catch(error){state.error=String(error);}finally{state.busy=false;refresh();}});
 row.append(select,run);panel.append(row);
 if(state.error){const el=make('p',state.error,'placeholder');el.setAttribute('role','alert');panel.append(el);}if(!state.report)return panel;
 const report=state.report,s=report.sample;
 const status=make('p',`CPU PASS · ${report.propertyCount} candidate properties · energy balance verified`,'placeholder');status.setAttribute('role','status');panel.append(status);
 const pre=make('pre',JSON.stringify({bundleIdentity:report.bundleIdentity,propertyTransport:report.propertyTransport,sample:s,expected:report.expected,events:report.events,pathProof:report.pathProof,closureMixProof:report.closureMixProof},null,2));pre.style.whiteSpace='pre-wrap';pre.style.overflowWrap='anywhere';pre.style.maxHeight='320px';pre.style.overflow='auto';panel.append(pre);
 const copy=make('button','COPY OPTICAL QA JSON','inspector-action');copy.type='button';copy.disabled=!clipboard?.writeText;copy.addEventListener('click',async()=>{try{await clipboard.writeText(JSON.stringify(report,null,2));}catch(error){state.error=String(error);refresh();}});panel.append(copy);return panel;
}
