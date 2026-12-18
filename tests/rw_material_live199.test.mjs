import {test} from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {mappingFromPointer,mappingFromKey,wireMappingSurface,createMappingControls} from '../ui/material_mapping_controls.js';
import {createOpticalGesture} from '../ui/material_live_edit.js';
import {isTextureDraft,wireTextureScalar} from '../ui/material_texture_live.js';
import {scrubValue} from '../ui/scrub_fields.js';
const base=Object.freeze({rotationDeg:12.345,offsetU:.12345,offsetV:-.34567});
const rect={left:10,top:20,width:100,height:100};
const op=transform=>({kind:'setTextureUvTransform',input:'base_color',transform});
class Control extends EventTarget{
 value='';style={};attrs={};children=[];captured=null;disabled=false;textContent='';
 constructor(tag='button'){super();this.tag=tag;}
 append(...nodes){this.children.push(...nodes);}
 setAttribute(k,v){this.attrs[k]=String(v);}
 focus(){}getBoundingClientRect(){return rect;}
 checkValidity(){return this.value!==''&&Number.isFinite(Number(this.value));}
 setPointerCapture(id){this.captured=id;}hasPointerCapture(id){return this.captured===id;}
 releasePointerCapture(id){assert.equal(this.captured,id);this.captured=null;this.fire('lostpointercapture',{pointerId:id});}
 fire(type,extra={}){this.dispatchEvent(Object.assign(new Event(type,{cancelable:true}),extra));}
}
function session(){const previews=[],commits=[],displays=[];let valid=true,cancels=0;
 const gesture=createOpticalGesture({preview:c=>previews.push(c),commit:c=>commits.push(c),cancel:()=>cancels++});
 return {previews,commits,displays,gesture,guard:()=>()=>valid,display:v=>displays.push(v),invalidate:()=>{valid=false;},cancels:()=>cancels};}
function setup(kind='offset'){
 const s=session(),control=new Control();wireMappingSurface({control,kind,value:base,gesture:s.gesture,guard:s.guard,operation:op,display:s.display});return {...s,control};
}
const transform=c=>c.texture.transform;
const pointer=(s,type,x,y,id=1,extra={})=>s.control.fire(type,{button:0,pointerId:id,clientX:x,clientY:y,...extra});
test('S199 dial cardinal angles, exact offsets and pivot dead zone',()=>{
 for(const [x,y,a] of [[60,20,0],[110,70,90],[10,70,-90],[60,120,180]])assert.deepEqual(mappingFromPointer('rotation',base,rect,x,y),{...base,rotationDeg:a});
 assert.equal(mappingFromPointer('rotation',base,rect,60,70),null);
 assert.equal(mappingFromPointer('rotation',base,rect,80,20,{shift:true}).rotationDeg,15);
 assert.equal(mappingFromPointer('rotation',base,{...rect,width:0},80,20),null);
 assert.equal(mappingFromPointer('rotation',base,rect,NaN,20),null);
});
test('S199 pad axes, clamping, snapping and rotation preservation',()=>{
 assert.deepEqual(mappingFromPointer('offset',base,rect,85,45),{...base,offsetU:.5,offsetV:.5});
 assert.deepEqual(mappingFromPointer('offset',base,rect,-10,200),{...base,offsetU:-1,offsetV:-1});
 assert.deepEqual(mappingFromPointer('offset',base,rect,73,88,{shift:true}),{...base,offsetU:.3,offsetV:-.4});
 assert.deepEqual(mappingFromPointer('offset',base,rect,60,70),{...base,offsetU:0,offsetV:0});
});
test('S199 one pad drag produces canonical combined UV commands and one commit',()=>{
 const s=setup();pointer(s,'pointerdown',60,70);pointer(s,'pointermove',85,45);pointer(s,'pointermove',10,20,2);assert.equal(s.previews.length,2);
 pointer(s,'pointerup',100,100);pointer(s,'pointerup',100,100);assert.equal(s.commits.length,1);assert.deepEqual(transform(s.commits[0]),{...base,offsetU:.8,offsetV:-.6});assert(s.previews.every(isTextureDraft));assert(s.commits.every(isTextureDraft));assert.equal(s.cancels(),0);assert.equal(s.control.captured,null);
});
test('S199 dial drag preserves offsets and ignores undefined pivot sample',()=>{
 const s=setup('rotation');pointer(s,'pointerdown',110,70);pointer(s,'pointermove',60,70);pointer(s,'pointerup',60,70);assert.equal(s.previews.length,1);assert.deepEqual(transform(s.commits[0]),{...base,rotationDeg:90});
});
test('S199 Escape, pointercancel, lost capture and blur restore exact original tuple',()=>{
 for(const event of ['keydown','pointercancel','lostpointercapture','blur']){const s=setup();pointer(s,'pointerdown',85,45);s.control.fire(event,{key:'Escape',pointerId:1});pointer(s,'pointerup',100,100);assert.equal(s.commits.length,0);assert.equal(s.cancels(),1);assert.deepEqual(s.displays.at(-1),base);assert.equal(s.control.captured,null);}
});
test('S199 stale guard and superseded token cannot commit or paint over newer edit',()=>{
 const s=setup();pointer(s,'pointerdown',85,45);s.invalidate();pointer(s,'pointerup',100,100);assert.equal(s.commits.length,0);assert.deepEqual(s.displays.at(-1),base);
 const t=setup();pointer(t,'pointerdown',85,45);const next=t.gesture.begin('texture',op(base),()=>true);const count=t.displays.length;pointer(t,'pointerup',100,100);assert.equal(t.displays.length,count);assert(t.gesture.active);assert(t.gesture.finish('texture',op({...base,rotationDeg:90}),next));assert.equal(t.commits.length,1);
});
test('S199 pointer admission and capture failure are fail-closed',()=>{
 const s=setup();pointer(s,'pointerdown',85,45,1,{button:2});pointer(s,'pointerdown',85,45,1,{isPrimary:false});assert.equal(s.previews.length,0);s.control.disabled=true;pointer(s,'pointerdown',85,45);assert.equal(s.previews.length,0);s.control.disabled=false;s.control.setPointerCapture=()=>{throw Error('no capture');};pointer(s,'pointerdown',85,45);assert.equal(s.previews.length,0);assert.equal(s.commits.length,0);assert(!s.gesture.active);
});
test('S199 keyboard actions are bounded and single commits',()=>{
 assert.deepEqual(mappingFromKey('offset',base,'Home'),{...base,offsetU:0,offsetV:0});assert.equal(mappingFromKey('rotation',base,'ArrowRight',true).rotationDeg,27.345);assert.equal(mappingFromKey('rotation',{...base,rotationDeg:179},'ArrowRight',true).rotationDeg,180);assert.equal(mappingFromKey('rotation',base,'toString'),null);
 const s=setup();s.control.fire('keydown',{key:'ArrowUp'});s.control.fire('keydown',{key:'ArrowUp',repeat:true});assert.equal(s.commits.length,1);assert.equal(transform(s.commits[0]).offsetV,-.33567);
});
test('S199 actual graphical component and scalar observer synchronize without synthetic input events',()=>{
 const old=globalThis.document;globalThis.document={createElement:t=>new Control(t),createElementNS:(_,t)=>new Control(t)};
 try{const s=session(),controls=createMappingControls({value:base,gesture:s.gesture,guard:s.guard,operation:op,onDisplay:s.display,enabled:true});const dial=controls.root.children[0],pad=controls.root.children[1];assert.equal(dial.children[2].textContent,'12.345°');assert.equal(pad.children[2].textContent,'0.12345 / -0.34567');
 const slider=new Control(),number=new Control(),label=new Control();wireTextureScalar({slider,number,label,value:base.rotationDeg,gesture:s.gesture,guard:s.guard,operation:v=>op({...base,rotationDeg:v}),scrubValue,limits:{min:-180,max:180,step:.1},onDisplay:v=>controls.paint({...base,rotationDeg:v})});slider.value='45';slider.fire('input');assert.equal(dial.children[2].textContent,'45°');slider.fire('keydown',{key:'Escape'});assert.equal(dial.children[2].textContent,'12.345°');
 pad.children[1].fire('pointerdown',{button:0,pointerId:1,clientX:85,clientY:45});assert.equal(pad.children[2].textContent,'0.5 / 0.5');assert.deepEqual(s.displays.at(-1),{...base,offsetU:.5,offsetV:.5});pad.children[1].fire('keydown',{key:'Escape'});assert.equal(pad.children[2].textContent,'0.12345 / -0.34567');assert.equal(s.commits.length,0);
 }finally{globalThis.document=old;}
});
test('S199 all texture details use same canonical tuple, scalar rows and tokenized CSS',()=>{
 const read=p=>readFileSync(new URL('../'+p,import.meta.url),'utf8'),props=read('ui/material_properties.js');assert.match(props,/createMappingControls\(\{value:uv,gesture/);assert.match(props,/operation:transform=>op\('setTextureUvTransform',\{transform\}\)/);assert.match(props,/\.\.\.Object\.values\(uvRows\),mappingControls\.root/);assert.match(props,/row\.querySelectorAll\('input'\)/);for(const path of ['ui/styles/50-viewport-appearance.css','ui/shell.css']){const css=read(path);assert.match(css,/\.mp-mapping-surface\{[^}]*border-radius:0[^}]*touch-action:none/);assert.match(css,/\.mp-mapping-accent\{stroke:var\(--rw-active-hi\)/);assert.match(css,/\.mp-mapping-surface:focus-visible\{outline:2px solid var\(--rw-focus\)/);}
});
