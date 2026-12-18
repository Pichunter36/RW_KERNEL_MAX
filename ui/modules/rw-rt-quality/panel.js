import {createProgressiveProgress,progressiveProgressText} from './progressive_progress.js';
/** RW RT Quality: replaceable viewport-only panel. No HTML select controls. */
import {RT_QUALITY_PRESET_NAMES,RT_QUALITY_DEFAULT,RT_QUALITY_UI_KEY,
 targetSpp,normalizeQuality,RT_QUALITY_DEPTH_KEY,resolveDepth,defaultDepth,
 RT_QUALITY_SCALE_KEY,RT_QUALITY_SCALE_VALUES,resolveScale,
 RT_QUALITY_CUSTOM_SPP_KEY,RT_QUALITY_CUSTOM_SPP_ENABLED_KEY,validCustomSpp,
 RT_DENOISE_ACTIVE_GROUPS,RT_INTERACTIVE_PRESETS,RT_INTERACTIVE_PRESET_KEY} from './policy.js';
export function createRtQualityPanel({host,storage,onChange=()=>{}}={}){
 if(!host)throw Error('RW_RT6_QUALITY_HOST_MISSING');
 let preset=RT_QUALITY_DEFAULT,overrideDepth=0,overrideScale=0,customEnabled=false,customSpp=128,advancedOpen=false,debugView=158,nativeOnly=false;
 let activeProfile='PROGRESSIVE_RT',interactivePreset='BALANCED',progressiveDebugView=158;
 // Experiment state is intentionally transient: it never changes saved work/project.
 // S20F100: ONE explicit TEST button for AA-3 edge-radiance experiment.
 // Accepted Primary-Ray QA164/168 and archived DLAA TEST QA171/172 stay separate.
 let interactiveReconstruction='NVIDIA_RELAX',interactiveAa='TEMPORAL';
 try{preset=normalizeQuality(storage?.getItem(RT_QUALITY_UI_KEY));}catch{}
 try{const name=storage?.getItem(RT_INTERACTIVE_PRESET_KEY);if(Object.hasOwn(RT_INTERACTIVE_PRESETS,name))interactivePreset=name;}catch{}
 try{const n=Number(storage?.getItem(RT_QUALITY_DEPTH_KEY));if([1,2,3,4,5].includes(n))overrideDepth=n;}catch{}
 try{const n=Number(storage?.getItem(RT_QUALITY_SCALE_KEY));if(RT_QUALITY_SCALE_VALUES.includes(n))overrideScale=n;}catch{}
 try{const n=Number(storage?.getItem(RT_QUALITY_CUSTOM_SPP_KEY));if(validCustomSpp(n))customSpp=n;}catch{}
 try{customEnabled=storage?.getItem(RT_QUALITY_CUSTOM_SPP_ENABLED_KEY)==='1';}catch{}
 const el=(tag,klass,text)=>{const node=document.createElement(tag);node.className=klass;
  if(text!==undefined)node.textContent=text;return node;};
 const row=el('div','rw-rt-quality-options');row.setAttribute('role','group');
 row.setAttribute('aria-label','Progressive RT quality presets');
 const buttons=new Map();
 const interactiveButtons=new Map();
 const interactiveSmallLabels=new Map();
 const progress=el('div','rw-rt-quality-progress');progress.setAttribute('role','status');
 progress.title='Current native DComp-presented samples for this Progressive accumulation. Not denoiser convergence.';
 const foot=el('div','rw-rt-quality-note');
 const reconstruction=el('div','rw-rt-reconstruction'); // Progressive only
 const interactiveReconstructionPane=el('div','rw-rt-reconstruction rw-rt-interactive-reconstruction');
 const interactiveReconstructionHead=el('div','rw-rt-quality-diag-heading','RECONSTRUCTION');
 const interactiveReconstructionOptions=el('div','rw-rt-quality-diag-list');
 interactiveReconstructionOptions.setAttribute('role','group');
 interactiveReconstructionOptions.setAttribute('aria-label','Interactive RT reconstruction');
 const interactiveReconstructionButtons=new Map();
 for(const [key,label] of [['NVIDIA_RELAX','NVIDIA RELAX'],['NVIDIA_REBLUR','NVIDIA REBLUR']]){
  const button=el('button','rw-rt-quality-diag-button',label);button.type='button';
  button.title=label+' reconstruction';button.setAttribute('aria-pressed','false');
  button.addEventListener('click',()=>{
   if(activeProfile!=='INTERACTIVE_RT'||nativeOnly||interactiveReconstruction===key)return;
   interactiveReconstruction=key;update();onChange();
  });
  interactiveReconstructionButtons.set(key,button);interactiveReconstructionOptions.append(button);
 }
 const runtimeModes=new Map();
 const activeRuntimeMode=()=>runtimeModes.get(interactiveReconstruction)?.descriptor;
 function setUnavailableReconstructions(descriptors){
  let changed=false;
  for(const item of descriptors||[]){
   if(!item||typeof item.id!=='string'||typeof item.selectable!=='boolean')continue;
   let entry=runtimeModes.get(item.id);
   if(!entry){
    if(interactiveReconstructionButtons.has(item.id))continue;
    const button=el('button','rw-rt-quality-diag-button',item.label);button.type='button';
    changed=true;entry={button,descriptor:item};runtimeModes.set(item.id,entry);
    interactiveReconstructionButtons.set(item.id,button);interactiveReconstructionOptions.append(button);
    button.addEventListener('click',()=>{
     if(activeProfile!=='INTERACTIVE_RT'||nativeOnly||!entry.descriptor.selectable||interactiveReconstruction===item.id)return;
     interactiveReconstruction=item.id;if(entry.descriptor.aaLocked)interactiveAa='OFF';update();onChange();
    });
   }
   if(JSON.stringify(entry.descriptor)!==JSON.stringify(item))changed=true;
   entry.descriptor=item;entry.button.title=String(item.diagnostic||item.state||'UNAVAILABLE');
  }
  if(changed)update();
 }
 const interactiveReconstructionNote=el('p','rw-rt-quality-diag-note');
 const interactiveAaHead=el('div','rw-rt-quality-diag-heading','ANTI-ALIASING');
 const interactiveAaOptions=el('div','rw-rt-quality-diag-list');
 interactiveAaOptions.setAttribute('role','group');
 interactiveAaOptions.setAttribute('aria-label','Interactive RT anti-aliasing');
 const interactiveAaButtons=new Map();
 for(const [mode,label,help] of [
  ['OFF','OFF','No additional post-reconstruction AA'],
  ['TEMPORAL','TEMPORAL AA','Accepted HDR Temporal AA'],
  ['DLAA','NVIDIA DLAA','Accepted NVIDIA DLAA native 1x via Streamline']]){
  const button=el('button','rw-rt-quality-diag-button',label);
  button.type='button';button.title=help;button.setAttribute('aria-pressed','false');
  interactiveAaOptions.append(button);interactiveAaButtons.set(mode,button);
  button.addEventListener('click',()=>{
   if(activeProfile!=='INTERACTIVE_RT'||nativeOnly||activeRuntimeMode()?.aaLocked||interactiveAa===mode)return;
   interactiveAa=mode;update();onChange();
  });
 }
 interactiveReconstructionPane.append(interactiveReconstructionHead,interactiveReconstructionOptions,
  interactiveReconstructionNote,interactiveAaHead,interactiveAaOptions);
 const advanced=el('div','rw-rt-quality-advanced');
 const disclosure=el('button','rw-rt-quality-advanced-toggle','ADVANCED · SPP / PATH DEPTH / RESOLUTION');
 disclosure.type='button';disclosure.setAttribute('aria-expanded','false');
 const controls=el('div','rw-rt-quality-detail');controls.hidden=true;
 const makeChoices=(name,options,change)=>{
  const line=el('div','rw-rt-quality-setting');line.append(el('span','rw-rt-quality-setting-label',name));
  const choices=el('div','rw-rt-quality-small-options');choices.setAttribute('role','group');choices.setAttribute('aria-label',name);
  const indexed=new Map();for(const [value,label] of options){
   const btn=el('button','rw-rt-quality-small-option',label);btn.type='button';btn.dataset.value=String(value);
   btn.addEventListener('click',()=>change(value));indexed.set(value,btn);choices.append(btn);
  }
  line.append(choices);controls.append(line);
  return value=>{for(const [id,btn] of indexed){const yes=id===value;
   btn.classList.toggle('active',yes);btn.setAttribute('aria-pressed',String(yes));}};
 };
 // RC88-S19N: current QA only. Historical tests remain in the internal
 // numeric registry, not in the viewport panel. No saved QA state.
 const debugGroups=RT_DENOISE_ACTIVE_GROUPS;
 const debugButtons=new Map();
 for(const group of debugGroups){
  const section=el('section','rw-rt-quality-diag-section');
  section.append(el('div','rw-rt-quality-diag-heading',group.title));
  const list=el('div','rw-rt-quality-diag-list');
  list.setAttribute('role','group');list.setAttribute('aria-label',group.title);
  for(const {id,label} of group.views){
   const btn=el('button','rw-rt-quality-diag-button');btn.type='button';
   btn.dataset.qaView=String(id);
   // S20E_19C: backend names are the artist UI; QA IDs remain internal only.
   btn.title=label;
   btn.append(el('span','rw-rt-quality-diag-name',label));
   btn.addEventListener('click',()=>{if(activeProfile==='INTERACTIVE_RT')return;if(nativeOnly&&!([106,107,125,126,132].includes(id)))return;
    if(debugView===id)return;debugView=id;update();onChange();});
   debugButtons.set(id,btn);list.append(btn);
  }
  section.append(list);reconstruction.append(section);
 }
 const paintDebug=()=>{for(const [id,btn] of debugButtons){const active=id===debugView;
  btn.classList.toggle('active',active);btn.setAttribute('aria-pressed',String(active));
  btn.disabled=(activeProfile==='INTERACTIVE_RT'&&id!==0)||(nativeOnly&&!([106,107,125,126,132].includes(id)));}};
 const debugNote=el('p','rw-rt-quality-diag-note',
  'NVIDIA RELAX · clean QA158 Progressive baseline; REBLUR / RW Spatial evaluation; RAW FP32 reference.');
 reconstruction.append(debugNote);
 const customLine=el('div','rw-rt-quality-setting');
 const customHead=el('div','rw-rt-quality-custom-head');
 const customLabel=el('span','rw-rt-quality-setting-label','Accumulation target');
 const customButtons=el('div','rw-rt-quality-small-options');
 const customAuto=el('button','rw-rt-quality-small-option','AUTO');customAuto.type='button';
 const customButton=el('button','rw-rt-quality-small-option','CUSTOM');customButton.type='button';
 const customValue=el('span','rw-rt-quality-custom-value','128 SPP');
 const customSlider=el('input','rw-rt-quality-custom-slider');customSlider.type='range';
 customSlider.min='16';customSlider.max='2048';customSlider.step='16';customSlider.value=String(customSpp);
 customSlider.setAttribute('aria-label','Custom path samples per pixel');
 const saveCustom=()=>{try{storage?.setItem(RT_QUALITY_CUSTOM_SPP_ENABLED_KEY,customEnabled?'1':'0');
  storage?.setItem(RT_QUALITY_CUSTOM_SPP_KEY,String(customSpp));}catch{}};
 customAuto.addEventListener('click',()=>{if(!customEnabled)return;invalidateProgress();customEnabled=false;saveCustom();update();onChange();});
 customButton.addEventListener('click',()=>{if(customEnabled)return;invalidateProgress();customEnabled=true;saveCustom();update();onChange();});
 customSlider.addEventListener('input',()=>{customValue.textContent=customSlider.value+' SPP';});
 customSlider.addEventListener('change',()=>{const n=Number(customSlider.value);
  if(!validCustomSpp(n)||n===customSpp)return;invalidateProgress();customSpp=n;saveCustom();update();if(customEnabled)onChange();});
 customButtons.append(customAuto,customButton);customHead.append(customLabel,customButtons);
 customLine.append(customHead,customValue,customSlider);controls.append(customLine);
 const interactiveConfig=()=>RT_INTERACTIVE_PRESETS[interactivePreset];
 const effectiveTarget=()=>activeProfile==='INTERACTIVE_RT'?targetSpp(interactiveConfig().gpuPreset):
  customEnabled?customSpp:targetSpp(preset);
 // S20E-LINEAR: a discrete 1..5 bounce slider. AUTO keeps established
 // quality-preset defaults (1/1/2/3/3); moving the slider explicitly overrides.
 const depthLine=el('div','rw-rt-quality-setting');
 const depthHead=el('div','rw-rt-quality-custom-head');
 const depthCaption=el('span','rw-rt-quality-setting-label','Indirect segments');
 const depthAuto=el('button','rw-rt-quality-small-option','AUTO');depthAuto.type='button';
 const depthValue=el('span','rw-rt-quality-custom-value');
 const depthSlider=el('input','rw-rt-quality-custom-slider rw-rt-quality-depth-slider');
 depthSlider.type='range';depthSlider.min='1';depthSlider.max='5';depthSlider.step='1';
 depthSlider.setAttribute('aria-label','Maximum indirect ray bounces (1 to 5)');
 const saveDepth=value=>{if(overrideDepth===value)return;invalidateProgress();overrideDepth=value;
  try{storage?.setItem(RT_QUALITY_DEPTH_KEY,String(value));}catch{}update();onChange();};
 depthAuto.addEventListener('click',()=>saveDepth(0));
 depthSlider.addEventListener('input',()=>{depthValue.textContent=depthSlider.value+' indirect';});
 depthSlider.addEventListener('change',()=>saveDepth(Number(depthSlider.value)));
 depthHead.append(depthCaption,depthAuto);depthLine.append(depthHead,depthValue,depthSlider);
 controls.append(depthLine);
 const paintDepth=value=>{const isAuto=value===0;
  depthAuto.classList.toggle('active',isAuto);depthAuto.setAttribute('aria-pressed',String(isAuto));
  depthSlider.value=String(isAuto?defaultDepth(preset):value);
  depthValue.textContent=isAuto?'AUTO · '+defaultDepth(preset)+' indirect':value+' indirect';
 };
 const paintScale=makeChoices('Render resolution',[[0,'AUTO'],[50,'50%'],[75,'75%'],[100,'100%']],value=>{
  if(overrideScale===value)return;invalidateProgress();overrideScale=value;
  try{storage?.setItem(RT_QUALITY_SCALE_KEY,String(value));}catch{}update();onChange();
 });
 const scaleLine=controls.lastElementChild;
 for(const name of RT_QUALITY_PRESET_NAMES){
  const btn=el('button','rw-rt-quality-option');btn.type='button';btn.dataset.rtQualityPreset=name;
  btn.title=`${name}: ${targetSpp(name)} path samples per pixel`;
  btn.innerHTML=`<span>${name}</span><small>${targetSpp(name)} SPP</small>`;
  btn.addEventListener('click',()=>{if(activeProfile!=='PROGRESSIVE_RT'||preset===name&&!customEnabled)return;invalidateProgress();preset=name;overrideDepth=0;overrideScale=0;customEnabled=false;
   try{storage?.setItem(RT_QUALITY_UI_KEY,name);storage?.setItem(RT_QUALITY_DEPTH_KEY,'0');
    storage?.setItem(RT_QUALITY_SCALE_KEY,'0');storage?.setItem(RT_QUALITY_CUSTOM_SPP_ENABLED_KEY,'0');}catch{}update();onChange();});
  row.append(btn);buttons.set(name,btn);
 }
 const interactiveRow=el('div','rw-rt-quality-options rw-rt-interactive-options');
 interactiveRow.setAttribute('role','group');interactiveRow.setAttribute('aria-label','Interactive RT quality presets');
 for(const [name,config] of Object.entries(RT_INTERACTIVE_PRESETS)){
  const b=el('button','rw-rt-quality-option');b.type='button';b.dataset.rtInteractivePreset=name;
  b.title=`${name} · ${config.scale}% · ${config.depth} indirect · 1 SPP/frame`;
  const smallLabel=el('small',null,`NATIVE · ${config.depth} indirect`);
  b.append(el('span',null,name),smallLabel);interactiveSmallLabels.set(name,smallLabel);
  b.addEventListener('click',()=>{if(activeProfile!=='INTERACTIVE_RT'||interactivePreset===name)return;
   interactivePreset=name;try{storage?.setItem(RT_INTERACTIVE_PRESET_KEY,name);}catch{}
   update();onChange();});interactiveButtons.set(name,b);interactiveRow.append(b);
 }
 disclosure.addEventListener('click',()=>{advancedOpen=!advancedOpen;controls.hidden=!advancedOpen;
  disclosure.setAttribute('aria-expanded',String(advancedOpen));});
 advanced.append(disclosure,controls);host.append(row,interactiveRow,progress,foot,interactiveReconstructionPane,reconstruction,advanced);
 const nativeProgress=createProgressiveProgress();
 const renderProgress=()=>{
  if(activeProfile==='INTERACTIVE_RT'){
   progress.textContent='Interactive · awaiting RTX frame';return;
  }
  progress.textContent=progressiveProgressText(nativeProgress.snapshot(),effectiveTarget());
 };
 const invalidateProgress=()=>nativeProgress.invalidate();
 function update(){
  const interactive=activeProfile==='INTERACTIVE_RT';
  row.hidden=interactive;interactiveRow.hidden=!interactive;
  // A hidden profile must never accept pointer/keyboard input even if a CSS
  // regression accidentally exposes its controls again.
  row.inert=interactive;interactiveRow.inert=!interactive;
  interactiveReconstructionPane.hidden=!interactive;reconstruction.hidden=interactive;
  // Disallow hidden-mode clicks, and never infer acceptance from button press.
  interactiveReconstructionPane.inert=!interactive;
  for(const [mode,button] of interactiveReconstructionButtons){
   const yes=interactiveReconstruction===mode;
   button.classList.toggle('active',yes);button.setAttribute('aria-pressed',String(yes));
   button.disabled=nativeOnly||runtimeModes.get(mode)?.descriptor.selectable===false;
   button.setAttribute('aria-disabled',String(button.disabled));
  }
  for(const [mode,button] of interactiveAaButtons){
   button.disabled=nativeOnly||activeRuntimeMode()?.aaLocked===true;
   const yes=interactiveAa===mode;
   button.classList.toggle('active',yes);button.setAttribute('aria-pressed',String(yes));
  }
  interactiveReconstructionNote.textContent=activeRuntimeMode()?`${activeRuntimeMode().label} · ${activeRuntimeMode().diagnostic}`:interactiveReconstruction==='NVIDIA_REBLUR'?
   'NVIDIA REBLUR · Coat candidate · one current HDR sample / frame':'NVIDIA RELAX · Coat candidate';
  interactiveReconstructionNote.title='Selection is not GPU-fenced proof; compare GPU captures on Windows/RTX';
  advanced.hidden=interactive; // no irrelevant SPP/scale/progressive controls in Interactive

  for(const [name,btn] of interactiveButtons){
   const cfg=RT_INTERACTIVE_PRESETS[name];
   const small=interactiveSmallLabels.get(name);
   if(small)small.textContent=`NATIVE · ${cfg.depth} indirect`;
   btn.title=`${name} · ${cfg.scale}% · ${cfg.depth} indirect · 1 SPP/frame`;
   const yes=interactive&&name===interactivePreset;
   btn.classList.toggle('active',yes);btn.setAttribute('aria-pressed',String(yes));
   btn.disabled=false;}
  customLine.hidden=interactive;depthLine.hidden=interactive;
  // Interactive profile uses fixed 1 SPP/frame. Its quality is only scale/depth.
  if(scaleLine)scaleLine.hidden=interactive;
  for(const [name,btn] of buttons){const yes=name===preset&&!customEnabled;
   btn.classList.toggle('active',yes);btn.setAttribute('aria-pressed',String(yes));}
  paintDepth(overrideDepth);paintScale(overrideScale);paintDebug();
  if(!nativeOnly && !interactive)debugNote.textContent=
   debugView===158?'NVIDIA RELAX · Progressive baseline (QA158) · paired current samples · Coat candidate':
   debugView===105?'NVIDIA REBLUR · Coat candidate · paired current RGB / hitT input':
   debugView===106?'RW Spatial · robust isolated-HDR reconstruction':
   'RAW FP32 · unfiltered demod/remod · Coat candidate';
  for(const [btn,on] of [[customAuto,!customEnabled],[customButton,customEnabled]]){
   btn.classList.toggle('active',on);btn.setAttribute('aria-pressed',String(on));}
  customSlider.hidden=!customEnabled;customValue.hidden=!customEnabled;
  customSlider.value=String(customSpp);customValue.textContent=customSpp+' SPP';
  foot.textContent=interactive?
   `1 SPP/frame · native ${activeRuntimeMode()?.nativeScale?100:(interactiveAa==='DLAA'||interactiveAa==='PRIMARY'||interactiveAa==='EDGE_TEST')?100:interactiveConfig().scale}% · ${interactiveConfig().depth} indirect · ${activeRuntimeMode()?.label||(interactiveReconstruction==='NVIDIA_REBLUR'?'NVIDIA REBLUR':'NVIDIA RELAX')} · ${interactiveAa==='EDGE_TEST'?'TEST · static edge seed':interactiveAa==='PRIMARY'?'Adaptive Primary-Ray':interactiveAa==='DLAA'?'NVIDIA DLAA':interactiveAa==='TEMPORAL'?'Temporal AA':interactiveAa==='ADAPTIVE'?'Adaptive Legacy':'AA OFF'}`:
   `1 path sample / pixel / DXR dispatch · ${resolveScale(preset,overrideScale)}% internal`;
  renderProgress();
 }
 update();
 return Object.freeze({setUnavailableReconstructions,enableNativeOnlyRt(){
  // An explicit deployment policy, not an implicit failed-vendor fallback.
  // Never persist this QA choice in the authored Lighting Document.
   if(nativeOnly)return;nativeOnly=true;debugView=106;activeProfile='PROGRESSIVE_RT';interactiveReconstruction='NVIDIA_RELAX';interactiveAa='TEMPORAL';
  debugNote.textContent='RW Native · Spatial / RAW; NVIDIA reconstruction unavailable';
  update();onChange();
 },setProfile(id){
   if(id===activeProfile)return;
   if(!['INTERACTIVE_RT','PROGRESSIVE_RT'].includes(id)||nativeOnly&&id==='INTERACTIVE_RT')throw Error('RW_RT_UI_PROFILE_UNSUPPORTED');
   if(id==='INTERACTIVE_RT'){progressiveDebugView=debugView;debugView=0;interactiveReconstruction='NVIDIA_RELAX';interactiveAa='TEMPORAL';}
   else debugView=progressiveDebugView;
   invalidateProgress();activeProfile=id;update();
  },getProfile:()=>activeProfile,
  getPreset:()=>activeProfile==='INTERACTIVE_RT'?interactiveConfig().gpuPreset:customEnabled?'CUSTOM':preset,
  getTargetSpp:()=>effectiveTarget(),
  getDepth:()=>activeProfile==='INTERACTIVE_RT'?interactiveConfig().depth:resolveDepth(preset,overrideDepth),
  getDebugView:()=>activeProfile==='INTERACTIVE_RT'?0:debugView,
  getInteractiveIntent:()=>activeProfile==='INTERACTIVE_RT'?Object.freeze({reconstruction:interactiveReconstruction,aa:interactiveAa}):null,
  getScale:()=>activeProfile==='INTERACTIVE_RT'?(activeRuntimeMode()?.nativeScale?100:(interactiveAa==='DLAA'||interactiveAa==='PRIMARY'||interactiveAa==='EDGE_TEST')?100:interactiveConfig().scale):resolveScale(preset,overrideScale),updateTelemetry(telemetry){
  if(activeProfile==='INTERACTIVE_RT'){
   progress.textContent=Number.isInteger(telemetry?.dispatchSamples)?
    `Interactive · native frame received · ${activeRuntimeMode()?.label||(interactiveReconstruction==='NVIDIA_REBLUR'?'NVIDIA REBLUR':'NVIDIA RELAX')} / ${interactiveAa==='EDGE_TEST'?'TEST':interactiveAa==='PRIMARY'?'PRIMARY-RAY':interactiveAa} (not GPU-attested)`:'Interactive · awaiting DXR Present';return;
  }
  // Late GPU stats for an older preset may arrive after the UI target changed.
  // A receipt for another target is never a valid status of this selection.
  if(telemetry?.targetSpp===effectiveTarget())nativeProgress.accept(telemetry);
  renderProgress();
 },dispose(){host.replaceChildren();}});
}
