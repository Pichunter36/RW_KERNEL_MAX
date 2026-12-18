/** RW LIGHTING SYSTEM — LIGHT-1B compact Studio editor.
 * Replaceable presentation adapter over Appearance 0.1 compatibility, not a second authority.
 * Scene authoring must stay unavailable until an actual persisted Scene/GPU adapter exists.
 */
import {appendRWSlider} from '../../appearance_controls.js';
import {LIGHT_PRESETS} from '../../preview_lighting.js';
import {createArtistHDRILibrary,describeHDRIError} from '../../artist_hdri_library_client.js';
import {lightingSourceFlags,nextLegacyLightingMode,presetMatches} from './presentation_policy.js';
export const COMPACT_LIGHTING_UI_KEY='rw.kernel.max.lighting.compact.v1';
const ICON={
 studio:'<circle cx="12" cy="12" r="4"/><path d="M12 2v3M12 19v3M2 12h3M19 12h3M4.9 4.9l2.1 2.1M17 17l2.1 2.1M19.1 4.9L17 7M7 17l-2.1 2.1"/>',
 scene:'<path d="M8 3h8M10 3v7l-5 7h14l-5-7V3M8 17v3h8v-3"/>',
 hdri:'<circle cx="12" cy="12" r="9"/><path d="M3 12h18M12 3c-4 5-4 13 0 18M12 3c4 5 4 13 0 18"/>',
 camera:'<path d="M3 7h4l2-3h6l2 3h4v13H3z"/><circle cx="12" cy="13" r="4"/>',
 world:'<circle cx="12" cy="12" r="9"/><path d="M3 12h18M12 3c-4 5-4 13 0 18M12 3c4 5 4 13 0 18"/>',
 power:'<path d="M12 3v9M7 5a9 9 0 1 0 10 0"/>',
 chevron:'<path d="m7 10 5 5 5-5"/>',
 plus:'<path d="M12 4v16M4 12h16"/>',
 remove:'<path d="M4 7h16M10 11v7M14 11v7M6 7l1 14h10l1-14M9 7V4h6v3"/>',
 reset:'<path d="M3 11a9 9 0 1 1 2.6 6.4M3 4v7h7"/>'
};
function svg(key){return `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${ICON[key]}</svg>`;}
function node(tag,cls,text){const n=document.createElement(tag);if(cls)n.className=cls;if(text!==undefined)n.textContent=text;return n;}
function button(icon,label,active,handler){const b=node('button','rw-lighting-action');b.type='button';b.title=label;b.setAttribute('aria-label',label);b.setAttribute('aria-pressed',String(Boolean(active)));b.classList.toggle('active',Boolean(active));b.innerHTML=svg(icon);if(handler)b.addEventListener('click',handler);return b;}
function slider(where,label,value,min,max,step,change){return appendRWSlider(where,label,value,min,max,step,change);}
// LIGHT-2B-UX: keep the full pose in the wire contract, but give Studio
// artists only continuous rig-relative position sliders. A centered tick is
// zero; sliding updates the existing Appearance/0.3 + DXR V5 path immediately.
// Local rotation remains available to future Scene Light editors, not here.
function positionAxisSliders(where,light,offsetR,onAxis,onReset){
 const container=node('div','rw-lighting-position-axes');
 for(const [i,axis] of ['X','Y','Z'].entries()){
  const row=node('label','rw-lighting-position-axis-row');
  row.append(node('span','rw-lighting-position-axis-label',axis));
  const track=node('span','rw-lighting-position-track');
  const input=node('input','rw-lighting-position-slider');input.type='range';
  input.min='-3';input.max='3';input.step='0.05';input.value=String(offsetR[i]);
  input.dataset.positionAxis=axis;
  input.setAttribute('aria-label',`${light} position ${axis} (studio rig radii)`);
  input.title=`${light}: ${axis} offset relative to Studio Rig (−3 to +3 scene radii)`;
  const out=node('output','rw-lighting-position-value',Number(offsetR[i]).toFixed(2));
  input.addEventListener('input',()=>{
   const value=Number(input.value);
   out.textContent=value.toFixed(2);
   onAxis(i,value); // live GPU update: no panel rebuild while pointer is down
  });
  track.append(input);row.append(track,out);container.append(row);
 }
 const foot=node('div','rw-lighting-position-footer');
 foot.append(node('span','rw-lighting-position-hint','±3 × model radius · 0 = rig default'));
 const reset=node('button','rw-lighting-position-reset');reset.type='button';
 reset.title=`Reset ${light} position to Studio Rig default`;
 reset.setAttribute('aria-label',`Reset ${light} position X Y Z`);
 reset.innerHTML=svg('reset')+'<span>Reset</span>';
 reset.addEventListener('click',onReset);foot.append(reset);
 container.append(foot);where.append(container);return container;
}
const srgbToLinear=x=>x<=.04045?x/12.92:Math.pow((x+.055)/1.055,2.4);
const linearToSrgb=x=>x<=.0031308?12.92*x:1.055*Math.pow(x,1/2.4)-.055;
function rgbHex(linear){return '#'+linear.map(x=>Math.round(Math.min(1,Math.max(0,linearToSrgb(x)))*255).toString(16).padStart(2,'0')).join('');}
function hexLinear(hex){return [1,3,5].map(i=>srgbToLinear(parseInt(hex.slice(i,i+2),16)/255));}

export function createCompactLightingPanel({host,qualityHost=null,shadingHost=null,store,onChange=()=>{},onSourceChange=()=>{},getViewMode=()=> 'solid',invoke=null,uiStorage=null}){
 if(!host||!store||typeof store.getLighting!=='function')throw Error('RW_LIGHTING_COMPACT_HOST_INVALID');
 const ui=uiStorage??globalThis.localStorage??null;
 let expanded='';
 let positionExpanded='';
 let showLegacy=false;
 let showStudioLights=false,showEnvironment=false,showRig=false;
 try{const saved=JSON.parse(ui?.getItem(COMPACT_LIGHTING_UI_KEY)||'{}');
  if(typeof saved?.expanded==='string'&&/^(?:key|fill|rim|environment|studio:user-[0-9]{4,})$/.test(saved.expanded))expanded=saved.expanded;
  if(typeof saved?.positionExpanded==='string'&&/^(?:key|fill|rim|studio:user-[0-9]{4,})$/.test(saved.positionExpanded))positionExpanded=saved.positionExpanded;
  showLegacy=saved?.legacy===true;
  showStudioLights=saved?.studioLights===true;
  showEnvironment=saved?.environment===true;
  showRig=saved?.rig===true;
 }catch{}
 const saveUi=()=>{try{ui?.setItem(COMPACT_LIGHTING_UI_KEY,JSON.stringify({expanded,positionExpanded,legacy:showLegacy,studioLights:showStudioLights,environment:showEnvironment,rig:showRig}));}catch{}};
 const refreshPresetIndicators=()=>{
  const row=host.querySelector('.rw-lighting-preset-row');if(!row)return;
  const match=presetMatches(store.getLighting(),LIGHT_PRESETS);
  for(const option of row.querySelectorAll('.rw-lighting-preset')){
   const active=option.dataset.lightingPreset===match;
   option.classList.toggle('active',active);option.setAttribute('aria-pressed',String(active));
  }
  let custom=row.querySelector('.rw-lighting-custom');
  if(match==='CUSTOM'&&!custom){custom=node('span','rw-lighting-custom','CUSTOM');row.append(custom);}
  else if(match!=='CUSTOM'&&custom)custom.remove();
 };
 const update=patch=>{store.setLighting(patch);onChange();refreshPresetIndicators();};
 const library=typeof invoke==='function'?createArtistHDRILibrary({invoke,lightingStore:store,onChange}):null;
 let busy=false,error='';
 const lastIntensity={key:null,fill:null,rim:null};
 const setMode=action=>{const old=store.getLighting().mode;
  const next=nextLegacyLightingMode(old,action);
  if(next!==old){update({mode:next});render();onSourceChange();}
 };
 const section=(title)=>{const n=node('div','rw-lighting-section');if(title)n.append(node('div','rw-lighting-section-heading',title));host.append(n);return n;};
 // Compact lighting: presets and source switches are always visible, but
 // detailed rigs, lights and environment editors are collapsed by default.
 const foldSection=(title,isOpen,toggle)=>{
  const outer=section();const head=node('button','rw-lighting-section-toggle');
  head.type='button';head.dataset.lightingSection=title;
  head.setAttribute('aria-expanded',String(isOpen));head.title=`${isOpen?'Collapse':'Expand'} ${title}`;
  head.append(node('span',null,title));head.insertAdjacentHTML('beforeend',svg('chevron'));
  head.addEventListener('click',()=>{toggle();saveUi();render();});outer.append(head);
  const body=node('div','rw-lighting-section-body');body.hidden=!isOpen;outer.append(body);
  return body;
 };
 const applyPreset=name=>{store.setPreset(name);onChange();render();};
 const lightDetail=(name,key,settings,progressive)=>{
  const row=node('div','rw-lighting-source-row');row.dataset.lightUid=`studio:${key}`;
  const power=button('power',`${name}: ${settings[key]>0?'turn off':'turn on'} (zero brightness legacy mapping)`,settings[key]>0,()=>{
   const current=store.getLighting()[key];if(current>0){lastIntensity[key]=current;update({[key]:0});}
   else update({[key]:lastIntensity[key]??LIGHT_PRESETS[store.getLighting().preset]?.[key]??1});
   render();
  });power.classList.add('rw-lighting-source-power');row.append(power);
  const label=node('button','rw-lighting-source-expand');label.type='button';label.dataset.lightEditor=key;
  label.setAttribute('aria-expanded',String(expanded===key));label.title=`Edit ${name} light`;
  label.append(node('span','rw-lighting-source-name',name),node('span','rw-lighting-source-intensity',settings[key].toFixed(2)));
  label.insertAdjacentHTML('beforeend',svg('chevron'));
  label.addEventListener('click',()=>{expanded=expanded===key?'':key;saveUi();render();});row.append(label);
  const group=node('div','rw-lighting-light-row-group');group.append(row);
  if(expanded===key){const details=node('div','rw-lighting-light-details');
   slider(details,'Brightness',settings[key],0,8,.05,v=>{update({[key]:v});const num=group.querySelector('.rw-lighting-source-intensity');if(num)num.textContent=v.toFixed(2);});
   if(progressive){
    const index=['key','fill','rim'].indexOf(key);
    const detail=settings.studioLightDetails[index];
    const setDetail=patch=>{
     const next=store.getLighting().studioLightDetails.map((v,j)=>j===index?{...v,...patch}:v);
     update({studioLightDetails:next});
    };
    slider(details,'Base size',settings[key+'Size']??1,.25,3,.05,v=>update({[key+'Size']:v}));
    slider(details,'Width',detail.widthScale,.25,3,.05,v=>setDetail({widthScale:v}));
    slider(details,'Height',detail.heightScale,.25,3,.05,v=>setDetail({heightScale:v}));
    const cr=node('label','rw-lighting-color-row');cr.append(node('span',null,'Color'));
    const picker=node('input');picker.type='color';picker.value=rgbHex(detail.colorLinear);
    picker.dataset.lightColor=key;picker.title=name+' emitted color';
    picker.addEventListener('input',()=>setDetail({colorLinear:hexLinear(picker.value)}));
    cr.append(picker);details.append(cr);
    const pose=settings.studioLightPoses[index];
    const setPose=(field,axis,value)=>{
     const next=store.getLighting().studioLightPoses.map((p,j)=>j===index?
       {...p,[field]:p[field].map((v,i)=>i===axis?value:v)}:p);
     update({studioLightPoses:next});
    };
    const positionHead=node('button','rw-lighting-position-toggle');positionHead.type='button';
    positionHead.dataset.positionEditor=key;
    positionHead.setAttribute('aria-expanded',String(positionExpanded===key));
    positionHead.append(node('span',null,'POSITION · XYZ'),node('span','rw-lighting-position-summary',pose.offsetR.map(v=>v.toFixed(2)).join(' / ')));
    positionHead.insertAdjacentHTML('beforeend',svg('chevron'));
    positionHead.addEventListener('click',()=>{positionExpanded=positionExpanded===key?'':key;saveUi();render();});
    details.append(positionHead);
    if(positionExpanded===key)positionAxisSliders(details,name,pose.offsetR,
     (axis,value)=>{setPose('offsetR',axis,value);
      positionHead.querySelector('.rw-lighting-position-summary').textContent=
       store.getLighting().studioLightPoses[index].offsetR.map(v=>v.toFixed(2)).join(' / ');},
     ()=>{const next=store.getLighting().studioLightPoses.map((p,j)=>j===index?{...p,offsetR:[0,0,0]}:p);
      update({studioLightPoses:next});render();});
    // Projects authored in S4/S5 may contain nonzero rotation. Never discard
    // it silently: offer explicit reset without reinstating rotation editors.
    if(pose.rotationDegXYZ.some(v=>v!==0)){
     const legacy=node('div','rw-lighting-legacy-rotation');
     legacy.append(node('span',null,'Legacy orientation active'));
     const reset=node('button','rw-lighting-position-reset','Reset orientation');reset.type='button';
     reset.title='Reset previous Studio light rotation (position is preserved)';
     reset.addEventListener('click',()=>{const next=store.getLighting().studioLightPoses.map((p,j)=>
       j===index?{...p,rotationDegXYZ:[0,0,0]}:p);
       update({studioLightPoses:next});render();});
     legacy.append(reset);details.append(legacy);
    }
   }
   group.append(details);
  }
  return group;
 };
 // LIGHT-3: UI adapter edits only module-owned, strictly validated user Studio lights.
 // These are DXR Progressive lights; Raster/Scene do not falsely claim support.
 const userCommand=command=>{store.studioLightCommand(command);onChange();refreshPresetIndicators();};
 const addUserLight=(source=null)=>{
  userCommand({type:'ADD',source});
  expanded=store.getLighting().userStudioLights.at(-1).lightUid;
  positionExpanded='';saveUi();render();
 };
 const userLightDetail=(light)=>{
  const uid=light.lightUid;
  const group=node('div','rw-lighting-light-row-group rw-lighting-user-light');group.dataset.lightUid=uid;
  const row=node('div','rw-lighting-source-row');
  const power=button('power',`${light.name}: ${light.enabled?'disable':'enable'}`,light.enabled,()=>{
   userCommand({type:'UPDATE',lightUid:uid,patch:{enabled:!store.getLighting().userStudioLights.find(l=>l.lightUid===uid).enabled}});render();
  });power.classList.add('rw-lighting-source-power');row.append(power);
  const label=node('button','rw-lighting-source-expand');label.type='button';label.dataset.lightEditor=uid;
  label.setAttribute('aria-expanded',String(expanded===uid));label.title=`Edit ${light.name}`;
  label.append(node('span','rw-lighting-source-name',light.name),node('span','rw-lighting-source-intensity',light.intensity.toFixed(2)));
  label.insertAdjacentHTML('beforeend',svg('chevron'));label.addEventListener('click',()=>{
   expanded=expanded===uid?'':uid;positionExpanded='';saveUi();render();
  });row.append(label);
  const duplicate=button('plus',`Duplicate ${light.name}`,false,()=>{
   userCommand({type:'DUPLICATE',lightUid:uid});expanded=store.getLighting().userStudioLights.at(-1).lightUid;
   positionExpanded='';saveUi();render();
  });duplicate.classList.add('rw-lighting-user-action');row.append(duplicate);
  const remove=button('remove',`Remove ${light.name}`,false,()=>{
   userCommand({type:'REMOVE',lightUid:uid});if(expanded===uid)expanded='';
   if(positionExpanded===uid)positionExpanded='';saveUi();render();
  });remove.classList.add('rw-lighting-user-action');row.append(remove);
  group.append(row);
  if(expanded!==uid)return group;
  const details=node('div','rw-lighting-light-details');
  const renameRow=node('label','rw-lighting-user-rename');renameRow.append(node('span',null,'Name'));
  const nameField=node('input');nameField.type='text';nameField.maxLength=64;nameField.value=light.name;
  nameField.setAttribute('aria-label','Studio light name');
  nameField.addEventListener('change',()=>{
   const name=nameField.value.trim();if(!name){nameField.value=store.getLighting().userStudioLights.find(l=>l.lightUid===uid).name;return;}
   userCommand({type:'UPDATE',lightUid:uid,patch:{name}});
   label.querySelector('.rw-lighting-source-name').textContent=name;
  });renameRow.append(nameField);details.append(renameRow);
  const patch=(field,value)=>userCommand({type:'UPDATE',lightUid:uid,patch:{[field]:value}});
  slider(details,'Brightness',light.intensity,0,8,.05,v=>{
   patch('intensity',v);label.querySelector('.rw-lighting-source-intensity').textContent=v.toFixed(2);
  });
  slider(details,'Width',light.widthScale,.25,3,.05,v=>patch('widthScale',v));
  slider(details,'Height',light.heightScale,.25,3,.05,v=>patch('heightScale',v));
  const cr=node('label','rw-lighting-color-row');cr.append(node('span',null,'Color'));
  const picker=node('input');picker.type='color';picker.value=rgbHex(light.colorLinear);
  picker.dataset.lightColor=uid;picker.title=light.name+' emitted color';
  picker.addEventListener('input',()=>patch('colorLinear',hexLinear(picker.value)));
  cr.append(picker);details.append(cr);
  const positionHead=node('button','rw-lighting-position-toggle');positionHead.type='button';
  positionHead.dataset.positionEditor=uid;positionHead.setAttribute('aria-expanded',String(positionExpanded===uid));
  positionHead.append(node('span',null,'POSITION · XYZ'),node('span','rw-lighting-position-summary',light.offsetR.map(v=>v.toFixed(2)).join(' / ')));
  positionHead.insertAdjacentHTML('beforeend',svg('chevron'));
  positionHead.addEventListener('click',()=>{positionExpanded=positionExpanded===uid?'':uid;saveUi();render();});
  details.append(positionHead);
  if(positionExpanded===uid)positionAxisSliders(details,light.name,light.offsetR,(axis,value)=>{
   const current=store.getLighting().userStudioLights.find(l=>l.lightUid===uid);
   patch('offsetR',current.offsetR.map((v,i)=>i===axis?value:v));
   positionHead.querySelector('.rw-lighting-position-summary').textContent=store.getLighting().userStudioLights
     .find(l=>l.lightUid===uid).offsetR.map(v=>v.toFixed(2)).join(' / ');
  },()=>{patch('offsetR',[0,0,0]);render();});
  group.append(details);return group;
 };
 async function selectHdri(id){busy=true;error='';render();try{await library.activate(id);}catch(e){error=String(e?.message||e);}finally{busy=false;render();}}
 async function removeHdri(id){busy=true;error='';render();try{await library.remove(id);}catch(e){error=String(e?.message||e);}finally{busy=false;render();}}
 async function importHdri(file){busy=true;error='Converting / installing environment…';render();try{await library.importFile(file);error='';}catch(e){error=describeHDRIError(e,{name:file.name});}finally{busy=false;render();}}
 function render(){host.replaceChildren();const s=store.getLighting(), flags=lightingSourceFlags(s.mode);
  const progressive=getViewMode()==='beauty-progressive';
  if(flags.studio){
   const pres=section('QUICK PRESETS');const options=node('div','rw-lighting-preset-row');
   const match=presetMatches(s,LIGHT_PRESETS);
   for(const name of Object.keys(LIGHT_PRESETS)){const b=node('button','rw-lighting-preset',name);b.type='button';
    b.dataset.lightingPreset=name;b.classList.toggle('active',match===name);b.setAttribute('aria-pressed',String(match===name));
    b.addEventListener('click',()=>applyPreset(name));options.append(b);}
   if(match==='CUSTOM')options.append(node('span','rw-lighting-custom','CUSTOM'));
   pres.append(options);
  }
  const source=section('LIGHT SOURCE');const switches=node('div','rw-lighting-source-buttons');
  const studio=button('studio','Studio lights',flags.studio,()=>setMode('TOGGLE_STUDIO'));studio.disabled=flags.studio&&!flags.hdri;
  studio.dataset.source='STUDIO';studio.append(node('span',null,'Studio'));switches.append(studio);
  const scene=button('scene','Scene lights: available after LIGHT-4',false);scene.disabled=true;scene.dataset.source='SCENE';scene.append(node('span',null,'Scene'));switches.append(scene);
  const env=button('hdri','HDRI environment',flags.hdri,()=>setMode('TOGGLE_HDRI'));env.disabled=flags.hdri&&!flags.studio;
  env.dataset.source='HDRI';env.append(node('span',null,'+ HDRI'));switches.append(env);source.append(switches);
  if(flags.studio){
   if(progressive){const rig=foldSection('RIG TRANSFORM',showRig,()=>{showRig=!showRig;});
    if(showRig){const modes=node('div','rw-lighting-rig-buttons');
    const camera=button('camera','Camera Follow',s.studioRigMode==='CAMERA_FOLLOW',()=>{update({studioRigMode:'CAMERA_FOLLOW'});render();});
    const world=button('world','World Locked',s.studioRigMode==='WORLD_LOCKED',()=>{update({studioRigMode:'WORLD_LOCKED'});render();});
    camera.append(node('span',null,'Camera'));world.append(node('span',null,'World'));
    modes.append(camera,world);rig.append(modes);
    if(s.studioRigMode==='WORLD_LOCKED')slider(rig,'Azimuth',s.studioRigAzimuthDeg,0,360,1,v=>update({studioRigAzimuthDeg:v}));}
   }
   const list=foldSection('LIGHTS · STUDIO',showStudioLights,()=>{showStudioLights=!showStudioLights;});
   if(showStudioLights){list.append(node('p','rw-lighting-help','System lights · cannot be deleted'));
   for(const [name,key] of [['KEY','key'],['FILL','fill'],['RIM','rim']])list.append(lightDetail(name,key,s,progressive));
   if(progressive){
    const userHeading=node('div','rw-lighting-user-heading');
    userHeading.append(node('span',null,`USER LIGHTS · ${s.userStudioLights.length}`));
    const add=button('plus','Add Studio Light',false,()=>addUserLight());
    add.dataset.lightAdd='user';add.disabled=s.userStudioLights.length>=253;
    add.classList.add('rw-lighting-user-action');userHeading.append(add);list.append(userHeading);
    for(const light of s.userStudioLights)list.append(userLightDetail(light));
   }else if(s.userStudioLights.length){list.append(node('p','rw-lighting-help',
     `${s.userStudioLights.length} custom Studio lights · active in Beauty Progressive only`));}
   } // end folded Studio lights editor
  }
  if(flags.hdri){
   const e=foldSection('ENVIRONMENT',showEnvironment,()=>{showEnvironment=!showEnvironment;});
   if(showEnvironment){const assets=library?.current()??{items:[],active:''};
   const row=node('div','rw-hdri-library-row');
   const select=node('select','rw-hdri-library-select');select.setAttribute('aria-label','Active HDRI environment');
   const builtin=node('option',null,'Built-in Studio HDRI');builtin.value='';select.append(builtin);
   for(const item of assets.items){const o=node('option',null,item.name);o.value=item.id;select.append(o);}
   select.value=assets.active;select.disabled=!library||busy;
   select.addEventListener('change',()=>void selectHdri(select.value));row.append(select);
   const upload=node('input');upload.type='file';upload.accept='.hdr,.rwib';upload.hidden=true;upload.setAttribute('aria-label','Import HDRI');
   upload.addEventListener('change',()=>{if(upload.files?.[0])void importHdri(upload.files[0]);});
   const add=node('button','rw-hdri-library-action');add.type='button';add.setAttribute('aria-label','Import HDRI');add.title='Import HDRI';add.innerHTML=svg('plus');
   add.disabled=!library||busy;add.addEventListener('click',()=>upload.click());
   const remove=node('button','rw-hdri-library-action');remove.type='button';remove.setAttribute('aria-label','Remove HDRI');remove.title='Remove HDRI';remove.innerHTML=svg('remove');
   remove.disabled=!library||busy||!assets.active;remove.addEventListener('click',()=>void removeHdri(assets.active));
   row.append(add,upload,remove);e.append(row);
   slider(e,'Strength',s.environment,0,3,.025,v=>update({environment:v}));
   slider(e,'Rotation',s.environmentRotationDeg,0,360,1,v=>update({environmentRotationDeg:v}));
   if(error)e.append(node('p','rw-lighting-help',error));}
  }
  // Reuse the reserved bottom View Settings area for the independent RT
  // Quality adapter. The QUALITY controls do not belong to Studio Lighting;
  // moving their existing host preserves the selected preset and listeners.
  const legacy=section();
  // RT_UI_1: Quality/Reconstruction are top-level render settings, never nested in Lighting.
  const disclosure=node('button','rw-lighting-legacy-toggle',showLegacy?'Hide additional settings':'Additional settings');
  disclosure.type='button';disclosure.setAttribute('aria-expanded',String(showLegacy));
  disclosure.addEventListener('click',()=>{showLegacy=!showLegacy;saveUi();render();});legacy.append(disclosure);
  if(showLegacy){const details=node('div','rw-lighting-legacy-details');
   slider(details,'Exposure',s.exposure,.25,4,.05,v=>update({exposure:v}));
   if(flags.studio)slider(details,'Ambient',s.ambient,0,2,.025,v=>update({ambient:v}));
   legacy.append(details);
  }
 }
 // Loading the HDRI library is independent of source mode and must not rebuild on every GPU present.
 if(library)void library.refresh().then(()=>render()).catch(e=>{error=String(e?.message||e);render();});
 else render();
 return {element:host,render,dispose(){}};
}
