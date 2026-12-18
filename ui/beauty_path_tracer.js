/** RW_KERNEL_MAX 0.6 Stage A4 — genuine progressive WebGL2 ray/path tracing.
 * Geometry snapshots are transformed into world-space triangles and a CPU-built
 * BVH, then traced on the GPU. 2+ Monte Carlo surface bounces and real shadow
 * rays are evaluated independently of the raster PBR/AO pass.
 *
 * This is a bounded interactive preview, NOT a production-grade spectral or
 * MIS reference renderer. It owns no Document, Picking, UI, or authored data.
 */
import {matPoint,matInverse,norm} from './transform_math.js';
import {hexToLinear} from './preview_materials.js';
import {studioIBLLevels,webGLStudioTextureRows} from './studio_ibl.js';

export const BEAUTY_LIMITS=Object.freeze({maxTriangles:16000,maxNodes:16000,maxSamples:96,maxPixels:320000,maxBounces:3});
const TRI_TEXELS=8,NODE_TEXELS=2;
const finite3=v=>Array.isArray(v)&&v.length>=3&&v.slice(0,3).every(Number.isFinite);
const normalTransform=(inverse,n)=>norm([
 inverse[0]*n[0]+inverse[1]*n[1]+inverse[2]*n[2],
 inverse[4]*n[0]+inverse[5]*n[1]+inverse[6]*n[2],
 inverse[8]*n[0]+inverse[9]*n[1]+inverse[10]*n[2]
]);
const min3=(a,b)=>a.map((v,i)=>Math.min(v,b[i]));
const max3=(a,b)=>a.map((v,i)=>Math.max(v,b[i]));

/** Pure source conversion: triangles keep semantic material assignments, not baked results. */
export function buildBeautyTraceScene({meshes,transforms,identity,objects,assignments,materials,lighting,previewOnly=false,previewObjectId=null}){
 const byId=new Map(objects.map(o=>[o.id,o]));
 const triangles=[];let lo=[Infinity,Infinity,Infinity],hi=[-Infinity,-Infinity,-Infinity];
 for(const mesh of meshes){
  if(previewOnly&&previewObjectId&&mesh.id!==previewObjectId)continue;
  if(byId.get(mesh.id)?.visible===false)continue;
  const source=mesh.shaded;if(!source)continue;
  const m=transforms.get(mesh.id)||identity,inv=matInverse(m);
  const material=materials.get(assignments.get(mesh.id));
  const display=byId.get(mesh.id)?.displayColor||[.58,.60,.63];
  const base=lighting.clay?[.38,.40,.42]:material?hexToLinear(material.color):display.map(v=>v<=.04045?v/12.92:((v+.055)/1.055)**2.4);
  const metallic=lighting.clay?0:(material?.metallic??.2),roughness=lighting.clay?.8:(material?.roughness??.55),coat=lighting.clay?0:(material?.clearcoat??0);
  const {vertices,normals,indices}=source;
  for(let i=0;i<indices.length;i+=3){
   const p=[],ns=[];
   for(let k=0;k<3;k++){
    const j=indices[i+k]*3;
    p.push(matPoint(m,[vertices[j],vertices[j+1],vertices[j+2]]));
    ns.push(normalTransform(inv,[normals[j],normals[j+1],normals[j+2]]));
   }
   if(!p.every(finite3)||!ns.every(finite3))continue;
   const ab=p[1].map((v,k)=>v-p[0][k]),ac=p[2].map((v,k)=>v-p[0][k]);
   const cross=[ab[1]*ac[2]-ab[2]*ac[1],ab[2]*ac[0]-ab[0]*ac[2],ab[0]*ac[1]-ab[1]*ac[0]];
   if(Math.hypot(...cross)<1e-9)continue;
   const tlo=min3(min3(p[0],p[1]),p[2]),thi=max3(max3(p[0],p[1]),p[2]);
   lo=min3(lo,tlo);hi=max3(hi,thi);
   triangles.push({p,n:ns,base,metallic,roughness,coat,lo:tlo,hi:thi,center:tlo.map((v,k)=>(v+thi[k])*.5)});
   if(triangles.length>BEAUTY_LIMITS.maxTriangles)throw Error('BEAUTY_TRIANGLE_BUDGET_EXCEEDED');
  }
 }
 const nodes=[],ordered=[];
 function build(list){
  const id=nodes.length;nodes.push(null);
  let bmin=[Infinity,Infinity,Infinity],bmax=[-Infinity,-Infinity,-Infinity];
  for(const t of list){bmin=min3(bmin,t.lo);bmax=max3(bmax,t.hi)}
  if(list.length<=4){const first=ordered.length;ordered.push(...list);nodes[id]={lo:bmin,hi:bmax,left:-first-1,right:list.length};return id;}
  const extent=bmax.map((v,k)=>v-bmin[k]),axis=extent.indexOf(Math.max(...extent));
  list.sort((a,b)=>a.center[axis]-b.center[axis]);
  const half=Math.floor(list.length/2),left=build(list.slice(0,half)),right=build(list.slice(half));
  nodes[id]={lo:bmin,hi:bmax,left,right};return id;
 }
 if(triangles.length)build(triangles);
 if(nodes.length>BEAUTY_LIMITS.maxNodes)throw Error('BEAUTY_BVH_BUDGET_EXCEEDED');
 return {triangles:ordered,nodes,bounds:{lo,hi},radius:triangles.length?Math.max(1,Math.hypot(...hi.map((v,i)=>v-lo[i]))):1};
}
/** Packs BVH nodes and 8 float texels per triangle, avoiding shader uniform array limits. */
export function packBeautyScene(scene,width=1024){
 if(!Number.isInteger(width)||width<1)throw Error('BEAUTY_TEXTURE_WIDTH_INVALID');
 const pack=(count,writer)=>{const height=Math.max(1,Math.ceil(count/width)),data=new Float32Array(width*height*4);writer(data);return {width,height,data};};
 const tri=pack(scene.triangles.length*TRI_TEXELS,data=>{
  scene.triangles.forEach((t,i)=>{
   const tex=[...t.p.map(v=>[...v,0]),...t.n.map(v=>[...v,0]),[...t.base,t.metallic],[t.roughness,t.coat,0,0]];
   tex.forEach((v,j)=>data.set(v,(i*TRI_TEXELS+j)*4));
  });
 });
 const bvh=pack(scene.nodes.length*NODE_TEXELS,data=>scene.nodes.forEach((n,i)=>{
  data.set([...n.lo,n.left],(i*NODE_TEXELS)*4);data.set([...n.hi,n.right],(i*NODE_TEXELS+1)*4);
 }));
 return {tri,bvh};
}
const VERT=`#version 300 es
 precision highp float;out vec2 uv;
 void main(){vec2 p=vec2(gl_VertexID==1?3.0:-1.0,gl_VertexID==2?3.0:-1.0);uv=p*.5+.5;gl_Position=vec4(p,0.,1.);}`;
const TRACE=`#version 300 es
 precision highp float;precision highp int;in vec2 uv;out vec4 color;
 uniform sampler2D triData,bvhData,environment;
 uniform int triWidth,bvhWidth,triangleCount,frameIndex,mode,castShadows;
 uniform vec2 filmSize;
 uniform mat4 inverseVP;
 uniform vec3 keyDirection,fillDirection,rimDirection;
 uniform vec3 lightPower;uniform float ambient,envPower,sceneEpsilon;
 const float PI=3.14159265358979;
 uint seed;
 float random(){seed^=seed<<13;seed^=seed>>17;seed^=seed<<5;return float(seed&0x00ffffffu)/16777216.;}
 vec4 readTex(sampler2D tex,int idx,int width){return texelFetch(tex,ivec2(idx%width,idx/width),0);}
 vec3 sampleEnv(vec3 d){vec2 e=vec2(.5+atan(d.y,d.x)/(2.*PI),.5-asin(clamp(d.z,-1.,1.))/PI);
  if(mode==0)return texture(environment,e).rgb*envPower;
  return vec3(.035,.038,.043)*ambient;}
 bool boxTest(vec3 o,vec3 d,vec3 lo,vec3 hi,float limit){
  vec3 safe=vec3(d.x>=0.?max(d.x,1e-7):min(d.x,-1e-7),d.y>=0.?max(d.y,1e-7):min(d.y,-1e-7),d.z>=0.?max(d.z,1e-7):min(d.z,-1e-7));
  vec3 t0=(lo-o)/safe,t1=(hi-o)/safe;
  vec3 nearv=min(t0,t1),farv=max(t0,t1);
  float nearT=max(max(nearv.x,nearv.y),max(nearv.z,0.0));
  float farT=min(min(farv.x,farv.y),farv.z);
  return nearT<=farT&&nearT<=limit;
 }
 struct Hit {float t;vec3 normal,base;float metal,rough,coat;};
 Hit trace(vec3 ro,vec3 rd,float limit){
  Hit outHit;outHit.t=limit;outHit.normal=vec3(0.,0.,1.);outHit.base=vec3(0.);outHit.metal=0.;outHit.rough=.5;outHit.coat=0.;
  if(triangleCount<1)return outHit;
  int stack[48];int sp=0;stack[sp++]=0;
  // Explicit bounded BVH traversal. A leaf has at most four triangles.
  for(int iter=0;iter<256;iter++){
   if(sp==0)break;
   int node=stack[--sp];vec4 a=readTex(bvhData,node*2,bvhWidth),b=readTex(bvhData,node*2+1,bvhWidth);
   if(!boxTest(ro,rd,a.xyz,b.xyz,outHit.t))continue;
   int left=int(round(a.w)),right=int(round(b.w));
   if(left>=0){if(sp<46){stack[sp++]=right;stack[sp++]=left;}continue;}
   int start=-left-1;
   for(int k=0;k<4;k++){
    if(k>=right)break;int ix=(start+k)*8;
    vec3 v0=readTex(triData,ix,triWidth).xyz;
    vec3 v1=readTex(triData,ix+1,triWidth).xyz;
    vec3 v2=readTex(triData,ix+2,triWidth).xyz;
    vec3 e1=v1-v0,e2=v2-v0;
    vec3 h=cross(rd,e2);float det=dot(e1,h);
    if(abs(det)<1e-10)continue;
    float f=1./det;vec3 s=ro-v0;
    float u=dot(s,h)*f;if(u<0.||u>1.)continue;
    vec3 q=cross(s,e1);float v=dot(rd,q)*f;
    if(v<0.||u+v>1.)continue;
    float t=dot(e2,q)*f;
    if(t>sceneEpsilon&&t<outHit.t){
     outHit.t=t;
     vec3 n0=readTex(triData,ix+3,triWidth).xyz;
     vec3 n1=readTex(triData,ix+4,triWidth).xyz;
     vec3 n2=readTex(triData,ix+5,triWidth).xyz;
     outHit.normal=normalize(n0*(1.-u-v)+n1*u+n2*v);
     vec4 base=readTex(triData,ix+6,triWidth),par=readTex(triData,ix+7,triWidth);
     outHit.base=base.rgb;outHit.metal=base.a;outHit.rough=par.x;outHit.coat=par.y;
    }
   }
  }
  return outHit;
 }
 vec3 hemisphere(vec3 n){
  float phi=6.2831853*random(),z=sqrt(random()),r=sqrt(max(0.,1.-z*z));
  vec3 t=normalize(cross(abs(n.z)<.9?vec3(0.,0.,1.):vec3(0.,1.,0.),n));vec3 b=cross(n,t);
  return normalize(t*(r*cos(phi))+b*(r*sin(phi))+n*z);
 }
 vec3 ggxNormal(vec3 n,float rough){
  float a=max(.002,rough*rough),phi=6.2831853*random(),u=random();
  float cosTheta=sqrt((1.-u)/(1.+(a*a-1.)*u));
  float sinTheta=sqrt(max(0.,1.-cosTheta*cosTheta));
  vec3 t=normalize(cross(abs(n.z)<.9?vec3(0.,0.,1.):vec3(0.,1.,0.),n));
  return normalize(n*cosTheta+(t*cos(phi)+cross(n,t)*sin(phi))*sinTheta);
 }
 vec3 fresnel(float cosTheta,vec3 f0){return f0+(1.-f0)*pow(1.-clamp(cosTheta,0.,1.),5.);}
 vec3 directLight(vec3 p,vec3 n,vec3 v,vec3 base,float metal,float rough,vec3 f0,vec3 direction,vec3 tint){
  vec3 jitter=hemisphere(direction),l=normalize(mix(direction,jitter,.09));
  float nl=max(dot(n,l),0.);if(nl<=0.||dot(tint,tint)<.0001)return vec3(0.);
  // These are true visibility rays, not shadow-map multiplication.
  if(castShadows!=0){Hit blocking=trace(p+n*sceneEpsilon*3.,l,1e18);
   if(blocking.t<1e17)return vec3(0.);}

  vec3 h=normalize(v+l);float nv=max(dot(n,v),.001),nh=max(dot(n,h),.001),vh=max(dot(v,h),.001);
  float alpha=max(.002,rough*rough),a2=alpha*alpha;
  float denom=nh*nh*(a2-1.)+1.;float D=a2/max(PI*denom*denom,.00001);
  float k=pow(rough+1.,2.)/8.;float G=(nv/(nv*(1.-k)+k))*(nl/(nl*(1.-k)+k));
  vec3 F=fresnel(vh,f0);
  return ((base*(1.-metal)*(1.-F)/PI)+(D*G*F/max(4.*nl*nv,.001)))*nl*tint;
 }
 void main(){
  seed=uint(gl_FragCoord.x)*1973u^uint(gl_FragCoord.y)*9277u^uint(frameIndex+1)*26699u^0x9e3779b9u;
  vec2 jitter=(vec2(random(),random())-.5)/filmSize;
  vec4 nearP=inverseVP*vec4((uv+jitter)*2.-1.,-1.,1.);
  vec4 farP=inverseVP*vec4((uv+jitter)*2.-1.,1.,1.);
  vec3 ro=nearP.xyz/nearP.w;
  vec3 rd=normalize(farP.xyz/farP.w-ro);
  vec3 radiance=vec3(0.),throughput=vec3(1.);
  bool visible=false;
  for(int bounce=0;bounce<3;bounce++){
   Hit h=trace(ro,rd,1e18);
   if(h.t>1e17){radiance+=throughput*sampleEnv(rd);break;}
   visible=true;vec3 pos=ro+rd*h.t;
   vec3 n=normalize(h.normal);if(dot(n,rd)>0.)n=-n;
   vec3 v=-rd,f0=mix(vec3(.04),h.base,h.metal);
   if(mode==1){
    radiance+=throughput*(directLight(pos,n,v,h.base,h.metal,h.rough,f0,normalize(keyDirection),vec3(1.,.95,.87)*lightPower.x)
      +directLight(pos,n,v,h.base,h.metal,h.rough,f0,normalize(fillDirection),vec3(.78,.86,1.)*lightPower.y)
      +directLight(pos,n,v,h.base,h.metal,h.rough,f0,normalize(rimDirection),vec3(1.)*lightPower.z));
   }
   float specProb=clamp(max(max(f0.r,f0.g),f0.b)*.75+h.metal*.2+h.coat*.12,.12,.88);
   float choose=random();
   if(choose<specProb){
    vec3 halfvec=ggxNormal(n,h.rough),next=normalize(reflect(rd,halfvec));
    if(dot(next,n)<=0.)break;
    vec3 F=fresnel(max(dot(v,halfvec),0.),f0);
    throughput*=F/specProb;rd=next;
   }else{
    throughput*=h.base*(1.-h.metal)*(1.-fresnel(max(dot(n,v),0.),f0))/(1.-specProb);
    rd=hemisphere(n);
   }
   ro=pos+n*sceneEpsilon*3.;
   if(bounce==2)radiance+=throughput*sampleEnv(rd);
  }
  // Composite path-traced surfaces only; keep editor grid and tools intact.
  color=vec4(visible?min(radiance,vec3(128.)):vec3(0.),visible?1.:0.);
 }`;
const ACCUM=`#version 300 es
 precision highp float;in vec2 uv;out vec4 result;
 uniform sampler2D previous,current;uniform float count;
 void main(){result=(texture(previous,uv)*count+texture(current,uv))/(count+1.);}`;
const DISPLAY=`#version 300 es
 precision highp float;in vec2 uv;out vec4 result;
 uniform sampler2D radiance;uniform float exposure;
 vec3 tonemap(vec3 c){return clamp((c*(2.51*c+.03))/(c*(2.43*c+.59)+.14),0.,1.);}
 vec3 srgb(vec3 c){return mix(c*12.92,1.055*pow(max(c,vec3(0.)),vec3(1./2.4))-.055,step(vec3(.0031308),c));}
 void main(){vec4 s=texture(radiance,uv);result=vec4(srgb(tonemap(max(s.rgb,vec3(0.))*exposure)),clamp(s.a,0.,1.));}`;
function compile(gl,type,source){const sh=gl.createShader(type);gl.shaderSource(sh,source);gl.compileShader(sh);if(!gl.getShaderParameter(sh,gl.COMPILE_STATUS)){const why=gl.getShaderInfoLog(sh);gl.deleteShader(sh);throw Error('BEAUTY_SHADER_COMPILE_FAILED:'+why)}return sh;}
function makeProgram(gl,fs){const v=compile(gl,gl.VERTEX_SHADER,VERT),f=compile(gl,gl.FRAGMENT_SHADER,fs),p=gl.createProgram();gl.attachShader(p,v);gl.attachShader(p,f);gl.linkProgram(p);gl.deleteShader(v);gl.deleteShader(f);if(!gl.getProgramParameter(p,gl.LINK_STATUS)){const why=gl.getProgramInfoLog(p);gl.deleteProgram(p);throw Error('BEAUTY_SHADER_LINK_FAILED:'+why)}return p;}
function makeTexture(gl,w,h,format,type,data=null,filter=gl.NEAREST){const t=gl.createTexture();gl.bindTexture(gl.TEXTURE_2D,t);gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_MIN_FILTER,filter);gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_MAG_FILTER,filter);gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_WRAP_S,gl.CLAMP_TO_EDGE);gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_WRAP_T,gl.CLAMP_TO_EDGE);gl.texImage2D(gl.TEXTURE_2D,0,format,w,h,0,gl.RGBA,type,data);return t;}
function makeBuffer(gl,w,h){const t=makeTexture(gl,w,h,gl.RGBA16F,gl.HALF_FLOAT,null,gl.getExtension('OES_texture_float_linear')?gl.LINEAR:gl.NEAREST),f=gl.createFramebuffer();gl.bindFramebuffer(gl.FRAMEBUFFER,f);gl.framebufferTexture2D(gl.FRAMEBUFFER,gl.COLOR_ATTACHMENT0,gl.TEXTURE_2D,t,0);if(gl.checkFramebufferStatus(gl.FRAMEBUFFER)!==gl.FRAMEBUFFER_COMPLETE)throw Error('BEAUTY_FLOAT_FRAMEBUFFER_UNAVAILABLE');return {t,f};}
export function createBeautyPathTracer(gl){
 if(!gl.getExtension('EXT_color_buffer_float'))throw Error('BEAUTY_FLOAT_TARGET_UNSUPPORTED');
 const programs={trace:makeProgram(gl,TRACE),accum:makeProgram(gl,ACCUM),display:makeProgram(gl,DISPLAY)};
 const maxTexture=gl.getParameter(gl.MAX_TEXTURE_SIZE);
 const env=studioIBLLevels().specular[0],envHalf=webGLStudioTextureRows(env);
 const envTex=makeTexture(gl,env.width,env.height,gl.RGBA16F,gl.HALF_FLOAT,new Uint16Array(envHalf.buffer,envHalf.byteOffset,envHalf.byteLength/2),gl.getExtension('OES_texture_float_linear')?gl.LINEAR:gl.NEAREST);
 gl.bindTexture(gl.TEXTURE_2D,envTex);gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_WRAP_S,gl.REPEAT);
 let sceneTextures=[],buffers=[],w=0,h=0,samples=0,active=0,sceneKey=null,sceneRadius=1,triCount=0;
 const clearScene=()=>{for(const t of sceneTextures)gl.deleteTexture(t);sceneTextures=[];sceneKey=null;samples=0;};
 const clearSize=()=>{for(const b of buffers){gl.deleteFramebuffer(b.f);gl.deleteTexture(b.t)}buffers=[];w=h=0;samples=0;active=0;};
 const reset=()=>{samples=0;active=0;};
 function uploadScene(args,key){
  const scene=buildBeautyTraceScene(args),textureWidth=Math.min(maxTexture,1024);
  const packed=packBeautyScene(scene,textureWidth);
  if(packed.tri.height>maxTexture||packed.bvh.height>maxTexture)throw Error('BEAUTY_TEXTURE_SIZE_EXCEEDED');
  const created=[packed.tri,packed.bvh].map(p=>makeTexture(gl,p.width,p.height,gl.RGBA32F,gl.FLOAT,p.data));
  clearScene();sceneTextures=created;sceneKey=key;sceneRadius=scene.radius;triCount=scene.triangles.length;
  return scene;
 }
 function resize(width,height){
  const scale=Math.min(1,Math.sqrt(BEAUTY_LIMITS.maxPixels/Math.max(1,width*height)));
  const nw=Math.max(1,Math.floor(width*scale)),nh=Math.max(1,Math.floor(height*scale));
  if(w===nw&&h===nh&&buffers.length)return;
  clearSize();w=nw;h=nh;
  for(let i=0;i<3;i++)buffers.push(makeBuffer(gl,w,h));
 }
 function render(args){
  const {width,height,sceneRevision,vp,viewInfo,lighting,lights}=args;
  const key=sceneRevision;
  if(sceneKey!==key)uploadScene(args,key);
  if(!sceneTextures.length||!triCount)return {needsNext:false,samples:0};
  resize(width,height);
  if(samples>=BEAUTY_LIMITS.maxSamples)return {needsNext:false,samples};
  gl.disable(gl.BLEND);gl.disable(gl.DEPTH_TEST);gl.depthMask(false);
  gl.viewport(0,0,w,h);
  gl.bindFramebuffer(gl.FRAMEBUFFER,buffers[0].f);
  gl.useProgram(programs.trace);
  const uniform=(name)=>gl.getUniformLocation(programs.trace,name);
  gl.activeTexture(gl.TEXTURE2);gl.bindTexture(gl.TEXTURE_2D,sceneTextures[0]);gl.uniform1i(uniform('triData'),2);
  gl.activeTexture(gl.TEXTURE3);gl.bindTexture(gl.TEXTURE_2D,sceneTextures[1]);gl.uniform1i(uniform('bvhData'),3);
  gl.activeTexture(gl.TEXTURE4);gl.bindTexture(gl.TEXTURE_2D,envTex);gl.uniform1i(uniform('environment'),4);
  gl.uniform1i(uniform('triWidth'),Math.min(maxTexture,1024));gl.uniform1i(uniform('bvhWidth'),Math.min(maxTexture,1024));
  gl.uniform1i(uniform('triangleCount'),triCount);
  gl.uniform1i(uniform('frameIndex'),samples);
  gl.uniform1i(uniform('mode'),lighting.mode==='LIGHTS'?1:0);
  gl.uniform1i(uniform('castShadows'),lighting.shadows?1:0);
  gl.uniform2f(uniform('filmSize'),w,h);
  gl.uniformMatrix4fv(uniform('inverseVP'),false,new Float32Array(matInverse(vp)));
  gl.uniform3fv(uniform('keyDirection'),new Float32Array(lights.key));
  gl.uniform3fv(uniform('fillDirection'),new Float32Array(lights.fill));
  gl.uniform3fv(uniform('rimDirection'),new Float32Array(lights.rim));
  gl.uniform3f(uniform('lightPower'),lighting.key,lighting.fill,lighting.rim);
  gl.uniform1f(uniform('ambient'),lighting.ambient);gl.uniform1f(uniform('envPower'),lighting.environment);
  gl.uniform1f(uniform('sceneEpsilon'),Math.max(.0005,sceneRadius*1e-5));
  gl.drawArrays(gl.TRIANGLES,0,3);
  const next=1-active,previous=buffers[active+1],target=buffers[next+1];
  gl.bindFramebuffer(gl.FRAMEBUFFER,target.f);gl.useProgram(programs.accum);
  gl.activeTexture(gl.TEXTURE5);gl.bindTexture(gl.TEXTURE_2D,previous.t);gl.uniform1i(gl.getUniformLocation(programs.accum,'previous'),5);
  gl.activeTexture(gl.TEXTURE6);gl.bindTexture(gl.TEXTURE_2D,buffers[0].t);gl.uniform1i(gl.getUniformLocation(programs.accum,'current'),6);
  gl.uniform1f(gl.getUniformLocation(programs.accum,'count'),samples);
  gl.drawArrays(gl.TRIANGLES,0,3);
  active=next;samples++;
  gl.bindFramebuffer(gl.FRAMEBUFFER,null);gl.viewport(0,0,width,height);
  gl.useProgram(programs.display);
  gl.activeTexture(gl.TEXTURE5);gl.bindTexture(gl.TEXTURE_2D,target.t);gl.uniform1i(gl.getUniformLocation(programs.display,'radiance'),5);
  gl.uniform1f(gl.getUniformLocation(programs.display,'exposure'),lighting.exposure);
  gl.enable(gl.BLEND);gl.blendFunc(gl.SRC_ALPHA,gl.ONE_MINUS_SRC_ALPHA);
  gl.drawArrays(gl.TRIANGLES,0,3);
  gl.disable(gl.BLEND);gl.depthMask(true);gl.enable(gl.DEPTH_TEST);gl.activeTexture(gl.TEXTURE0);
  return {needsNext:samples<BEAUTY_LIMITS.maxSamples,samples};
 }
 return {render,reset,invalidateScene:clearScene,dispose(){clearScene();clearSize();gl.deleteTexture(envTex);for(const p of Object.values(programs))gl.deleteProgram(p);}};
}
