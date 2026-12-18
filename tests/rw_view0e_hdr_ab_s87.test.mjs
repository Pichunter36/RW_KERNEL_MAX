import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {resolve,dirname,join} from 'node:path';
import {fileURLToPath} from 'node:url';
import {RenderCompareCanvas,matchingResolution,validExtent} from '../ui/render_viewer/compare.js';
import {isValidHdrFullReceipt} from '../ui/render_viewer/codec.js';
import {verifyView0E} from '../scripts/view0e_hdr_ab_s87_source_qa.mjs';
const root=resolve(dirname(fileURLToPath(import.meta.url)),'..');
const read=p=>readFileSync(join(root,p),'utf8');
const mutate=(path,from,to)=>verifyView0E(p=>p===path?read(p).replace(from,to):read(p));
const metadata=(scope='FULL_INTERNAL_DXR_PROGRESSIVE_PHYSICAL_HDR')=>({
 contract:'RW_VIEWER_HDR_FULL_0.1',scope,id:'rvf-12345-1',width:2048,height:1024,
 createdMs:1795400000000,colorSpace:'scene-linear-FP32',histogram:Array(64).fill(0)
});

test('S20F87 source contract: toolbar, context menu, persistent A/B and typed HDR previews',()=>{
 assert.deepEqual(verifyView0E(),[]);
});
test('HDR RAW and BEAUTY accepted only with valid bounded metadata',()=>{
 assert(isValidHdrFullReceipt(metadata()));
 assert(isValidHdrFullReceipt(metadata('FULL_INTERNAL_DXR_PROGRESSIVE_BEAUTY_HDR')));
 for(const [key,value] of [['scope','UNKNOWN'],['width',4097],['height',0],['colorSpace','sRGB'],['histogram',[]],['id','../tmp'],['createdMs',NaN]]){
  assert.equal(isValidHdrFullReceipt({...metadata(),[key]:value}),false,key);
 }
 assert(!isValidHdrFullReceipt(null));
});
test('native extent guard disallows unaligned data and invalid dimensions',()=>{
 assert(matchingResolution({width:2048,height:1024},{width:2048,height:1024}));
 assert(!matchingResolution({width:2048,height:1024},{width:1920,height:1080}));
 assert(!validExtent({width:0,height:2048}));
 assert(!validExtent({width:1.1,height:2}));
});
test('HDR/SDR previews compare in identical native pixel extent despite different preview dimensions',()=>{
 const previousWindow=globalThis.window,previousDocument=globalThis.document;
 const events=new Map(),draws=[];
 const ctx={setTransform(){},fillRect(){},drawImage(...args){draws.push(args)},save(){},restore(){},beginPath(){},rect(){},clip(){},
  set fillStyle(v){this._fill=v},set globalAlpha(v){this._alpha=v},set globalCompositeOperation(v){this._mode=v}};
 const canvas={clientWidth:800,clientHeight:500,width:800,height:500,getContext:()=>ctx,
  getBoundingClientRect:()=>({left:0,top:0,width:800,height:500}),addEventListener(name,cb){events.set(name,cb)},setPointerCapture(){}};
 globalThis.window={devicePixelRatio:1};globalThis.document={hidden:false,addEventListener(){}};
 try{
  const view=new RenderCompareCanvas(canvas);
  const raw={width:1600,height:800};  // HDR RAW bounded native preview
  const beauty={width:1200,height:600}; // different preview sampling density
  const native={width:2048,height:1024};
  view.setSingle(raw);view.setPair(raw,beauty,native);
  assert(view.setMode('wipe'));assert.equal(view.fitScale(),Math.min(780/2048,480/1024));
  draws.length=0;view.draw();assert.equal(draws.length,2);
  assert.deepEqual(draws.map(x=>[x[3],x[4]]),Array(2).fill([native.width*view.currentScale(),native.height*view.currentScale()]));
  view.one();draws.length=0;view.draw();
  assert.deepEqual(draws.map(x=>[x[3],x[4]]),[[2048,1024],[2048,1024]]);
  for(const mode of ['split','blink','overlay','difference']){
   assert(view.setMode(mode));draws.length=0;view.draw();
   assert.equal(draws.length,mode==='blink'?1:2,mode);
   if(mode!=='blink')assert.equal(draws[0][3],draws[1][3],mode);
  }
  view.setPair(null,null);assert.equal(view.setMode('wipe'),false);
  assert.throws(()=>view.setPair(raw,beauty,{width:-1,height:1024}),/VIEW0C_COMPARE_EXTENT_INVALID/);
  view.dispose();
 }finally{globalThis.window=previousWindow;globalThis.document=previousDocument;}
});
test('regression: reintroducing SDR-only A/B in toolbar, action or context menu fails acceptance',()=>{
 assert(mutate('ui/render_viewer/main.js', 'assignA.disabled=!selected||busy','assignA.disabled=!selected||isHdr(selected)||busy').includes('HDR_TOOLBAR_ASSIGN_ENABLED'));
 assert(mutate('ui/render_viewer/main.js', "if(!frame(id))throw Error('VIEW0C_ASSIGN_SOURCE_MISSING')", "if(!frame(id)||isHdr(frame(id)))throw Error('VIEW0C_ASSIGN_SDR_ONLY')").includes('HDR_ASSIGN_ALLOWED'));
 assert(mutate('ui/render_viewer/main.js', "const hdr=isHdr(frame(id));", "const hdr=isHdr(frame(id));menu.querySelector('[data-action=\"a\"]').hidden=true;").includes('HDR_CONTEXT_MENU_AB_VISIBLE'));
});
test('regression: silent native/preview resolution conflation and fake HDR differences fail acceptance',()=>{
 assert(mutate('ui/render_viewer/main.js',"view.setPair(a.img,b.img,{width:a.meta.width,height:a.meta.height})","view.setPair(a.img,b.img)").includes('NATIVE_PIXEL_ALIGNMENT_DESPITE_BOUNDED_PREVIEW'));
 assert(mutate('ui/render_viewer/main.js', "if(mode!=='single'&&compareReady()){\n  const surface=boundedComparisonCanvas();", "if(false){\n  const surface=boundedComparisonCanvas();").includes('COMPARE_SAVE_IS_VISIBLE_PNG_ORIGINAL_EXR_UNMODIFIED'));
 assert(mutate('ui/render-viewer.html','not FP32 HDR difference','is FP32 HDR difference').includes('NO_FAKE_FP32_OR_TEMPORAL_REGISTRATION'));
});
