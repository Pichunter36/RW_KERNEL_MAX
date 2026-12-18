/** RW_VISUAL_SYSTEM VS3-A/HF2: active provider modes, lighting context,
 * user HDRI and per-mode GPU effects. No fake cast shadows or progressive DXR.
 * Viewer-only preferences, never authoritative Document geometry.
 */
import {VIEW_MODE_DESCRIPTORS} from './renderer/viewport_toolbar_state.js';
import {RT_RENDER_PROFILES,rtProfileForNativeMode,rtProfileCanActivate} from './renderer/rt_render_profiles.js';
import {appendRWSlider} from './appearance_controls.js';
import {EFFECT_MODES} from './viewport_effects.js';
import {describeAppliedEffects} from './renderer/native_effect_receipt.js';
import {beautyAaOptions} from './renderer/beauty_aa_policy.js';
import {createCompactLightingPanel} from './modules/rw-lighting/panel.js';
import {createFinalPanel} from './modules/rw-rt-quality/final_panel.js';
import {createRtQualityPanel} from './modules/rw-rt-quality/panel.js';
import {readSmoothAnglePreference} from './modules/rw-shading/smooth_angle.js';
const PBR_MODES=new Set(['solid','solid-feature','solid-wire','beauty','beauty-progressive']);
const group=(name)=>{const el=document.createElement('div');el.className='rw-visual-group-label';el.textContent=name;return el;};
export const LIGHTING_PANEL_UI_KEY='rw.kernel.max.visual.panel.v1';
export function createLightingPanel(store,{onChange=()=>{},toolbar=null,invoke=null,effectsStore=null,uiStorage=null,onQualityChange=()=>{},onFinalChange=()=>{},onFinalProgress=()=>{} }={}){
 if(!store||typeof store.getLighting!=='function'||typeof store.setLighting!=='function')throw Error('RW_VS2_LIGHTING_STORE_INVALID');
 const root=document.createElement('div');root.className='rw-lighting-editor rw-visual-settings';
 let effectReceipt=null;
 
 // Disclosure state belongs to the user interface, not the document or lighting store.
 const disclosureStorage=uiStorage??globalThis.localStorage??null;
 let disclosureState={};
 try{const saved=JSON.parse(disclosureStorage?.getItem(LIGHTING_PANEL_UI_KEY)||'{}');
  if(saved&&typeof saved==='object'&&!Array.isArray(saved))
   disclosureState=Object.fromEntries(Object.entries(saved).filter(([key,value])=>
    /^(?:fx:[a-z-]+:[a-z-]+)$/.test(key)&&typeof value==='boolean'));
 }catch{}
 const isExpanded=key=>disclosureState[key]===true;
 const setExpanded=(key,value)=>{disclosureState[key]=value===true;
  try{disclosureStorage?.setItem(LIGHTING_PANEL_UI_KEY,JSON.stringify(disclosureState))}catch{}
 };
 const CHEVRON='<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="m8 10 4 4 4-4"/></svg>';
 function slider(target,label,value,min,max,step,callback,help){
  const input=appendRWSlider(target,label,value,min,max,step,callback);
  if(help)input.title=help;
  return input;
 }
 const modeHost=document.createElement('div');modeHost.className='rw-visual-mode-grid';
 const qualityHost=document.createElement('div');qualityHost.className='rw-rt-quality';
 const profileHeading=group('RAY TRACED PROFILE'),qualityHeading=group('QUALITY / RECONSTRUCTION');
 const finalHeading=group('FINAL RENDER'),finalHost=document.createElement('div');finalHost.className='rw-final-settings';finalHost.hidden=true;finalHeading.hidden=true;let finalExpanded=false;
 const finalPanel=createFinalPanel({host:finalHost,invoke,storage:disclosureStorage,onChange:onFinalChange,onProgress:onFinalProgress});
 const PROFILE_KEY='rw.kernel.max.rt.render.profile.v1';
 let requestedProfile='PROGRESSIVE_RT',appliedProfile=null,profilePending=true;
 try{const saved=disclosureStorage?.getItem(PROFILE_KEY);
  if(rtProfileCanActivate(saved))requestedProfile=saved;}catch{}
 const profileHost=document.createElement('div');profileHost.className='rw-rt-profile-choices';
 profileHost.setAttribute('role','group');profileHost.setAttribute('aria-label','Ray Traced render profiles');
 for(const profile of RT_RENDER_PROFILES){
  const button=document.createElement('button');button.type='button';button.className='rw-rt-profile-option';
  button.dataset.rtRenderProfile=profile.id;button.textContent=profile.label;
  button.disabled=!rtProfileCanActivate(profile.id);button.title=profile.reason;
  if(profile.id==='FINAL_RENDER'){
   button.disabled=typeof invoke!=='function';button.title='Show Final Render settings · independent job';
   button.setAttribute('aria-expanded','false');
  }
  button.setAttribute('aria-pressed','false');
  if(profile.id==='INTERACTIVE_RT')button.setAttribute('aria-description','Experimental real-time RELAX; temporal refinement pending');
  button.addEventListener('click',()=>{
   if(profile.id==='FINAL_RENDER'){
    finalExpanded=!finalExpanded;button.setAttribute('aria-expanded',String(finalExpanded));button.classList.toggle('settings-open',finalExpanded);updateModes();onFinalChange();
    return;
   }
   if(!rtProfileCanActivate(profile.id)||requestedProfile===profile.id)return;
   requestedProfile=profile.id;appliedProfile=null;profilePending=true;
   rtQuality.setProfile(profile.id);
   try{disclosureStorage?.setItem(PROFILE_KEY,profile.id);}catch{}
   paintProfiles();onQualityChange();
  });
  profileHost.append(button);
 }
 const lightingHost=document.createElement('div');lightingHost.className='rw-visual-lighting';
 const effectsHost=document.createElement('div');effectsHost.className='rw-visual-effects';
 const receiptTooltip=(mode,ack)=>ack?`GPU frame #${ack.frame}: ${describeAppliedEffects(ack.values)}`:
  'Waiting for an applied native GPU frame';
 const markEffectPending=()=>{effectReceipt=null;const node=effectsHost.querySelector('.rw-visual-effects-receipt');
  if(node){node.dataset.state='pending';node.title=receiptTooltip(snapshot().mode,null);
   node.setAttribute('aria-label',node.title);node.textContent='·';}
  const aaStatus=effectsHost.querySelector('.rw-visual-aa-application');
  if(aaStatus){aaStatus.textContent='Waiting for native GPU frame';aaStatus.dataset.state='pending';}};
 function paintProfiles(){for(const b of profileHost.querySelectorAll('[data-rt-render-profile]')){
  if(b.dataset.rtRenderProfile==='FINAL_RENDER'){b.setAttribute('aria-pressed','false');b.dataset.gpuState='inactive';continue;}

  const selected=b.dataset.rtRenderProfile===requestedProfile;
  const applied=selected&&appliedProfile===requestedProfile&&!profilePending;
  b.classList.toggle('active',applied);b.classList.toggle('requested',selected&&!applied);
  // Selection is immediate; actual GPU acceptance remains a separate receipt.
  b.setAttribute('aria-pressed',String(selected));
  b.dataset.gpuState=applied?'applied':selected?'pending':'inactive';
  b.title=applied?`${requestedProfile} · GPU Present confirmed`:selected?`${requestedProfile} · awaiting GPU`:
   RT_RENDER_PROFILES.find(p=>p.id===b.dataset.rtRenderProfile)?.reason||'';
 }}
 const lightingHeading=group('LIGHTING · SHARED');
 // RT Quality is mounted in the bottom settings section,
 // not above Lighting. One module owns its controls; Lighting owns placement only.
 root.append(group('VIEW MODE'),modeHost,profileHeading,profileHost,qualityHeading,qualityHost,
  lightingHeading,lightingHost,effectsHost);
 profileHost.after(finalHeading,finalHost);
 const rtQuality=createRtQualityPanel({host:qualityHost,storage:uiStorage,onChange:onQualityChange});
 rtQuality.setProfile(requestedProfile);paintProfiles();
 const smoothAngle={getAngle:()=>readSmoothAnglePreference(uiStorage)}; // legacy GPU shading setting preserved, no editor control
 const modeButtons=new Map();
 const snapshot=()=>toolbar?.snapshot?.()||{nativeReady:false,supportedModes:[],mode:'solid'};
 function updateModes(){const current=snapshot();
  for(const [id,button] of modeButtons){
   const enabled=current.nativeReady&&current.supportedModes.includes(id);
   const active=current.mode===id;
   button.disabled=!enabled;button.classList.toggle('active',active);
   button.setAttribute('aria-pressed',String(active));
  }
  const activeMode=current.mode;
  qualityHost.hidden=activeMode!=='beauty-progressive'||finalExpanded;qualityHeading.hidden=qualityHost.hidden;
  profileHost.hidden=rtProfileForNativeMode(activeMode)===null;profileHeading.hidden=profileHost.hidden;
  finalHost.hidden=!finalExpanded&&!finalPanel.isRunning();finalHeading.hidden=finalHost.hidden;
  finalPanel.setReady(current.nativeReady&&activeMode==='beauty-progressive');
  // No running explanatory text. Expose mode and availability context on hover.
  lightingHost.classList.toggle('rw-visual-lighting-inactive',!PBR_MODES.has(activeMode));
  lightingHost.hidden=!PBR_MODES.has(activeMode);lightingHeading.hidden=lightingHost.hidden;
  lightingHost.title=PBR_MODES.has(activeMode)?'Studio/HDRI lighting applies to this mode':
   'Lighting preferences are saved; this technical view does not use PBR lights';

 }
 for(const mode of VIEW_MODE_DESCRIPTORS){
  const b=document.createElement('button');b.type='button';b.className='rw-visual-mode-option';
  b.dataset.visualMode=mode.id;
  const key=document.createElement('span');key.className='rw-visual-mode-key';key.textContent=mode.key;
  const label=document.createElement('span');label.textContent=mode.id==='beauty-progressive'?'Ray Traced':mode.label;
  b.append(key,label);b.setAttribute('aria-label',`${mode.label} · ${mode.key}`);
  b.title=mode.id==='beauty-progressive'?'Ray Traced · Progressive RT · metric NVIDIA RELAX':`View mode ${mode.key}: ${mode.label}`;
  b.setAttribute('aria-pressed','false');
  b.addEventListener('click',()=>{try{toolbar?.setMode(mode.id)}catch{updateModes()}});
  modeButtons.set(mode.id,b);modeHost.appendChild(b);
 }
 const EFFECT_ICONS=Object.freeze({
  aa:'<path d="M3 18L19 4M6 20h14M4 14v-8"/><path d="M11 9l6 6"/>',
  ao:'<circle cx="12" cy="12" r="9"/><path d="M12 3c-6 4-6 14 0 18M12 3c6 4 6 14 0 18"/>',
  contact:'<path d="M3 17l8-8 4 4 6-7M4 21h16M17 3l4 3"/>',
  shadows:'<circle cx="8" cy="7" r="3"/><path d="M4 15h11l5 6H7zM13 3l2-2M3 8H1M15 10l2 2"/>',
  reflections:'<path d="M3 18l6-12 7 12M6 13h7M16 4l5 4-5 4M21 8H11"/>',
 });
 function drawEffects(){
  effectsHost.replaceChildren();
  const mode=snapshot().mode;
  const allowed=EFFECT_MODES[mode]||[];
  effectsHost.hidden=!effectsStore||allowed.length===0;
  if(effectsHost.hidden)return;
  const settings=effectsStore.get(mode);
  const header=group('MODE EFFECTS · GPU');
  header.title='GPU effects are stored independently for each View Mode';
  const ack=effectReceipt?.mode===mode?effectReceipt:null;
  const receipt=document.createElement('span');receipt.className='rw-visual-effects-receipt';
  receipt.setAttribute('role','status');receipt.setAttribute('aria-label',receiptTooltip(mode,ack));
  receipt.dataset.state=ack?'applied':'pending';receipt.title=receiptTooltip(mode,ack);
  receipt.textContent=ack?'●':'·';header.append(receipt);effectsHost.append(header);
  const studioActive=store.getLighting().mode!=='HDRI';
  const descriptions={
   aa:'4× hardware multisampling of scene geometry; CAD overlays stay sharp',
   ao:'Screen-space ambient occlusion using reconstructed world positions',
   shadows:'Real Studio Key Light shadow map; not available in HDRI-only lighting',
   reflections:'DXR scene reflections when hardware supports RayQuery; SSR fallback otherwise',
  };
  // One exclusive Beauty AA choice. Two LIVE selections use the existing
  // GPU effects.aa path; unavailable NVIDIA modes are visible but never emit
  // an unsupported native request or create a fake success receipt.
  if(mode==='beauty'&&allowed.includes('aa')&&effectsStore){
   const section=document.createElement('div');section.className='rw-visual-fx rw-visual-aa';section.dataset.fx='aa';
   const heading=document.createElement('div');heading.className='rw-visual-aa-heading';heading.textContent='ANTI-ALIASING';
   section.append(heading);
   const options=document.createElement('div');options.className='rw-visual-aa-options';
   options.setAttribute('role','group');options.setAttribute('aria-label','Beauty anti-aliasing mode');
   const current=effectsStore.getBeautyAaMode();
   const gpu=snapshot();
   for(const entry of beautyAaOptions({nativeReady:gpu.nativeReady,beautySupported:gpu.supportedModes.includes('beauty')})){
    const choice=document.createElement('button');choice.type='button';choice.className='rw-visual-aa-choice';
    choice.dataset.beautyAaMode=entry.id;choice.textContent=entry.label;
    choice.disabled=!entry.enabled;choice.title=entry.reason;
    choice.setAttribute('aria-label',entry.label);choice.setAttribute('aria-pressed',String(entry.id===current));
    if(entry.id===current)choice.classList.add('active');
    choice.addEventListener('click',()=>{
     if(!entry.enabled||effectsStore.getBeautyAaMode()===entry.id)return;
     effectsStore.setBeautyAaMode(entry.id);markEffectPending();drawEffects();onChange();
    });
    options.append(choice);
   }
   section.append(options);
   const applied=document.createElement('div');applied.className='rw-visual-aa-application';
   const confirmed=ack&&ack.values?.aa===settings.aa&&ack.values?.dlaa===settings.dlaa&&ack.values?.dlssSr===settings.dlssSr&&
    (current!=='NVIDIA_DLAA'||ack.nvidiaDlaaApplied===true)&&
    (current!=='NVIDIA_DLSS_SR'||ack.nvidiaSrApplied===true);
   applied.dataset.state=confirmed?'applied':'pending';
   applied.textContent=confirmed?`GPU frame #${ack.frame} · ${current==='SPATIAL'?'Spatial AA':current==='NVIDIA_DLAA'?'NVIDIA DLAA':current==='NVIDIA_DLSS_SR'?'NVIDIA DLSS SR Quality':'Off'} applied`:
     current==='NVIDIA_DLAA'?'NVIDIA DLAA waiting for eligible GPU frame':current==='NVIDIA_DLSS_SR'?'DLSS SR Quality waiting for eligible RTX GPU frame':'Waiting for native GPU frame';
   applied.setAttribute('role','status');section.append(applied);
   effectsHost.append(section);
  }
  for(const [id,label] of [['aa','MSAA 4×'],['ao','3D AO'],['shadows','Cast Shadows'],['reflections','Scene Reflections']]){
   if(!allowed.includes(id)||(mode==='beauty'&&id==='aa'))continue;
   const section=document.createElement('div');section.className='rw-visual-fx';section.dataset.fx=id;
   const line=document.createElement('div');line.className='rw-visual-fx-row';
   const toggle=document.createElement('button');toggle.type='button';
   toggle.className='rw-visual-effect-choice';toggle.dataset.effect=id;
   toggle.setAttribute('aria-pressed',String(settings[id]));
   toggle.setAttribute('aria-label',`${label} · ${mode}`);
   toggle.title=descriptions[id];
   const unavailable=id==='shadows'&&!studioActive;
   toggle.disabled=unavailable;
   if(settings[id])toggle.classList.add('active');
   toggle.innerHTML=`<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${EFFECT_ICONS[id]}</svg><span>${label}</span>`;
   line.append(toggle);
   let details=null;
   if(id!=='aa'){
    const controlKey=`fx:${mode}:${id}`;
    const expand=document.createElement('button');expand.type='button';expand.className='rw-visual-fx-expand';
    expand.title=`Adjust ${label}`;expand.setAttribute('aria-label',`Settings: ${label}`);
    expand.setAttribute('aria-expanded',String(isExpanded(controlKey)));expand.dataset.disclosure=controlKey;
    expand.innerHTML=CHEVRON;expand.disabled=unavailable;
    line.append(expand);
    details=document.createElement('div');details.className='rw-visual-fx-details';
    details.hidden=!isExpanded(controlKey)||!settings[id]||unavailable;
    expand.addEventListener('click',()=>{const expanded=!isExpanded(controlKey);setExpanded(controlKey,expanded);
     expand.setAttribute('aria-expanded',String(expanded));details.hidden=!expanded||!effectsStore.get(mode)[id]||unavailable;});
   }
   toggle.addEventListener('click',()=>{
    const next=!effectsStore.get(mode)[id];effectsStore.set(mode,{[id]:next});
    toggle.classList.toggle('active',next);toggle.setAttribute('aria-pressed',String(next));
    if(details)details.hidden=!next||!isExpanded(`fx:${mode}:${id}`)||unavailable;
    markEffectPending();onChange();
   });
   section.append(line);
   if(details){section.append(details);
    const change=key=>value=>{effectsStore.set(mode,{[key]:value});markEffectPending();onChange();};
    if(id==='ao'){
     slider(details,'Strength',settings.aoStrength,0,1,.025,change('aoStrength'),
      'Ambient occlusion strength');
     slider(details,'Radius',settings.aoRadius,2,24,1,change('aoRadius'),
      'Screen-space sampling radius in physical pixels');
    }else if(id==='shadows'){
     slider(details,'Strength',settings.shadowStrength,0,1,.025,change('shadowStrength'),
      'Studio Key Light cast-shadow strength');
    }else if(id==='reflections'){
     slider(details,'Strength',settings.reflectionStrength,0,1,.025,change('reflectionStrength'),
      'Reflection blend strength');
     slider(details,'Distance',settings.reflectionDistance,.5,100,.5,change('reflectionDistance'),
      'Maximum reflection ray distance in world units');
     slider(details,'Roughness',settings.reflectionRoughness,.08,.9,.02,change('reflectionRoughness'),
      'Maximum roughness for scene reflections');
     slider(details,'Quality',settings.reflectionQuality,16,64,16,change('reflectionQuality'),
      'SSR: 16 / 32 / 48 / 64 trace steps. DXR: 1 / 2 / 3 / 4 spatial samples, automatically limited at 1440p and 4K.');
    }
   }
   effectsHost.append(section);
  }
  // Legacy screen-contact simulation stays disabled; the shadow map is geometric.
 }
 // LIGHT-1B: lighting UI is a replaceable RW LIGHTING SYSTEM presentation adapter.
 // Host owns only View Mode, GPU effects and lifecycle notifications.
 const compactLighting=createCompactLightingPanel({host:lightingHost,qualityHost,store,invoke,uiStorage,
  getViewMode:()=>snapshot().mode,onChange,
  onSourceChange:()=>drawEffects()});
 const drawLighting=()=>compactLighting.render();
 drawEffects();
 let lastMode=snapshot().mode;
 let lastProjection=snapshot().projection;
 let lastBeautyAvailability=Boolean(snapshot().nativeReady&&snapshot().supportedModes.includes('beauty'));
 const unsub=toolbar?.subscribe?.(()=>{updateModes();const state=snapshot(),mode=state.mode;
  const beautyAvailable=Boolean(state.nativeReady&&state.supportedModes.includes('beauty'));
  // Only mode/availability changes rebuild controls; pointer drag on AO
  // sliders must not be interrupted by unrelated toolbar notifications.
  if(mode!==lastMode||beautyAvailable!==lastBeautyAvailability||state.projection!==lastProjection){
   const modeChanged=mode!==lastMode;
   lastMode=mode;lastBeautyAvailability=beautyAvailable;lastProjection=state.projection;effectReceipt=null;
   if(modeChanged)drawLighting(); // rebuild mode-gated Studio controls once, not on every frame
   drawEffects();
  }
 });
 updateModes();
 return {element:root,
  setUnavailableReconstructions:items=>rtQuality.setUnavailableReconstructions(items),
  enableNativeOnlyRt:()=>{rtQuality.enableNativeOnlyRt();requestedProfile='PROGRESSIVE_RT';appliedProfile=null;profilePending=true;
   for(const b of profileHost.querySelectorAll('[data-rt-render-profile="INTERACTIVE_RT"]'))b.disabled=true;
   paintProfiles();},
  getRtRenderProfile:()=>requestedProfile,
  updateRtProfileReceipt:(profile,sequence)=>{
   const verified=Number.isSafeInteger(sequence)&&sequence>0&&profile===requestedProfile;
   if(verified===!profilePending&&appliedProfile===profile)return;
   profilePending=!verified;appliedProfile=verified?profile:null;paintProfiles();
  },getRtQualityPreset:()=>rtQuality.getPreset(),getRtQualityDepth:()=>rtQuality.getDepth(),getRtQualityScale:()=>rtQuality.getScale(),getRtQualityTargetSpp:()=>rtQuality.getTargetSpp(),getRtDiagnosticView:()=>rtQuality.getDebugView(),getRtInteractiveIntent:()=>rtQuality.getInteractiveIntent(),getSmoothAngle:()=>smoothAngle.getAngle(),
  updateRtQualityTelemetry:(receipt,mode)=>{
   if(mode==='beauty-progressive')rtQuality.updateTelemetry(receipt);
  },refresh(){drawLighting();drawEffects();},
  updateNativeEffects(values,mode,frame,nvidiaDlaaApplied=false,nvidiaSrApplied=false){
   if(!values||typeof mode!=='string'||!Number.isSafeInteger(frame))return;
   if(effectReceipt?.mode===mode&&effectReceipt.frame===frame)return;
   // Never mark a stale, superseded AA preference as applied. Native
   // provider already verifies exact requested effects against its receipt.
   if(mode==='beauty'&&effectsStore&&
    (effectsStore.get('beauty').aa!==values.aa||effectsStore.get('beauty').dlaa!==values.dlaa||effectsStore.get('beauty').dlssSr!==values.dlssSr))return;
   effectReceipt={values,mode,frame,nvidiaDlaaApplied,nvidiaSrApplied};
   // Updating the frame receipt must NEVER replace a live range input.
   // Replacing the slider on every Present cancelled the pointer drag.
   const node=effectsHost.querySelector('.rw-visual-effects-receipt');
   if(node&&mode===snapshot().mode){node.title=receiptTooltip(mode,effectReceipt);
    node.dataset.state=(values.dlaa&&!nvidiaDlaaApplied)||(values.dlssSr&&!nvidiaSrApplied)?'pending':'applied';node.setAttribute('aria-label',node.title);node.textContent=((values.dlaa&&!nvidiaDlaaApplied)||(values.dlssSr&&!nvidiaSrApplied))?'·':'●';}
   const aaStatus=effectsHost.querySelector('.rw-visual-aa-application');
   if(aaStatus&&mode==='beauty'){
    const requested=effectsStore.getBeautyAaMode();
    const applied=(requested!=='NVIDIA_DLAA'||nvidiaDlaaApplied===true)&&
      (requested!=='NVIDIA_DLSS_SR'||nvidiaSrApplied===true);
    aaStatus.dataset.state=applied?'applied':'pending';
    aaStatus.textContent=applied?`GPU frame #${frame} · ${requested==='NVIDIA_DLAA'?'NVIDIA DLAA':requested==='NVIDIA_DLSS_SR'?'NVIDIA DLSS SR Quality':values.aa?'Spatial AA':'Off'} applied`:
      requested==='NVIDIA_DLSS_SR'?'NVIDIA DLSS SR Quality requested · Beauty fallback (waiting for eligible RTX frame)':
      'NVIDIA DLAA requested · Beauty fallback (waiting for eligible GPU frame)';
   }
  },dispose(){unsub?.();compactLighting.dispose();rtQuality.dispose();}};
}
