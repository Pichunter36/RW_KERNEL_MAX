import test from 'node:test';
import assert from 'node:assert/strict';
import {createRtQualityPanel} from '../ui/modules/rw-rt-quality/panel.js';
import {RT_INTERACTIVE_LANES,validDenoiseView} from '../ui/modules/rw-rt-quality/policy.js';

class FakeNode {
 constructor(tag){this.tag=tag;this.children=[];this.className='';this.attributes={};this.listeners={};
  this.dataset={};this.hidden=false;this.inert=false;this.disabled=false;this.textContent='';this.value='';
  this.classList={toggle(){},add(){},remove(){}};}
 append(...items){this.children.push(...items)}
 get lastElementChild(){return this.children.at(-1)??null}
 setAttribute(k,v){this.attributes[k]=String(v)}
 addEventListener(type,fn){(this.listeners[type]??=[]).push(fn)}
 click(){if(!this.disabled)for(const fn of this.listeners.click??[])fn()}
 replaceChildren(...items){this.children=items}
}
function walk(root,fn){if(fn(root))return root;for(const child of root.children){const item=walk(child,fn);if(item)return item}return null}
function setup(){const prior=globalThis.document;globalThis.document={createElement:tag=>new FakeNode(tag)};
 const host=new FakeNode('div'),saved=new Map();let dispatched=0;
 const panel=createRtQualityPanel({host,storage:{getItem:k=>saved.get(k)??null,setItem:(k,v)=>saved.set(k,v)},onChange:()=>dispatched++});
 const button=label=>{const b=walk(host,n=>n.tag==='button'&&n.textContent===label);assert.ok(b,'button '+label);return b};
 return {host,panel,button,saved,changes:()=>dispatched,close(){panel.dispose();globalThis.document=prior}};
}
test('private Interactive lanes append QA156 without renumbering 0..155',()=>{
 assert.deepEqual(RT_INTERACTIVE_LANES,{MAIN_ADAPTIVE:0,MAIN_OFF:154,MAIN_TEMPORAL:153,TEST_OFF:155,TEST_TEMPORAL:156});
 for(const value of [0,153,154,155,156])assert(validDenoiseView(value));
 assert(validDenoiseView(160));
});
