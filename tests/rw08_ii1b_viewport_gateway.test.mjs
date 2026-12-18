import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {createApplicationViewportController} from '../ui/renderer/application_viewport_controller.js';
import {createEditorViewportGateway} from '../ui/renderer/editor_viewport_gateway.js';

function fixture({ready=true}={}){
 const log=[],drawn=new Map();
 const adapter=kind=>({
  async start(){log.push(kind+':start');return ready;},
  schedule(){log.push(kind+':schedule');},scheduleResize(){log.push(kind+':resize');},
  setTransformPreview(items){log.push(kind+':transform:'+items.length);},
  clearTransformPreview(){log.push(kind+':clear-transform');},
  setDirectFormPreview(geometry){log.push(kind+':direct:'+geometry.objectId);return true;},
  clearDirectFormPreview(){log.push(kind+':clear-direct');},
  setMode(id){log.push(kind+':mode:'+id);},
  setQualityMode(id){log.push(kind+':quality:'+id);},
  getStatus(){return {enabled:true,active:true,qualityMode:'auto'};},
  async stop(){log.push(kind+':stop');},dispose(){log.push(kind+':dispose');},
 });
 const sink={
  setMeshes(items){log.push('scene:set');drawn.clear();for(const item of items)drawn.set(item.objectId,item);},
  applyMeshDelta(batch){log.push('scene:delta');for(const id of batch.removed)drawn.delete(id);
   for(const mesh of batch.meshes)drawn.set(mesh.objectId,mesh);},
  setObjectPositions(items){log.push('scene:positions:'+items.length);},
  setSelections(ids){log.push('scene:selections:'+ids.length);},
  setInteractionContext(x){log.push('scene:context:'+x);},
  getMeshGeometry:id=>drawn.get(id)||null,
 };
 let ctrl=null;
 const gateway=createEditorViewportGateway({getController:()=>ctrl,geometrySink:sink});
 const controller=()=>ctrl=createApplicationViewportController({native:adapter('native'),compatibility:adapter('legacy')});
 return {log,gateway,controller,drawn,sink};
}
const mesh=(objectId,offset=0)=>({objectId,positions:[offset,1,2,3,4,5,6,7,8],indices:[0,1,2]});

test('II1-B: injection fails closed without a scene adapter or a provider resolver',()=>{
 assert.throws(()=>createEditorViewportGateway(),/GATEWAY_ARGUMENT_INVALID/);
 assert.throws(()=>createEditorViewportGateway({getController:()=>null,geometrySink:{setMeshes(){}}}),/GATEWAY_ARGUMENT_INVALID/);
});

test('II1-B: one native provider receives transform/FORM/mode/viewport events',async()=>{
 const f=fixture();const {presentation}=f.gateway;
 assert.equal(presentation.isNativeReady(),false);
 presentation.setTransformPreview([]);presentation.clearTransformPreview();presentation.schedule();
 assert.deepEqual(f.log,[],'before start must not write into an unavailable GPU');
 assert.throws(()=>presentation.setDirectFormPreview({objectId:'a'},[]),/DIRECT_FORM_NATIVE_REQUIRED/);
 const c=f.controller();await c.start({nativeReview:true});
 presentation.setTransformPreview([{id:'a'}]);presentation.schedule();presentation.scheduleResize();
 presentation.setDirectFormPreview({objectId:'a'},[{id:'a'}]);presentation.clearDirectFormPreview();
 presentation.setNativeMode('wire');presentation.clearTransformPreview();
 assert.deepEqual(f.log,['native:start','native:transform:1','native:schedule','native:resize',
  'native:direct:a','native:clear-direct','native:mode:wire','native:clear-transform']);
 assert.throws(()=>presentation.setQualityMode('quality'),/QUALITY_UNAVAILABLE/);
 await c.dispose();assert.equal(presentation.isNativeReady(),false);
 assert.throws(()=>presentation.setNativeMode('solid'),/NATIVE_MODE_UNAVAILABLE/);
 assert.ok(!f.log.some(x=>x.startsWith('legacy:')));
});

test('II1-B: explicit historical comparison never sees Direct or native view-mode calls',async()=>{
 const f=fixture();const c=f.controller();await c.start({nativeReview:false});
 const p=f.gateway.presentation;
 p.setTransformPreview([{id:'one'}]);p.clearTransformPreview();p.schedule();p.setQualityMode('performance');
 assert.throws(()=>p.setDirectFormPreview({objectId:'one'},[]),/DIRECT_FORM_NATIVE_REQUIRED/);
 assert.throws(()=>p.setNativeMode('wire'),/NATIVE_MODE_UNAVAILABLE/);
 assert.deepEqual(f.log,['legacy:start','legacy:transform:1','legacy:clear-transform',
  'legacy:schedule','legacy:quality:performance']);
 await c.dispose();
 assert.ok(!f.log.some(x=>x.startsWith('native:')));
});

test('II1-B: native failure has no hidden legacy 3D renderer',async()=>{
 const f=fixture({ready:false});const c=f.controller();
 await assert.rejects(c.start({nativeReview:true}),/NATIVE_RENDERER_REQUIRED/);
 f.gateway.presentation.setTransformPreview([]);f.gateway.presentation.schedule();
 assert.deepEqual(f.log,['native:start']);await c.dispose();
});

test('II1-B: scene adapter cache is derived from accepted evaluated snapshots',()=>{
 const f=fixture(),s=f.gateway.scene;
 const a=mesh('a',2),b=mesh('b',3),c=mesh('c',4);
 s.setMeshes([a,b]);assert.deepEqual(s.cacheStatus(),{geometryRevision:1,meshCount:2});
 let saved=s.getGeometrySnapshot('a');saved.positions[0]=-999;
 assert.equal(s.getGeometrySnapshot('a').positions[0],2,'consumer must not mutate cache');
 s.applyMeshDelta({meshes:[c],removed:['b']});
 assert.equal(s.getGeometrySnapshot('b'),null);
 assert.equal(s.getGeometrySnapshot('c').positions[0],4);
 assert.deepEqual(s.cacheStatus(),{geometryRevision:2,meshCount:2});
 s.setObjectPositions([{id:'a'}]);s.setSelections(['a']);s.setInteractionContext(9);
 assert.ok(f.log.includes('scene:positions:1'));
 assert.ok(f.log.includes('scene:selections:1'));
 assert.ok(f.log.includes('scene:context:9'));
});

test('II1-B: transient preview does not overwrite authoritative geometry cache',()=>{
 const f=fixture();const s=f.gateway.scene;
 s.setMeshes([mesh('box',100)]);
 s.applyTransientMeshDelta({meshes:[mesh('box',500)],removed:[]});
 assert.equal(s.getGeometrySnapshot('box').positions[0],100);
 assert.equal(f.drawn.get('box').positions[0],500,'viewport may show uncommitted geometry');
 s.applyMeshDelta({meshes:[mesh('box',200)],removed:[]});
 assert.equal(s.getGeometrySnapshot('box').positions[0],200);
 assert.deepEqual(s.cacheStatus(),{geometryRevision:2,meshCount:1});
});

test('II1-B: rejected geometry snapshot or delta retains prior accepted state',()=>{
 const f=fixture();const s=f.gateway.scene;
 s.setMeshes([mesh('x',20)]);
 assert.throws(()=>s.applyMeshDelta(null),/GEOMETRY_DELTA_INVALID/);
 assert.throws(()=>s.applyTransientMeshDelta({meshes:[],removed:null}),/TRANSIENT_DELTA_INVALID/);
 assert.throws(()=>s.setMeshes(null),/GEOMETRY_BATCH_INVALID/);
 assert.equal(s.getGeometrySnapshot('x').positions[0],20);
 assert.deepEqual(s.cacheStatus(),{geometryRevision:1,meshCount:1});
});

test('II1-B: a scene sink rejection cannot poison the CPU cache',()=>{
 const f=fixture();const s=f.gateway.scene;
 s.setMeshes([mesh('a',1)]);
 const old=f.sink.applyMeshDelta;
 f.sink.applyMeshDelta=()=>{throw Error('bad sink');};
 assert.throws(()=>s.applyMeshDelta({meshes:[mesh('b')],removed:['a']}),/bad sink/);
 assert.equal(s.getGeometrySnapshot('a').positions[0],1);
 assert.equal(s.cacheStatus().geometryRevision,1);
 f.sink.applyMeshDelta=old;
});

test('II1-B: browser-only scene gateway works without any GPU provider',()=>{
 const f=fixture(),s=f.gateway.scene;
 s.setMeshes([mesh('guide')]);s.applyTransientMeshDelta({meshes:[mesh('guide',9)],removed:[]});
 assert.equal(s.getGeometrySnapshot('guide').positions[0],0);
 assert.equal(f.gateway.presentation.status().phase,'IDLE');
});

test('II1-B: gateway source has no backend, Wry, DOM or editor command authority',()=>{
 const source=readFileSync(new URL('../ui/renderer/editor_viewport_gateway.js',import.meta.url),'utf8');
 assert.doesNotMatch(source,/\b(?:D3D12|DXR|Wry|WebGL2|webgl2|editor_dispatch|DocumentCommand|\.getContext\()\b/);
 const app=readFileSync(new URL('../ui/app.js',import.meta.url),'utf8');
 assert.match(app,/createEditorViewportGateway\(\{getController:\(\)=>applicationViewport,geometrySink:viewport3d,toolbarStorage:uiPreferenceStorage\}\)/);
 assert.match(app,/onTransformPreview:[\s\S]*?viewportGateway\?\.presentation\.setTransformPreview\(items\)/);
 assert.match(app,/onTransformCommit:[\s\S]*?await dispatch\('object\.transform_batch'/);
 assert.match(app,/finally\{viewportGateway\?\.presentation\.clearTransformPreview\(\);\}/);
 assert.match(app,/viewportGateway\.presentation\.setDirectFormPreview/);
 assert.match(app,/viewportGateway\.scene\.applyTransientMeshDelta/);
 assert.match(source,/setQualityMode\(mode\)/);
 assert.doesNotMatch(app,/wry-dxr-quality/);
 assert.doesNotMatch(app,/nativeWryCompositionBridge\?\.setTransformPreview\(items\)|rw08NativeViewportBridge\?\.setTransformPreview\(items\)/);
});
