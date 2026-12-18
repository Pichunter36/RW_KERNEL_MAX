/** R8-RC42 VS3-A: mode-scoped viewer preferences, never Document geometry.
 * Capability filtering is strict: no fake AO/Contact/AA for topology overlays.
 * Contact is hidden until genuine geometric shadow maps are implemented.
 */
import {assertWorkingBeautyAaMode} from './renderer/beauty_aa_policy.js';
export const VIEWPORT_EFFECTS_KEY='rw.kernel.max.viewport.effects.v1';
export const EFFECT_MODES=Object.freeze({
 solid:Object.freeze(['aa','ao','shadows']),
 'solid-feature':Object.freeze(['aa','ao','shadows']),
 'solid-wire':Object.freeze(['aa','ao','shadows']),
 wire:Object.freeze(['aa']),
 'hidden-line':Object.freeze([]),
 'x-ray':Object.freeze(['aa']),
 ghost:Object.freeze(['aa']),
 clay:Object.freeze(['aa','ao']),
 beauty:Object.freeze(['aa','ao','shadows','reflections']),
 'beauty-progressive':Object.freeze([]),
 depth:Object.freeze([]),
});
export const EFFECT_DEFAULTS=Object.freeze({aa:false,ao:false,contact:false,aoStrength:.7,aoRadius:14,contactStrength:.5,shadows:false,shadowStrength:.85,reflections:false,reflectionStrength:.85,reflectionDistance:25,reflectionRoughness:.55,reflectionQuality:32});
const validNum=(x,a,b,defaultValue)=>Number.isFinite(x)?Math.min(b,Math.max(a,x)):defaultValue;
export function normalizeModeEffects(mode,values={}){
 if(!Object.hasOwn(EFFECT_MODES,mode))throw Error('RW_VS3_MODE_UNKNOWN');
 const allowed=EFFECT_MODES[mode];
 return Object.freeze({
  aa:allowed.includes('aa')&&values.aa===true,
  dlaa:mode==='beauty'&&values.dlaa===true&&values.aa!==true&&values.dlssSr!==true,
  dlssSr:mode==='beauty'&&values.dlssSr===true&&values.aa!==true&&values.dlaa!==true,
  ao:allowed.includes('ao')&&values.ao===true,
  contact:false, // disabled legacy screen-space approximation
  shadows:allowed.includes('shadows')&&values.shadows===true,
  reflections:allowed.includes('reflections')&&values.reflections===true,
  aoStrength:validNum(values.aoStrength,0,1,EFFECT_DEFAULTS.aoStrength),
  aoRadius:validNum(values.aoRadius,2,24,EFFECT_DEFAULTS.aoRadius),
  contactStrength:validNum(values.contactStrength,0,1,EFFECT_DEFAULTS.contactStrength),
  shadowStrength:validNum(values.shadowStrength,0,1,EFFECT_DEFAULTS.shadowStrength),
  reflectionStrength:validNum(values.reflectionStrength,0,1,EFFECT_DEFAULTS.reflectionStrength),
  reflectionDistance:validNum(values.reflectionDistance,.5,100,EFFECT_DEFAULTS.reflectionDistance),
  reflectionRoughness:validNum(values.reflectionRoughness,.08,.9,EFFECT_DEFAULTS.reflectionRoughness),
  reflectionQuality:[16,32,48,64].includes(values.reflectionQuality)?values.reflectionQuality:EFFECT_DEFAULTS.reflectionQuality,
 });
}
export function createViewportEffectsStore(storage=null){
 let prior={};try{prior=JSON.parse(storage?.getItem(VIEWPORT_EFFECTS_KEY)||'{}')||{}}catch{}
 const states=Object.fromEntries(Object.keys(EFFECT_MODES).map(mode=>[mode,
  normalizeModeEffects(mode,prior?.[mode]&&typeof prior[mode]==='object'?prior[mode]:{})]));
 // Migration from the already deployed Beauty AA boolean is lossless.
 // AA method remains a VIEWER preference: it never enters Rust's strict
 // Pilot Resource or RW_KERNEL document. DLAA is an additive viewer-only native field.
 let beautyAaMode=['OFF','SPATIAL','NVIDIA_DLAA','NVIDIA_DLSS_SR'].includes(prior?.beautyAaMode)?
  prior.beautyAaMode:(states.beauty.aa?'SPATIAL':'OFF');
 states.beauty=normalizeModeEffects('beauty',{...states.beauty,aa:beautyAaMode==='SPATIAL',dlaa:beautyAaMode==='NVIDIA_DLAA',dlssSr:beautyAaMode==='NVIDIA_DLSS_SR'});
 const save=()=>{try{storage?.setItem(VIEWPORT_EFFECTS_KEY,JSON.stringify({...states,beautyAaMode}))}catch{}};
 return Object.freeze({
  get(mode){return {...states[mode]??normalizeModeEffects(mode)}} ,
  getBeautyAaMode(){return beautyAaMode;},
  setBeautyAaMode(mode){
   assertWorkingBeautyAaMode(mode);
   if(beautyAaMode===mode)return this.get('beauty');
   beautyAaMode=mode;states.beauty=normalizeModeEffects('beauty',{...states.beauty,aa:mode==='SPATIAL',dlaa:mode==='NVIDIA_DLAA',dlssSr:mode==='NVIDIA_DLSS_SR'});
   save();return this.get('beauty');
  },
  set(mode,values){
   const prev=this.get(mode);states[mode]=normalizeModeEffects(mode,{...prev,...values});
   // Backward compatible for existing tests/QA that directly update aa.
   if(mode==='beauty'&&(Object.hasOwn(values,'aa')||Object.hasOwn(values,'dlaa')||Object.hasOwn(values,'dlssSr')))beautyAaMode=states.beauty.dlssSr?'NVIDIA_DLSS_SR':(states.beauty.dlaa?'NVIDIA_DLAA':(states.beauty.aa?'SPATIAL':'OFF'));
   save();return this.get(mode);
  },
  reset(mode){states[mode]=normalizeModeEffects(mode);
   if(mode==='beauty')beautyAaMode='OFF';save();return this.get(mode)},
 });
}
