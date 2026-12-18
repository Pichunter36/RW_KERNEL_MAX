import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {RT_DENOISE_VIEWS,RT_DENOISE_ACTIVE_GROUPS,validDenoiseView} from '../ui/modules/rw-rt-quality/policy.js';
import {createRtQualityPanel} from '../ui/modules/rw-rt-quality/panel.js';

class MockElement {
 constructor(tag){this.tagName=tag;this.children=[];this.dataset={};this.attributes={};this.events={};this.style={};this.hidden=false;
  this.classList={values:new Set(),toggle:(c,on)=>on?this.classList.values.add(c):this.classList.values.delete(c)};}
 append(...children){this.children.push(...children);}
 replaceChildren(...children){this.children=children;}
 setAttribute(key,val){this.attributes[key]=String(val);}
 addEventListener(type,callback){this.events[type]=callback;}
 get textContent(){return this._textContent??'';}
 set textContent(v){this._textContent=String(v);}
}
function descendants(el){return [el,...el.children.flatMap(descendants)];}

test('S19N/S20E: panel keeps a compact, numbered, mutually exclusive QA shortlist',()=>{
 const ids=RT_DENOISE_ACTIVE_GROUPS.flatMap(group=>group.views.map(v=>v.id));
 assert.deepEqual(ids,[158,105,106,107]);
 assert.equal(new Set(ids).size,ids.length);
 assert.ok(ids.every(validDenoiseView));
 assert.deepEqual(RT_DENOISE_VIEWS.map(([n])=>n),Array.from({length:164},(_,n)=>n));
 assert.equal(validDenoiseView(104),true);assert.equal(validDenoiseView(133),true);
 const prev=globalThis.document;
 globalThis.document={createElement:(tag)=>new MockElement(tag)};
 try{
  const host=new MockElement('div');let changes=0;
  const panel=createRtQualityPanel({host,storage:null,onChange:()=>changes++});
  let nodes=descendants(host);
  const buttons=nodes.filter(n=>n.dataset.qaView!==undefined);
  assert.equal(buttons.length,4);
  assert.deepEqual(buttons.map(b=>Number(b.dataset.qaView)),ids);
  assert.ok(buttons.every(b=>b.children.length===1 && b.children[0].textContent.length>0));
  assert.ok(buttons.every(b=>!b.title?.startsWith('QA ')));
  assert.equal(panel.getDebugView(),158);
  assert.ok(!buttons.some(b=>b.dataset.qaView==='132')); // V11-only forensic view
  buttons.find(b=>b.dataset.qaView==='105').events.click();
  assert.equal(panel.getDebugView(),105);assert.equal(changes,1);
  buttons.find(b=>b.dataset.qaView==='105').events.click();assert.equal(changes,1);
  buttons.find(b=>b.dataset.qaView==='158').events.click();
  assert.equal(panel.getDebugView(),158);assert.equal(changes,2);
  assert.ok(!nodes.some(n=>n.textContent.includes('S19G: views 75')));
  for(const id of [3,32,98,112,124,127])assert(!buttons.some(b=>b.dataset.qaView===String(id))); 
  panel.dispose();assert.equal(host.children.length,0);
 }finally{globalThis.document=prev;}
});

test('S19N: visible QA list cannot restore the 100+ historical button wall',()=>{
 const source=readFileSync(new URL('../ui/modules/rw-rt-quality/panel.js',import.meta.url),'utf8');
 assert.doesNotMatch(source,/RT_DENOISE_VIEWS\.slice/);
 assert.doesNotMatch(source,/const debugNote=el\([^;]{250,}/);
 assert.match(source,/RT_DENOISE_ACTIVE_GROUPS/);
 const css=readFileSync(new URL('../ui/styles/50-viewport-appearance.css',import.meta.url),'utf8');
 assert.match(css,/rw-rt-quality-diag-number/);
});
