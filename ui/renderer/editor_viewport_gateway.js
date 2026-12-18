import {createViewportToolbarState} from './viewport_toolbar_state.js';
/** II1-B: editor-facing, renderer-neutral viewport gateway.
 * The active presentation owner comes only from ApplicationViewportController.
 * The CPU geometry sink is a transitional adapter; evaluated RW_KERNEL batches
 * remain authoritative, and this derived cache never persists authoring state.
 */
export function createEditorViewportGateway({getController,geometrySink,toolbarStorage=null}={}){
 if(typeof getController!=='function'||!geometrySink||
    typeof geometrySink.applyMeshDelta!=='function'||
    typeof geometrySink.setMeshes!=='function'||
    typeof geometrySink.setObjectPositions!=='function')
  throw Error('RW08_II1B_GATEWAY_ARGUMENT_INVALID');
 const meshes=new Map();
 // Authored topology is a read-only derivative of accepted RW_KERNEL meshes.
 // Never attach triangle-index IDs, preview topology or renderer-derived strokes.
 const cadTopologies=new Map();
 let lastTopologyExits=[];
 let geometryRevision=0,authoritativeGeometrySeen=false;
 // This is a derived delivery watermark, not a second authoring revision.
 let lastCanonicalDeltaRevision=0;
 const controller=()=>getController();
 const status=()=>controller()?.status?.()??Object.freeze({phase:'IDLE',kind:null,active:false,rendererStatus:null});
 const active=()=>{const s=status();return s.active?controller():null;};
 const isNativeReady=()=>{const s=status();return s.active&&s.kind==='NATIVE'&&s.rendererStatus?.enabled===true;};
 function setTransformPreview(items){if(!Array.isArray(items))throw Error('RW08_II1B_TRANSFORM_PREVIEW_INVALID');
  active()?.setTransformPreview(items);}
 function clearTransformPreview(){active()?.clearTransformPreview();}
 function setDirectFormPreview(geometry,transforms){
  if(!isNativeReady())throw Error('RW08_II1B_DIRECT_FORM_NATIVE_REQUIRED');
  return active().setDirectFormPreview(geometry,transforms);
 }
 function clearDirectFormPreview(){if(isNativeReady())active().clearDirectFormPreview();}
 function setNativeMode(mode){if(!isNativeReady())throw Error('RW08_II1B_NATIVE_MODE_UNAVAILABLE');
  active().setMode(mode);}
 function setNativeGridVisible(visible){
  if(!isNativeReady())throw Error('RW08_II3_NATIVE_GRID_UNAVAILABLE');
  active().setGridVisible(visible);
 }
 function setQualityMode(mode){const s=status();
  if(!s.active||s.kind!=='COMPATIBILITY')throw Error('RW08_II1B_QUALITY_UNAVAILABLE');
  return active().setQualityMode(mode);
 }
 // Validate an entire proposed canonical batch BEFORE touching the display sink.
 // A renderer must never receive a half-valid scene delta, and a caller must
 // not be able to modify an accepted CPU snapshot by mutating its input arrays.
 function cloneMesh(m){
  if(!m||typeof m.objectId!=='string'||!m.objectId||m.objectId.length>256||
     !(Array.isArray(m.positions)||ArrayBuffer.isView(m.positions))||
     !(Array.isArray(m.indices)||ArrayBuffer.isView(m.indices)))
    throw Error('RW08_II2A_GEOMETRY_MESH_INVALID');
  const positions=Array.from(m.positions),indices=Array.from(m.indices);
  if(positions.length%3||indices.length%3||positions.some(v=>!Number.isFinite(v))||
     indices.some(v=>!Number.isSafeInteger(v)||v<0||v>=positions.length/3))
    throw Error('RW08_II2A_GEOMETRY_TOPOLOGY_INVALID');
  return {positions,indices};
 }
 // Provenance describes accepted publication history, NOT rebind instructions.
 // Invalid lineage must reject the WHOLE canonical delta before any sink call.
 function validateCadLineage(lineage,topology){
  if(lineage===undefined||lineage===null)return;
  if(typeof lineage!=='object'||lineage.schema!=='rw.kernel.topology.lineage/1'||
     !['INITIAL','TRACKED','REPLACED_SOURCE','UNRESOLVED_LINEAGE'].includes(lineage.status))
   throw Error('RW08_B2B3_LINEAGE_SCHEMA_INVALID');
  const groups=['retained','newlyPublished','noLongerPublished','unresolvedPrevious'];
  const across=new Set();
  for(const group of groups){
   if(!Array.isArray(lineage[group])||lineage[group].length>256)throw Error('RW08_B2B3_LINEAGE_LIST_INVALID');
   const unique=new Set();
   for(const uid of lineage[group]){
    if(typeof uid!=='string'||!uid||uid.length>2048||unique.has(uid)||across.has(uid))
     throw Error('RW08_B2B3_LINEAGE_UID_INVALID');
    unique.add(uid);across.add(uid);
   }
  }
  const current=new Set(topology.features.map(f=>f.uid));
  if([...lineage.retained,...lineage.newlyPublished].some(uid=>!current.has(uid))||
     [...lineage.noLongerPublished,...lineage.unresolvedPrevious].some(uid=>current.has(uid)))
   throw Error('RW08_B2B3_LINEAGE_CURRENT_MISMATCH');
  if(lineage.status==='UNRESOLVED_LINEAGE'&&lineage.retained.length)
   throw Error('RW08_B2B3_LINEAGE_AMBIGUOUS_REBIND');
  if((lineage.status==='INITIAL'||lineage.status==='REPLACED_SOURCE')&&lineage.retained.length)
   throw Error('RW08_B2B3_LINEAGE_RETAINED_INVALID');
  if(![null,undefined].includes(lineage.reason)&&typeof lineage.reason!=='string')
   throw Error('RW08_B2B3_LINEAGE_REASON_INVALID');
  for(const field of ['previousBodyUid','previousConstructionUid','previousInstanceUid']){
   if(![null,undefined].includes(lineage[field])&&(typeof lineage[field]!=='string'||lineage[field].length>256))
    throw Error('RW08_B2B3_LINEAGE_OWNER_INVALID');
  }
 }
 function cloneTopologyExits(exits,removed){
  if(exits===undefined)return [];
  if(!Array.isArray(exits)||exits.length>removed.length)throw Error('RW08_B2B3_EXIT_SCHEMA_INVALID');
  const removedSet=new Set(removed),seen=new Set();
  for(const exit of exits){
   if(!exit||exit.status!=='NO_LONGER_PUBLISHED'||!removedSet.has(exit.objectId)||seen.has(exit.objectId)||
      !Array.isArray(exit.previousFeatureUids)||exit.previousFeatureUids.length>256)
    throw Error('RW08_B2B3_EXIT_INVALID');
   seen.add(exit.objectId);
   const features=new Set();
   for(const uid of exit.previousFeatureUids){
    if(typeof uid!=='string'||!uid||uid.length>2048||features.has(uid))throw Error('RW08_B2B3_EXIT_UID_INVALID');
    features.add(uid);
   }
  }
  return JSON.parse(JSON.stringify(exits));
 }
 // Authored graph source evidence. It documents operation/contour origin but
 // NEVER authorizes an edge rebind or resolves generated CSG faces. Validate
 // before geometrySink and take a defensive copy with the rest of the sidecar.
 function validateOperationOrigin(origin){
  if(origin===undefined||origin===null)return;
  const uid=value=>typeof value==='string'&&value.length>0&&value.length<=256&&
   !/[\x00-\x1f\x7f]/.test(value);
  if(!origin||origin.schema!=='rw.kernel.operation-origin/1'||origin.status!=='ORIGIN_EVIDENCE_ONLY'||
     !uid(origin.objectUid)||!uid(origin.outputNodeUid)||!Array.isArray(origin.nodes)||
     !origin.nodes.length||origin.nodes.length>128||!Array.isArray(origin.profiles)||origin.profiles.length>128)
   throw Error('RW08_B2B3B1_ORIGIN_SCHEMA_INVALID');
  const known=new Set();
  for(const node of origin.nodes){
   if(!node||!uid(node.nodeUid)||known.has(node.nodeUid)||!uid(node.operationId)||
      !['SOURCE','PROFILE_SOURCE','GEOMETRY_MODIFIER','TOPOLOGY_OPERATOR','BODY_ASSEMBLY','UNKNOWN'].includes(node.effect)||
      !Array.isArray(node.sourceNodeUids)||node.sourceNodeUids.length>128)
    throw Error('RW08_B2B3B1_ORIGIN_NODE_INVALID');
   known.add(node.nodeUid);
  }
  if(!known.has(origin.outputNodeUid))throw Error('RW08_B2B3B1_ORIGIN_OUTPUT_INVALID');
  for(const node of origin.nodes){
   const sources=new Set();
   for(const source of node.sourceNodeUids){
    if(!uid(source)||!known.has(source)||source===node.nodeUid||sources.has(source))
     throw Error('RW08_B2B3B1_ORIGIN_SOURCE_INVALID');
    sources.add(source);
   }
  }
  // The source set is only the graph reachable from the authored output.
  const reachable=new Set();const visit=[origin.outputNodeUid];
  const byId=new Map(origin.nodes.map(node=>[node.nodeUid,node]));
  while(visit.length){const next=visit.pop();if(reachable.has(next))continue;
   reachable.add(next);visit.push(...byId.get(next).sourceNodeUids);
  }
  if(reachable.size!==origin.nodes.length)throw Error('RW08_B2B3B1_ORIGIN_DISCONNECTED');
  // A forged cyclic source chain cannot become accepted CAD evidence.
  const activeNodes=new Set(),finished=new Set();
  const pending=[[origin.outputNodeUid,false]];
  while(pending.length){const [id,closing]=pending.pop();
   if(closing){activeNodes.delete(id);finished.add(id);continue;}
   if(activeNodes.has(id))throw Error('RW08_B2B3B1_ORIGIN_CYCLE');
   if(finished.has(id))continue;
   activeNodes.add(id);pending.push([id,true]);
   for(const source of byId.get(id).sourceNodeUids)pending.push([source,false]);
  }
  const owners=new Set();
  for(const profile of origin.profiles){
   if(!profile||!uid(profile.ownerNodeUid)||owners.has(profile.ownerNodeUid)||
      byId.get(profile.ownerNodeUid)?.effect!=='PROFILE_SOURCE'||!uid(profile.profileUid))
    throw Error('RW08_B2B3B1_ORIGIN_PROFILE_OWNER_INVALID');
   owners.add(profile.ownerNodeUid);
   for(const field of ['loopUids','pointUids','shapeUids']){
    if(!Array.isArray(profile[field])||profile[field].length>256||
       profile[field].some(s=>typeof s!=='string'||!s||s.length>1024)||
       new Set(profile[field]).size!==profile[field].length)
     throw Error('RW08_B2B3B1_ORIGIN_PROFILE_UID_INVALID');
   }
   // Only an explicit, literal, single-loop polygon can be the source of a
   // verified Extrude output; never accept shape samples as CAD vertices.
   if(profile.authoredPolygon!==undefined&&profile.authoredPolygon!==null){
    const polygon=profile.authoredPolygon;
    if(!polygon||!uid(polygon.loopUid)||profile.loopUids.length!==1||
       profile.loopUids[0]!==polygon.loopUid||profile.shapeUids.length||
       !Array.isArray(polygon.points)||polygon.points.length<3||polygon.points.length>32)
     throw Error('RW08_B2B3B2_ORIGIN_POLYGON_INVALID');
    const vertices=new Set();
    for(const p of polygon.points){
     const label=`${polygon.loopUid.length}:${polygon.loopUid}:${p?.pointUid?.length}:${p?.pointUid}`;
     if(!p||!uid(p.pointUid)||vertices.has(p.pointUid)||
        !Number.isFinite(p.uMm)||!Number.isFinite(p.vMm)||
        Math.abs(p.uMm)>1e9||Math.abs(p.vMm)>1e9||!profile.pointUids.includes(label))
      throw Error('RW08_B2B3B2_ORIGIN_POINT_INVALID');
     vertices.add(p.pointUid);
    }
   }
  }
  if(origin.nodes.some(n=>n.effect==='PROFILE_SOURCE'&&!owners.has(n.nodeUid)))
   throw Error('RW08_B2B3B1_ORIGIN_PROFILE_MISSING');
 }
 function cloneCadTopology(topology,objectId){
  if(topology===undefined)return null; // legacy delivery without CAD schema
  if(!topology||topology.schema!=='rw.kernel.topology/1'||
      !['RESOLVED','UNRESOLVED_TOPOLOGY'].includes(topology.status)||
      !Array.isArray(topology.features)||topology.features.length>256)
   throw Error('RW08_II3B2B2_TOPOLOGY_SCHEMA_INVALID');
  if(topology.status==='UNRESOLVED_TOPOLOGY'){
   if(topology.features.length||typeof topology.reason!=='string'||!topology.reason)
    throw Error('RW08_II3B2B2_TOPOLOGY_UNRESOLVED_INVALID');
  }else{
   if(!topology.bodyUid||!topology.constructionUid||!topology.features.length)
    throw Error('RW08_II3B2B2_TOPOLOGY_OWNER_INVALID');
   const seen=new Set();
   for(const feature of topology.features){
    if(!feature||typeof feature.uid!=='string'||!feature.uid||seen.has(feature.uid)||
       !['face','edge'].includes(feature.kind)||typeof feature.role!=='string'||!feature.role||
       typeof feature.geometry?.type!=='string')throw Error('RW08_II3B2B2_TOPOLOGY_FEATURE_INVALID');
    seen.add(feature.uid);
    const geometry=feature.geometry;
    if(geometry.type==='polygon'){
     if(feature.kind!=='face'||!Array.isArray(geometry.verticesMm)||
        geometry.verticesMm.length<3||geometry.verticesMm.length>32||
        geometry.verticesMm.some(p=>!Array.isArray(p)||p.length!==3||p.some(n=>!Number.isFinite(n)||Math.abs(n)>1e9)))
      throw Error('RW08_B2B3B2_TOPOLOGY_POLYGON_INVALID');
     continue;
    }
    const allowed={plane:['originMm','normal'],cylinder:['centerMm','axis','radiusMm','heightMm'],
      segment:['startMm','endMm'],circle:['centerMm','normal','radiusMm']}[geometry.type];
    if(!allowed)throw Error('RW08_II3B2B2_TOPOLOGY_GEOMETRY_INVALID');
    for(const key of allowed){const value=geometry[key];
     if(Array.isArray(value)){
      if(value.length!==3||value.some(n=>!Number.isFinite(n)))throw Error('RW08_II3B2B2_TOPOLOGY_ANALYTIC_INVALID');
     }else if(!Number.isFinite(value)||value<=0)throw Error('RW08_II3B2B2_TOPOLOGY_ANALYTIC_INVALID');
    }
   }
  }
  validateCadLineage(topology.provenance,topology);
  validateOperationOrigin(topology.operationOrigin);
  if(topology.operationOrigin&&topology.operationOrigin.objectUid!==objectId)
   throw Error('RW08_B2B3B1_ORIGIN_OBJECT_MISMATCH');
  // Source evidence is necessary, but never sufficient: only RW_KERNEL may
  // publish resolved Extrude topology, and an inconsistent sidecar is rejected.
  if(topology.status==='RESOLVED'&&topology.features.some(f=>f.uid.startsWith('rw.kernel.extrude-feature/1/'))){
   const origin=topology.operationOrigin,proof=origin?.profiles?.[0]?.authoredPolygon;
   const extrude=origin?.nodes?.filter(n=>n.operationId==='rw.operation.geometry.extrude');
   if(!proof||!extrude||extrude.length!==1||topology.bodyUid!==objectId||
      topology.constructionUid!==extrude[0].nodeUid||
      topology.features.length!==4*proof.points.length+2||
      topology.features.some(f=>!f.uid.startsWith('rw.kernel.extrude-feature/1/')))
    throw Error('RW08_B2B3B2_EXTRUDE_PROOF_INVALID');
  }
  return JSON.parse(JSON.stringify(topology));
 }
 function candidateMeshes(entries,removed=[],replace=false){
  const next=replace?new Map():new Map(meshes),seen=new Set(),removedSeen=new Set();
  const nextCad=replace?new Map():new Map(cadTopologies);
  for(const id of removed){
   if(typeof id!=='string'||!id||removedSeen.has(id))throw Error('RW08_II2A_GEOMETRY_REMOVE_INVALID');
   removedSeen.add(id);next.delete(id);nextCad.delete(id);
  }
  for(const m of entries){
   if(seen.has(m?.objectId))throw Error('RW08_II2A_GEOMETRY_DUPLICATE');
   const copy=cloneMesh(m),cad=cloneCadTopology(m.topology,m.objectId);
   seen.add(m.objectId);next.set(m.objectId,copy);
   if(cad)nextCad.set(m.objectId,cad);else nextCad.delete(m.objectId);
  }
  return {next,nextCad};
 }
 function setMeshes(batch){
  if(!Array.isArray(batch))throw Error('RW08_II1B_GEOMETRY_BATCH_INVALID');
  const {next,nextCad}=candidateMeshes(batch,[],true);
  geometrySink.setMeshes(batch);
  meshes.clear();for(const [id,m] of next)meshes.set(id,m);
  cadTopologies.clear();for(const [id,t] of nextCad)cadTopologies.set(id,t);
  lastTopologyExits=[];
  authoritativeGeometrySeen=true;geometryRevision++;
 }
 function applyMeshDelta(batch){
  if(!batch||!Array.isArray(batch.meshes)||!Array.isArray(batch.removed))
   throw Error('RW08_II1B_GEOMETRY_DELTA_INVALID');
  const canonical='revision' in batch;
  if(canonical&&(!Number.isSafeInteger(batch.revision)||batch.revision<=lastCanonicalDeltaRevision||
      !Number.isSafeInteger(batch.documentRevision)||batch.documentRevision<0))
   throw Error('RW08_II2B2_DELTA_REVISION_INVALID_OR_STALE');
  const {next,nextCad}=candidateMeshes(batch.meshes,batch.removed);
  const nextExits=cloneTopologyExits(batch.topologyExits,batch.removed);
  geometrySink.applyMeshDelta(batch);
  meshes.clear();for(const [id,m] of next)meshes.set(id,m);
  cadTopologies.clear();for(const [id,t] of nextCad)cadTopologies.set(id,t);
  lastTopologyExits=nextExits;
  authoritativeGeometrySeen=true;geometryRevision++;
  if(canonical)lastCanonicalDeltaRevision=batch.revision;
 }
 function applyTransientMeshDelta(batch){
  if(!batch||!Array.isArray(batch.meshes)||!Array.isArray(batch.removed))
   throw Error('RW08_II1B_TRANSIENT_DELTA_INVALID');
  // Preview must never overwrite the authoritative derived scene cache.
  geometrySink.applyMeshDelta(batch);
 }
 // Explicit document-new/load boundary: object IDs may be reused by a new
 // canonical document. Never allow a prior document's meshes into the new one.
 function clearForNewDocument(){
  geometrySink.setMeshes([]);
  meshes.clear();cadTopologies.clear();lastTopologyExits=[];authoritativeGeometrySeen=true;geometryRevision++;
  // Evaluator revisions are monotonic across invalidate_all() in the same host.
  // Keep lastCanonicalDeltaRevision so a late old delta cannot be installed.
 }
 function getGeometrySnapshot(id){
  const source=meshes.get(id);
  // Once a canonical evaluated batch has been delivered, missing means
  // removed or not yet evaluated. NEVER resurrect stale legacy preview buffers.
  if(!source)return authoritativeGeometrySeen?null:(geometrySink.getMeshGeometry?.(id)??null);
  // Consumer receives a defensive copy; never hand back cache-owned buffers.
  return {positions:source.positions.slice(),indices:source.indices.slice()};
 }
 function getCadTopologyExits(){return JSON.parse(JSON.stringify(lastTopologyExits));}
 function getCadTopologySnapshot(id){
  const value=cadTopologies.get(id);
  return value?JSON.parse(JSON.stringify(value)):null;
 }
 const scene=Object.freeze({
  setMeshes,applyMeshDelta,applyTransientMeshDelta,getGeometrySnapshot,getCadTopologySnapshot,getCadTopologyExits,clearForNewDocument,
  setObjectPositions:objects=>geometrySink.setObjectPositions(objects),
  setSelections:ids=>geometrySink.setSelections(ids),
  setInteractionContext:revision=>geometrySink.setInteractionContext?.(revision),
  cacheStatus:()=>Object.freeze({geometryRevision,meshCount:meshes.size}),
 });
 // Headless/legacy geometry sinks may not expose UI interaction controls.
 // The real editor supplies these methods; do not fabricate action support.
 const toolbar=typeof geometrySink.setSnap==='function'&&typeof geometrySink.setCadSelectionMode==='function'
  ?createViewportToolbarState({getStatus:status,setNativeMode,setNativeGridVisible,interaction:geometrySink,storage:toolbarStorage}):null;
 const presentation=Object.freeze({status,isNativeReady,toolbar,
  schedule:()=>active()?.schedule(),
  scheduleCamera:()=>{const owner=active();
   if(owner?.scheduleCamera)owner.scheduleCamera();else owner?.schedule();},
  scheduleResize:()=>active()?.scheduleResize(),
  setTransformPreview,clearTransformPreview,setDirectFormPreview,clearDirectFormPreview,
  setNativeMode,setNativeGridVisible,setQualityMode,
 });
 return Object.freeze({scene,presentation});
}
