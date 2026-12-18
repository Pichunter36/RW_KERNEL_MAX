import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {join,resolve,dirname} from 'node:path';
import {fileURLToPath} from 'node:url';
import {RenderCompareCanvas,MODES,clamp,zoomForWheel,matchingResolution} from '../ui/render_viewer/compare.js';
import {verifyView0C} from '../scripts/view0c_compare_source_qa.mjs';
const root=resolve(dirname(fileURLToPath(import.meta.url)),'..');
const read=p=>readFileSync(join(root,p),'utf8');
test('VIEW-0C uses six explicit modes including single',()=>{
 assert.deepEqual(MODES,['single','wipe','split','blink','overlay','difference']);
 assert.deepEqual(verifyView0C(),[]);
});
test('VIEW-0C rejects unaligned A/B sources for pixel comparison',()=>{
 assert(matchingResolution({width:128,height:64},{width:128,height:64}));
 assert(!matchingResolution({width:128,height:64},{width:127,height:64}));
 assert(!matchingResolution(null,{width:128,height:64}));
});
test('VIEW-0C zoom is smooth, bounded and reversible',()=>{
 assert(zoomForWheel(1,-100)>1);assert(zoomForWheel(1,100)<1);
 assert(Math.abs(zoomForWheel(zoomForWheel(1,100),-100)-1)<1e-10);
 assert.equal(zoomForWheel(32,-1000),32);assert.equal(zoomForWheel(0.025,1000),0.025);
 assert.equal(clamp(-2,0,1),0);assert.equal(clamp(4,0,1),1);
});
test('VIEW-0C rejects invalid new source ownership or missing context menu',()=>{
 let issues=verifyView0C(p=>p==='src-tauri/src/render_viewer/snapshots.rs'?read(p).replace('pub fn rw_render_viewer_delete(caller:WebviewWindow,id:String)->Result<(),String>{\n viewer_only(&caller)?;', 'pub fn rw_render_viewer_delete(caller:WebviewWindow,id:String)->Result<(),String>{') : read(p));
 assert(issues.includes('VIEW0C_DELETE_COMMAND_GUARD'));
 issues=verifyView0C(p=>p==='ui/render-viewer.html'?read(p).replace('data-action="delete"','data-action="remove"'):read(p));
 assert(issues.includes('VIEW0C_THUMB_CONTEXT_MENU'));
});
test('VIEW-0C detects E0433-style Tauri command misregistration',()=>{
 const issues=verifyView0C(p=>p==='src-tauri/src/main.rs'?read(p).replace('render_viewer::snapshots::rw_render_viewer_delete','render_viewer::rw_render_viewer_delete'):read(p));
 assert(issues.includes('VIEW0C_TAURI_COMMAND_MACRO_ORIGIN'));
});
test('VIEW-0C cannot silently disable middle-mouse pan or change scene renderer',()=>{
 const pan=verifyView0C(p=>p==='ui/render_viewer/compare.js'?read(p).replace('if(e.button===1&&this.active())','if(e.button===0&&this.active())'):read(p));
 assert(pan.includes('VIEW0C_MMB_PAN'));
 const engine=verifyView0C(p=>p==='ui/render_viewer/main.js'?read(p)+'\n// rc18_wry_native_frame':read(p));
 assert(engine.includes('VIEW0C_NO_SECOND_RENDERER'));
});
test('VIEW-0C canvas actually renders Wipe/Split/Difference and handles MMB + cursor zoom',()=>{
 const previousWindow=globalThis.window,previousDocument=globalThis.document;
 const calls=[],handlers=new Map();const context={
  setTransform(){},fillRect(...a){calls.push(['fill',...a])},drawImage(...a){calls.push(['draw',...a])},
  save(){},restore(){},beginPath(){},rect(){},clip(){},
  set fillStyle(v){this._fill=v},set globalAlpha(v){this._alpha=v},set globalCompositeOperation(v){calls.push(['blend',v]);this._blend=v}
 };
 const canvas={clientWidth:800,clientHeight:500,width:800,height:500,getContext:()=>context,
  getBoundingClientRect:()=>({left:0,top:0,width:800,height:500}),
  addEventListener(name,cb){handlers.set(name,cb)},setPointerCapture(){}};
 globalThis.window={devicePixelRatio:1};globalThis.document={hidden:false,addEventListener(){}};
 try{
  const view=new RenderCompareCanvas(canvas);
  const a={width:400,height:300},b={width:400,height:300};
  view.setSingle(a);view.setPair(a,b);
  assert(view.setMode('wipe'));assert(calls.filter(x=>x[0]==='draw').length>=2);
  assert(view.setMode('split'));
  assert(view.setMode('difference'));assert(calls.some(x=>x[0]==='blend'&&x[1]==='difference'));
  const old=view.currentScale();let prevented=false;
  handlers.get('wheel')({clientX:200,clientY:180,deltaY:-120,preventDefault(){prevented=true}});
  assert(prevented);assert(view.currentScale()>old);
  handlers.get('pointerdown')({button:1,clientX:100,clientY:100,pointerId:8,preventDefault(){}});
  const px=view.panX;handlers.get('pointermove')({clientX:123,clientY:113});
  assert.equal(view.panX,px+23);
  handlers.get('pointerup')({});
  view.dispose();
 }finally{globalThis.window=previousWindow;globalThis.document=previousDocument;}
});
