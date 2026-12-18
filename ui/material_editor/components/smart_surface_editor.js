import {el,btn,note,statusNote,segments} from './property_controls.js';
import {surfaceDefinition,surfaceFromCarrierInput,linearToDisplayHex,srgbHexToLinear,surfacePropertyAvailability} from '../../material_definition.js';
import {selectableSurfaceProperty} from '../../material_optical_profile.js';
import {editMaterialDefinition,normalizePreviewMaterial} from '../../preview_materials.js';
import {isCompositionMaterial} from '../../material_composition.js';
import {createOpticalGesture} from '../../material_live_edit.js';
import {bindNumericLabelScrub} from '../../scrub_fields.js';

// Presentation only: canonical property IDs, defaults, provenance and admission
// remain native. No inferred physical domains or new material types.
const primary={Base:['base_color','base_metalness'],Specular:['specular_roughness','specular_ior']};
const labels={base_color:'Color',base_metalness:'Metalness',base_diffuse_roughness:'Diffuse roughness',specular_roughness_anisotropy:'Anisotropy',coat_roughness_anisotropy:'Anisotropy',specular_ior:'IOR',coat_ior:'IOR',thin_film_ior:'IOR',transmission_scatter_anisotropy:'Scatter anisotropy',subsurface_scatter_anisotropy:'Scatter anisotropy',transmission_dispersion_abbe_number:'Abbe number',geometry_thin_walled:'Thin walled',geometry_coat_normal:'Coat normal',geometry_coat_tangent:'Coat tangent'};
const labelOf=d=>labels[d.id]??d.id.replace(/^(base|specular|transmission|subsurface|coat|fuzz|emission|thin_film|geometry)_/,'').replaceAll('_',' ').replace(/^./,x=>x.toUpperCase());
const unitOf=d=>d.unit==='1'||d.unit==='linear-srgb'?'':d.unit==='um'?'µm':d.unit==='cd/m2'?'cd/m²':d.unit;
const modeIcons={AUTO:'live',ON:'apply',OFF:'eyeOff'};
const defaultOpen=()=>new Set(['Base','Specular']);
const displayLocal=v=>Array.isArray(v)?v.map(x=>Number(x.toPrecision(5))).join(' / '):v&&typeof v==='object'?v.value?displayLocal(v.value):v.context??'Context':typeof v==='number'?String(Number(v.toPrecision(6))):String(v);
const rateLabel=rate=>rate==='F'?'Field · Fixed':rate==='D'?'Field · Dynamic':'Field · rate unavailable';
export function createSurfaceViewState(){return {open:defaultOpen(),advanced:new Set(),details:new Set(),availability:new Map(),filter:'',diagnostics:false};}

// The native graph reader is read-only and optional for standalone/local
// materials. A failed graph read never masquerades as an effective receipt.
export function graphSurfaceInspect(invoke,getProject,materialId){return async (profile,{emissionReference=false,emissionLayer=null}={})=>{
 const p=getProject?.();const direct=[...(p?.generatorSources?.connections??[]),...(p?.textureDrafts?.bindings??[])].some(c=>c.materialId===materialId&&['base_color','base_metalness','specular_roughness','coat_weight','geometry_normal','emission_color'].includes(c.input));if(!p||!isCompositionMaterial(p.materialComposition,materialId)&&!direct)return invoke('rw_smart_surface_inspect',{profile,...(emissionLayer?{emissionLayer}:{})});
 try{const project={...p,userMaterials:p.userMaterials.map(m=>m.id===materialId?normalizePreviewMaterial(editMaterialDefinition(m,{surface:profile})):m)};
  return await invoke('rw_smart_surface_graph_inspect',{project,materialId,...(emissionReference?{emissionReference:true}:{}),...(emissionLayer?{emissionLayer}:{})});
 }catch(e){const local=await invoke('rw_smart_surface_inspect',{profile});
  // The fallback describes authored locals only, never the effective graph.
  const surface={...local.surface,properties:{...local.surface.properties}};delete surface.effectiveIdentity;delete surface.properties.identity;
  return {...local,surface,physicalEmission:{diagnostic:'Graph emission readout unavailable'},layeredEmission:{diagnostic:'Graph layered emission readout unavailable'},graphDiagnostic:String(e)};}

};}

// Native-backed draft inspector; connected values and hardware are not evaluated
// by the local receipt. View state is kept separate from the authored Surface.
export function surfaceEditor(m,commit,report,connected,invoke,{view=createSurfaceViewState(),onFilter=()=>{},onExpand=()=>{},gesture=null,isCurrent=()=>true,preview=()=>{},cancelPreview=()=>{},inspectProfile=null,onReceipt=()=>{}}={}){
 const readOnly=m.id.startsWith('builtin:');
 const box=el('section','rw-surface-editor'),body=el('div','rw-surface-body'),status=statusNote('Reading native registry…');
 let layerOptions={viewCosine:1,referenceWhiteCdM2:1000},layerExpanded=false;
 const initial=surfaceDefinition(m.surface??(m.opticalProfile?.contract==='rw.pbr.surface/2'?m.opticalProfile:surfaceFromCarrierInput(m)));let draft=structuredClone(initial),committed=structuredClone(initial),ticket=0,receipt=null,pending=false,interacting=false,requested=null,inFlight=false,timer=null,gestureToken=null;
 const liveGesture=gesture??createOpticalGesture({preview,commit,cancel:cancelPreview});
 const current=()=>box.isConnected&&isCurrent();
 const head=el('div','rw-surface-toolbar'),title=el('strong','rw-surface-title','RW_PBR Surface');head.append(title);
 const diagnostic=btn('Surface diagnostics',()=>{view.diagnostics=!view.diagnostics;showStatus();},false,'inspect');
 const reset=btn('Discard uncommitted changes',()=>cancelEdit(),true,'undo');
 const retry=btn('Retry graph readout',()=>requestInspect('read'),false,'refresh');retry.hidden=true;
 const draftState=el('span','rw-surface-readonly');head.append(draftState,diagnostic,retry);if(!readOnly)head.append(reset);else draftState.textContent='Read-only';
 const tools=el('div','mp-tools rw-surface-search'),search=el('input');search.type='search';search.placeholder='Filter properties…';search.value=view.filter;search.setAttribute('aria-label','Filter properties');
 search.addEventListener('input',()=>{view.filter=search.value;redraw();onFilter(view.filter);});
 const expand=all=>{view.open=new Set(all&&receipt?receipt.registry.entries.map(e=>e.descriptor.group):[]);if(all&&receipt?.auxiliaryExecution?.length)view.open.add('Auxiliary execution');view.advanced=new Set(all?['Base','Specular']:[]);redraw();onExpand(all);};
 tools.append(search,btn('Expand all groups',()=>expand(true),false,'list'),btn('Collapse all groups',()=>expand(false),false,'right'));
 status.classList.add('rw-surface-status');box.append(head,tools,status,body);
 const dirty=()=>JSON.stringify(draft)!==JSON.stringify(committed);
 function showStatus(){if(!readOnly)draftState.textContent=pending?'Checking…':status.classList.contains('error')?'Check values':dirty()?'Uncommitted':'';diagnostic.setAttribute('aria-expanded',String(view.diagnostics));diagnostic.classList.toggle('active',view.diagnostics);status.hidden=!view.diagnostics&&(interacting||!!receipt&&!status.classList.contains('error')&&!receipt.graphDiagnostic&&!receipt.graphValueDiagnostic);reset.disabled=!dirty();retry.hidden=!receipt?.graphDiagnostic&&!receipt?.graphValueDiagnostic;retry.disabled=pending||interacting;}
 function startGesture(){if(gestureToken===null||!liveGesture.active)gestureToken=liveGesture.begin('surface',committed,current);}
 function cancelGesture(){if(gestureToken!==null){liveGesture.cancel(gestureToken);gestureToken=null;}}
 function cancelEdit(){ticket++;requested=null;if(timer!==null){clearTimeout(timer);timer=null;}interacting=false;cancelGesture();draft=structuredClone(committed);requestInspect('read');}
 function update(k,v,final=true){if(readOnly||!current())return;startGesture();if(v===undefined)delete draft.properties[k];else draft.properties[k]=v;interacting=!final;requestInspect(final?'commit':'preview');}
 function propertyModeUpdate(key,v){if(readOnly||!current())return;startGesture();draft.groupModes['property:'+key]=v;interacting=false;requestInspect('commit');}
 function modeUpdate(name,v){if(readOnly||!current())return;startGesture();draft.groupModes[name]=v;if(v==='ON')view.open.add(name);interacting=false;requestInspect('commit');}
 // One native request in flight; latest snapshot wins. Never replace a live
 // range/color/scrub DOM node before its gesture has ended. The authoritative
 // Host still performs full candidate admission at the single final commit.
 function requestInspect(kind){const t=++ticket;requested={t,kind,profile:structuredClone(draft),emissionLayer:kind==='emissionLayer'?{...layerOptions}:null};pending=true;status.textContent='Checking native resolver…';status.classList.remove('error');showStatus();if(kind==='preview'){if(!inFlight&&timer===null)timer=setTimeout(()=>{timer=null;void drain();},80);}else{if(timer!==null){clearTimeout(timer);timer=null;}void drain();}}
 async function drain(){if(inFlight||!requested||!current())return;const q=requested;requested=null;inFlight=true;
  try{const profile=surfaceDefinition(q.profile);if(!invoke&&!inspectProfile)throw Error('SMART_NATIVE_INSPECT_UNAVAILABLE');const r=await (inspectProfile&&q.kind!=='preview'?inspectProfile(profile,{emissionReference:q.kind==='emissionReference',emissionLayer:q.emissionLayer}):invoke('rw_smart_surface_inspect',{profile,...(q.emissionLayer?{emissionLayer:q.emissionLayer}:{})}));if(q.t!==ticket||!current())return;
   if(r.schema!=='rw.smartSurface.inspect/1')throw Error('SMART_INSPECT_SCHEMA');
   if(q.kind!=='preview')receipt=r;if(q.kind==='read')onReceipt(r,profile);pending=false;status.textContent=r.admission.admitted?`Local ${r.admission.target} admission: PASS (not GPU qualification) · ${r.surface.effective.length} resolved · ${r.surface.properties.entries.length} sparse exported. Connected sources and geometry are validated separately.`:String(r.admission.diagnostic??'Surface not admitted');if(r.graphScope)status.textContent+=` · Graph ${r.graphScope==='UNIFORM_READOUT'?'Uniform readout':r.graphScope==='TYPED_READOUT'?'Typed U/F/D readout':'partial readout'}; not graph/GPU admission.`;if(r.graphReadbackPath==='DIRECT_IMAGE_SOURCE_GRAPH')status.textContent+=' · Direct image source readback; ordinary fixed-map renderer unchanged.';if(r.unusedBundleEntries?.length)status.textContent+=' · Auxiliary Bundle: '+r.unusedBundleEntries.join(', ');if(r.graphDiagnostic)status.textContent+=' · Graph readout unavailable: '+r.graphDiagnostic;if(r.graphValueDiagnostic)status.textContent+=' · Graph value readback: '+r.graphValueDiagnostic;status.classList.toggle('error',!r.admission.admitted||!!r.graphDiagnostic||!!r.graphValueDiagnostic);
   if(q.kind!=='preview')for(const [name,g] of Object.entries(r.surface.groups)){const available=g.available&&g.mode!=='OFF';if(available&&!view.availability.get(name))view.open.add(name);view.availability.set(name,available);}
   if(!r.admission.admitted){cancelGesture();if(!interacting)redraw();showStatus();return;}
   if(q.kind==='preview'&&dirty()){startGesture();liveGesture.update('surface',profile,gestureToken);}
   if(q.kind==='commit'&&dirty()){startGesture();const token=gestureToken;gestureToken=null;if(liveGesture.finish('surface',profile,token))committed=structuredClone(profile);}
   else if(q.kind==='commit')cancelGesture();
   if(!interacting&&current())redraw();showStatus();
  }catch(e){if(q.t===ticket&&current()){pending=false;cancelGesture();status.textContent=String(e);status.classList.add('error');status.hidden=false;showStatus();}}
  finally{inFlight=false;if(requested&&current()){if(requested.kind==='preview'){if(timer===null)timer=setTimeout(()=>{timer=null;void drain();},80);}else void drain();}}
 }
 function redraw(){if(!receipt)return;const focused=document.activeElement,focusKey=box.contains(focused)?focused?.dataset?.surfaceFocus:null,uncommitted=focusKey&&focused.dataset.editing==='true'?focused.value:undefined;draw(receipt);if(focusKey){const next=Array.from(body.querySelectorAll('[data-surface-focus]')).find(n=>n.dataset.surfaceFocus===focusKey);if(next&&!next.disabled){if(uncommitted!==undefined){next.value=uncommitted;next.dataset.editing='true';}next.focus({preventScroll:true});}}}
 function groupHead(name,open,toggle){const b=btn(name,toggle,false,open?'chevron':'right');b.className='rw-surface-disclosure';b.append(el('span','',name));b.setAttribute('aria-expanded',String(open));b.dataset.surfaceFocus='group:'+name;return b;}
 function draw(r){body.replaceChildren();const groups=new Map(),rows=new Map(r.surface.effective.map(e=>[e.semantic,e]));const q=view.filter.trim().toLowerCase();
  for(const e of r.registry.entries){const d=e.descriptor;if(d.group==='Auxiliary')continue;if(q&&!`${d.group} ${labelOf(d)} ${d.id} ${d.unit}`.toLowerCase().includes(q))continue;if(!groups.has(d.group))groups.set(d.group,[]);groups.get(d.group).push(e);}
  const aux=(r.auxiliaryExecution??[]).filter(a=>!q||`${a.semantic} ${a.provenance} ${a.executionRoute??''}`.toLowerCase().includes(q));
  if(!groups.size&&!aux.length){body.append(note('No matching properties'));return;}
  for(const [name,entries] of groups){const g=el('section','rw-surface-group'),bar=el('div','rw-surface-group-head'),group=r.surface.groups[name];const open=!!q||view.open.has(name);
   const toggle=()=>{if(q)return;if(open)view.open.delete(name);else view.open.add(name);redraw();};bar.append(groupHead(name,open,toggle));
   if(group){const modes=el('div','rw-surface-modes');modes.setAttribute('role','group');modes.setAttribute('aria-label',name+' activation');
    const mode=el('span','rw-surface-mode-text',group.mode==='AUTO'?(group.available?'AUTO · active':'AUTO · idle'):group.mode);mode.dataset.active=String(group.mode!=='OFF'&&(group.mode==='ON'||group.available));mode.title=group.mode==='OFF'?'Disabled · authored values retained':group.featureMayBeActive===null?'Graph weight not read back':group.featureMayBeActive?'Potential physical contribution':'Zero physical weight';modes.append(mode);
    for(const v of ['AUTO','ON','OFF']){const b=btn(`${name}: ${v}`,()=>modeUpdate(name,v),readOnly,modeIcons[v]);b.setAttribute('aria-pressed',String(group.mode===v));b.classList.toggle('active',group.mode===v);b.dataset.surfaceFocus=name+':'+v;modes.append(b);}bar.append(modes);
   }g.append(bar);body.append(g);if(!open)continue;
   const main=primary[name];const basic=main&&!q?entries.filter(e=>main.includes(e.descriptor.id)):entries;const extra=main&&!q?entries.filter(e=>!main.includes(e.descriptor.id)):[];
   for(const e of basic)g.append(field(e,rows.get(e.descriptor.id)));
   if(name==='Emission'&&!q&&group?.mode!=='OFF'&&(group?.available||group?.featureMayBeActive||r.physicalEmission?.requiresReference)){
    const edf=r.physicalEmission;const section=el('div','rw-surface-field');section.append(note('Physical EDF · before Coat / Fuzz · CPU reference'));
    if(edf?.schema==='rw.physicalEmissionReference/1'&&edf.scope==='UNLAYERED_CPU_EDF'&&edf.targetAdmission==='UNQUALIFIED'&&edf.sceneCalibration==='UNDEFINED'&&edf.unit==='cd/m2'&&Array.isArray(edf.stats)&&edf.stats.length===4&&edf.stats.every(x=>['min','mean','max'].every(k=>Number.isFinite(x[k])&&x[k]>=0))&&Array.isArray(edf.probe?.edfRgb)&&edf.probe.edfRgb.length===3&&edf.probe.edfRgb.every(x=>Number.isFinite(x)&&x>=0)&&Number.isFinite(edf.probe.photopicY)){
     section.append(note('EDF RGB · '+displayLocal(edf.probe.edfRgb)+' cd/m²'),note('Photopic Y · '+displayLocal(edf.probe.photopicY)+' cd/m²'));
     if(edf.width>1){section.append(note(`${edf.width} × ${edf.height} · 100 × 100 mm · mip 0 for physical Fixed`));section.append(note('Y min / mean / max · '+['min','mean','max'].map(k=>displayLocal(edf.stats[3][k])).join(' / ')+' cd/m²'));}
    }else if(edf?.diagnostic){section.append(note(edf.diagnostic));}else if(edf?.requiresReference){section.append(note('Independent spatial luminance / color fields. Evaluate the selected pair.'));}
    if(inspectProfile&&(edf?.requiresReference||edf?.diagnostic||edf?.width>1))section.append(btn('Evaluate physical emission',()=>requestInspect('emissionReference'),pending||interacting||dirty(),'inspect'));
    section.append(btn(layerExpanded?'Hide outgoing EDF reference':'Outgoing EDF reference',()=>{layerExpanded=!layerExpanded;redraw();},false,layerExpanded?'chevron':'right'));
    if(layerExpanded){section.append(note('Outgoing EDF · single-pass Coat approximation (CPU). Fuzz / Thin Film not supported.'));
    const inputs=el('div','rw-surface-field');
    for(const [key,label,min,max] of [['viewCosine','View cosine to coat normal',0,1],['referenceWhiteCdM2','Reference white · cd/m²',Number.MIN_VALUE,Number.MAX_VALUE]]){
     const row=el('label','rw-surface-field');row.append(note(label));const input=el('input');input.type='number';input.step='any';input.min=String(min);input.max=String(max);input.value=String(layerOptions[key]);input.disabled=pending||interacting;input.setAttribute('aria-label',label);
     input.addEventListener('change',()=>{const v=input.valueAsNumber;if(Number.isFinite(v)&&v>=min&&v<=max){layerOptions={...layerOptions,[key]:v};redraw();}else input.value=String(layerOptions[key]);});row.append(input);inputs.append(row);
    }
    section.append(inputs,btn('Evaluate outgoing EDF',()=>requestInspect('emissionLayer'),pending||interacting||dirty(),'inspect'));
    const layer=r.layeredEmission;
    if(layer?.schema==='rw.emissionLayerReference/1'&&layer.scope==='CPU_SINGLE_PASS_COAT'&&layer.targetAdmission==='UNQUALIFIED'&&layer.sceneCalibration==='UNDEFINED'&&layer.viewCosine===layerOptions.viewCosine&&layer.referenceWhiteCdM2===layerOptions.referenceWhiteCdM2&&[layer.probe?.unlayeredRgb,layer.probe?.outgoingRgb,layer.probe?.relativeRgb].every(v=>Array.isArray(v)&&v.length===3&&v.every(x=>Number.isFinite(x)&&x>=0))&&Number.isFinite(layer.probe.photopicY)){
      section.append(note('Before coat · '+displayLocal(layer.probe.unlayeredRgb)+' cd/m²'),note('Outgoing RGB · '+displayLocal(layer.probe.outgoingRgb)+' cd/m²'),note('Outgoing Y · '+displayLocal(layer.probe.photopicY)+' cd/m²'),note('Relative to chosen white · '+displayLocal(layer.probe.relativeRgb)));
      if(layer.exitance?.unit==='lm/m2'&&layer.referencePatch?.scope==='REFERENCE_PATCH_ONLY'&&Number.isFinite(layer.exitance.mean)&&Number.isFinite(layer.referencePatch.fluxLm))section.append(note('Mean hemispherical exitance · '+displayLocal(layer.exitance.mean)+' lm/m²'),note('100 × 100 mm reference patch · '+displayLocal(layer.referencePatch.fluxLm)+' lm (not mesh flux)'));
      if(layer.width>1&&Array.isArray(layer.stats)&&layer.stats.length===4&&['min','mean','max'].every(k=>Number.isFinite(layer.stats[3][k])))section.append(note('Outgoing Y min / mean / max · '+['min','mean','max'].map(k=>displayLocal(layer.stats[3][k])).join(' / ')+' cd/m²'));
    }else if(layer?.diagnostic)section.append(note(layer.diagnostic));
    section.append(note('Reference white is not scene calibration. GPU emission transport not admitted.'));}g.append(section);
   }
   if(extra.length){const advanced=view.advanced.has(name),b=groupHead('Advanced '+name.toLowerCase(),advanced,()=>{if(advanced)view.advanced.delete(name);else view.advanced.add(name);redraw();});b.classList.add('rw-surface-advanced');const authored=extra.filter(e=>Object.hasOwn(draft.properties,e.descriptor.id)||connected instanceof Set&&(connected.has(e.descriptor.id)||connected.has('property:'+e.descriptor.id))).length;if(authored)b.append(el('span','mp-count',String(authored)));g.append(b);if(advanced)for(const e of extra)g.append(field(e,rows.get(e.descriptor.id)));}
  }
  if(aux.length){const g=el('section','rw-surface-group'),bar=el('div','rw-surface-group-head'),open=!!q||view.open.has('Auxiliary execution');bar.append(groupHead('Auxiliary execution',open,()=>{if(q)return;if(open)view.open.delete('Auxiliary execution');else view.open.add('Auxiliary execution');redraw();}));g.append(bar);body.append(g);if(open)for(const a of aux){const label=a.semantic==='rw.generator.normalTS/1'?'Normal TS':'Legacy Emission Radiance',row=el('div','rw-surface-field');row.append(note(`${label} · ${a.provenance} · ${a.executionRoute??'Unavailable'}`));if(a.source?.kind==='constant')row.append(note(displayLocal(a.source.value)));const identity=a.source?.identity??a.source?.irIdentity;if(identity){const id=note('IR · '+identity.slice(0,12));id.title=identity;row.append(id);}if(a.diagnostic)row.append(note(a.diagnostic));g.append(row);}}
 }
 function field(e,row){const d=e.descriptor,k=d.id,has=Object.hasOwn(draft.properties,k),graphKnown=!!receipt?.graphSources,auxiliary=['geometry_normal','emission_color'].includes(k)&&connected instanceof Set&&connected.has(k),
  absentDirect=graphKnown&&Array.isArray(receipt.absentDirectProperties)&&receipt.absentDirectProperties.includes(k),
  linked=graphKnown?Object.hasOwn(receipt.graphSources,k):connected instanceof Set&&((connected.has(k)&&!auxiliary)||connected.has('property:'+k)),
  selectable=e.propertyActivation??selectableSurfaceProperty(k),activation=surfacePropertyAvailability(draft,k,linked),off=activation.off||row?.provenance==='FORCED_OFF'||row?.provenance==='MASKED',unread=linked&&!off&&(row?.source?.kind==='graphValueUnavailable'||!graphKnown||!Object.hasOwn(receipt.graphSources,k)),spatial=linked&&!off&&row?.source?.kind==='ir',
  v=(linked||off)&&row?.source?.kind==='constant'?row.source.value:has&&(!selectable||activation.mode!=='AUTO')?draft.properties[k]:e.default?.value,idle=selectable&&!activation.active&&!activation.off,blocked=readOnly||linked||off||activation.off||idle;
  const root=el('div','rw-surface-field'),line=el('div','rw-surface-row mp-row'),label=el('span','rw-surface-label',labelOf(d)),value=el('div','rw-surface-value');root.dataset.semantic=k;root.dataset.activation=activation.off?'off':idle?'idle':'active';label.title=`${k} · ${d.unit} · ${e.ratePolicy} · ${linked?`${row.provenance??'Connected'}${unread?' · value unavailable':''}`:row.provenance}`;line.append(label,value);root.append(line);
  if(selectable){const modes=el('div','rw-surface-property-modes');modes.setAttribute('role','group');modes.setAttribute('aria-label',`${d.group} ${labelOf(d)} activation`);const state=el('span','rw-surface-mode-text',activation.mode==='AUTO'?(activation.active?'AUTO · active':'AUTO · idle'):activation.mode);state.dataset.active=String(activation.active);modes.append(state);for(const v of ['AUTO','ON','OFF']){const b=btn(`${d.group} ${labelOf(d)}: ${v}`,()=>propertyModeUpdate(k,v),readOnly,modeIcons[v]);b.setAttribute('aria-pressed',String(activation.mode===v));b.classList.toggle('active',activation.mode===v);b.dataset.surfaceFocus=k+':mode:'+v;modes.append(b);}root.append(modes);}
  const set=(x,final=true)=>update(k,x,final),scalar=typeof v==='number',bounded=d.kind==='unit'||d.kind==='signed',min=d.kind==='signed'?-1:0,max=bounded?1:undefined;
  const num=(val,on,name,axis=null,disabled=blocked)=>{const n=el('input','rw-surface-number');n.type='number';n.step='any';n.value=String(val);n.disabled=disabled;n.setAttribute('aria-label',`${d.group} ${labelOf(d)}${name?' '+name:''}${unitOf(d)?' · '+unitOf(d):''}`);n.dataset.surfaceFocus=k+':'+(name||'value');
   let cancelled=false;n.addEventListener('input',()=>{cancelled=false;n.dataset.editing='true';if(n.value!==''&&Number.isFinite(Number(n.value)))on(Number(n.value),false);});n.addEventListener('change',()=>{delete n.dataset.editing;if(cancelled){cancelled=false;return;}if(n.value!==''&&Number.isFinite(Number(n.value)))on(Number(n.value));else{n.value=String(val);cancelEdit();}});n.addEventListener('keydown',ev=>{if(ev.key==='Enter'){ev.preventDefault();n.blur();}else if(ev.key==='Escape'){ev.stopPropagation();cancelled=true;delete n.dataset.editing;n.value=String(val);cancelEdit();n.blur();}});if(axis)bindNumericLabelScrub(axis,n,{step:.01,onPreview:x=>on(x,false),onCommit:x=>on(x,true),onCancel:()=>cancelEdit()});return n;};
  const moreOpen=view.details.has(k);
  if(unread){value.append(el('span','rw-surface-summary','Graph · value not read back'));}
  else if(spatial){const n=el('span','rw-surface-summary',rateLabel(row.rate));n.title=row.source.identity??'';value.append(n);}
  else if(off||activation.off){value.append(el('span','rw-surface-summary',row.provenance==='FORCED_OFF'?'OFF · effective 0':'OFF · masked'));}
  else if(d.kind==='boolean'){const s=segments(['OFF','ON'],v?'ON':'OFF',x=>set(x==='ON'),blocked);s.setAttribute('role','group');s.setAttribute('aria-label',`${d.group} ${labelOf(d)}`);value.append(s);}
  else if(d.kind==='direction'){value.append(el('span','rw-surface-summary',v?.value?'Explicit XYZ':e.default?.query??'Context'));}
  else if(Array.isArray(v)){const isColor=d.unit==='linear-srgb'&&k!=='transmission_scatter';if(isColor){const c=el('input','rw-surface-swatch');c.type='color';c.value=linearToDisplayHex(v.map(x=>Math.max(0,Math.min(1,x))));c.disabled=blocked;c.setAttribute('aria-label',`${d.group} ${labelOf(d)} color`);c.dataset.surfaceFocus=k+':color';const hex=el('span','rw-surface-summary',c.value.toUpperCase());c.addEventListener('input',()=>{hex.textContent=c.value.toUpperCase();set(srgbHexToLinear(c.value),false);});c.addEventListener('change',()=>set(srgbHexToLinear(c.value)));value.append(c,hex);}else value.append(el('span','rw-surface-summary',v.map(x=>Number(x.toPrecision(4))).join(' / ')));}
  else if(scalar){const n=num(v,set,'');if(bounded){n.min=String(min);n.max=String(max);const range=el('input');range.type='range';range.min=String(min);range.max=String(max);range.step='.001';range.value=String(v);range.disabled=blocked;range.setAttribute('aria-label',`${d.group} ${labelOf(d)} slider`);range.dataset.surfaceFocus=k+':slider';let cancelled=false;range.addEventListener('pointerdown',()=>{cancelled=false;});range.addEventListener('input',()=>{if(cancelled)return;n.value=range.value;set(Number(range.value),false);});range.addEventListener('change',()=>{if(!cancelled)set(Number(range.value));});const cancelRange=()=>{cancelled=true;range.value=String(v);n.value=String(v);cancelEdit();};range.addEventListener('pointercancel',cancelRange);range.addEventListener('keydown',ev=>{if(ev.key==='Escape'){ev.preventDefault();ev.stopPropagation();cancelRange();}else cancelled=false;});n.addEventListener('input',()=>{if(n.value!==''&&Number.isFinite(Number(n.value)))range.value=n.value;});value.append(range);}
   value.append(n);if(unitOf(d))value.append(el('span','rw-surface-unit',unitOf(d)));if(!blocked)bindNumericLabelScrub(label,n,{step:bounded?.01:d.unit==='mm'?.1:.01,min:bounded?min:undefined,max:bounded?max:undefined,onCommit:x=>set(x),onPreview:x=>{const r=value.querySelector('input[type=range]');if(r)r.value=String(x);set(x,false);},onCancel:()=>cancelEdit()});
  }
  if(absentDirect){const mark=el('span','rw-surface-linked','Split outlet absent');mark.title='Connection retained · no value provided · '+(row?.provenance??'receiver fallback');value.append(mark);}
  if(linked){const mark=el('span','rw-surface-linked',off?'Link retained':'Linked');mark.title=graphKnown?`${row.provenance} · ${unread?'value not read back':'native graph receipt'}`:'Connected source is not evaluated here; local value retained';value.append(mark);}
  const reset=btn(`${d.group} ${labelOf(d)}: use receiver default`,()=>update(k,undefined),!has||blocked,'reset');reset.classList.add('rw-surface-icon');reset.dataset.surfaceFocus=k+':reset';line.append(reset);
  const more=btn(`${d.group} ${labelOf(d)} details`,()=>{if(moreOpen)view.details.delete(k);else view.details.add(k);redraw();},false,moreOpen?'chevron':'right');more.classList.add('rw-surface-icon');more.setAttribute('aria-expanded',String(moreOpen));more.dataset.surfaceFocus=k+':details';line.append(more);
  if(moreOpen){const detail=el('div','rw-surface-detail');if(!unread&&!spatial&&!off&&(Array.isArray(v)||d.kind==='direction'&&v?.value)){const a=Array.isArray(v)?v:v.value;const axes=Array.isArray(v)?(d.unit==='linear-srgb'?'RGB':'XYZ'):'XYZ';const vector=el('div','rw-surface-vector');for(let i=0;i<3;i++){const part=el('div','rw-surface-component'),axis=el('span','',axes[i]);part.append(axis,num(a[i],(x,final)=>{const prev=draft.properties[k];const b=[...(Array.isArray(prev)?prev:prev?.value??a)];b[i]=x;if(Array.isArray(v))set(b,final);else{const len=Math.hypot(...b);if(len>0)set({frame:d.frame,value:b.map(y=>y/len)},final);}},axes[i],blocked?null:axis));vector.append(part);}detail.append(vector);}
   else if(!unread&&!spatial&&!off&&d.kind==='direction')detail.append(btn('Set explicit direction',()=>set({frame:d.frame,value:d.id.includes('tangent')?[1,0,0]:[0,0,1]}),blocked,'edit'));
   detail.append(note(`${k} · ${d.unit} · ${e.ratePolicy} · ${linked?`${row.provenance} · local value retained${unread?' · value not read back':''}`:row.provenance}${row.provenance==='FORCED_OFF'?' · effective weight 0':row.provenance==='MASKED'?' · masked by group':''}`));
   if(linked||off||idle&&has){const retained=has?draft.properties[k]:e.default?.value;detail.append(note('Retained local · '+(has?displayLocal(retained):'receiver default')));if(has&&!readOnly&&!idle&&!off)detail.append(btn('Reset retained local',()=>update(k,undefined),false,'reset'));

   }
   if(e.carrier){const c=e.carrier;detail.append(note('Preparation · '+c.preparationRates.join(' / ')+(c.sampledDomain?' · sampled domain '+c.sampledDomain:'')));if(c.restriction)detail.append(note(c.restriction.replaceAll('_',' ').toLowerCase()));if(c.physicalFixedCandidate?.scope==='NATIVE_EXPLICIT_RANGE_ONLY'&&c.physicalFixedCandidate.targetAdmission==='UNQUALIFIED'){const p=c.physicalFixedCandidate;detail.append(note(`Physical Fixed candidate · ${p.format} · ${p.unit} · 2D physical reference available for selected compatible field; explicit range · target admission separate`));}}
   if(row?.source?.physicalRange){const p=row.source.physicalRange;const lanes=p.semantic==='emission_color'?3:1;const endpoint=v=>Array.isArray(v)?v.slice(0,lanes).map(x=>Number(x.toPrecision(6))).join(' / '):String(v);detail.append(note(`Physical range · ${endpoint(p.start)} → ${endpoint(p.end)} · ${p.unit}`));}
   if(row?.executionRoute)detail.append(note('Execution · '+row.executionRoute));
   if(row?.transportScope)detail.append(note(({ORDINARY_SPATIAL_ROUTE:'Ordinary spatial route · target admission separate',TARGET_NEUTRAL_ONLY:'Target-neutral preparation only',PHYSICAL_FIXED_ORDINARY_CANDIDATE:'Physical FP32 Fixed · ordinary target candidate',PHYSICAL_DYNAMIC_ORDINARY_CANDIDATE:'Physical Dynamic · ordinary target candidate',PHYSICAL_FIXED_REFERENCE:'Physical FP32 Fixed · target admission separate',PHYSICAL_POST_SAMPLE_REFERENCE:'Physical post-sample · CPU reference only',SHADING_CONTEXT_REQUIRED:'Shading context required',UNIFORM_PROFILE_REQUIRED:'Uniform target profile required',UNAVAILABLE:'Transport unavailable'})[row.transportScope]??'Transport scope unavailable'));
   if(row?.executionClosure){const closure=row.executionClosure;detail.append(note(`Sealed closure · ${closure.reachableRecords} records · ${closure.sources.length} sources`));for(const src of closure.sources){const source=note(`${src.output}${src.projection?' / '+src.projection:''} · revision ${src.revision}`);source.title=`${src.scope} · ${src.libraryUid??''} · ${src.resourceUid} · ${src.generation}`;detail.append(source);}}
   if(spatial){detail.append(note(rateLabel(row.rate)+' · native planned source, not a sampled value or target admission'));if(row.source.identity){const id=note('IR · '+row.source.identity.slice(0,12));id.title=row.source.identity;detail.append(id);}}
   if(unread&&receipt?.graphPropertyDiagnostics?.[k])detail.append(note(receipt.graphPropertyDiagnostics[k]));
   if(auxiliary)detail.append(note(k==='geometry_normal'?'NormalTS binding is separate from the canonical world direction.':'Legacy emission binding is separate from physical emission color.'));
   root.append(detail);
  }
  return root;
 }
 queueMicrotask(()=>requestInspect('read'));return box;
}
