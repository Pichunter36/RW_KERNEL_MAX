/** RT_UI_3: prevent the exact screenshot regression: hidden grid rows rendered by CSS. */
import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {join,resolve,dirname} from 'node:path';
import {fileURLToPath} from 'node:url';
import {createRtQualityPanel} from '../ui/modules/rw-rt-quality/panel.js';
const root=resolve(dirname(fileURLToPath(import.meta.url)),'..');
const read=p=>readFileSync(join(root,p),'utf8');

class NodeStub {
 constructor(tag){this.tag=tag;this.children=[];this.attributes={};this.dataset={};this.listeners={};
  this.className='';this.hidden=false;this.inert=false;this.disabled=false;this.value='';
  this.classList={toggle:()=>{},add:()=>{},remove:()=>{}};}
 append(...nodes){this.children.push(...nodes);}
 get lastElementChild(){return this.children.at(-1)??null;}
 setAttribute(name,value){this.attributes[name]=String(value);}
 addEventListener(type,callback){(this.listeners[type]??=[]).push(callback);}
 click(){for(const callback of this.listeners.click??[])callback();}
 replaceChildren(...nodes){this.children=nodes;}
}
function find(root,predicate){if(predicate(root))return root;
 for(const child of root.children){const hit=find(child,predicate);if(hit)return hit;}return null;}
function panelFixture(){const oldDocument=globalThis.document;
 globalThis.document={createElement:tag=>new NodeStub(tag)};
 const host=new NodeStub('div'),values=new Map(),storage={getItem:key=>values.get(key)??null,setItem:(key,value)=>values.set(key,value)};
 let changes=0;
 try{const panel=createRtQualityPanel({host,storage,onChange:()=>{changes++;}});
  return {host,panel,changes:()=>changes,restore:()=>{panel.dispose();globalThis.document=oldDocument;}};
 }catch(e){globalThis.document=oldDocument;throw e;}
}
const byClass=(root,klass)=>find(root,n=>n.className?.split(/\s+/).includes(klass));
const byProgressiveRecon=root=>find(root,n=>n.className?.split(/\s+/).includes('rw-rt-reconstruction')&&!n.className?.split(/\s+/).includes('rw-rt-interactive-reconstruction'));
const byData=(root,key,value)=>find(root,n=>n.dataset?.[key]===value);

test('RT_UI_3 CSS hidden priority overrides preset display:grid in source and shipped bundle',()=>{
 for(const path of ['ui/styles/50-viewport-appearance.css','ui/shell.css']){
  const css=read(path);
  assert.match(css,/\.rw-rt-quality-options\s*\{\s*display:grid/);
  assert.match(css,/\.rw-rt-quality\s+\[hidden\]\s*\{\s*display:none\s*!important\s*\}/);
 }
});
test('RT_UI_3 Progressive shows only its buttons and reconstruction on initial load',()=>{
 const f=panelFixture();try{
  const row=byClass(f.host,'rw-rt-quality-options');
  const interactive=byClass(f.host,'rw-rt-interactive-options');
  const progressiveRecon=byProgressiveRecon(f.host);
  const interactiveRecon=byClass(f.host,'rw-rt-interactive-reconstruction');
  const advanced=byClass(f.host,'rw-rt-quality-advanced');
  assert.equal(row.hidden,false);assert.equal(row.inert,false);
  assert.equal(interactive.hidden,true);assert.equal(interactive.inert,true);
  assert.equal(progressiveRecon.hidden,false);assert.equal(interactiveRecon.hidden,true);
  assert.equal(advanced.hidden,false);
 }finally{f.restore();}
});
test('RT_UI_3 Interactive shows only its own presets/reconstruction/notes; Progressive inputs are inert',()=>{
 const f=panelFixture();try{
  f.panel.setProfile('INTERACTIVE_RT');
  const progressiveRow=byClass(f.host,'rw-rt-quality-options');
  const interactiveRow=byClass(f.host,'rw-rt-interactive-options');
  const progressiveRecon=byProgressiveRecon(f.host);
  const interactiveRecon=byClass(f.host,'rw-rt-interactive-reconstruction');
  const advanced=byClass(f.host,'rw-rt-quality-advanced');
  assert.equal(progressiveRow.hidden,true);assert.equal(progressiveRow.inert,true);
  assert.equal(interactiveRow.hidden,false);assert.equal(interactiveRow.inert,false);
  assert.equal(progressiveRecon.hidden,true);assert.equal(interactiveRecon.hidden,false);
  assert.equal(advanced.hidden,true);
  assert.equal(byData(f.host,'rtQualityPreset','ULTRA').disabled,false);
  const old=f.panel.getPreset(),n=f.changes();
  byData(f.host,'rtQualityPreset','ULTRA').click();
  assert.equal(f.panel.getPreset(),old,'a foreign profile preset must have no effect even if a CSS regression exposes it');
  assert.equal(f.changes(),n,'hidden profile click must not dispatch GPU quality change');
  byData(f.host,'rtInteractivePreset','QUALITY').click();
  assert.equal(f.panel.getPreset(),'ULTRA');
  assert.equal(f.panel.getDepth(),4);assert.equal(f.panel.getScale(),100);
  assert.equal(f.changes(),n+1);
 }finally{f.restore();}
});
test('RT_UI_3 repeated Interactive ↔ Progressive switches restore both sets independently',()=>{
 const f=panelFixture();try{
  byData(f.host,'rtQualityPreset','HIGH').click();
  assert.equal(f.panel.getPreset(),'HIGH');
  f.panel.setProfile('INTERACTIVE_RT');
  byData(f.host,'rtInteractivePreset','PERFORMANCE').click();
  assert.equal(f.panel.getDepth(),2);
  f.panel.setProfile('PROGRESSIVE_RT');
  assert.equal(f.panel.getPreset(),'HIGH');
  assert.equal(byClass(f.host,'rw-rt-quality-options').hidden,false);
  assert.equal(byClass(f.host,'rw-rt-interactive-options').hidden,true);
  f.panel.setProfile('INTERACTIVE_RT');
  assert.equal(f.panel.getDepth(),2);
  assert.equal(byClass(f.host,'rw-rt-quality-options').hidden,true);
  assert.equal(byClass(f.host,'rw-rt-interactive-options').hidden,false);
 }finally{f.restore();}
});
