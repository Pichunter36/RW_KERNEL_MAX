// RW_RENDER_CONTRACTS/0.8: semantic lines as backend-neutral overlay commands.
// Stable IDs belong to the source. Topology must be supplied explicitly;
// triangle indices are never treated as real CAD edges.
import {RENDER_CONTRACT,assertOverlayBuffer} from './protocol.mjs';
const finite=v=>typeof v==='number'&&Number.isFinite(v);
const vec=(v,n)=>Array.isArray(v)&&v.length===n&&v.every(finite);
const goodId=v=>typeof v==='string'&&v.length>0&&v.length<=256;
export function makeNativeInteractionOverlay({viewportId,epoch,topologyEdges=[],boundsEdges=[],
 gizmoStrokes=[],topologyVisible=true,boundsVisible=true,gizmoVisible=true}={}){
 const commands=[];
 for(const edge of topologyVisible?topologyEdges:[]){
  if(!goodId(edge.id)||!goodId(edge.objectId)||!vec(edge.start,3)||!vec(edge.end,3))
   throw Error('RW_OVERLAY_TOPOLOGY_EDGE_INVALID');
  commands.push({id:`topology:${edge.objectId}:${edge.id}`,semanticKey:`${edge.objectId}/${edge.id}`,
   kind:'line',space:'world',pointsWorld:[edge.start,edge.end],
   priority:10,widthPx:edge.widthPx??1.3,color:edge.color??[.78,.86,.94,.9]});
 }
 for(const edge of boundsVisible?boundsEdges:[]){
  if(!goodId(edge.id)||!vec(edge.start,3)||!vec(edge.end,3))
   throw Error('RW_OVERLAY_BOUNDS_EDGE_INVALID');
  commands.push({id:`bounds:${edge.id}`,semanticKey:edge.id,kind:'bounds',space:'world',
   pointsWorld:[edge.start,edge.end],priority:20,widthPx:1.0,color:[.93,.72,.3,.7]});
 }
 for(const handle of gizmoVisible?gizmoStrokes:[]){
  if(!goodId(handle.id)||!vec(handle.anchorWorld,3)||
     !vec(handle.startPx,2)||!vec(handle.endPx,2))
   throw Error('RW_OVERLAY_GIZMO_STROKE_INVALID');
  commands.push({id:`gizmo:${handle.id}:${handle.segment??0}`,semanticKey:handle.id,
   kind:'gizmo',space:'screen',anchorWorld:handle.anchorWorld,
   offsetsPx:[handle.startPx,handle.endPx],priority:100,
   widthPx:handle.widthPx??2,color:handle.color??[.9,.9,.9,.9]});
 }
 return assertOverlayBuffer({contract:RENDER_CONTRACT,viewportId,epoch,commands});
}
