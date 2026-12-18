/** RW08 I6-B: renderer-neutral, geometry-snapshot object picker.
 * No graphics backend resource, Document mutation or authoring topology IDs.
 * Input meshes are RW_KERNEL evaluation outputs; objectId is the ONLY selection identity.
 * Triangle ordinals and BVH nodes are transient acceleration metadata.
 */
import {matInverse,matPoint,matVector,worldMatrices} from '../transform_math.js';
import {effectiveSceneVisibility} from './scene_visibility.js';
import {locateCadFace,locateCadEdge,cadSelectionOverlay,validCadTopology} from './cad_feature_geometry.js';

const EPS=1e-10,LEAF_SIZE=12;
const finite3=v=>Array.isArray(v)&&v.length===3&&v.every(Number.isFinite);
const axisBounds=()=>[[Infinity,Infinity,Infinity],[-Infinity,-Infinity,-Infinity]];
function grow(bounds,p){for(let a=0;a<3;a++){bounds[0][a]=Math.min(bounds[0][a],p[a]);bounds[1][a]=Math.max(bounds[1][a],p[a]);}}
function triangleBounds(v,indices,i){const b=axisBounds();for(let j=0;j<3;j++){const k=indices[i*3+j]*3;grow(b,[v[k],v[k+1],v[k+2]]);}return b;}
function mergeBounds(indices,triangles){const b=axisBounds();for(const i of indices){const t=triangles[i];grow(b,t.min);grow(b,t.max);}return b;}
function buildBvh(triangles,ids){const [min,max]=mergeBounds(ids,triangles);
 if(ids.length<=LEAF_SIZE)return {min,max,ids};
 const span=max.map((v,i)=>v-min[i]);let axis=span.indexOf(Math.max(...span));
 if(!Number.isFinite(span[axis])||span[axis]<=EPS)return {min,max,ids};
 const sorted=[...ids].sort((a,b)=>triangles[a].center[axis]-triangles[b].center[axis]||a-b);
 const half=Math.floor(sorted.length/2);
 return {min,max,left:buildBvh(triangles,sorted.slice(0,half)),right:buildBvh(triangles,sorted.slice(half))};
}
function intersectAabb(o,d,min,max,limit){let near=0,far=limit;
 for(let i=0;i<3;i++){
  if(Math.abs(d[i])<EPS){if(o[i]<min[i]||o[i]>max[i])return false;continue;}
  let t0=(min[i]-o[i])/d[i],t1=(max[i]-o[i])/d[i];if(t0>t1)[t0,t1]=[t1,t0];
  near=Math.max(near,t0);far=Math.min(far,t1);if(near>far)return false;
 }
 return far>=0;
}
function hitTriangle(o,d,vertices,indices,tri){const at=j=>{const i=indices[3*tri+j]*3;return [vertices[i],vertices[i+1],vertices[i+2]];};
 const a=at(0),b=at(1),c=at(2);
 const e1=b.map((v,i)=>v-a[i]),e2=c.map((v,i)=>v-a[i]);
 const cross=(u,v)=>[u[1]*v[2]-u[2]*v[1],u[2]*v[0]-u[0]*v[2],u[0]*v[1]-u[1]*v[0]];
 const dot=(u,v)=>u[0]*v[0]+u[1]*v[1]+u[2]*v[2];
 const p=cross(d,e2),det=dot(e1,p);if(Math.abs(det)<EPS)return Infinity;
 const inv=1/det,t=o.map((v,i)=>v-a[i]),u=dot(t,p)*inv;
 if(u<0||u>1)return Infinity;const q=cross(t,e1),v=dot(d,q)*inv;
 if(v<0||u+v>1)return Infinity;
 const distance=dot(e2,q)*inv;return distance>EPS?distance:Infinity;
}
function makeMesh(entry,{maxTriangles}){
 const id=entry?.objectId;
 if(typeof id!=='string'||!id||id.length>256)throw Error('RW08_I6B_MESH_ID_INVALID');
 const v=Array.from(entry.positions||[]),idx=Array.from(entry.indices||[]);
 if(v.length===0||idx.length===0)return {id,vertices:[],indices:[],triangles:[],bvh:null,topology:null};
 if(v.length%3||idx.length%3||idx.length/3>maxTriangles||
  v.some(x=>!Number.isFinite(x)||Math.abs(x)>1e10)||
  idx.some(x=>!Number.isSafeInteger(x)||x<0||x>=v.length/3))throw Error('RW08_I6B_MESH_DATA_INVALID');
 const tris=[];for(let i=0;i<idx.length/3;i++){
  const [min,max]=triangleBounds(v,idx,i);
  tris.push({min,max,center:min.map((a,j)=>(a+max[j])*.5)});
 }
 return {id,vertices:v,indices:idx,triangles:tris,bvh:buildBvh(tris,tris.map((_,i)=>i)),
  topology:validCadTopology(entry.topology)?structuredClone(entry.topology):null};
}
function validRay(ray){return ray&&finite3(ray.origin)&&finite3(ray.dir)&&Math.hypot(...ray.dir)>.999&&Math.hypot(...ray.dir)<1.001;}
export function createNativeScenePicker({maxMeshes=4096,maxTrianglesPerMesh=2000000}={}){
 let meshes=new Map(),instances=[],revision=0;
 function replaceMeshes(entries){if(!Array.isArray(entries)||entries.length>maxMeshes)throw Error('RW08_I6B_MESH_LIMIT');
  const next=new Map();for(const entry of entries){const mesh=makeMesh(entry,{maxTriangles:maxTrianglesPerMesh});if(next.has(mesh.id))throw Error('RW08_I6B_MESH_DUPLICATE');next.set(mesh.id,mesh);}
  meshes=next;revision++;return revision;
 }
 function applyMeshDelta({meshes:updates=[],removed=[]}={}){
  if(!Array.isArray(updates)||!Array.isArray(removed))throw Error('RW08_I6B_DELTA_INVALID');
  const next=new Map(meshes),seen=new Set();
  for(const id of removed){if(typeof id!=='string')throw Error('RW08_I6B_REMOVE_ID_INVALID');next.delete(id);}
  for(const entry of updates){const mesh=makeMesh(entry,{maxTriangles:maxTrianglesPerMesh});if(seen.has(mesh.id))throw Error('RW08_I6B_MESH_DUPLICATE');seen.add(mesh.id);next.set(mesh.id,mesh);}
  if(next.size>maxMeshes)throw Error('RW08_I6B_MESH_LIMIT');meshes=next;revision++;return revision;
 }
 function setObjects(objects){if(!Array.isArray(objects))throw Error('RW08_I6B_OBJECTS_INVALID');
  const matrices=worldMatrices(objects),next=[];
  const visibility=effectiveSceneVisibility(objects);
  for(const obj of objects){if(!visibility.get(obj.id)||obj.kind==='group'||!meshes.has(obj.id))continue;
   const mesh=meshes.get(obj.id);if(!mesh.bvh)continue;
   const world=matrices.get(obj.id);try{next.push({id:obj.id,mesh,world,inverse:matInverse(world)});}catch(e){
    if(e.message!=='SINGULAR_PARENT_TRANSFORM')throw e;
    // A zero-scale/invalid transform cannot be ray-picked; do not guess a target.
   }
  }
  instances=next.sort((a,b)=>a.id.localeCompare(b.id,'en'));revision++;return revision;
 }
 function pickRay(ray,{excludeObjectIds=[]}={}){if(!validRay(ray))throw Error('RW08_I6B_RAY_INVALID');
  const excluded=new Set(excludeObjectIds);
  let best=null,closest=Infinity;
  for(const instance of instances){if(excluded.has(instance.id))continue;const origin=matPoint(instance.inverse,ray.origin),dir=matVector(instance.inverse,ray.dir),mesh=instance.mesh;
   const walk=node=>{if(!node||!intersectAabb(origin,dir,node.min,node.max,closest))return;
    if(node.ids){for(const i of node.ids){const t=hitTriangle(origin,dir,mesh.vertices,mesh.indices,i);
     if(t<closest-1e-8||(Math.abs(t-closest)<=1e-8&&(!best||instance.id.localeCompare(best.objectId,'en')<0))){closest=t;best={kind:'object',objectId:instance.id,targetRef:instance.id,distance:t,hitPoint:ray.origin.map((v,k)=>v+ray.dir[k]*t),geometryRevision:revision};}
    }}else{walk(node.left);walk(node.right);}
   };
   walk(mesh.bvh);
  }
  return best;
 }
 function pickCad({x,y,mode='FACE',rayFromScreen,project,radiusPx=11}={}){
  if(!['FACE','EDGE'].includes(mode)||typeof rayFromScreen!=='function'||typeof project!=='function')throw Error('RW08_CAD_B_PICK_MODE_INVALID');
  if(mode==='FACE'){const hit=pickRay(rayFromScreen(x,y));if(!hit)return null;
   const instance=instances.find(i=>i.id===hit.objectId);
   return instance?.mesh.topology?locateCadFace(hit,instance.mesh.topology,instance.inverse):null;
  }
  return locateCadEdge(instances.map(i=>({...i,topology:i.mesh.topology})),{x,y,project,rayAt:rayFromScreen,pickMeshRay:pickRay,radiusPx});
 }
 function snapCad({x,y,rayFromScreen,project,radiusPx=16,excludeObjectIds=[],acceptTarget=null}={}){
  return locateCadEdge(instances.map(i=>({...i,topology:i.mesh.topology})),
   {x,y,project,rayAt:rayFromScreen,pickMeshRay:pickRay,radiusPx,snap:true,
    excludeObjectIds,acceptTarget});
 }
 function hasCadFeature(hit){return !!hit&&instances.some(i=>i.id===hit.objectId&&
  validCadTopology(i.mesh.topology)&&i.mesh.topology.features.some(f=>f.uid===hit.featureUid&&f.kind===hit.kind));}
 function cadOverlay(hit,options={}){
  const instance=instances.find(i=>i.id===hit?.objectId);
  return instance?cadSelectionOverlay(hit,instance.mesh.topology,instance.world,options):[];
 }
 function queryRect(rect,project){if(!rect||!['minX','minY','maxX','maxY'].every(k=>Number.isFinite(rect[k]))||typeof project!=='function')throw Error('RW08_I6B_RECT_INVALID');
  const result=[];
  for(const {id,mesh,world} of instances){let minX=Infinity,minY=Infinity,maxX=-Infinity,maxY=-Infinity;
   for(let i=0;i<mesh.vertices.length;i+=3){const pt=project(matPoint(world,mesh.vertices.slice(i,i+3)));
    if(!pt||!Number.isFinite(pt[0])||!Number.isFinite(pt[1]))continue;
    minX=Math.min(minX,pt[0]);minY=Math.min(minY,pt[1]);maxX=Math.max(maxX,pt[0]);maxY=Math.max(maxY,pt[1]);
   }
   if(minX<=rect.maxX&&maxX>=rect.minX&&minY<=rect.maxY&&maxY>=rect.minY)result.push(id);
  }
  return result;
 }
 function getWorldBoundsCorners(objectId){
  const instance=instances.find(v=>v.id===objectId);if(!instance)return null;
  const [lo,hi]=[instance.mesh.bvh.min,instance.mesh.bvh.max];
  const result=[];for(let b=0;b<8;b++)result.push(matPoint(instance.world,
   [b&1?hi[0]:lo[0],b&2?hi[1]:lo[1],b&4?hi[2]:lo[2]]));
  return result;
 }
 function clear(){meshes=new Map();instances=[];revision++;}
 return {replaceMeshes,applyMeshDelta,setObjects,pickRay,pickCad,snapCad,hasCadFeature,cadOverlay,queryRect,getWorldBoundsCorners,clear,
  get revision(){return revision;},get stats(){return {meshCount:meshes.size,visibleInstances:instances.length,triangles:[...meshes.values()].reduce((n,m)=>n+m.triangles.length,0),revision};}};
}
