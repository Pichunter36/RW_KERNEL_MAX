import {test} from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {REPEAT_MM_STEPS,repeatSliderScale,wireTextureScalar,isTextureDraft} from '../ui/material_texture_live.js';
import {createOpticalGesture} from '../ui/material_live_edit.js';
import {scrubValue} from '../ui/scrub_fields.js';
const read=p=>readFileSync(new URL('../'+p,import.meta.url),'utf8');
class Control extends EventTarget{
 value='';style={};attrs={};
 checkValidity(){return this.value!==''&&Number.isFinite(Number(this.value))&&Number(this.value)>=1&&Number(this.value)<=10000;}
 setAttribute(k,v){this.attrs[k]=String(v);}
 focus(){}setPointerCapture(){}
 fire(type,extra={}){this.dispatchEvent(Object.assign(new Event(type,{cancelable:true}),extra));}
}
function setup(value=37.5){
 const preview=[],commit=[];let cancelled=0,valid=true;
 const gesture=createOpticalGesture({preview:c=>preview.push(c),commit:c=>commit.push(c),cancel:()=>cancelled++});
 const slider=new Control(),number=new Control(),label=new Control();
 wireTextureScalar({slider,number,label,value,gesture,guard:()=>()=>valid,operation:repeatMm=>({kind:'setTextureRepeat',input:'base_color',repeatMm}),scrubValue,limits:{min:1,max:10000,step:1},sliderScale:repeatSliderScale});
 return {slider,number,label,preview,commit,gesture,cancelled:()=>cancelled,invalidate:()=>{valid=false;}};
}
const mm=c=>c.texture.repeatMm;
const move=(s,v)=>{s.slider.value=String(repeatSliderScale.encode(v));s.slider.fire('input');};
test('S198 repeat ladder includes dense engineering steps and exact bounds',()=>{
 assert.deepEqual(REPEAT_MM_STEPS.slice(3,13),[10,20,30,40,50,60,70,80,90,100]);
 assert.equal(REPEAT_MM_STEPS[0],1);assert.equal(REPEAT_MM_STEPS.at(-1),10000);
 assert.equal(repeatSliderScale.max,REPEAT_MM_STEPS.length-1);
 REPEAT_MM_STEPS.forEach((mm,i)=>{assert.equal(repeatSliderScale.encode(mm),i);assert.equal(repeatSliderScale.decode(i),mm);if(i)assert(mm>REPEAT_MM_STEPS[i-1]);});
 for(const v of [0,10001,NaN,Infinity])assert.throws(()=>repeatSliderScale.encode(v));
 for(const v of [-1,repeatSliderScale.max+1,.5,NaN])assert.throws(()=>repeatSliderScale.decode(v));
});
test('S198 off-ladder numeric initialization and precise input never snap',()=>{
 const s=setup();assert.equal(s.number.value,'37.5');assert.equal(s.slider.value,String(repeatSliderScale.encode(37.5)));assert.equal(s.slider.attrs['aria-valuetext'],'37.5 mm');assert.equal(s.preview.length,0);
 s.number.value='126.125';s.number.fire('input');assert.equal(mm(s.preview.at(-1)),126.125);assert.equal(s.slider.attrs['aria-valuetext'],'126.125 mm');assert.equal(s.number.value,'126.125');
 s.number.fire('keydown',{key:'Enter'});s.number.fire('change');assert.deepEqual(s.commit.map(mm),[126.125]);assert(s.commit.every(isTextureDraft));
});
test('S198 index gestures send only physical mm and commit once',()=>{
 const s=setup();s.slider.fire('pointerdown');for(const v of [40,50,60,70,100,200])move(s,v);
 assert.deepEqual(s.preview.map(mm),[40,50,60,70,100,200]);assert.equal(s.number.value,'200');assert.equal(s.slider.attrs['aria-valuetext'],'200 mm');s.slider.fire('change');s.slider.fire('change');assert.deepEqual(s.commit.map(mm),[200]);
});
test('S198 cancel restores exact off-ladder value and ignores late range change',()=>{
 const s=setup();move(s,70);s.slider.fire('keydown',{key:'Escape'});s.slider.fire('change');move(s,90);assert.equal(s.number.value,'37.5');assert.equal(s.slider.attrs['aria-valuetext'],'37.5 mm');assert.equal(s.commit.length,0);assert.equal(s.cancelled(),1);
 s.slider.fire('pointerdown');move(s,100);s.slider.fire('change');assert.deepEqual(s.commit.map(mm),[100]);
});
test('S198 precise label scrubbing retains existing modifier behavior',()=>{
 const s=setup();s.label.fire('pointerdown',{button:0,pointerId:1,clientX:10});s.label.fire('pointermove',{pointerId:1,clientX:15,shiftKey:true});assert.equal(mm(s.preview.at(-1)),38);s.label.fire('pointermove',{pointerId:1,clientX:15,ctrlKey:true});assert.equal(mm(s.preview.at(-1)),87.5);s.label.fire('pointerup',{pointerId:1});assert.deepEqual(s.commit.map(mm),[87.5]);
});
test('S198 invalid exact input and stale authority cannot commit',()=>{
 const s=setup();s.number.value='10001';s.number.fire('input');s.number.fire('blur');assert.equal(s.number.value,'37.5');assert.equal(s.preview.length,0);assert.equal(s.commit.length,0);
 s.slider.fire('pointerdown');move(s,100);s.invalidate();s.slider.fire('change');assert.equal(s.commit.length,0);
});
test('S198 binding ranges join existing square tokenized CSS in source and runtime bundle',()=>{
 const props=read('ui/material_properties.js');assert.match(props,/el\('input','mp-texture-range'\)/);assert.match(props,/setTextureRepeat',\{repeatMm:v\}\),remote,repeatSliderScale/);assert.match(props,/n\.step='any'/);
 for(const path of ['ui/styles/50-viewport-appearance.css','ui/shell.css']){
  const css=read(path),base='.mp-detail-row input.mp-texture-range[type=range]';
  for(const [pseudo,tokens] of [['::-webkit-slider-runnable-track',['var(--rw-line)','var(--rw-hover)','border-radius:0']],['::-webkit-slider-thumb',['var(--rw-focus)','var(--rw-active)','border-radius:0']],['::-moz-range-track',['var(--rw-line)','var(--rw-hover)']],['::-moz-range-thumb',['var(--rw-focus)','var(--rw-active)']],[':focus-visible',['var(--rw-focus)']]]){
   const pos=css.indexOf(base+pseudo+'{');assert(pos>=0);const rule=css.slice(pos,css.indexOf('}',pos));for(const t of tokens)assert(rule.includes(t));
  }
 }
});
