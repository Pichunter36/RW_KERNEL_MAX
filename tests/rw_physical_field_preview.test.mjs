import {test} from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {PHYSICAL_REFERENCE_FIELDS,physicalFieldsFor,physicalPreviewRange,validatePhysicalPreview,physicalDisplayPixels,validatePhysicalComparison,physicalDifferencePixels} from '../ui/material_editor/services/physical_field_preview.js';
import {materialFieldPreviewRequest,createMaterialFieldPreviewLoader} from '../ui/material_editor/services/generator_field_preview.js';
const base=()=>({semantic:'emission_luminance',start:[500,0,0],end:[1500,0,0],mode:'postSample',mip:0});
const root='a'.repeat(64),projection={kind:'V.scalar',material:{id:'user:mg-value-preview'},drafts:{compositionProject:{userMaterials:[{id:'user:mg-value-preview'}],assignments:[]}}};
function fixture(request,change=()=>{},raw=null){
 const r=request.physicalRange,f=PHYSICAL_REFERENCE_FIELDS.find(f=>f.id===r.semantic),channels=f.channels,count=request.extent**2,values=raw??Array.from({length:count*channels},(_,i)=>Math.fround(r.start[i%channels]+(r.end[i%channels]-r.start[i%channels])*((Math.floor(i/channels)%4)/3)));
 const stats=Array.from({length:channels},(_,c)=>{const a=values.filter((_,i)=>i%channels===c);return {min:Math.min(...a),max:Math.max(...a),mean:a.reduce((a,b)=>a+b,0)/a.length};});
 const source={scope:'SEALED_EXECUTION_CLOSURE',rootIdentity:root};
 const header={schema:'rw.physicalReference/1',scope:'CPU_REFERENCE_ONLY',targetAdmission:'UNQUALIFIED',semantic:r.semantic,unit:f.unit,mode:r.mode,mip:r.mip,width:request.extent,height:request.extent,planeMm:[request.mm,request.mm],channels,range:{start:r.start,end:r.end},stats,source,artifact:r.mode==='fixed'?{scope:'CPU_FIXED_PREPARED',targetAdmission:'UNQUALIFIED',semantic:r.semantic,unit:f.unit,format:channels===1?'R32_FLOAT':'RGBA32_FLOAT',compileKey:'b'.repeat(64),payloadSha256:'c'.repeat(64),source,mipCount:7,range:{start:r.start,end:r.end}}:null};change(header);
 const h=new TextEncoder().encode(JSON.stringify(header)),bytes=new Uint8Array(8+h.length+values.length*4),v=new DataView(bytes.buffer);bytes.set([82,87,80,49]);v.setUint32(4,h.length,true);bytes.set(h,8);for(let i=0;i<values.length;i++)v.setFloat32(8+h.length+i*4,values[i],true);return bytes;
}
test('physical preview exact semantic set, range and shape',()=>{
 const source=readFileSync(new URL('../sdk/rw_material_contracts_1_0/src/physical_field.rs',import.meta.url),'utf8');
 const expected=[...source.matchAll(/Self::\w+\s*=>\s*"([a-z_]+)"/g)].map(m=>m[1]).filter(x=>x.includes('_'));
 assert.deepEqual(PHYSICAL_REFERENCE_FIELDS.map(f=>f.id).sort(),expected.sort());assert.equal(physicalFieldsFor('V.scalar').length,6);assert.equal(physicalFieldsFor('V.color3').length,1);assert.equal(physicalFieldsFor('V.normalTS').length,0);
 for(const q of [{...base(),semantic:'transmission_depth'},{...base(),start:[-1,0,0]},{...base(),start:[1e-100,0,0]},{...base(),end:[1e100,0,0]},{...base(),start:[0,1,0]},{...base(),mip:1},{...base(),semantic:'coat_ior',start:[0,0,0]}])assert.throws(()=>physicalPreviewRange('V.scalar',q));
 assert.throws(()=>physicalPreviewRange('V.color3',base()));assert.deepEqual(physicalPreviewRange('V.scalar',{...base(),start:[1500,0,0],end:[500,0,0]}).start,[1500,0,0]);
});
test('transient request leaves authored projection unchanged; old PNG request unaffected',()=>{
 const original=structuredClone(projection),q=materialFieldPreviewRequest(projection,64,100,'test',base());assert.deepEqual(q.invocation[1].physicalRange,base());assert.deepEqual(projection,original);assert.equal(materialFieldPreviewRequest(projection,64,100,'test').invocation[1].physicalRange,undefined);
});
test('wire preserves physical FP32, exact receipts, stats and pixel display',()=>{
 const q=materialFieldPreviewRequest(projection,64,100,'test',base()),f=validatePhysicalPreview(fixture(q),q);assert.equal(f.values[0],500);assert.equal(f.values[3],1500);assert.ok(Math.abs(f.receipt.stats[0].mean-1000)<0.0001);assert.deepEqual([...physicalDisplayPixels(f).slice(0,4)],[0,0,0,255]);assert.deepEqual([...physicalDisplayPixels(f).slice(12,16)],[255,255,255,255]);
 const fixed=materialFieldPreviewRequest(projection,64,100,'test',{...base(),mode:'fixed',mip:2});assert.equal(validatePhysicalPreview(fixture(fixed),fixed).receipt.artifact.format,'R32_FLOAT');
 const rgb=materialFieldPreviewRequest({...projection,kind:'V.color3'},64,100,'test',{semantic:'emission_color',start:[2,8,4],end:[4,2,4],mode:'fixed',mip:0});const color=validatePhysicalPreview(fixture(rgb),rgb);assert.deepEqual([...color.values.slice(0,3)],[2,8,4]);assert.deepEqual([...physicalDisplayPixels(color).slice(0,4)],[0,0,128,255]);
});
test('wire rejects stale/forged metadata, invalid payload, mip, wrong target and stats',()=>{
 const q=materialFieldPreviewRequest(projection,64,100,'test',{...base(),mode:'fixed',mip:2});for(const mutate of [h=>h.targetAdmission='PASS',h=>h.mip=1,h=>h.unit='mm',h=>h.range.start=[0,0,0],h=>h.artifact=null,h=>h.artifact.mipCount=2,h=>h.artifact.payloadSha256='bad',h=>h.stats[0].mean+=1,h=>h.planeMm=[100,50]])assert.throws(()=>validatePhysicalPreview(fixture(q,mutate),q));
 const bytes=fixture(q),v=new DataView(bytes.buffer),offset=8+v.getUint32(4,true);for(const n of [NaN,Infinity,-0,1501]){const bad=bytes.slice();new DataView(bad.buffer).setFloat32(offset,n,true);assert.throws(()=>validatePhysicalPreview(bad,q));}assert.throws(()=>validatePhysicalPreview(bytes.subarray(0,-1),q));
});
test('shared loader emits physical results only, cancels and drops stale physical frames',async()=>{
 let release;let job=0;const frames=[],calls=[],errors=[],tick=()=>new Promise(r=>setImmediate(r));const loader=createMaterialFieldPreviewLoader({newJob:()=>`job-${++job}`,invoke:async(n,a)=>{calls.push([n,a]);if(n==='rw_pt_cancel')return;if(a.jobId==='job-1')await new Promise(r=>release=r);return fixture({physicalRange:a.physicalRange,extent:a.extent,mm:a.planeMm[0]});},onPhysicalFrame:(_,r)=>frames.push(r.mm),onFrame:()=>assert.fail('wrong dispatch'),onError:e=>errors.push(e)});
 const first=loader.load(projection,64,100,base());await tick();const second=loader.load(projection,64,500,base());await tick();assert.ok(calls.some(([n,a])=>n==='rw_pt_cancel'&&a.jobId==='job-1'));release();await Promise.all([first,second]);assert.deepEqual(frames,[500]);assert.deepEqual(errors,[]);loader.dispose();
});
test('native preview boundary preserves Pilot admission, root and production fence',()=>{
 const read=p=>readFileSync(new URL('../'+p,import.meta.url),'utf8');const host=read('src-tauri/src/material_composition_host.rs'),native=read('engine/rw_texture_compiler/src/physical_reference.rs'),fixed=read('engine/rw_texture_compiler/src/physical_material.rs');
 const route=host.slice(host.indexOf('pub async fn rw_material_field_preview'),host.indexOf('/// One exact conversion'));
 assert.match(route,/validate_authorized_cached\(&project,pilot,&mut cache\)/);const authority=host.split("fn validate_authorized_cached(")[1].split("pub(crate) fn verify(")[0];assert.match(authority,/verify_module_snapshots/);assert.ok(authority.indexOf("verify_module_snapshots")<authority.indexOf("generator_context_cached"));assert.match(route,/admit_composition_fields/);assert.match(route,/physical_reference\(&plan,slot.id\(\),request/);assert.match(native,/evaluate_metric_preview\(plan,root/);assert.match(native,/compile_physical_fixed_property\(plan,root/);assert.match(fixed,/bilinear_footprint\(m.width,m.height/);assert.match(native,/"CPU_REFERENCE_ONLY"/);assert.match(native,/"UNQUALIFIED"/);
 for(const p of ['compiled_material_packet.rs','compiled_texture_staging.rs'])assert.match(read('engine/rw_kernel_gpu/src/'+p),/RW_TX_PHYSICAL_TARGET_UNQUALIFIED/);
});

function pairFixture(q,{fixedChange=()=>{},postChange=()=>{},fixedValues=null,postValues=null}={}){
 const a=fixture({...q,physicalRange:{...q.physicalRange,mode:'fixed'}},fixedChange,fixedValues),b=fixture({...q,physicalRange:{...q.physicalRange,mode:'postSample',mip:0}},postChange,postValues);
 const bytes=new Uint8Array(12+a.length+b.length),v=new DataView(bytes.buffer);bytes.set([82,87,80,50]);v.setUint32(4,a.length,true);v.setUint32(8,b.length,true);bytes.set(a,12);bytes.set(b,12+a.length);return bytes;
}
test('paired reference residuals preserve physical units and distinct mip footprint',()=>{
 const q=materialFieldPreviewRequest(projection,64,100,'test',{...base(),mode:'compare',mip:3}),a=Array(4096).fill(1000),b=a.map((v,i)=>i%2?v-100:v+100);
 const result=validatePhysicalComparison(pairFixture(q,{fixedValues:a,postValues:b}),q);
 assert.equal(result.fixed.receipt.mip,3);assert.equal(result.post.receipt.mip,0);assert.deepEqual(result.stats,[{bias:0,mae:100,rmse:100,maxAbs:100}]);assert.deepEqual([...physicalDifferencePixels(result).slice(0,4)],[255,255,255,255]);
 const equal=validatePhysicalComparison(pairFixture(q),q);assert.deepEqual(equal.stats,[{bias:0,mae:0,rmse:0,maxAbs:0}]);assert.deepEqual([...physicalDifferencePixels(equal).slice(0,4)],[0,0,0,255]);
});
test('paired HDR comparison keeps channels and FP64 residual accumulation independent',()=>{
 const q=materialFieldPreviewRequest({...projection,kind:'V.color3'},64,100,'test',{semantic:'emission_color',start:[0,0,0],end:[1e38,10,10],mode:'compare',mip:0});
 const a=Array.from({length:4096*3},(_,i)=>[Math.fround(1e38),4,2][i%3]),b=a.map((_,i)=>[0,6,2][i%3]);const pair=validatePhysicalComparison(pairFixture(q,{fixedValues:a,postValues:b}),q);
 assert.ok(Number.isFinite(pair.stats[0].rmse));assert.ok(Math.abs(pair.stats[0].rmse/a[0]-1)<1e-12);assert.deepEqual(pair.stats[1],{bias:-2,mae:2,rmse:2,maxAbs:2});assert.equal(pair.stats[2].maxAbs,0);
});
test('paired wire rejects mismatched snapshot, malformed legs and stale request',()=>{
 const q=materialFieldPreviewRequest(projection,64,100,'test',{...base(),mode:'compare',mip:2});
 for(const options of [{postChange:h=>h.source.rootIdentity='b'.repeat(64)},{postChange:h=>h.source.sources=[{generation:'other'}]},{postChange:h=>h.mip=2},{fixedChange:h=>h.targetAdmission='PASS'},{fixedChange:h=>h.artifact=null}])assert.throws(()=>validatePhysicalComparison(pairFixture(q,options),q));
 const bytes=pairFixture(q);assert.throws(()=>validatePhysicalComparison(bytes.subarray(0,-1),q));assert.throws(()=>validatePhysicalComparison(bytes,{...q,mm:500}));assert.throws(()=>validatePhysicalPreview(bytes,q));
 const bad=bytes.slice();new DataView(bad.buffer).setUint32(4,0xffffffff,true);assert.throws(()=>validatePhysicalComparison(bad,q));
});
test('one paired job uses existing stale fence and no partial dispatch',async()=>{
 let release;let job=0;const frames=[],calls=[],errors=[],tick=()=>new Promise(r=>setImmediate(r));const loader=createMaterialFieldPreviewLoader({newJob:()=>`pair-${++job}`,invoke:async(n,a)=>{calls.push([n,a]);if(n==='rw_pt_cancel')return;if(a.jobId==='pair-1')await new Promise(r=>release=r);return pairFixture({physicalRange:a.physicalRange,kind:a.kind,extent:a.extent,mm:a.planeMm[0]});},onPhysicalComparison:(_,r)=>frames.push(r.mm),onPhysicalFrame:()=>assert.fail('partial dispatch'),onFrame:()=>assert.fail('wrong dispatch'),onError:e=>errors.push(e)});
 const range={...base(),mode:'compare',mip:1},first=loader.load(projection,64,100,range);await tick();const second=loader.load(projection,64,500,range);await tick();assert.ok(calls.some(([n,a])=>n==='rw_pt_cancel'&&a.jobId==='pair-1'));release();await Promise.all([first,second]);assert.deepEqual(frames,[500]);assert.deepEqual(errors,[]);assert.equal(calls.filter(([n])=>n==='rw_material_field_preview').length,2);loader.dispose();
});
test('paired native route shares the existing plan, leases and cancellation',()=>{
 const read=p=>readFileSync(new URL('../'+p,import.meta.url),'utf8'),host=read('src-tauri/src/material_composition_host.rs'),native=read('engine/rw_texture_compiler/src/physical_reference.rs');
 assert.match(host,/physical_reference_compare_wire\(&plan,slot.id\(\),request,[^\n]*&admitted,remaining/);
 assert.match(native,/physical_reference\(plan,root,&fixed_request,extent,plane_mm,sources,budget,fixed_work,&mut cancel\)/);
 assert.match(native,/physical_reference\(plan,root,&post_request,extent,plane_mm,sources,budget,post_work,&mut cancel\)/);assert.match(native,/post.receipt\(\)\["source"\]!=source/);assert.match(native,/work_budget.checked_sub\(post_work\)/);assert.match(native,/b"RWP2"/);
 const ui=read('ui/material_editor/components/generator_field_preview.js'),css=read('ui/styles/60-generator-construction.css');assert.match(ui,/compareRow=el\('div','rw-mg-field-preview'\)/);assert.match(css,/\.rw-mg-field-preview\[hidden\]\{display:none!important\}/);
});
