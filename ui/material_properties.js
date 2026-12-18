/** MAT-1F: reusable property registry and UI. No project authority, no shader claims. */
import {opticalProfileEditor} from "./material_editor/components/optical_profile_editor.js";
import {createSurfaceViewState,graphSurfaceInspect} from "./material_editor/components/smart_surface_editor.js";
import {wireTextureScalar,repeatSliderScale} from './material_texture_live.js';
import {createMappingControls} from './material_mapping_controls.js';
import {scrubValue} from './scrub_fields.js';
import {compactHelp} from './graph_ui/compact_property.js';
import {el,btn,note,img,segments,labelled,PROPERTY_ICONS} from './material_editor/components/property_controls.js';
import {VALUE_TRANSFORM_INPUTS,identityValueTransform,repeatVOf} from './material_texture_drafts.js';
import {openTextureImport} from './material_editor/components/texture_import_dialog.js';
import {closeEditorDialog} from './material_editor/components/editor_dialog.js';
import {createWorkspaceTexturePicker} from './material_editor/components/workspace_texture_picker.js';
import {createTextureBindingActions} from './material_editor/texture_binding_actions.js';
import {BEAUTY_MAP_INPUTS,PROGRESSIVE_MAP_INPUTS} from './renderer/native_base_color_input.js';
import {PROPERTY_GROUPS,isScalarMap,compatibleAssets} from './material_editor/property_registry.js';
export {PROPERTY_GROUPS,MAP_INPUTS,isScalarMap,mapEncoding,compatibleAssets} from './material_editor/property_registry.js';
function number(value,min,max,step,label,disabled=false){const n=el('input');n.type='number';n.value=value;n.min=min;n.max=max;n.step=step;n.disabled=disabled;n.setAttribute('aria-label',label);return n;}
export function createMaterialProperties(host,{current,drafts,remote,commit,preview,gesture,invoke,report,guard,changeTexture,revealTexture=()=>{},generatorSources=()=>null,revealGenerator=()=>{},previewPublished=()=>false,graphProject=()=>null,onSurfaceReceipt=()=>{}}){
 let lastMaterialId=null,clipboard=null,publishedPicker=null,closePropertyContext=null;const unlockedAxes=new Set();const state={groups:new Set(['BASE','SPECULAR','NORMAL / BUMP']),expanded:new Set(),filter:'',picker:null,bindingsOpen:false,surfaceView:createSurfaceViewState()};
 const safe=fn=>{try{fn()}catch(e){report(String(e),true)}};
 const {attach,bindDrop}=createTextureBindingActions({guard,report,changeTexture,onAttach:p=>{state.picker=null;state.expanded.add(p.id);}});
 function disposePicker(){closePropertyContext?.(false);closeEditorDialog(host);publishedPicker?.dispose();publishedPicker=null;}
 function draw(){disposePicker();gesture?.cancel();const scroll=host.scrollTop;host.replaceChildren();const m=current();if(!m)return;if(m.id!==lastMaterialId){state.picker=null;state.bindingsOpen=false;state.surfaceView=createSurfaceViewState();state.filter='';lastMaterialId=m.id;}drawParam(m);host.scrollTop=scroll;}
 function revealInput(input,{picker=false}={}){const group=PROPERTY_GROUPS.find(([,ps])=>ps.some(p=>p.id===input));if(!group)return false;state.filter='';state.surfaceView.filter='';state.bindingsOpen=true;state.groups.add(group[0]);state.expanded.add(input);state.picker=picker?input:null;draw();host.querySelector(`[data-input="${input}"]`)?.scrollIntoView?.({block:'nearest'});return true;}
 function refresh(){draw();}
 function drawParam(m){
  const name=el('input');name.value=m.name;name.maxLength=64;name.setAttribute('aria-label','Material name');name.disabled=m.id.startsWith('builtin:');name.addEventListener('change',()=>commit({name:name.value}));host.append(labelled('Name',name));
  const connected=new Set([...(drafts()?.bindings??[]),...(generatorSources()?.connections??[])].filter(b=>b.materialId===m.id).map(b=>b.input));
  for(const e of graphProject()?.materialComposition?.edges??[])if(e.to.node==='material/'+m.id)connected.add(e.to.port);
  const groups=el('div','mp-groups'),bindings=el('section','rw-surface-binding-section');
  const bindingHead=btn('Texture & generator bindings',()=>{state.bindingsOpen=!state.bindingsOpen;syncBindings();},false,'right');bindingHead.className='rw-surface-disclosure';
  function syncBindings(){bindingHead.innerHTML=`<svg viewBox="0 0 24 24" aria-hidden="true">${PROPERTY_ICONS[state.bindingsOpen?'chevron':'right']}</svg>`;bindingHead.append(el('span','','Texture & generator bindings'));if(connected.size)bindingHead.append(el('span','mp-count',String(connected.size)));bindingHead.setAttribute('aria-expanded',String(state.bindingsOpen));groups.hidden=!state.bindingsOpen;if(state.bindingsOpen)renderGroups(m,groups);else disposePicker();}
  bindings.append(bindingHead,groups);
  host.append(opticalProfileEditor(m,commit,report,connected,invoke,{view:state.surfaceView,gesture,isCurrent:guard(),onReceipt:onSurfaceReceipt,inspectProfile:invoke?graphSurfaceInspect(invoke,graphProject,m.id):null,onFilter:q=>{state.filter=q;if(q.trim()&&state.bindingsOpen)for(const [n] of PROPERTY_GROUPS)state.groups.add(n);if(!m.opticalProfile)syncBindings();},onExpand:all=>{state.bindingsOpen=all;state.groups=new Set(all?PROPERTY_GROUPS.map(([n])=>n):[]);if(!m.opticalProfile)syncBindings();}}));
  if(!m.opticalProfile){host.append(bindings);syncBindings();}
  host.append(compactHelp('Material capabilities','One RW_PBR Surface · current six binding slots for Standard Beauty / Preview / Progressive / Interactive / RR / FINAL. Physical Emission and general U/F/D lowering pending. Local values update live; one commit per completed gesture; connected sources and geometry are validated separately.'));
 }
 function renderGroups(m,groups){disposePicker();gesture?.cancel();groups.replaceChildren();const d=drafts(),q=state.filter.trim().toLowerCase();for(const [name,all] of PROPERTY_GROUPS){const props=all.filter(p=>p.map&&(!q||`${name} ${p.label} ${p.id}`.toLowerCase().includes(q)));if(!props.length)continue;const open=state.groups.has(name),g=el('section','mp-group'),head=btn(name,()=>{if(state.groups.has(name))state.groups.delete(name);else state.groups.add(name);renderGroups(m,groups)},false,open?'chevron':'right');head.className='mp-group-title';head.setAttribute('aria-expanded',String(open));head.append(el('span','',name),el('span','mp-rule'));const count=d.bindings.filter(b=>b.materialId===m.id&&all.some(p=>p.id===b.input)).length;if(count)head.append(el('span','mp-count',String(count)));g.append(head);if(open)for(const p of props)renderRow(g,m,p,d);groups.append(g);}}
 function renderRow(g,m,p,d){const binding=d.bindings.find(b=>b.materialId===m.id&&b.input===p.id),asset=d.assets.find(a=>a.id===binding?.assetId);const row=el('div','mp-row');row.dataset.input=p.id;const label=el('span','mp-label',p.label);label.title=p.id;row.append(label);const value=m[p.key]??(p.key==='emissionColor'?m.color:p.value),active=!!p.key&&!m.surface;const live=generatorSources()?.connections.find(c=>c.materialId===m.id&&c.input===p.id); if(!active){label.title=p.id+(m.surface?' · edit local value in RW_PBR Surface':' · physical evaluation pending');label.classList.add('mp-inactive');}
  if(m.surface){row.classList.add('rw-surface-binding-row');row.append(el('span','rw-surface-binding-source',live?'Generator':asset?'Texture':'Unassigned'));}
  else if(p.type==='scalar'){const input=el('input');input.type='range';input.min=p.min;input.max=p.max;input.step=p.step;input.value=value;input.disabled=!active;input.setAttribute('aria-label',p.label);const n=number(value,p.min,p.max,p.step,p.label+' value',!active);
   if(active){let owner=null,scrub=null,rangeCancelled=false;const valid=()=>n.value!==''&&n.checkValidity();const sync=v=>{input.value=String(v);n.value=String(v)};
    const begin=source=>{if(owner===source&&gesture.active)return;owner=source;gesture.begin(p.key,value,guard());};
    const update=v=>{sync(v);gesture.update(p.key,v);};
    const abort=()=>{owner=null;scrub=null;gesture.cancel();sync(value);};
    const finish=v=>{const was=owner;owner=null;scrub=null;if(was)gesture.finish(p.key,v);};
    input.addEventListener('pointerdown',()=>{rangeCancelled=false;});
    input.addEventListener('keydown',e=>{if(e.key!=='Escape')rangeCancelled=false;});
    input.addEventListener('input',()=>{if(rangeCancelled){sync(value);return;}begin(input);update(Number(input.value));});
    input.addEventListener('change',()=>{if(owner===input)finish(Number(input.value));});
    input.addEventListener('pointercancel',()=>{rangeCancelled=true;abort();});input.addEventListener('blur',()=>{if(owner===input)abort();});
    n.addEventListener('input',()=>{begin(n);if(valid()){input.value=n.value;gesture.update(p.key,Number(n.value));}});
    n.addEventListener('change',()=>{if(owner===n){if(valid())finish(Number(n.value));else abort();}});
    n.addEventListener('blur',()=>{if(owner===n){if(valid())finish(Number(n.value));else abort();}});
    n.addEventListener('keydown',e=>{if(e.key==='Enter'){e.preventDefault();if(owner===n){if(valid())finish(Number(n.value));else abort();}}});
    for(const control of [input,n,label])control.addEventListener('keydown',e=>{if(e.key==='Escape'&&owner){e.preventDefault();e.stopPropagation();if(owner===input)rangeCancelled=true;abort();}});
    label.style.cursor='ew-resize';label.tabIndex=0;label.title+=' · Drag to scrub; Shift fine, Ctrl coarse';
    label.addEventListener('pointerdown',e=>{if(e.button!==0)return;e.preventDefault();label.focus();begin(label);scrub={id:e.pointerId,x:e.clientX};label.setPointerCapture(e.pointerId);});
    label.addEventListener('pointermove',e=>{if(scrub?.id!==e.pointerId)return;const v=scrubValue(value,e.clientX-scrub.x,{step:p.step,min:p.min,max:p.max,shift:e.shiftKey,ctrl:e.ctrlKey});update(v);});
    label.addEventListener('pointerup',e=>{if(scrub?.id===e.pointerId)finish(Number(n.value));});
    for(const event of ['pointercancel','lostpointercapture'])label.addEventListener(event,()=>{if(owner===label)abort();});
   }row.append(input,n);}
  else if(p.type==='color'){const c=el('input');c.type='color';c.value=value;c.disabled=!active;c.setAttribute('aria-label',p.label);let started=false,cancelled=false;
   c.addEventListener('pointerdown',()=>{cancelled=false;});
   c.addEventListener('keydown',e=>{if(e.key!=='Escape')cancelled=false;});
   c.addEventListener('input',()=>{if(cancelled)return;if(!started||!gesture.active){gesture.begin(p.key,p.key==='emissionColor'?m.emissionColor??null:value,guard());started=true;}gesture.update(p.key,c.value);});
   c.addEventListener('change',()=>{if(cancelled||!active)return;if(started){started=false;gesture.finish(p.key,c.value);}else commit({[p.key]:c.value});});
   c.addEventListener('keydown',e=>{if(e.key==='Escape'&&started){started=false;cancelled=true;gesture.cancel();c.value=value;e.stopPropagation();}});
   c.addEventListener('blur',()=>{if(started){started=false;cancelled=true;gesture.cancel();c.value=value;}});
   row.append(c,p.key==='emissionColor'?btn(m.emissionColor?'RGB':'INHERIT',()=>commit({emissionColor:m.emissionColor?null:value}),!active):el('span','mp-value',value.toUpperCase()));}
  else{const c=btn('OFF',null,true);row.append(c,el('span'));}
  const canMap=remote&&p.map&&m.id.startsWith('user:')&&!live;const slot=btn(live?'Open assigned Generator properties':asset?'Replace '+p.label+' map':'Assign '+p.label+' map',()=>{if(live){revealGenerator(live.instanceId);return;}state.picker=state.picker===p.id?null:p.id;draw()},!canMap&&!live,live?'procedural':'slot');slot.classList.add('mp-slot');if(asset){slot.replaceChildren(img(asset,invoke));slot.classList.add('assigned');}if(live){slot.classList.add('assigned');slot.title='Driven by Generator · open Generator Properties';}else if(!canMap)slot.title=p.map?'Duplicate built-in material to assign maps':'Not implemented';if(canMap)bindDrop(slot,m,p,d,binding);row.append(slot);const expanded=state.expanded.has(p.id);const more=btn(asset?(expanded?'Collapse map settings':'Expand map settings'):'Property actions · '+p.label,e=>{if(!asset){contextMenu(e);return;}if(expanded)state.expanded.delete(p.id);else state.expanded.add(p.id);draw()},!asset&&!active&&!canMap&&!live,asset?'chevron':'more');more.classList.add('mp-more');more.setAttribute('aria-expanded',String(!!asset&&expanded));row.append(more);if(!active&&!canMap)row.classList.add('mp-planned');g.append(row);
  function contextMenu(e){e.preventDefault();e.stopPropagation();if(!active&&!canMap&&!live&&!asset)return;const origin=e.currentTarget===more||e.currentTarget===slot?e.currentTarget:more;if(!asset&&more.getAttribute('aria-expanded')==='true'&&e.currentTarget===more&&e.type==='click'){closePropertyContext?.();return;}closePropertyContext?.(false);const menu=el('div','mp-inline mp-context');menu.setAttribute('role','group');menu.setAttribute('aria-label',p.label+' actions');const close=(restore=true)=>{menu.remove();if(!asset)more.setAttribute('aria-expanded','false');if(closePropertyContext===close)closePropertyContext=null;if(restore&&origin.isConnected)origin.focus();};closePropertyContext=close;if(!asset)more.setAttribute('aria-expanded','true');menu.addEventListener('keydown',event=>{if(event.key==='Escape'){event.preventDefault();event.stopPropagation();close();}});menu.append(btn('Reset to default',()=>{close();commit({[p.key]:p.key==='emissionColor'?null:p.value})},!active),btn('Copy value',()=>{clipboard={type:p.type,value};close()},!active),btn('Paste value',()=>{const v=clipboard?.value;close();commit({[p.key]:v})},!active||clipboard?.type!==p.type||(p.type==='scalar'&&!(clipboard.value>=p.min&&clipboard.value<=p.max))),...(live?[btn('Generator Properties',()=>{close();revealGenerator(live.instanceId);})]:[btn('Assign texture',()=>{state.picker=p.id;draw()},!canMap)]),btn('Disconnect texture',()=>changeTexture('removeTexture',{input:p.id}),!asset||!canMap),btn('Reveal in Textures',()=>revealTexture(asset.id),!asset),btn('Close',()=>close()));row.after(menu);menu.querySelector('button:not(:disabled)')?.focus();}
  row.addEventListener('contextmenu',contextMenu);for(const target of [slot,more])target.addEventListener('keydown',e=>{if(e.key==='ContextMenu'||e.shiftKey&&e.key==='F10')contextMenu(e)});
  if(state.picker===p.id&&canMap)g.append(picker(m,p,d,binding));if(asset&&expanded)g.append(details(m,p,binding,asset));
 }
 function picker(m,p,d,binding){const panel=el('div','mp-picker-host'),capture=guard();
  const close=()=>{state.picker=null;draw();};
  const repeat=binding?.repeatMm??100;
  publishedPicker=createWorkspaceTexturePicker({invoke,input:p.id,label:p.label,guard,isMounted:()=>host.contains(panel),report,previewPublished,allowPreview:!d.bindings.some(b=>b.materialId===m.id),sceneAssets:compatibleAssets(d,p.id),sceneSets:d.sceneSets??[],binding,onClose:close,onImport:()=>openTextureImport(panel,{invoke,guard,report,input:p.id,channels:isScalarMap(p.id)?binding?.channels??'r':'rgb',onImported:async(reference,input,channels)=>{if(!capture()||!host.contains(panel))throw Error('MATERIAL_EDITOR_STALE_STATE');state.picker=null;state.expanded.add(input);await changeTexture('assignWorkspaceTexture',{input,reference,channels});}}),
   onAssignScene:(a,ch)=>safe(()=>{if(!capture())throw Error('MATERIAL_EDITOR_STALE_STATE');void attach(m,p,a,ch,repeat);}),
   onAssignWorkspace:(reference,channels,libraryId)=>safe(()=>{if(!capture())throw Error('MATERIAL_EDITOR_STALE_STATE');state.picker=null;state.expanded.add(p.id);void changeTexture('assignWorkspaceTexture',{input:p.id,reference,channels,...(libraryId?{libraryId}:{})});})});
  panel.append(publishedPicker.element);return panel;
 }
 function details(m,p,b,a){const panel=el('div','mp-inline'),top=el('div','mp-map-top');const summary=note(`${p.label} · ${a.descriptor.width}×${a.descriptor.height} · ${a.descriptor.colorEncoding.toUpperCase()}`);summary.title=p.id==='emission_color'?'ALL STANDARD RENDERERS · COLOR × STRENGTH':PROGRESSIVE_MAP_INPUTS.includes(p.id)?'BEAUTY / PROGRESSIVE / INTERACTIVE RT':BEAUTY_MAP_INPUTS.includes(p.id)?'BEAUTY / DXR REFLECTION / FINAL':'DRAFT';top.append(img(a,invoke),summary,btn('Replace map',()=>{state.picker=p.id;draw()},!remote,'replace'),btn('Disconnect map (keep texture resource in SCENE)',()=>changeTexture('removeTexture',{input:p.id}),false,'unlink'));panel.append(top,btn('REVEAL IN TEXTURES',()=>revealTexture(a.id)));
  if(isScalarMap(p.id))panel.append(labelled('Channel',segments(['R','G','B','A'],b.channels.toUpperCase(),v=>{if(v.toLowerCase()!==b.channels)void attach(m,p,a,v.toLowerCase(),b.repeatMm)})));
  panel.append(labelled('Mapping',segments(['UV','BOX','TRI'],'UV',()=>{},true)));
  // Each scalar is one gesture; shared UV tuple is projected by the same canonical setter on both render routes.
  function live(label,value,min,max,step,operation,enabled=remote,sliderScale=null,onDisplay){
   const slider=el('input','mp-texture-range');slider.type='range';slider.min=sliderScale?.min??min;slider.max=sliderScale?.max??max;slider.step=sliderScale?.step??step;slider.value=sliderScale?sliderScale.encode(value):value;slider.disabled=!enabled;slider.setAttribute('aria-label',label+' slider');
   if(sliderScale){slider.setAttribute('aria-valuetext',sliderScale.text(value));slider.title='Typical repeat sizes · exact mm in numeric field';}
   const n=number(value,min,max,step,label,!enabled),row=labelled(label,slider,n);n.step='any';
   if(enabled)wireTextureScalar({slider,number:n,label:row.firstChild,value,gesture,guard,operation,scrubValue,limits:{min,max,step},sliderScale,onDisplay});
   return row;
  }
  const op=(kind,args)=>({kind,input:p.id,...args});
  const uv=b.uvTransform??{rotationDeg:0,offsetU:0,offsetV:0};
  let mappingControls;
  const uvRows={
   rotationDeg:live('Rotation · °',uv.rotationDeg,-180,180,.1,v=>op('setTextureUvTransform',{transform:{...uv,rotationDeg:v}}),remote,null,v=>mappingControls?.paint({...uv,rotationDeg:v})),
   offsetU:live('Offset U · cycles',uv.offsetU,-1,1,.01,v=>op('setTextureUvTransform',{transform:{...uv,offsetU:v}}),remote,null,v=>mappingControls?.paint({...uv,offsetU:v})),
   offsetV:live('Offset V · cycles',uv.offsetV,-1,1,.01,v=>op('setTextureUvTransform',{transform:{...uv,offsetV:v}}),remote,null,v=>mappingControls?.paint({...uv,offsetV:v}))};
  mappingControls=createMappingControls({value:uv,gesture,guard:()=>{const valid=guard();return ()=>valid()&&host.contains(panel);},operation:transform=>op('setTextureUvTransform',{transform}),enabled:remote,onDisplay:transform=>{for(const [key,row] of Object.entries(uvRows))for(const field of row.querySelectorAll('input'))field.value=String(transform[key]);}});
  const axisKey=JSON.stringify([m.id,b.mappingSet==='shared'?'shared':p.id]);
  if(b.repeatMm!==repeatVOf(b))unlockedAxes.add(axisKey);
  const locked=b.repeatMm===repeatVOf(b)&&!unlockedAxes.has(axisKey);
  const lock=btn(locked?'LINKED':'INDEPENDENT',()=>{if(locked){unlockedAxes.add(axisKey);draw();}else{unlockedAxes.delete(axisKey);if(b.repeatMm!==repeatVOf(b))void changeTexture('setTextureRepeatAxes',{input:p.id,repeatMm:b.repeatMm,repeatVMm:b.repeatMm});else draw();}},!remote);
  lock.setAttribute('aria-pressed',String(locked));
  panel.append(labelled('Repeat axes',lock));
  if(locked)panel.append(live('Repeat · mm',b.repeatMm,1,10000,1,v=>op('setTextureRepeat',{repeatMm:v}),remote,repeatSliderScale));
  else panel.append(live('Repeat U · mm',b.repeatMm,1,10000,1,v=>op('setTextureRepeatAxes',{repeatMm:v,repeatVMm:repeatVOf(b)}),remote,repeatSliderScale),live('Repeat V · mm',repeatVOf(b),1,10000,1,v=>op('setTextureRepeatAxes',{repeatMm:b.repeatMm,repeatVMm:v}),remote,repeatSliderScale));
  panel.append(
   ...Object.values(uvRows),mappingControls.root,
   btn('RESET ROTATION / OFFSET',()=>changeTexture('setTextureUvTransform',{input:p.id,transform:{rotationDeg:0,offsetU:0,offsetV:0}}),!remote),
   labelled('Wrap',segments(['REPEAT','CLAMP','MIRROR'],(b.addressMode??'repeat').toUpperCase(),v=>{if(v.toLowerCase()!==(b.addressMode??'repeat'))void changeTexture('setTextureAddressMode',{input:p.id,mode:v.toLowerCase()});},!remote)),labelled('Mapping set',segments(['LOCAL','SHARED'],b.mappingSet==='shared'?'SHARED':'LOCAL',v=>{if((v==='SHARED')!==(b.mappingSet==='shared'))void changeTexture('setTextureMappingMembership',{input:p.id,linked:v==='SHARED'});},!remote)),btn('COPY REPEAT TO ALL MAPS',()=>changeTexture('setAllTextureRepeats',{repeatMm:b.repeatMm,repeatVMm:repeatVOf(b)}),!remote),note('Repeat · stepped slider, exact mm input; drag label to scrub (Shift fine, Ctrl coarse). Release / Enter commits, Esc cancels. Shared mapping links Repeat, Rotation, Offset and Wrap. Rotation about UV origin; offset in texture cycles. Dial: Shift 15°. Pad: U right / V up, Shift 0.1 cycle.'));
  if(p.id==='geometry_normal'){
   panel.append(live('Normal Strength ×',b.normalStrength??1,0,1,.01,v=>op('setTextureNormalStrength',{strength:v})),btn('RESET NORMAL STRENGTH',()=>changeTexture('setTextureNormalStrength',{input:p.id,strength:1}),!remote),note('0 = original surface normal · 1 = original normal map. Linear tangent X/Y scaling before normalization.'));
  }else{
   const t=b.valueTransform??identityValueTransform(),enabled=remote&&VALUE_TRANSFORM_INPUTS.includes(p.id);
   // Bounds stay valid for imported values not aligned to a .01 step; clamp the sum exactly.
   const cap=(v,other)=>Math.min(v,1-other);
   const step=.01;
   panel.append(live('Factor ×',t.factor,0,1-t.bias,step,v=>op('setTextureValueTransform',{transform:{...t,factor:cap(v,t.bias)}}),enabled),
    live('Bias',t.bias,0,1-t.factor,step,v=>op('setTextureValueTransform',{transform:{...t,bias:cap(v,t.factor)}}),enabled),
    labelled('Invert',btn(t.invert?'ON':'OFF',()=>changeTexture('setTextureValueTransform',{input:p.id,transform:{...t,invert:!t.invert}}),!enabled)),
    btn('RESET VALUE TRANSFORM',()=>changeTexture('setTextureValueTransform',{input:p.id,transform:identityValueTransform()}),!enabled),note(enabled?'Linear input · (Invert ? 1 − x : x) × Factor + Bias. Factor + Bias ≤ 1.':'Value transform unavailable for this input.'));
  }
  return panel;
 }
 return {refresh,revealInput,suspend:disposePicker};
}
