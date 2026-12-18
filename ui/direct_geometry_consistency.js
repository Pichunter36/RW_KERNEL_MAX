// RW DIRECT geometry parity, not an exact floating-point sort.
// Browser previews use JS f64 while the Rust -> Tauri -> WebGL transport exports
// f32 positions. Sorting those representations by unrounded coordinates can
// reorder vertices and report a several-millimetre MISMATCH for identical meshes.
// Compare indexed vertices first (the common Revolve path), then use a spatial
// one-to-one match if another builder publishes the same vertices in a new order.
// Check triangle topology when both sides provide indices.
export function meshDimensions(mesh){
 const p=mesh?.positions;if(!p||p.length<9||p.length%3)throw Error('DIRECT_MESH_INVALID');
 const min=[Infinity,Infinity,Infinity],max=[-Infinity,-Infinity,-Infinity];
 for(let i=0;i<p.length;i+=3)for(let a=0;a<3;a++){
  const v=p[i+a];if(!Number.isFinite(v))throw Error('DIRECT_MESH_NONFINITE');
  min[a]=Math.min(min[a],v);max[a]=Math.max(max[a],v);
 }
 return max.map((v,i)=>v-min[i]);
}
function validFaces(mesh){
 const inds=mesh?.indices;
 if(inds==null)return null;
 const n=mesh.positions.length/3;
 if(inds.length%3)throw Error('DIRECT_MESH_INVALID_INDICES');
 for(const v of inds)if(!Number.isInteger(v)||v<0||v>=n)throw Error('DIRECT_MESH_INVALID_INDICES');
 return inds;
}
function sameTriangles(a,b,vertexMap){
 if(a==null||b==null)return null; // Historical preview-only meshes may omit faces.
 if(a.length!==b.length)return false;
 // Preserve winding, but accept cyclic rotations and any triangle sequence.
 const key=(i,j,k)=>{
  if(i<=j&&i<=k)return `${i}:${j}:${k}`;
  if(j<=k)return `${j}:${k}:${i}`;
  return `${k}:${i}:${j}`;
 };
 const counts=new Map();
 for(let i=0;i<a.length;i+=3){
  const k=key(vertexMap?vertexMap[a[i]]:a[i],vertexMap?vertexMap[a[i+1]]:a[i+1],vertexMap?vertexMap[a[i+2]]:a[i+2]);
  counts.set(k,(counts.get(k)||0)+1);
 }
 for(let i=0;i<b.length;i+=3){
  const k=key(b[i],b[i+1],b[i+2]),n=counts.get(k)||0;
  if(!n)return false;
  if(n===1)counts.delete(k);else counts.set(k,n-1);
 }
 return counts.size===0;
}
function compareOrdered(a,b){
 let max=0;
 for(let i=0;i<a.length;i++){
  const d=Math.abs(a[i]-b[i]);
  max=Math.max(max,d);
 }
 return max;
}
function compareUnordered(a,b,eps){
 // Each native point can be consumed once; duplicate profile vertices retain
 // multiplicity. A 3D cell neighborhood avoids voxel-boundary false negatives.
 const buckets=new Map(),count=b.length/3;
 const cell=(x,y,z)=>`${x},${y},${z}`;
 for(let i=0;i<count;i++){
  const k=cell(Math.floor(b[3*i]/eps),Math.floor(b[3*i+1]/eps),Math.floor(b[3*i+2]/eps));
  const arr=buckets.get(k);if(arr)arr.push(i);else buckets.set(k,[i]);
 }
 const used=new Uint8Array(count),mapping=new Int32Array(count);
 let maxError=0;
 for(let i=0;i<count;i++){
  const x=a[3*i],y=a[3*i+1],z=a[3*i+2];
  const cx=Math.floor(x/eps),cy=Math.floor(y/eps),cz=Math.floor(z/eps);
  let nearest=-1,best=Infinity,bestMax=Infinity;
  for(let dx=-1;dx<=1;dx++)for(let dy=-1;dy<=1;dy++)for(let dz=-1;dz<=1;dz++){
   const candidates=buckets.get(cell(cx+dx,cy+dy,cz+dz));if(!candidates)continue;
   for(const j of candidates){
    if(used[j])continue;
    const ex=Math.abs(x-b[3*j]),ey=Math.abs(y-b[3*j+1]),ez=Math.abs(z-b[3*j+2]);
    const error=Math.max(ex,ey,ez);if(error>eps)continue;
    const dist=ex*ex+ey*ey+ez*ez;
    if(dist<best){best=dist;bestMax=error;nearest=j;}
   }
  }
  if(nearest<0)return {match:false,maxPointError:Infinity,mapping:null};
  used[nearest]=1;mapping[i]=nearest;maxError=Math.max(maxError,bestMax);
 }
 return {match:true,maxPointError:maxError,mapping};
}
export function compareDirectMesh(preview,native,{tolerance=0.002}={}){
 const expected=meshDimensions(preview);
 if(!native)return {kind:'NATIVE_MESH_MISSING',match:false,expected,actual:[],maxError:Infinity,maxPointError:Infinity};
 const actual=meshDimensions(native);
 const maxError=Math.max(...expected.map((v,i)=>Math.abs(v-actual[i])));
 const maximum=Math.max(1,...expected);
 const epsilon=Math.max(tolerance,maximum*0.00005);
 const boundsMatch=maxError<=epsilon;
 const sameCount=preview.positions.length===native.positions.length;
 let maxPointError=Infinity,topologyMatch=null,match=false;
 if(boundsMatch&&sameCount){
  const a=preview.positions,b=native.positions;
  const facesA=validFaces(preview),facesB=validFaces(native);
  const ordered=compareOrdered(a,b);
  if(ordered<=epsilon){
   maxPointError=ordered;
   topologyMatch=sameTriangles(facesA,facesB,null);
   match=topologyMatch!==false;
  }else{
   const equivalent=compareUnordered(a,b,epsilon);
   maxPointError=equivalent.match?equivalent.maxPointError:ordered;
   if(equivalent.match){
    topologyMatch=sameTriangles(facesA,facesB,equivalent.mapping);
    match=topologyMatch!==false;
   }
  }
 }
 return {kind:match?'MATCH':'MISMATCH',match,expected,actual,maxError,maxPointError,
  topologyMatch,vertexCount:[preview.positions.length/3,native.positions.length/3]};
}
