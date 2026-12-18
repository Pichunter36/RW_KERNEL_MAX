import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {createEditorViewportGateway} from '../ui/renderer/editor_viewport_gateway.js';
import {classifyCanonicalGeometryBatch} from '../ui/renderer/canonical_geometry_delivery.js';
import {createNativeScenePicker} from '../ui/interaction/native_scene_picker.js';
import {matPoint,worldMatrices} from '../ui/transform_math.js';

const mesh=(id,x=0)=>({objectId:id,positions:[x,0,0,x+2,0,0,x,2,0],indices:[0,1,2]});
const obj=(id,overrides={})=>({id,kind:'box',visible:true,position:[0,0,0],rotation:[0,0,0],scale:[1,1,1],pivot:[0,0,0],...overrides});
function fixture(){
 const drawn=new Map(),events=[];
 const sink={
  setMeshes(batch){events.push('set');drawn.clear();for(const item of batch)drawn.set(item.objectId,item);},
  applyMeshDelta(batch){events.push('delta');for(const id of batch.removed)drawn.delete(id);for(const item of batch.meshes)drawn.set(item.objectId,item);},
  setObjectPositions(objects){events.push('positions:'+objects.length);},setSelections(){},
  getMeshGeometry:id=>drawn.get(id)||null,
 };
 return {drawn,events,scene:createEditorViewportGateway({getController:()=>null,geometrySink:sink}).scene};
}
const delta=(revision,documentRevision,meshes=[],removed=[])=>({revision,documentRevision,meshes,removed});

test('II2-B2: revision clocks are independent, and stale document snapshots never install',()=>{
 const current={requestSerial:4,currentSerial:4,documentRevision:22};
 assert.equal(classifyCanonicalGeometryBatch(delta(8,22,[mesh('a')]),current),'CURRENT');
 assert.equal(classifyCanonicalGeometryBatch(delta(9,21,[mesh('a')]),current),'STALE_DOCUMENT');
 assert.equal(classifyCanonicalGeometryBatch(delta(10,23,[mesh('a')]),current),'STALE_DOCUMENT');
 assert.equal(classifyCanonicalGeometryBatch(delta(11,22,[mesh('a')]),{...current,requestSerial:3}),'SUPERSEDED');
 assert.throws(()=>classifyCanonicalGeometryBatch({...delta(2,22),documentRevision:NaN},current),/DELIVERY_BATCH_INVALID/);
 assert.throws(()=>classifyCanonicalGeometryBatch(delta(2,22),{...current,documentRevision:-1}),/DELIVERY_CONTEXT_INVALID/);
});

test('II2-B2: out-of-order geometry delivery cannot resurrect removed instances',()=>{
 const {scene,events,drawn}=fixture();
 scene.applyMeshDelta(delta(10,30,[mesh('parent'),mesh('child')],[]));
 scene.applyMeshDelta(delta(12,32,[],['child']));
 assert.equal(scene.getGeometrySnapshot('child'),null);
 const before=[...events];
 for(const old of [delta(11,31,[mesh('child',80)]),delta(12,32,[mesh('child',80)])])
  assert.throws(()=>scene.applyMeshDelta(old),/DELTA_REVISION_INVALID_OR_STALE/);
 assert.deepEqual(events,before,'stale or duplicate must not call display sink');
 assert.equal(drawn.has('child'),false);
 scene.applyMeshDelta(delta(13,33,[mesh('child',20)],[]));
 assert.equal(scene.getGeometrySnapshot('child').positions[0],20);
});

test('II2-B2: atomically reject invalid update while preserving previous instance snapshots',()=>{
 const {scene,events}=fixture();scene.applyMeshDelta(delta(1,1,[mesh('a')],[]));
 const snapshot=scene.getGeometrySnapshot('a'),before=[...events];
 assert.throws(()=>scene.applyMeshDelta(delta(2,2,[mesh('b'),{...mesh('c'),indices:[0,99,1]}],['a'])),/GEOMETRY_TOPOLOGY_INVALID/);
 assert.deepEqual(scene.getGeometrySnapshot('a'),snapshot);assert.deepEqual(events,before);
 // The failed revision must not consume the watermark; a corrected retry is allowed.
 scene.applyMeshDelta(delta(2,2,[mesh('b')],['a']));
 assert.equal(scene.getGeometrySnapshot('a'),null);assert.equal(scene.getGeometrySnapshot('b').positions[0],0);
});

test('II2-B2: new-document boundary discards prior object IDs and rejects delayed deltas',()=>{
 const {scene,events,drawn}=fixture();
 scene.applyMeshDelta(delta(5,100,[mesh('obj_0001',10)],[]));
 scene.clearForNewDocument();
 assert.equal(scene.getGeometrySnapshot('obj_0001'),null);
 assert.equal(drawn.size,0);assert.deepEqual(events,['delta','set']);
 assert.throws(()=>scene.applyMeshDelta(delta(4,100,[mesh('obj_0001',10)],[])),/DELTA_REVISION_INVALID_OR_STALE/);
 scene.applyMeshDelta(delta(6,101,[mesh('obj_0001',60)],[]));
 assert.equal(scene.getGeometrySnapshot('obj_0001').positions[0],60);
});

test('II2-B2: transient preview does not consume canonical evaluator revision',()=>{
 const {scene}=fixture();scene.applyMeshDelta(delta(3,11,[mesh('same',5)],[]));
 scene.applyTransientMeshDelta({meshes:[mesh('same',80)],removed:[]});
 assert.equal(scene.getGeometrySnapshot('same').positions[0],5);
 scene.applyMeshDelta(delta(4,12,[mesh('same',9)],[]));
 assert.equal(scene.getGeometrySnapshot('same').positions[0],9);
});

test('II2-B2: same geometry identity can have independent nested world transforms and picks',()=>{
 const picker=createNativeScenePicker();
 const parent=obj('parent',{kind:'group',position:[10,20,0],rotation:[0,0,90]});
 const a=obj('a',{parent:'parent',position:[2,0,0]});
 const b=obj('b',{parent:'parent',position:[8,0,0]});
 picker.replaceMeshes([mesh('a'),mesh('b')]);picker.setObjects([parent,a,b]);
 const matrices=worldMatrices([parent,a,b]);
 const pa=matPoint(matrices.get('a'),[.4,.4,0]),pb=matPoint(matrices.get('b'),[.4,.4,0]);
 const ray=p=>({origin:[p[0],p[1],10],dir:[0,0,-1]});
 assert.equal(picker.pickRay(ray(pa))?.objectId,'a');assert.equal(picker.pickRay(ray(pb))?.objectId,'b');
 const changed={...parent,position:[40,20,0]};
 picker.setObjects([changed,a,b]);
 assert.equal(picker.pickRay(ray(pa)),null);
 const moved=matPoint(worldMatrices([changed,a,b]).get('a'),[.4,.4,0]);
 assert.equal(picker.pickRay(ray(moved))?.objectId,'a');
 picker.setObjects([parent,a,b]); // Undo: original positions restored.
 assert.equal(picker.pickRay(ray(pa))?.objectId,'a');
});

test('II2-B2: canonical Rust revision is serialized for sync and scheduler and checked before ACK',()=>{
 const root=new URL('../',import.meta.url),main=readFileSync(new URL('src-tauri/src/main.rs',root),'utf8');
 const app=readFileSync(new URL('ui/app.js',root),'utf8');
 assert.match(main,/struct GeometryBatch \{revision:u64,document_revision:u64,/);
 assert.match(main,/evaluate_snapshot\(inputs,document_revision,&evaluator\)/);
 assert.match(main,/doc\.data\.document\.revision/);
 assert.match(app,/classifyCanonicalGeometryBatch\(batch,/);
 assert.match(app,/batch\.documentRevision===state\.scene\.revision/);
 assert.match(app,/if\(id==='document\.new'\)viewportGateway\?\.scene\.clearForNewDocument\(\)/);
 assert.match(app,/viewportGateway\.scene\.applyMeshDelta\(drawable\)/);
});
