import {test} from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {compactProperty,compactHelp,namePropertyControl} from '../ui/graph_ui/compact_property.js';
import {sourcePresentation,displayValue,quantityUnit} from '../ui/texture_graph/pcs_property_presentation.js';
import {labelled,statusNote} from '../ui/material_editor/components/property_controls.js';
import {browserSearchRow} from '../ui/material_editor/components/browser_chrome.js';
import {anchoredPanelGeometry} from '../ui/material_editor/components/editor_dialog.js';
const read=p=>readFileSync(new URL('../'+p,import.meta.url),'utf8');
class Node {
 constructor(tag){this.tag=tag;this.children=[];this.attributes={};this.events={};this.hidden=false;this.textContent='';this.className='';this.classList={add:c=>{this.className+=' '+c;},toggle:(c,on)=>{if(on)this.classList.add(c);}};}
 append(...nodes){for(const n of nodes){n.parentElement=this;this.children.push(n);}}
 replaceChildren(...nodes){this.children=[];this.append(...nodes);}
 setAttribute(k,v){this.attributes[k]=v;}
 getAttribute(k){return this.attributes[k]??null;}
 addEventListener(k,fn){(this.events[k]??=[]).push(fn);}
 click(){this.events.click?.forEach(fn=>fn({}));}
 focus(){this.focused=true;}
 querySelectorAll(){return this.children.flatMap(n=>[...(n.attributes['aria-expanded']==='true'?[n]:[]),...n.querySelectorAll()]);}
}
function dom(fn){const old=globalThis.document;globalThis.document={createElement:t=>new Node(t)};try{fn();}finally{if(old===undefined)delete globalThis.document;else globalThis.document=old;}}
test('compact field starts collapsed, opens only one context, Escape restores focus without applying an edit',()=>dom(()=>{
 const group=new Node('div'),a=new Node('button'),b=new Node('button');let builds=0;
 const create=toggle=>compactProperty({label:'Radius',value:new Node('input'),unit:'mm',linked:true,toggle,details:panel=>{builds++;panel.append(new Node('span'));}});
 const first=create(a),second=create(b);group.append(first,second);const pa=first.children[1],pb=second.children[1];
 assert.equal(pa.hidden,true);assert.equal(pb.hidden,true);assert.equal(builds,0);a.click();assert.equal(pa.hidden,false);assert.equal(a.attributes['aria-expanded'],'true');assert.equal(builds,1);
 b.click();assert.equal(pa.hidden,true);assert.equal(pb.hidden,false);assert.equal(builds,2);
 let stopped=false;pb.events.keydown[0]({key:'Escape',preventDefault(){},stopPropagation(){stopped=true;}});assert.equal(pb.hidden,true);assert.equal(b.focused,true);assert.equal(stopped,true);assert.equal(builds,2);
}));
test('compact help is collapsed by default and readout has no fake action',()=>dom(()=>{
 const h=compactHelp('Capabilities','Pending options');assert.equal(h.tag,'details');assert.equal(h.children[0].textContent,'Capabilities');assert.equal(h.open,undefined);
 const r=compactProperty({label:'Output',value:new Node('span')});assert.equal(r.children.length,1);
}));
test('PCS source presentation retains actual reference aliases and never evaluates formulas',()=>{
 const d={nodes:[{id:'n1',op:'control.length@1'}],parameters:[{id:'count',label:'Count'},{id:'phase',label:'Phase'}],presentation:{nodeLabels:{n1:'Radius source'}}};
 assert.equal(sourcePresentation({kind:'edge',nodeId:'n1',portId:'out'},d).detail,'Connected · Radius source · out');
 const expr={kind:'expr',ast:{op:'add',args:[{input:'p'},{const:180,type:'angle'}]},refs:{p:{kind:'param',paramId:'phase'}}};
 const p=sourcePresentation(expr,d);assert.equal(p.text,'= (p + 180deg)');assert.equal(p.detail,'Expression · p = Phase');assert.equal(p.editableText,'(phase + 180deg)');
 assert.equal(sourcePresentation({...expr,ast:{input:'phase'},refs:{phase:{kind:'param',paramId:'phase'}}},d).editableText,'phase');
 const renamed={...expr,refs:{p:{kind:'param',paramId:'count'}}};assert.equal(sourcePresentation(renamed,d).editableText,'(count + 180deg)');assert.equal(renamed.ast.args[0].input,'p');
 for(const source of [{kind:'edge',nodeId:'n1',portId:'out'},{kind:'param',paramId:'phase',component:'x'},{kind:'param',paramId:'absent'}])assert.equal(sourcePresentation({...expr,refs:{p:source}},d).editableText,undefined);
 assert.equal(sourcePresentation({kind:'components',items:{x:{kind:'param',paramId:'phase',component:'x'}}},d).detail,'x: Parameter · Phase.x');
 assert.equal(displayValue([0,8]),'0 / 8');assert.equal(quantityUnit('Length'),'mm');assert.equal(quantityUnit('Angle'),'°');
});
test('D18 links canonical standard and palette, compact chrome uses only existing tokens',()=>{
 const standard=read('doc/standards/RW_UI_design.md'),tokens=read('ui/tokens.css'),plan=read('doc/architecture/MASTER_PLAN.md');
 for(const [,name,color] of tokens.matchAll(/(--rw-[\w-]+):(#[0-9a-f]{6})/g))assert.ok(standard.includes('`'+name+'`')&&standard.includes('`'+color+'`'));
 assert.match(plan,/D18 — RW_UI_design/);assert.match(plan,/\.\.\/standards\/RW_UI_design\.md/);
 const css=read('ui/styles/60-generator-construction.css').split('/* RW_UI_design:')[1];assert.ok(css);assert.doesNotMatch(css,/#(?:[a-f\d]{3,8})\b|\b(?:rgb|hsl)a?\(/i);
 const w=read('ui/texture_graph/workspace.js').split('function drawPcsInspector(){')[1].split('function drawInspector(){')[0];assert.match(w,/compactProperty/);assert.doesNotMatch(w,/JSON\.stringify/);assert.match(w,/kind:'makeLocalCurrent'/);assert.match(w,/kind:'exposeParameter'/);
 assert.match(read('ui/material_properties.js'),/compactHelp\('Material capabilities'/);
});

test('D18 shared rows name unnamed fields without overriding intentional labels',()=>dom(()=>{
 const n=new Node('input'),s=new Node('input');n.type='number';s.type='range';
 const row=labelled('Repeat',s,n);assert.match(row.className,/rw-me-labelled/);assert.equal(row.children[0].title,'Repeat');assert.equal(s.getAttribute('aria-label'),'Repeat slider');assert.equal(n.getAttribute('aria-label'),'Repeat value');
 n.setAttribute('aria-label','Exact repeat in millimeters');namePropertyControl(n,'Other');assert.equal(n.getAttribute('aria-label'),'Exact repeat in millimeters');
 const select=new Node('select');compactProperty({label:'Plane',unit:'mm',value:select});assert.equal(select.getAttribute('aria-label'),'Plane · mm');
 const search=new Node('input');search.placeholder='Search generators…';browserSearchRow(search);assert.equal(search.getAttribute('aria-label'),'Search generators…');
 const status=statusNote('Loading…');assert.equal(status.getAttribute('role'),'status');assert.equal(status.getAttribute('aria-atomic'),'true');
}));
test('D18 anchored panels fit inside narrow workspace and open above low anchors',()=>{
 const owner={top:100,bottom:400,left:50,right:250,width:200,height:300};
 assert.deepEqual(anchoredPanelGeometry(owner,{top:120,bottom:150,right:245}),{right:6,maxHeight:240,top:54,bottom:null});
 assert.deepEqual(anchoredPanelGeometry(owner,{top:350,bottom:380,right:245}),{right:6,maxHeight:240,top:null,bottom:54});
 const wide={top:0,bottom:600,left:0,right:800,width:800,height:600};assert.equal(anchoredPanelGeometry(wide,{top:20,bottom:50,right:5}).right,454);
});
test('D18 disabled contextual property cannot run details through a synthetic click',()=>dom(()=>{
 const toggle=new Node('button');toggle.disabled=true;let count=0;const r=compactProperty({label:'Value',value:new Node('input'),toggle,details:()=>count++});toggle.click();assert.equal(count,0);assert.equal(r.children[1].hidden,true);
}));
test('D18 ordinary Material properties expose contextual actions without requiring a texture binding',()=>{
 const s=read('ui/material_properties.js');assert.match(s,/Property actions · /);assert.doesNotMatch(s,/if\(!asset\)more\.style\.visibility='hidden'/);assert.match(s,/closePropertyContext\?\.\(false\)/);assert.match(s,/menu\.addEventListener\('keydown'/);assert.match(s,/origin\.isConnected\)origin\.focus\(\)/);
});
