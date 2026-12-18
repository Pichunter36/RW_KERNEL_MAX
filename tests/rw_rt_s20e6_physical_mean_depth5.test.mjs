import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {RT_DENOISE_VIEWS,RT_DENOISE_ACTIVE_GROUPS,validDenoiseView,
  RT_QUALITY_DEPTH_KEY,resolveDepth,defaultDepth} from '../ui/modules/rw-rt-quality/policy.js';
import {createRtQualityPanel} from '../ui/modules/rw-rt-quality/panel.js';
const read=p=>readFileSync(new URL('../'+p,import.meta.url),'utf8');
const rt='engine/rw_kernel_gpu/backends/rt_beauty/';

class StubElement {
 constructor(tag){this.tagName=tag;this.children=[];this.dataset={};this.attributes={};this.events={};this.hidden=false;
  this.classList={toggle:()=>{}};}
 append(...items){this.children.push(...items);}
 replaceChildren(...items){this.children=items;}
 setAttribute(key,v){this.attributes[key]=String(v);}
 addEventListener(event,fn){this.events[event]=fn;}
 set textContent(v){this._text=String(v);}
 get textContent(){return this._text??'';}
}
const flatten=e=>[e,...e.children.flatMap(flatten)];

test('S20E-LINEAR: QA125 is appended, 000..124 IDs remain unchanged, V11 wire preserved',()=>{
 assert.deepEqual(RT_DENOISE_VIEWS.map(([n])=>n),Array.from({length:164},(_,i)=>i));
 assert.equal(RT_DENOISE_VIEWS[125][0],125);
 assert(validDenoiseView(125)&&validDenoiseView(133));
 const active=RT_DENOISE_ACTIVE_GROUPS.flatMap(g=>g.views.map(v=>v.id));
 assert(!active.includes(125));assert.equal(new Set(active).size,active.length); // forensic QA125 is V11-only
 const abi=read('engine/rw_kernel_gpu/backends/d3d12_raster/rw_raster_backend_abi.h');
 assert.match(abi,/sizeof\(RwRasterBeautyRequestRt6V11\)==280/);
});

test('S20E-LINEAR: QA125 uses physical mean directly in both GPU composers without demodulation, filter or NRD',()=>{
 const n=read(rt+'rt3c2b_native_compose.hlsl');
 const c=read(rt+'rt3c2b_compose.hlsl');
 for(const [name,source,fn] of [['native',n,'linearColor'],['shared',c,'rwReconstructionLinear']]){
  const body=source.slice(source.indexOf('float3 '+fn+'(int2 p){'));
  assert.match(body,/if\(DebugView==125u \|\| \(DebugView>=126u && DebugView<=132u\)\)\s*return max\(PhysicalMeanHDR\.Load\(int3\(p,0\)\)\.rgb,0\.0f\)/,name);
  const qa125=body.indexOf('if(DebugView==125u ||');
  assert(qa125<body.indexOf(name==='native'?'if(mixed(p))':'const float2 coverage',qa125),name);
 }
 assert.match(c,/DebugView>=105u && DebugView<=152u/);
 assert.match(n,/DebugView<110u\|\|DebugView>132u/);
 const router=read(rt+'rw_rt_reconstruction_contract.h');
 assert.match(router,/from_view\(kPhysicalFp32MeanView\)==Backend::RawFp32/);
 assert.match(router,/constexpr bool external\(Backend backend\)/);
 assert.match(n,/return \(DebugView==119u \|\| DebugView==120u \|\| DebugView==124u \|\|[\s\S]*?DebugView==128u\)\?saturate\(linear\):tone\(linear\)/);
});

test('S20E-LINEAR: QA107 and QA125 drive identical DXR sample physics and jitter, not a separate sampling path',()=>{
 const h=read(rt+'rt1b_shared_device.h');
 const ray=read(rt+'rt3c2_pathtrace.hlsl');
 assert.match(h,/\(diagnosticView==107u\)\?56\.f/);
 assert.match(h,/\(diagnosticView==125u\)\?56\.f/);
 assert.match(read(rt+'rw_rt_subpixel_contract.h'),/qa>=105u&&qa<=152u/);
 assert.match(ray,/float3 mean=previous\+\(radiance-previous\)\/float\(sampleIndex\+1u\)/);
 assert.match(ray,/LinearHDRAccum\[pixel\]=float4\(mean,1\)/);
 assert.match(h,/rt6_identity_anchor_\.Get\(\),hdr_\.Get\(\)/); // physical mean t19 is existing hdr_
});

test('S20E-LINEAR: depth override 1..5, old AUTO defaults and no new public ABI',()=>{
 assert.equal(defaultDepth('FAST'),1);assert.equal(defaultDepth('BALANCED'),2);
 assert.equal(defaultDepth('ULTRA'),3);
 for(let depth=1;depth<=5;++depth)assert.equal(resolveDepth('FAST',depth),depth);
 assert.equal(resolveDepth('HIGH',6),3);assert.equal(resolveDepth('HIGH',0),3);
 const native=read(rt+'rt6_quality_policy.h');
 assert.match(native,/return value>=1u&&value<=5u/);
 assert.match(read(rt+'rt3c2_pathtrace.hlsl'),/d==0u\?3u:min\(d,5u\)/);
 const rust=read('src-tauri/src/rw_gpu_editor_adapter.rs');
 assert.match(rust,/\(1\.\.=5\)\.contains\(&self\.rt_quality_depth\)/);
 assert.match(read('engine/rw_kernel_gpu/runtime/dcomp/rw_gpu_dcomp_session.cpp'),/rw_rt6_quality::valid_depth\(q8->max_indirect_depth\)/);
});

test('S20E-LINEAR: DXR recursion budget supports five secondary bounces + terminal shadow ray',()=>{
 const raster=read('engine/rw_kernel_gpu/backends/d3d12_raster/raster_d3d12.cpp');
 assert.match(raster,/initialize_canonical_rt\(rt3d_len!=0\)/);
 assert.match(read(rt+'rt_canonical_init_policy.h'),/a\.trace\.size\(\),7u,true,true,true/);
 assert.match(read(rt+'rt1b_shared_device.h'),/pipeline\.MaxTraceRecursionDepth=recursionDepth/);
});

test('S20E-LINEAR: usable depth slider persists 5, AUTO restores preset, native-only QA125 is enabled',()=>{
 const prev=globalThis.document;
 globalThis.document={createElement:tag=>new StubElement(tag)};
 const values=new Map();const storage={getItem:k=>values.get(k)??null,setItem:(k,v)=>values.set(k,v)};
 try{
  const host=new StubElement('div');let changes=0;
  const panel=createRtQualityPanel({host,storage,onChange:()=>changes++});
  const nodes=flatten(host);
  const slider=nodes.find(n=>n.attributes['aria-label']==='Maximum indirect ray bounces (1 to 5)');
  assert(slider && slider.tagName==='input'&&slider.max==='5'&&slider.min==='1');
  assert.equal(panel.getDepth(),2);
  slider.value='5';slider.events.input();slider.events.change();
  assert.equal(panel.getDepth(),5);assert.equal(values.get(RT_QUALITY_DEPTH_KEY),'5');
  const auto=nodes.find(n=>n.tagName==='button'&&n.textContent==='AUTO');
  assert(auto);
  // A button labelled AUTO also exists in SPP; choose one in the depth header.
  const depthAuto=nodes.find(n=>n.tagName==='button'&&n.textContent==='AUTO'&&n!==auto)??auto;
  const depthButton=nodes.find(n=>n.tagName==='button'&&n.textContent==='AUTO'&&n.events.click&&n!==auto)??depthAuto;
  depthButton.events.click();
  assert.equal(panel.getDepth(),2);
  panel.enableNativeOnlyRt();
  const qa125=nodes.find(n=>n.dataset.qaView==='125');assert(!qa125); // hidden; V11 still valid
  assert(validDenoiseView(125));
  const raw=nodes.find(n=>n.dataset.qaView==='107');assert(raw&&!raw.disabled);
  raw.events.click();assert.equal(panel.getDebugView(),107);
  panel.dispose();
  assert(changes>=2);
 }finally{globalThis.document=prev;}
});
