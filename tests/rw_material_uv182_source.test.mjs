import test from 'node:test';
import assert from 'node:assert/strict';
import {parseAuthoredUvFile,readAuthoredUvFile,UV_SOURCE_FILE_LIMIT} from '../ui/authored_uv_source.js';
const source={contract:'RW_AUTHORED_UV_SOURCE_0.1',geometrySha256:'a'.repeat(64),uv:{contract:'RW_AUTHORED_UV_0.1',units:'NORMALIZED',referenceMm:200,cornerUv:[0,0,1,0,0,1]}};
test('S182 explicit source and filled template retain actual coordinates',()=>{
 assert.deepEqual(parseAuthoredUvFile(JSON.stringify(source)),source);
 assert.deepEqual(parseAuthoredUvFile(JSON.stringify({contract:'RW_AUTHORED_UV_TEMPLATE_0.1',source,positionsMM:[0,0,0],indices:[0]})),source);
});
test('S182 template without explicit UV, wrong contract, and oversized input reject',()=>{
 assert.throws(()=>parseAuthoredUvFile(JSON.stringify({...source,uv:null})),/SOURCE_INVALID/);
 assert.throws(()=>parseAuthoredUvFile(JSON.stringify({...source,contract:'other'})),/SOURCE_INVALID/);
 assert.throws(()=>parseAuthoredUvFile(' '.repeat(UV_SOURCE_FILE_LIMIT+1)),/FILE_BUDGET/);
});
test('S182 file byte budget checked before reading, native authority handles semantic validation',async()=>{
 let read=false;
 await assert.rejects(()=>readAuthoredUvFile({size:UV_SOURCE_FILE_LIMIT+1,text:async()=>{read=true;return '{}';}}),/FILE_BUDGET/);
 assert.equal(read,false);
 const text=JSON.stringify(source);assert.deepEqual(await readAuthoredUvFile({size:text.length,text:async()=>text}),source);
});

import {makeFrameQaSource,FRAME_SOURCE_CONTRACT} from '../ui/authored_uv_source.js';
const frameTemplate={contract:'RW_AUTHORED_UV_TEMPLATE_0.1',source,positionsMM:[0,0,0,10,0,0,0,10,0,10,10,0],indices:[0,1,2,1,3,2]};
test('S188 diagnostic sources isolate N and T changes with same UV and geometry identity',()=>{
 const a=makeFrameQaSource(frameTemplate,'A'),b=makeFrameQaSource(frameTemplate,'B'),n=makeFrameQaSource(frameTemplate,'N');
 assert.equal(a.contract,FRAME_SOURCE_CONTRACT);assert.equal(a.geometrySha256,source.geometrySha256);
 assert.deepEqual(a.uv,b.uv);assert.deepEqual(a.uv,n.uv);
 assert.deepEqual(a.frames.cornerNormals,b.frames.cornerNormals);assert.notDeepEqual(a.frames.cornerTangents,b.frames.cornerTangents);
 assert.deepEqual(a.frames.cornerTangents,n.frames.cornerTangents);assert.notDeepEqual(a.frames.cornerNormals,n.frames.cornerNormals);
 for(const f of [a,b,n])for(let i=0;i<6;i++){
  const normal=f.frames.cornerNormals.slice(i*3,i*3+3),tangent=f.frames.cornerTangents.slice(i*4,i*4+3);
  assert.ok(Math.abs(Math.hypot(...normal)-1)<1e-12);assert.ok(Math.abs(Math.hypot(...tangent)-1)<1e-12);
  assert.ok(Math.abs(normal.reduce((s,v,j)=>s+v*tangent[j],0))<1e-12);
  assert.equal(f.frames.cornerTangents[i*4+3],i<3?1:-1);
 }
});
test('S188 explicit frame import roundtrips without silently dropping frame attributes',()=>{
 const a=makeFrameQaSource(frameTemplate,'A');assert.deepEqual(parseAuthoredUvFile(JSON.stringify(a)),a);
 assert.deepEqual(parseAuthoredUvFile(JSON.stringify({...frameTemplate,source:a})),a);
 assert.throws(()=>parseAuthoredUvFile(JSON.stringify({...a,contract:source.contract})),/SOURCE_INVALID/);
 assert.throws(()=>parseAuthoredUvFile(JSON.stringify({...a,frames:null})),/SOURCE_INVALID/);
 assert.throws(()=>parseAuthoredUvFile(JSON.stringify({...source,frames:null})),/SOURCE_INVALID/);
});
test('S188 QA rejects malformed and degenerate templates',()=>{
 assert.throws(()=>makeFrameQaSource({...frameTemplate,indices:[0,0,0]},'A'),/DEGENERATE/);
 assert.throws(()=>makeFrameQaSource({...frameTemplate,indices:[0,1,10]},'A'),/INVALID/);
 assert.throws(()=>makeFrameQaSource(frameTemplate,'invalid'),/INVALID/);
});

import {readFileSync} from 'node:fs';
import {createGeometryQaPanel} from '../ui/geometry_qa_panel.js';
function qaHarness({object={id:'box',name:'Box 001',typeId:'rw.geometry.box',capabilities:['geometry.mesh']},allow=true,afterTemplate=()=>{}}={}){
 const document={createElement(tag){return {tag,dataset:{},children:[],append(...nodes){this.children.push(...nodes);},addEventListener(name,cb){this[name]=cb;}};}};
 const scene={selected:object?.id??null,revision:9};let visible=true;
 const calls=[],messages=[];
 const panel=createGeometryQaPanel({document,object,getScene:()=>scene,isVisible:()=>visible,confirm:()=>allow,message:(...args)=>messages.push(args),dispatch:async(...args)=>{
  calls.push(args);if(args[0]==='object.uv_authored_template'){afterTemplate(scene);return frameTemplate;}return {objects:[]};
 }});
 const descendants=node=>[node,...node.children.flatMap(descendants)];
 const buttons=descendants(panel).filter(n=>n.tag==='button');
 return {scene,calls,messages,buttons,hide(){visible=false;},click:async(label)=>{const b=buttons.find(n=>n.textContent===label);assert.ok(b,`missing ${label}`);await b.click();}};
}
test('S189A QA panel preserves native commands, actual selection and revision',async()=>{
 const a=qaHarness();await a.click('UV QA · Chart A');assert.deepEqual(a.calls,[['object.uv_qa_a','box']]);
 const b=qaHarness();await b.click('B');assert.equal(b.calls.length,2);
 assert.deepEqual(b.calls[0],['object.uv_authored_template','box']);
 assert.equal(b.calls[1][0],'object.uv_authored_set');assert.equal(b.calls[1][1],'box');assert.equal(b.calls[1][2].expectedRevision,9);
 assert.deepEqual(b.calls[1][2].source,makeFrameQaSource(frameTemplate,'B'));
 const attached=qaHarness({object:{id:'box',typeId:'rw.geometry.box',capabilities:['geometry.mesh'],rwAuthoredUvSource:{}}});
 assert.ok(!attached.buttons.some(b=>b.textContent==='UV QA · Chart A'));
 await attached.click('CLEAR');assert.deepEqual(attached.calls,[['object.uv_authored_clear','box']]);
 const old=qaHarness({object:{id:'box',typeId:'rw.geometry.box',rwUvQaFixture:'A'}});await old.click('CLEAR');assert.deepEqual(old.calls,[['object.uv_qa_clear','box']]);
});
test('S189A diagnostic actions reject stale selection/revision, hidden panel and cancelled replacement',async()=>{
 const a=qaHarness();a.scene.selected='other';await a.click('A');assert.equal(a.calls.length,0);
 const b=qaHarness({afterTemplate:s=>s.revision++});await b.click('N');assert.equal(b.calls.length,1);assert.match(b.messages[0][0],/STALE/);
 const c=qaHarness({allow:false});await c.click('A');assert.equal(c.calls.length,0);
 const d=qaHarness();d.hide();await d.click('UV QA · Chart B');assert.equal(d.calls.length,0);
 assert.equal(qaHarness({object:null}).buttons.length,0);
});
test('S189A experimental UV/frame controls exist only under right DIAGNOSTIC branch',()=>{
 const app=readFileSync(new URL('../ui/app.js',import.meta.url),'utf8');
 assert.match(app,/if\(state.inspect==='diagnostics'\)\{\s*if\(uvQaNativeEnabled&&invoke\).*createGeometryQaPanel/);
 assert.equal((app.match(/createGeometryQaPanel\(/g)||[]).length,1);
 assert.doesNotMatch(app,/FRAME QA|UV QA · Chart [AB]/);
 assert.match(app,/state.inspect==='object'.*\(\(obj.capabilities/);
 assert.match(app,/button\('IMPORT UV \/ N\/T'/);
});
test('S190 Mikk generation is diagnostic only and revision-checked',async()=>{
 const object={id:'box',typeId:'rw.geometry.box',capabilities:['geometry.mesh'],rwAuthoredUvSource:source};
 const a=qaHarness({object});await a.click('GENERATE TANGENTS');assert.deepEqual(a.calls,[['object.uv_mikk_generate','box',{expectedRevision:9}]]);
 const b=qaHarness({object,allow:false});await b.click('GENERATE TANGENTS');assert.equal(b.calls.length,0);
 const c=qaHarness({object});c.scene.revision++;await c.click('GENERATE TANGENTS');assert.equal(c.calls.length,0);
 assert.ok(!qaHarness().buttons.some(b=>b.textContent==='GENERATE TANGENTS'));
});
