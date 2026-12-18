/** S197: bounded parameter-only texture drafts. Never carries image bytes or mutates authority. */
import {TEXTURE_INPUTS,VALUE_TRANSFORM_INPUTS,setMappingRepeat,setMappingRepeatAxes,setUvTransform,setNormalStrength,setValueTransform} from './material_texture_drafts.js';
const exact=(o,ks)=>o&&typeof o==='object'&&!Array.isArray(o)&&Object.keys(o).length===ks.length&&ks.every(k=>Object.hasOwn(o,k));
const range=(v,min,max)=>typeof v==='number'&&Number.isFinite(v)&&v>=min&&v<=max;
export function validTextureChange(t){
 if(!t||!TEXTURE_INPUTS.some(([id])=>id===t.input))return false;
 switch(t.kind){
 case 'setTextureRepeatAxes':return exact(t,['kind','input','repeatMm','repeatVMm'])&&range(t.repeatMm,1,10000)&&range(t.repeatVMm,1,10000);
 case 'setTextureRepeat':return exact(t,['kind','input','repeatMm'])&&range(t.repeatMm,1,10000);
 case 'setTextureUvTransform':return exact(t,['kind','input','transform'])&&exact(t.transform,['rotationDeg','offsetU','offsetV'])&&range(t.transform.rotationDeg,-180,180)&&range(t.transform.offsetU,-1,1)&&range(t.transform.offsetV,-1,1);
 case 'setTextureNormalStrength':return exact(t,['kind','input','strength'])&&t.input==='geometry_normal'&&range(t.strength,0,1);
 case 'setTextureValueTransform':return exact(t,['kind','input','transform'])&&VALUE_TRANSFORM_INPUTS.includes(t.input)&&exact(t.transform,['factor','bias','invert'])&&range(t.transform.factor,0,1)&&range(t.transform.bias,0,1)&&t.transform.factor+t.transform.bias<=1&&typeof t.transform.invert==='boolean';
 default:return false;
 }
}
export const isTextureDraft=c=>exact(c,['texture'])&&validTextureChange(c.texture);
export function projectTextureDraft(d,id,changes){
 if(d?.generatorSources){const {generatorSources,...staticDrafts}=d;d=staticDrafts;}
 if(!isTextureDraft(changes)||typeof id!=='string'||!id.startsWith('user:'))throw Error('MATERIAL_TEXTURE_LIVE_INVALID');
 const t=changes.texture,users=new Set((d?.bindings??[]).map(b=>b.materialId));
 if(!d?.bindings?.some(b=>b.materialId===id&&b.input===t.input))throw Error('MATERIAL_TEXTURE_LIVE_UNBOUND');
 let next;
 switch(t.kind){
 case 'setTextureRepeatAxes':next=setMappingRepeatAxes(d,id,t.input,t.repeatMm,t.repeatVMm,users);break;
 case 'setTextureRepeat':next=setMappingRepeat(d,id,t.input,t.repeatMm,users);break;
 case 'setTextureUvTransform':next=setUvTransform(d,id,t.input,t.transform,users);break;
 case 'setTextureNormalStrength':next=setNormalStrength(d,id,t.input,t.strength,users);break;
 case 'setTextureValueTransform':next=setValueTransform(d,id,t.input,t.transform,users);break;
 }
 // Existing canonical setter validates all bindings, including shared mappings.
 // Retain original immutable assets (no draft can change resource identity).
 return {assets:d.assets,bindings:next.bindings};
}
export const sameTextureBindings=(a,b)=>JSON.stringify(a.bindings)===JSON.stringify(b.bindings);

// S198: index space is a presentation-only choice. Persist and transmit mm, never indices.
// Dense practical 10–100 mm interval; broader engineering ladder above it.
export const REPEAT_MM_STEPS=Object.freeze([1,2,5,10,20,30,40,50,60,70,80,90,100,150,200,300,400,500,700,1000,1500,2000,3000,5000,7000,10000]);
export const repeatSliderScale=Object.freeze({
 min:0,max:REPEAT_MM_STEPS.length-1,step:1,
 encode(mm){
  if(!Number.isFinite(mm)||mm<1||mm>10000)throw Error('MATERIAL_REPEAT_MM_RANGE');
  let nearest=0;
  for(let i=1;i<REPEAT_MM_STEPS.length;i++)if(Math.abs(Math.log(mm/REPEAT_MM_STEPS[i]))<Math.abs(Math.log(mm/REPEAT_MM_STEPS[nearest])))nearest=i;
  return nearest;
 },
 decode(index){if(!Number.isInteger(index)||index<0||index>=REPEAT_MM_STEPS.length)throw Error('MATERIAL_REPEAT_SLIDER_INDEX');return REPEAT_MM_STEPS[index];},
 text:mm=>`${mm} mm`,
});

// One scalar gesture, shared by slider and precise input. The operation factory
// captures the complete canonical tuple (UV or factor/bias), not just one member.
export function wireTextureScalar({slider,number,label,value,gesture,guard,operation,scrubValue,limits,sliderScale=null,onDisplay=()=>{}}){
 let owner=null,drag=null,cancelled=false,token;
 const syncSlider=v=>{slider.value=String(sliderScale?sliderScale.encode(v):v);if(sliderScale)slider.setAttribute('aria-valuetext',sliderScale.text(v));};
 const sync=v=>{syncSlider(v);number.value=String(v);};
 const readSlider=()=>sliderScale?sliderScale.decode(Number(slider.value)):Number(slider.value);
 sync(value);
 const valid=()=>number.value!==''&&number.checkValidity();
 const begin=source=>{if(owner===source&&gesture.active)return;owner=source;token=gesture.begin('texture',operation(value),guard());};
 const update=v=>{sync(v);if(gesture.update('texture',operation(v),token))onDisplay(v);};
 const finish=v=>{const was=owner;owner=null;drag=null;if(was)gesture.finish('texture',operation(v),token);};
 const abort=()=>{owner=null;drag=null;const owned=gesture.cancel(token);sync(value);if(owned)onDisplay(value);};
 slider.addEventListener('pointerdown',()=>{cancelled=false;});
 slider.addEventListener('keydown',e=>{if(e.key!=='Escape')cancelled=false;});
 slider.addEventListener('input',()=>{if(cancelled){sync(value);return;}begin(slider);update(readSlider());});
 slider.addEventListener('change',()=>{if(owner===slider)finish(readSlider());});
 slider.addEventListener('pointercancel',()=>{if(owner===slider){cancelled=true;abort();}});
 slider.addEventListener('blur',()=>{if(owner===slider)abort();});
 number.addEventListener('input',()=>{begin(number);if(valid()){syncSlider(Number(number.value));if(gesture.update('texture',operation(Number(number.value)),token))onDisplay(Number(number.value));}});
 const settle=()=>{if(owner===number){if(valid())finish(Number(number.value));else abort();}};
 number.addEventListener('change',settle);number.addEventListener('blur',settle);
 number.addEventListener('keydown',e=>{if(e.key==='Enter'){e.preventDefault();settle();}});
 for(const control of [slider,number,label])control.addEventListener('keydown',e=>{if(e.key==='Escape'&&owner){e.preventDefault();e.stopPropagation();if(owner===slider)cancelled=true;abort();}});
 label.style.cursor='ew-resize';label.tabIndex=0;label.title='Drag to scrub; Shift fine, Ctrl coarse';
 label.addEventListener('pointerdown',e=>{if(e.button!==0)return;e.preventDefault();label.focus();begin(label);drag={id:e.pointerId,x:e.clientX};label.setPointerCapture(e.pointerId);});
 label.addEventListener('pointermove',e=>{if(drag?.id!==e.pointerId)return;update(scrubValue(value,e.clientX-drag.x,{...limits,shift:e.shiftKey,ctrl:e.ctrlKey}));});
 label.addEventListener('pointerup',e=>{if(drag?.id===e.pointerId)finish(Number(number.value));});
 for(const event of ['pointercancel','lostpointercapture'])label.addEventListener(event,()=>{if(owner===label)abort();});
}
