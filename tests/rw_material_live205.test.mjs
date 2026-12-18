import {test} from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {createMaterialPreviewRenderer} from '../ui/material_preview_renderer.js';
import {createMaterialThumbnailCache} from '../ui/material_thumbnail_cache.js';
import {nativePreviewRequest,PREVIEW_DEFERRED,isPreviewDeferred} from '../ui/native_material_preview_service.js';
import {DEFAULT_LIGHTING} from '../ui/preview_lighting.js';
const material={id:'user:a',color:'#888888',metallic:0,roughness:.5,clearcoat:0};
const tick=()=>new Promise(r=>setImmediate(r));
const frame=input=>({contract:'rw.material-preview/0.1',width:input.width,height:input.height,rgbaBase64:Buffer.alloc(input.width*input.height*4).toString('base64')});
const read=p=>readFileSync(new URL('../'+p,import.meta.url),'utf8');
function clock(){let now=0,id=0,timers=new Map();return {now:()=>now,setTimer:(fn,ms)=>{const i=++id;timers.set(i,{fn,at:now+ms});return i;},clearTimer:i=>timers.delete(i),size:()=>timers.size,advance(ms){now+=ms;for(const [i,t] of [...timers])if(t.at<=now){timers.delete(i);t.fn();}}};}
const canvas=()=>({clientWidth:128,clientHeight:128,width:0,height:0,getContext:()=>({putImageData(){}}),addEventListener(){},toDataURL:()=> 'image'});
test('S205 explicit request class, exact deferred error only',()=>{
 const input={material,lighting:DEFAULT_LIGHTING};assert.equal(nativePreviewRequest(input).requestClass,'interactive');assert.equal(nativePreviewRequest({...input,requestClass:'thumbnail'}).requestClass,'thumbnail');assert.throws(()=>nativePreviewRequest({...input,requestClass:'final'}),/RW08_MP_INPUT_INVALID/);
 assert(isPreviewDeferred(PREVIEW_DEFERRED));assert(isPreviewDeferred(Error(PREVIEW_DEFERRED)));assert(!isPreviewDeferred(Error('GPU '+PREVIEW_DEFERRED)));
});
test('S205 actual renderer defers and coalesces latest interactive input',async()=>{
 const c=clock(),calls=[],errors=[],old=globalThis.ImageData;globalThis.ImageData=class{};let blocked=true;
 const r=createMaterialPreviewRenderer(canvas(),{...c,getLighting:()=>DEFAULT_LIGHTING,onError:e=>errors.push(e),invoke:async(_,{input})=>{calls.push(input);if(blocked)throw PREVIEW_DEFERRED;return frame(input);}});
 try{r.setMaterial(material);await tick();assert.equal(calls.length,1);assert.equal(c.size(),1);r.setMaterial({...material,roughness:.7});r.setMaterial({...material,roughness:.9});c.advance(31);await tick();assert.equal(calls.length,1);blocked=false;c.advance(1);await tick();assert.equal(calls.length,2);assert.equal(calls[1].roughness,.9);assert.equal(calls[1].requestClass,'interactive');assert.deepEqual(errors,[]);assert.equal(c.size(),0);}finally{r.dispose();globalThis.ImageData=old;}
});
test('S205 hidden preview cancels retry, in-flight output cannot publish, reopen works',async()=>{
 const c=clock(),calls=[],old=globalThis.ImageData;globalThis.ImageData=class{};let success=0;
 const r=createMaterialPreviewRenderer(canvas(),{...c,getLighting:()=>DEFAULT_LIGHTING,onSuccess:()=>success++,invoke:(_,{input})=>new Promise((resolve,reject)=>calls.push({input,resolve,reject}))});
 try{r.setMaterial(material);calls[0].reject(PREVIEW_DEFERRED);await tick();r.setVisible(false);c.advance(1000);await tick();assert.equal(calls.length,1);assert.equal(c.size(),0);r.setVisible(true);r.setMaterial(material);r.setVisible(false);calls[1].resolve(frame(calls[1].input));await tick();assert.equal(success,0);r.setVisible(true);r.setMaterial(material);calls[2].resolve(frame(calls[2].input));await tick();assert.equal(success,1);}finally{r.dispose();globalThis.ImageData=old;}
});
test('S205 thumbnail deferral preserves pending state, latest content and hidden cancellation',async()=>{
 const c=clock(),calls=[],errors=[];let blocked=true;
 const cache=createMaterialThumbnailCache({...c,render:async j=>{calls.push(j.key);if(blocked)throw Error(PREVIEW_DEFERRED);return j.key;},onError:e=>errors.push(e)});
 try{cache.update([{id:'a',key:'1'}],['a']);await tick();assert.equal(cache.status('a'),'pending');assert.equal(c.size(),1);cache.update([{id:'a',key:'2'}],['a']);c.advance(499);await tick();assert.deepEqual(calls,['1']);cache.update([{id:'a',key:'3'}],[]);assert.equal(c.size(),0);c.advance(1);await tick();assert.deepEqual(calls,['1']);blocked=false;cache.update([{id:'a',key:'3'}],['a']);await tick();assert.deepEqual(calls,['1','3']);assert.equal(cache.image('a'),'3');assert.deepEqual(errors,[]);}finally{cache.dispose();}
});
test('S205 both thumbnail surfaces mark background via real renderer snapshot',async()=>{
 const calls=[],old=globalThis.ImageData;globalThis.ImageData=class{};
 const r=createMaterialPreviewRenderer(canvas(),{fixedSize:{width:128,height:128},getLighting:()=>DEFAULT_LIGHTING,invoke:async(_,{input})=>{calls.push(input);return frame(input);}});
 try{assert.equal(await r.snapshot(material),'image');assert.equal(calls[0].requestClass,'thumbnail');assert.equal(calls[0].zoom,1.48);for(const p of ['ui/shelves_dock.js','ui/material_editor/services/material_swatches.js'])assert.match(read(p),/thumbnailRenderer.snapshot\(job.material,job\)/);}finally{r.dispose();globalThis.ImageData=old;}
});
test('S205 source wiring: one process admission, before worker, FINAL reservation and orphan check',()=>{
 const rs=read('src-tauri/src/rw08_material_preview.rs'),managed=read('src-tauri/src/rw_gpu_managed_viewport.rs'),gate=read('src-tauri/src/material_gpu_admission.rs');
 assert.match(rs,/admission\(\).preview\(matches!\(input.request_class,PreviewRequestClass::Thumbnail\)\)\?[\s\S]*?spawn_blocking\(move\|\|\{[\s\S]*?material_preview_final_check\(&app\)\?;[\s\S]*?native::render/);
 assert.match(managed,/let _material_admission=crate::material_gpu_admission::admission\(\).viewport\(\)\?/);assert.match(managed,/admission\(\).final_job\(std::time::Duration::from_secs\(5\)\)\?[\s\S]*?final_start\(&app/);assert.match(managed,/session.module.final_status\(session.id\)\?.state,1\|2/);
 assert.match(gate,/static ADMISSION:OnceLock<Admission>/);assert.match(gate,/s.preview\|\|s.final_pending\|\|s.final_active\|\|s.viewport!=0/);assert.match(gate,/s.final_pending=true;[\s\S]*?wait_timeout_while/);assert.match(read('scripts/prepare_windows_release.bat'),/--bin RW_KERNEL_MAX mat205_/);
});
