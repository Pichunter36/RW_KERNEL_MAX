// RW_KERNEL_MAX 0.1.4: canonical client-side display math. Rust owns committed document.
export const vadd=(a,b)=>a.map((x,i)=>x+b[i]);
export const vsub=(a,b)=>a.map((x,i)=>x-b[i]);
export const vmul=(a,s)=>a.map(x=>x*s);
export const dot=(a,b)=>a.reduce((s,x,i)=>s+x*b[i],0);
export const cross=(a,b)=>[a[1]*b[2]-a[2]*b[1],a[2]*b[0]-a[0]*b[2],a[0]*b[1]-a[1]*b[0]];
export const norm=a=>{const d=Math.hypot(...a)||1;return vmul(a,1/d)};
export const quatNorm=q=>{const d=Math.hypot(...q)||1;return q.map(x=>x/d)};
export function qmul(a,b){return quatNorm([a[3]*b[0]+a[0]*b[3]+a[1]*b[2]-a[2]*b[1],a[3]*b[1]-a[0]*b[2]+a[1]*b[3]+a[2]*b[0],a[3]*b[2]+a[0]*b[1]-a[1]*b[0]+a[2]*b[3],a[3]*b[3]-a[0]*b[0]-a[1]*b[1]-a[2]*b[2]])}
export function qaxis(axis,radians){const s=Math.sin(radians/2);return [...vmul(norm(axis),s),Math.cos(radians/2)]}
export function qfromEuler(e){const rad=e.map(x=>x*Math.PI/180);return qmul(qmul(qaxis([0,0,1],rad[2]),qaxis([0,1,0],rad[1])),qaxis([1,0,0],rad[0]))}
export function qrotate(q,v){const a=q.slice(0,3),w=q[3];const t=vmul(cross(a,v),2);return vadd(vadd(v,vmul(t,w)),cross(a,t));}
export function qeuler(q){ // ZYX / X,Y,Z degrees
 const [x,y,z,w]=quatNorm(q);const sx=2*(w*x+y*z),cx=1-2*(x*x+y*y);
 const sy=Math.max(-1,Math.min(1,2*(w*y-z*x)));
 const sz=2*(w*z+x*y),cz=1-2*(y*y+z*z);
 return [Math.atan2(sx,cx),Math.asin(sy),Math.atan2(sz,cz)].map(x=>x*180/Math.PI);
}
export function matIdentity(){return [1,0,0,0,0,1,0,0,0,0,1,0,0,0,0,1]}
export function matMul(a,b){const o=new Array(16).fill(0);for(let c=0;c<4;c++)for(let r=0;r<4;r++)for(let k=0;k<4;k++)o[c*4+r]+=a[k*4+r]*b[c*4+k];return o;}
export function matTRS(p,r,s,pivot=[0,0,0]){const q=qfromEuler(r),[x,y,z,w]=q;const xx=x*x,yy=y*y,zz=z*z,xy=x*y,xz=x*z,yz=y*z,wx=w*x,wy=w*y,wz=w*z;
 const m=[(1-2*(yy+zz))*s[0],(2*(xy+wz))*s[0],(2*(xz-wy))*s[0],0,(2*(xy-wz))*s[1],(1-2*(xx+zz))*s[1],(2*(yz+wx))*s[1],0,(2*(xz+wy))*s[2],(2*(yz-wx))*s[2],(1-2*(xx+yy))*s[2],0,0,0,0,1];
 m[12]=p[0]+pivot[0]-m[0]*pivot[0]-m[4]*pivot[1]-m[8]*pivot[2];m[13]=p[1]+pivot[1]-m[1]*pivot[0]-m[5]*pivot[1]-m[9]*pivot[2];m[14]=p[2]+pivot[2]-m[2]*pivot[0]-m[6]*pivot[1]-m[10]*pivot[2];return m;}
export const matPoint=(m,v)=>[m[0]*v[0]+m[4]*v[1]+m[8]*v[2]+m[12],m[1]*v[0]+m[5]*v[1]+m[9]*v[2]+m[13],m[2]*v[0]+m[6]*v[1]+m[10]*v[2]+m[14]];
export const matVector=(m,v)=>[m[0]*v[0]+m[4]*v[1]+m[8]*v[2],m[1]*v[0]+m[5]*v[1]+m[9]*v[2],m[2]*v[0]+m[6]*v[1]+m[10]*v[2]];
export function matInverse(m){let a=Array.from({length:4},(_,r)=>Array.from({length:8},(_,c)=>c<4?m[c*4+r]:Number(c-4===r)));for(let c=0;c<4;c++){let p=c;for(let r=c+1;r<4;r++)if(Math.abs(a[r][c])>Math.abs(a[p][c]))p=r;if(Math.abs(a[p][c])<1e-12)throw Error('SINGULAR_PARENT_TRANSFORM');[a[p],a[c]]=[a[c],a[p]];const d=a[c][c];for(let j=0;j<8;j++)a[c][j]/=d;for(let r=0;r<4;r++)if(r!==c){const f=a[r][c];for(let j=0;j<8;j++)a[r][j]-=f*a[c][j];}}return Array.from({length:16},(_,i)=>a[i%4][4+Math.floor(i/4)]);}
export function worldMatrices(objects){const byId=new Map(objects.map(o=>[o.id,o])),cache=new Map(),visiting=new Set();const calc=id=>{if(cache.has(id))return cache.get(id);if(visiting.has(id))throw Error('SCENE_HIERARCHY_CYCLE');visiting.add(id);const o=byId.get(id);if(!o){visiting.delete(id);return matIdentity();}const local=matTRS(o.position||[0,0,0],o.rotation||[0,0,0],o.scale||[1,1,1],o.pivot||[0,0,0]);const result=o.parent?matMul(calc(o.parent),local):local;visiting.delete(id);cache.set(id,result);return result;};for(const o of objects)calc(o.id);return cache;}
