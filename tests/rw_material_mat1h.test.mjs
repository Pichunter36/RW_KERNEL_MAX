import test from 'node:test';
import assert from 'node:assert/strict';
import {nativeBaseColorInput,PROGRESSIVE_MAP_INPUTS,FINAL_SNAPSHOT_MAP_INPUTS} from '../ui/renderer/native_base_color_input.js';
const asset=id=>({id,workspaceSource:{bundleKey:id.padEnd(64,'a'),output:'image',semantic:'importData',encoding:'png8.c3'}});
const map=(materialId,input,assetId,repeatMm=100)=>({materialId,input,assetId,channels:'rgb',repeatMm});
test('MAT139 only assigned executable assets go to native Beauty snapshot, shared images not duplicated',()=>{
 const d={assets:[asset('a'),asset('b'),asset('c')],bindings:[map('user:a','base_color','a'),map('user:b','base_color','a',250),map('user:a','emission_color','b'),map('user:c','base_color','c')]};
 const original=JSON.stringify(d);const got=nativeBaseColorInput(d,{assignments:{x:'user:a',y:'user:b',z:'user:b'}});
 assert.deepEqual(got,{assets:d.assets.slice(0,2),bindings:d.bindings.slice(0,3)});assert.equal(JSON.stringify(d),original);
 assert.equal(nativeBaseColorInput(d,{assignments:{}}),null);assert.equal(nativeBaseColorInput(null,{}),null);
});
test('MAT139 detach removes transient GPU input but leaves project asset',()=>{
 const d={assets:[asset('a')],bindings:[]};assert.equal(nativeBaseColorInput(d,{assignments:{x:'user:a'}}),null);assert.equal(d.assets.length,1);
});

test('MAT141 packed DATA and normal share image, independent channels/repeats, emission included',()=>{
 const b=(input,channels,repeatMm,materialId='user:a')=>({materialId,input,assetId:'packed',channels,repeatMm});
 const d={assets:[asset('packed'),asset('color'),asset('unused')],bindings:[b('base_metalness','b',100),b('specular_roughness','g',250),b('coat_weight','a',500),b('geometry_normal','rgb',125),b('base_metalness','r',75,'user:b'),map('user:a','base_color','color'),map('user:a','emission_color','color')]};
 const before=JSON.stringify(d),got=nativeBaseColorInput(d,{assignments:{a:'user:a'}});
 assert.deepEqual(got.assets,d.assets.slice(0,2));assert.deepEqual(got.bindings,[...d.bindings.slice(0,4),d.bindings[5],d.bindings[6]]);assert.equal(JSON.stringify(d),before);
 assert.deepEqual(nativeBaseColorInput(d,{assignments:{b:'user:b'}}).bindings,[d.bindings[4]]);
});

test('MAT141 normal-only assignment uses same immutable DATA asset and detach keeps project asset',()=>{
 const d={assets:[asset('normal'),asset('unused')],bindings:[map('user:a','geometry_normal','normal',125)]};
 const before=JSON.stringify(d);assert.deepEqual(nativeBaseColorInput(d,{assignments:{a:'user:a'}}),{assets:[d.assets[0]],bindings:d.bindings});
 assert.equal(nativeBaseColorInput(d,{assignments:{a:'user:b'}}),null);assert.equal(JSON.stringify(d),before);
});

test('MAT146 Progressive projection four supported inputs, packed reuse and no authoring mutation',()=>{
 const d={assets:[asset('a'),asset('b')],bindings:[map('user:a','base_color','a'),map('user:a','base_metalness','b'),map('user:a','specular_roughness','b'),map('user:a','coat_weight','b'),map('user:a','geometry_normal','b')]};
 const before=JSON.stringify(d);const got=nativeBaseColorInput(d,{assignments:{x:'user:a'}},PROGRESSIVE_MAP_INPUTS);
 assert.deepEqual(got.bindings,[...d.bindings.slice(0,3),d.bindings[4]]);assert.deepEqual(got.assets,d.assets);assert.equal(JSON.stringify(d),before);
 assert.equal(nativeBaseColorInput({...d,bindings:[d.bindings[3]]},{assignments:{x:'user:a'}},PROGRESSIVE_MAP_INPUTS),null);
});

// S143: actual bridge IPC, including the shipped nonzero reconstruction IDs.
import {createRwGpuManagedViewportBridge} from '../ui/renderer/native_managed_viewport_bridge.js';
import {RT_DENOISE_ACTIVE_GROUPS} from '../ui/modules/rw-rt-quality/policy.js';
import {progressiveTextureView,rtTextureView} from '../ui/renderer/native_base_color_input.js';
import {nativePreviewRequest} from '../ui/native_material_preview_service.js';
const light={mode:'STUDIO',exposure:1,ambient:.4,environment:.7,key:1,fill:.5,rim:.4};
const appearance={materials:[{id:'user:a',baseColorLinear:[.5,.5,.5],metallic:0,roughness:.5,clearcoat:0}],assignments:{obj:'user:a'},lighting:light};
const drafts={assets:[asset('color'),asset('data'),asset('coat')],bindings:[map('user:a','base_color','color'),{...map('user:a','base_metalness','data'),channels:'r'},map('user:a','geometry_normal','data'),{...map('user:a','coat_weight','coat'),channels:'b'},map('user:a','emission_color','color')]};
test('S144 real Progressive and Interactive reconstruction requests carry maps through managed IPC; RR/debug typed requests included',async()=>{
 const views=RT_DENOISE_ACTIVE_GROUPS.flatMap(g=>g.views.map(v=>v.id));assert.ok(views.includes(158));assert.ok(views.every(progressiveTextureView));
 const old=globalThis.document;globalThis.document={hidden:false,documentElement:{classList:{add(){},remove(){}}}};
 const intents=['NVIDIA_RELAX','NVIDIA_REBLUR'].flatMap(reconstruction=>['OFF','TEMPORAL','DLAA'].map(aa=>({reconstruction,aa})));
 try{for(const [profile,view,expected,intent=null] of [...views.map(v=>['PROGRESSIVE_RT',v,true]),['PROGRESSIVE_RT',0,true],['PROGRESSIVE_RT',3,false],
 ...intents.map(intent=>['INTERACTIVE_RT',0,true,intent]),...([0,153,154,164,165,166,167,168,169,170].map(v=>['INTERACTIVE_RT',v,true])),
 ['INTERACTIVE_RT',155,false],['INTERACTIVE_RT',173,false],['INTERACTIVE_RT',175,false],['INTERACTIVE_RT',0,true,{reconstruction:'NVIDIA_DLSS_RR',aa:'OFF'}],['INTERACTIVE_RT',0,true,{reconstruction:'NVIDIA_DLSS_RR',aa:'OFF',debugView:'DIFFUSE_ALBEDO'}],['INTERACTIVE_RT',0,false,{reconstruction:'NVIDIA_RELAX',aa:'TEST'}]]){
  const sent=[];const bridge=createRwGpuManagedViewportBridge({
   invoke:async(name,args)=>{if(name==='rw_gpu_managed_status')return{contract:'rw.gpu.managed-status/1',enabled:true,progressiveAvailable:true,startupProgressive:true};if(name==='rw_gpu_managed_rt_status')return{contract:'rw.gpu.rt5-status/1',state:'READY',selectable:true};if(name==='rw_gpu_managed_update'){sent.push(args.input);return{contract:'rw.gpu.managed-update/1',instanceCount:1};}if(name==='rw_gpu_managed_stats')return{contract:'rw.gpu.managed-stats/1',acceptedFrames:1,progressiveFrameState:'PRESENTED'};if(name==='rw_gpu_managed_stop')return null;throw Error(name);},
   host:{clientWidth:750,clientHeight:500,getBoundingClientRect:()=>({left:0,top:0,width:750,height:500})},viewport:{getView:()=>({yaw:0,pitch:0,zoom:2,pan:[0,0],projection:'ortho',width:750,height:500}),setExternalRendererActive(){},getNativeGizmoLines:()=>[]},
   getAppearance:()=>appearance,getTextureDrafts:()=>drafts,getRtRenderProfile:()=>profile,getRtDiagnosticView:()=>view,getRtInteractiveIntent:()=>intent,deviceScale:()=>1});
  try{assert.equal(await bridge.start(),true);assert.equal(sent.at(-1).rtDiagnosticView,view);assert.equal(sent.at(-1).rtRenderProfile,profile);assert.deepEqual(sent.at(-1).rtReconstruction,intent);if(expected)assert.deepEqual(sent.at(-1).workspaceTextures.bindings,drafts.bindings);else assert.equal(sent.at(-1).workspaceTextures,undefined);}finally{await bridge.stop();}
 }}finally{globalThis.document=old;}
});
test('S143 native preview request carries all Beauty maps without scene assignment and omits textures on detach',()=>{
 const material={id:'user:a',color:'#808080',metallic:0,roughness:.5,clearcoat:0};
 const textures=nativeBaseColorInput(drafts,{assignments:{preview:material.id}});
 const req=nativePreviewRequest({material,lighting:light,textures});assert.deepEqual(req.workspaceTextures,drafts);
 assert.equal(nativePreviewRequest({material,lighting:light,textures:null}).workspaceTextures,undefined);
});

test('S145 typed RR valid with OFF only; invalid mixed and raw selectors excluded',()=>{
 assert.equal(rtTextureView('INTERACTIVE_RT',0,{reconstruction:'NVIDIA_DLSS_RR',aa:'OFF'}),true);
 assert.equal(rtTextureView('INTERACTIVE_RT',0,{reconstruction:'NVIDIA_DLSS_RR',aa:'DLAA'}),false);
 assert.equal(rtTextureView('INTERACTIVE_RT',0,{reconstruction:'NVIDIA_DLSS_RR',aa:'OFF',debugView:'INVALID'}),false);
 assert.equal(rtTextureView('INTERACTIVE_RT',175),false);
 assert.equal(rtTextureView('INTERACTIVE_RT',153,{reconstruction:'NVIDIA_RELAX',aa:'TEMPORAL'}),false);
 assert.equal(rtTextureView('PROGRESSIVE_RT',158,{reconstruction:'NVIDIA_RELAX',aa:'OFF'}),false);
 assert.equal(rtTextureView('INTERACTIVE_RT',0,{reconstruction:'NVIDIA_RELAX',aa:'TEMPORAL',debugView:'NORMALS'}),false);
});

test('S146 DXR normal-only packet retains resource and repeat; Coat and Emission remain excluded',()=>{
 const d={assets:[asset('n'),asset('c')],bindings:[map('user:a','geometry_normal','n',375),{...map('user:a','coat_weight','c'),channels:'r'},map('user:a','emission_color','c')]};
 assert.deepEqual(nativeBaseColorInput(d,{assignments:{x:'user:a'}},PROGRESSIVE_MAP_INPUTS),{assets:[d.assets[0]],bindings:[d.bindings[0]]});
 assert.equal(nativeBaseColorInput({...d,bindings:d.bindings.slice(1)},{assignments:{x:'user:a'}},PROGRESSIVE_MAP_INPUTS),null);
});

test('S164 snapshot retains Coat-only assets for FINAL, live projection is still four slots',()=>{
 const d={assets:[asset('coat'),asset('normal')],bindings:[{...map('user:a','coat_weight','coat'),channels:'b'},map('user:a','geometry_normal','normal')]};
 const a={assignments:{x:'user:a'}};const before=JSON.stringify(d);
 assert.deepEqual(nativeBaseColorInput(d,a,FINAL_SNAPSHOT_MAP_INPUTS),d);
 assert.deepEqual(nativeBaseColorInput(d,a,PROGRESSIVE_MAP_INPUTS),{assets:[d.assets[1]],bindings:[d.bindings[1]]});
 assert.equal(JSON.stringify(d),before);
});

test('S174 native preview carries independent linear emission, explicit black and legacy omission',()=>{
 const base={id:'user:a',color:'#808080',metallic:0,roughness:.5,clearcoat:0};
 const req=m=>nativePreviewRequest({material:m,lighting:light});
 assert.equal(req(base).emissionStrength,undefined);assert.equal(req(base).emissionColorLinear,undefined);
 assert.equal(req({...base,emissionStrength:4}).emissionStrength,4);
 assert.deepEqual(req({...base,emissionColor:'#000000',emissionStrength:4}).emissionColorLinear,[0,0,0]);
 assert.deepEqual(req({...base,emissionColor:'#ff0000',emissionStrength:4}).emissionColorLinear,[1,0,0]);
 assert.throws(()=>req({...base,emissionStrength:17}),/RW08_MP_INPUT_INVALID/);
 assert.throws(()=>req({...base,emissionColor:'invalid'}),/RW08_MP_INPUT_INVALID/);
});
