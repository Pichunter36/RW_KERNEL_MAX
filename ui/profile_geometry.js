// Browser-preview reference only; native RW_KERNEL::profile is authoritative.
export const PIPE_PROFILE=[[12,-30],[12,30],[8,30],[8,-30]];
export function profileBounds(points){
 if(!Array.isArray(points)||points.length<3)throw Error('INVALID_PROFILE');
 if(points.some(p=>!Array.isArray(p)||p.length!==2||p.some(v=>!Number.isFinite(v))||p[0]<.01))throw Error('INVALID_PROFILE');
 if(points.some((pt,i)=>{const next=points[(i+1)%points.length];return Math.abs(pt[0]-next[0])+Math.abs(pt[1]-next[1])<1e-9}))throw Error('DEGENERATE_PROFILE_EDGE');
 const r=Math.max(...points.map(p=>p[0])),z=points.map(p=>p[1]);return [2*r,2*r,Math.max(...z)-Math.min(...z)];
}
export function previewRevolveMesh(points,segments=48){
 if(!Number.isInteger(segments)||segments<3||segments>512)throw Error('INVALID_SEGMENTS');profileBounds(points);
 const positions=[],indices=[],n=points.length;
 for(let j=0;j<segments;j++){const a=2*Math.PI*j/segments;for(const [r,z] of points)positions.push(r*Math.cos(a),r*Math.sin(a),z)}
 for(let j=0;j<segments;j++)for(let k=0;k<n;k++){
  const next=(j+1)%segments,kk=(k+1)%n,a=j*n+k,b=j*n+kk,c=next*n+kk,d=next*n+k;
  indices.push(a,d,c,a,c,b);
 }return {positions,indices};
}
