// Camera-space mapping only. Geometry is always stored in profile R/Z coordinates.
export const clamp=(n,lo,hi)=>Math.min(hi,Math.max(lo,n));
export function profileBounds(points){
 if(!Array.isArray(points)||!points.length)return {minR:0,maxR:1,minZ:0,maxZ:1};
 return points.reduce((a,p)=>({minR:Math.min(a.minR,p[0]),maxR:Math.max(a.maxR,p[0]),minZ:Math.min(a.minZ,p[1]),maxZ:Math.max(a.maxZ,p[1])}),{minR:Infinity,maxR:-Infinity,minZ:Infinity,maxZ:-Infinity});
}
export function frameProfile(points,width,height){
 const b=profileBounds(points),w=Math.max(1,width),h=Math.max(1,height);
 const centerR=(b.minR+b.maxR)/2,centerZ=(b.minZ+b.maxZ)/2;
 const scale=clamp(Math.min(w*.75/Math.max(1e-6,b.maxR-b.minR),h*.75/Math.max(1e-6,b.maxZ-b.minZ)),.00001,100000);
 return {centerR,centerZ,scale};
}
export function profileToScreen(point,camera,width,height){return [width*.5+(point[0]-camera.centerR)*camera.scale,height*.5-(point[1]-camera.centerZ)*camera.scale]}
export function screenToProfile(px,py,camera,width,height){return [camera.centerR+(px-width*.5)/camera.scale,camera.centerZ-(py-height*.5)/camera.scale]}
export function zoomProfile(camera,px,py,width,height,factor){
 const before=screenToProfile(px,py,camera,width,height);const scale=clamp(camera.scale*factor,.00001,100000);
 const after={...camera,scale};const transformed=screenToProfile(px,py,after,width,height);
 return {...after,centerR:camera.centerR+before[0]-transformed[0],centerZ:camera.centerZ+before[1]-transformed[1]};
}
export function panProfile(camera,deltaX,deltaY){return {...camera,centerR:camera.centerR-deltaX/camera.scale,centerZ:camera.centerZ+deltaY/camera.scale}}
export function projectPointToSegment(p,a,b){const dr=b[0]-a[0],dz=b[1]-a[1],d=dr*dr+dz*dz;if(d<=1e-16)return {point:a.slice(),t:0};const t=clamp(((p[0]-a[0])*dr+(p[1]-a[1])*dz)/d,0,1);return {point:[a[0]+t*dr,a[1]+t*dz],t};}

// RW_TW-VED TW1: labels belong to the visible zero axes, not to screen corners.
export function profileAxisLabelPositions(camera,width,height){
 const [zeroX,zeroY]=profileToScreen([0,0],camera,width,height);
 return {
  v:zeroX>=0&&zeroX<=width-24?{x:zeroX+9,y:18}:null,
  u:zeroY>=0&&zeroY<=height-24?{x:width-12,y:zeroY+16}:null
 };
}
