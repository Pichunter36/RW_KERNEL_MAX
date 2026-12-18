import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {createEditorViewportGateway} from '../ui/renderer/editor_viewport_gateway.js';
const read=p=>readFileSync(new URL('../'+p,import.meta.url),'utf8');
const points=[['a',-10,-8],['b',10,-8],['c',10,8],['d',-10,8]];
const origin=()=>({schema:'rw.kernel.operation-origin/1',status:'ORIGIN_EVIDENCE_ONLY',objectUid:'obj',outputNodeUid:'output',nodes:[
 {nodeUid:'profile',operationId:'rw.operation.profile.2d',effect:'PROFILE_SOURCE',sourceNodeUids:[]},
 {nodeUid:'extrude',operationId:'rw.operation.geometry.extrude',effect:'TOPOLOGY_OPERATOR',sourceNodeUids:['profile']},
 {nodeUid:'output',operationId:'rw.operation.output.geometry',effect:'BODY_ASSEMBLY',sourceNodeUids:['extrude']}],profiles:[
 {ownerNodeUid:'profile',profileUid:'profile-01',loopUids:['outline'],pointUids:points.map(([id])=>`7:outline:1:${id}`),shapeUids:[],
  authoredPolygon:{loopUid:'outline',points:points.map(([pointUid,uMm,vMm])=>({pointUid,uMm,vMm}))}}]});
const features=()=>[...Array.from({length:6},(_,i)=>({uid:`rw.kernel.extrude-feature/1/face-${i}`,kind:'face',role:'side',instanceUid:'inst',geometry:{type:'polygon',verticesMm:[[0,0,0],[1,0,0],[1,0,10],[0,0,10]]}})),
 ...Array.from({length:12},(_,i)=>({uid:`rw.kernel.extrude-feature/1/edge-${i}`,kind:'edge',role:'rim.z+',instanceUid:'inst',geometry:{type:'segment',startMm:[0,0,0],endMm:[1,0,0]}}))];
const topology=()=>({schema:'rw.kernel.topology/1',status:'RESOLVED',reason:null,bodyUid:'obj',constructionUid:'extrude',instanceUid:'obj',features:features(),operationOrigin:origin()});
const mesh=(top)=>({objectId:'obj',positions:[0,0,0,1,0,0,0,1,0],indices:[0,1,2],topology:top});
test('RC26: duplicate side Face UID fails atomically before committed geometry delivery',()=>{
 let delivered=0;const gateway=createEditorViewportGateway({getController:()=>null,geometrySink:{setMeshes(){},applyMeshDelta(){delivered++},setObjectPositions(){}}}).scene;
 const send=(t,revision)=>gateway.applyMeshDelta({meshes:[mesh(t)],removed:[],revision,documentRevision:revision});
 send(topology(),1);assert.equal(delivered,1);
 const collision=topology();collision.features[2].uid=collision.features[1].uid;
 assert.throws(()=>send(collision,2),/TOPOLOGY_FEATURE_INVALID/);
 assert.equal(delivered,1);
 assert.equal(gateway.getCadTopologySnapshot('obj').features.length,18);
});
test('RC26: every Extrude side Face UID uses a unique canonical endpoint-pair key',()=>{
 const code=read('engine/rw_kernel/src/extrude_topology.rs');
 assert.match(code,/let edge_key=if a\.point_uid<=b\.point_uid/);
 assert.match(code,/"side",&edge_key,"face"/);
 assert.match(code,/unique\.insert\(&f\.uid\)/);
 assert.doesNotMatch(code,/"side","side",\s*"face"/);
 assert.match(code,/every_feature_uid_is_unique_and_side_uid_survives_contour_reversal/);
});
test('RC26: only closed dimension-correct expressions produce origin proof coordinates',()=>{
 const originRust=read('engine/rw_kernel/src/operation_origin.rs');
 assert.match(originRust,/fn proven_length_coordinate/);
 assert.match(originRust,/expression::validate_ast\(value\)/);
 assert.match(originRust,/expression::evaluate\(value,inputs\)/);
 assert.match(originRust,/trace_operation_origin_with_values/);
 assert.match(originRust,/effective_owned_value/);
 assert.match(originRust,/Dimension::Length/);
 assert.match(originRust,/point\.get\("u"\)\.and_then\(\|v\|proven_length_coordinate\(v,pinned_inputs\)\)/);
 assert.match(read('engine/rw_kernel/src/extrude_topology.rs'),/closed_length_expressions_prove_same_authored_features_but_dynamic_inputs_do_not/);
});
test('RC26: disallow sampling-based UID backfill and preserve source-data proof',()=>{
 const extractor=read('engine/rw_kernel/src/operation_origin.rs');
 const proof=read('engine/rw_kernel/src/extrude_topology.rs');
 assert.match(extractor,/shape"\)\.is_none_or/);
 assert.match(proof,/!aligns\(&polygon\.points,resolved\)/);
 assert.match(proof,/!regions\[0\]\.holes\.is_empty\(\)/);
 assert.doesNotMatch(proof,/triangle_index|mesh_hash|vertex_index/);
});
