// Pure, allocation-bounded geometry bounds for marquee / Frame All.
// Mesh vertices are canonical local coordinates. Every vertex is transformed
// exactly once using the complete parent-inclusive world matrix.
import {matPoint,dot} from './transform_math.js';

export function meshProjectedBounds(vertices,world,project){
 if(!vertices?.length)return null;
 let minX=Infinity,maxX=-Infinity,minY=Infinity,maxY=-Infinity;
 for(let i=0;i+2<vertices.length;i+=3){
  const p=project(matPoint(world,[vertices[i],vertices[i+1],vertices[i+2]]));
  if(!Number.isFinite(p[0])||!Number.isFinite(p[1]))continue;
  if(p[0]<minX)minX=p[0];if(p[0]>maxX)maxX=p[0];
  if(p[1]<minY)minY=p[1];if(p[1]>maxY)maxY=p[1];
 }
 return Number.isFinite(minX)?{minX,maxX,minY,maxY}:null;
}

export function sceneProjectedBounds(meshes,transforms,visibleIds,right,up,identity){
 let minX=Infinity,maxX=-Infinity,minY=Infinity,maxY=-Infinity;
 for(const m of meshes){
  if(!visibleIds.has(m.id))continue;
  const world=transforms.get(m.id)||identity,vertices=m.vertices;
  for(let i=0;i+2<vertices.length;i+=3){
   const p=matPoint(world,[vertices[i],vertices[i+1],vertices[i+2]]);
   const x=dot(p,right),y=dot(p,up);
   if(!Number.isFinite(x)||!Number.isFinite(y))continue;
   if(x<minX)minX=x;if(x>maxX)maxX=x;
   if(y<minY)minY=y;if(y>maxY)maxY=y;
  }
 }
 return Number.isFinite(minX)?{minX,maxX,minY,maxY}:null;
}
