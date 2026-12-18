/** Stage A3 — independent WebGL2 screen-space quality compositor.
 * Generates a real directional depth shadow map and screen-space AO from
 * immutable mesh snapshots. Renders a transparent darkening overlay on top
 * of EITHER the WebGPU main stage or the WebGL2 PBR main stage.
 * It owns no selection, Document, materials, or lighting editor state.
 * Screen-space AO is deliberately not described as global illumination.
 */
import {matPoint,matInverse,cross,norm,dot} from './transform_math.js';
const VS_MESH=`#version 300 es
 in vec3 p;in vec3 n;uniform mat4 vp,model;out vec3 normalWorld;
 void main(){vec4 w=model*vec4(p,1.0);normalWorld=mat3(transpose(inverse(model)))*n;gl_Position=vp*w;}`;
const FS_NORMAL=`#version 300 es
 precision highp float;in vec3 normalWorld;out vec4 result;
 void main(){vec3 n=normalize(normalWorld);if(!gl_FrontFacing)n=-n;result=vec4(n*.5+.5,1.0);}`;
const FS_DEPTH=`#version 300 es
 precision highp float;void main(){}`;
const VS_QUAD=`#version 300 es
 precision highp float;out vec2 uv;
 void main(){vec2 p=vec2((gl_VertexID==1)?3.0:-1.0,(gl_VertexID==2)?3.0:-1.0);uv=p*.5+.5;gl_Position=vec4(p,0,1);}`;
const FS_QUALITY=`#version 300 es
 precision highp float;in vec2 uv;out vec4 result;
 uniform sampler2D sceneDepth,sceneNormal,lightDepth;
 uniform mat4 inverseView,lightView;
 uniform vec2 resolution;
 uniform float aoStrength,shadowStrength,aoRadius,shadowBias;
 uniform vec3 keyDirection;
 uniform int sampleIndex;
 vec3 worldAt(vec2 pos,float depth){vec4 p=inverseView*vec4(pos*2.-1.,depth*2.-1.,1.);return p.xyz/p.w;}
 float shadowAt(vec3 world,vec3 n){
  vec4 c=lightView*vec4(world,1.0);vec3 p=c.xyz/c.w*.5+.5;
  if(p.x<=0.||p.x>=1.||p.y<=0.||p.y>=1.||p.z<=0.||p.z>=1.)return 0.;
  float blocked=0.;vec2 texel=1./vec2(textureSize(lightDepth,0));
  // Rotating Poisson pattern = soft penumbra approximation, not area-light path tracing.
  float rotation=float(sampleIndex)*2.399963;
  for(int i=0;i<9;i++){
   float a=float(i)*2.399963+rotation;vec2 offset=vec2(cos(a),sin(a))*sqrt((float(i)+.5)/9.)*2.*texel;
   float slope=1.0-max(dot(n,normalize(keyDirection)),0.0);
   float bias=shadowBias*(1.0+3.0*slope);
   blocked+=p.z-bias>texture(lightDepth,p.xy+offset).r?1.:0.;
  }
  return blocked/9.;
 }
 float ambientOcclusion(vec2 pixel,vec3 world,vec3 n,float depth){
  float occlusion=0.,weightSum=0.;
  float spin=float(sampleIndex)*1.947;
  for(int i=0;i<12;i++){
   float ang=float(i)*2.399963+spin;
   vec2 duv=vec2(cos(ang),sin(ang))*sqrt((float(i)+.5)/12.)*aoRadius/resolution;
   vec2 sampleUV=pixel+duv;
   if(any(lessThan(sampleUV,vec2(0.)))||any(greaterThan(sampleUV,vec2(1.))))continue;
   float neighborDepth=texture(sceneDepth,sampleUV).r;
   if(neighborDepth>.9999)continue;
   vec3 delta=worldAt(sampleUV,neighborDepth)-world;
   float range=length(delta);if(range<.1||range>20.)continue;
   // Only geometry protruding into the exposed normal hemisphere can occlude.
   float facing=max(dot(n,delta/range),0.);
   occlusion+=facing*(1.-smoothstep(.5,20.,range));
   weightSum+=1.;
  }
  return weightSum>0.?clamp(occlusion/weightSum*2.1,0.,1.):0.;
 }
 void main(){float depth=texture(sceneDepth,uv).r;
  if(depth>.9999){result=vec4(0.);return;}
  vec3 world=worldAt(uv,depth),normal=normalize(texture(sceneNormal,uv).rgb*2.-1.);
  float ao=aoStrength>0.?ambientOcclusion(uv,world,normal,depth):0.;
  // A camera-facing pixel receives shadowing only from the actual key-light contribution.
  // Never multiply the full HDR/fill/rim result by a stale black shadow mask.
  float keyNdotL=max(dot(normal,normalize(keyDirection)),0.0);
  float shadow=shadowStrength>0.0&&keyNdotL>0.0?shadowAt(world,normal):0.0;
  float darkness=1.-(1.-ao*aoStrength)*(1.-shadow*shadowStrength*keyNdotL);
  result=vec4(0.,0.,0.,clamp(darkness,0.,.85));
 }`;
// Progressive Beauty is a separate multi-bounce path-tracing backend.
function shader(gl,type,source){const s=gl.createShader(type);gl.shaderSource(s,source);gl.compileShader(s);if(!gl.getShaderParameter(s,gl.COMPILE_STATUS)){const e=gl.getShaderInfoLog(s);gl.deleteShader(s);throw Error('VIEWPORT_QUALITY_SHADER_INVALID:'+e)}return s;}
function program(gl,vs,fs){const v=shader(gl,gl.VERTEX_SHADER,vs),f=shader(gl,gl.FRAGMENT_SHADER,fs),p=gl.createProgram();gl.attachShader(p,v);gl.attachShader(p,f);gl.linkProgram(p);gl.deleteShader(v);gl.deleteShader(f);if(!gl.getProgramParameter(p,gl.LINK_STATUS)){const e=gl.getProgramInfoLog(p);gl.deleteProgram(p);throw Error('VIEWPORT_QUALITY_PROGRAM_INVALID:'+e)}return p;}
const texture=(gl,w,h,internal,format,type)=>{const t=gl.createTexture();gl.bindTexture(gl.TEXTURE_2D,t);gl.texImage2D(gl.TEXTURE_2D,0,internal,w,h,0,format,type,null);gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_MIN_FILTER,gl.NEAREST);gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_MAG_FILTER,gl.NEAREST);gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_WRAP_S,gl.CLAMP_TO_EDGE);gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_WRAP_T,gl.CLAMP_TO_EDGE);return t;};
const fboComplete=(gl,fbo)=>{gl.bindFramebuffer(gl.FRAMEBUFFER,fbo);if(gl.checkFramebufferStatus(gl.FRAMEBUFFER)!==gl.FRAMEBUFFER_COMPLETE)throw Error('VIEWPORT_QUALITY_FRAMEBUFFER_UNSUPPORTED');};
const cachedBounds=new WeakMap();
function worldCorners(mesh,world){let b=cachedBounds.get(mesh);if(!b){const p=mesh.vertices;let lo=[Infinity,Infinity,Infinity],hi=[-Infinity,-Infinity,-Infinity];for(let i=0;i<p.length;i+=3)for(let j=0;j<3;j++){lo[j]=Math.min(lo[j],p[i+j]);hi[j]=Math.max(hi[j],p[i+j])}b={lo,hi};cachedBounds.set(mesh,b)}const corners=[];for(let bits=0;bits<8;bits++)corners.push(matPoint(world,[0,1,2].map(k=>(bits&(1<<k))?b.hi[k]:b.lo[k])));return corners;}
export function directionalLightView(meshes,transforms,identity,lightDirection){
 const axisZ=norm(lightDirection),axisX=norm(cross(Math.abs(axisZ[2])>.9?[0,1,0]:[0,0,1],axisZ)),axisY=norm(cross(axisZ,axisX));
 const points=[];for(const m of meshes)points.push(...worldCorners(m,transforms.get(m.id)||identity));
 if(!points.length)return null;
 const axes=[axisX,axisY,axisZ],limits=axes.map(a=>{let min=Infinity,max=-Infinity;for(const p of points){const n=dot(p,a);min=Math.min(min,n);max=Math.max(max,n)}return {min,max}});
 const centers=limits.map(l=>(l.min+l.max)/2),radius=Math.max(...limits.map(l=>l.max-l.min),1)*.6+1;
 // Light looks toward -axisZ: increasing world distance toward light reduces depth.
 return [axisX[0]/radius,axisY[0]/radius,-axisZ[0]/radius,0,
         axisX[1]/radius,axisY[1]/radius,-axisZ[1]/radius,0,
         axisX[2]/radius,axisY[2]/radius,-axisZ[2]/radius,0,
         -centers[0]/radius,-centers[1]/radius,centers[2]/radius,1];
}
export function createViewportQualityPass(gl){
 const meshProgram=program(gl,VS_MESH,FS_NORMAL),shadowProgram=program(gl,VS_MESH,FS_DEPTH),qualityProgram=program(gl,VS_QUAD,FS_QUALITY);
 const meshLoc={p:gl.getAttribLocation(meshProgram,'p'),n:gl.getAttribLocation(meshProgram,'n'),vp:gl.getUniformLocation(meshProgram,'vp'),model:gl.getUniformLocation(meshProgram,'model')};
 const shadowLoc={p:gl.getAttribLocation(shadowProgram,'p'),vp:gl.getUniformLocation(shadowProgram,'vp'),model:gl.getUniformLocation(shadowProgram,'model')};
 const loc=Object.fromEntries(['sceneDepth','sceneNormal','lightDepth','inverseView','lightView','resolution','aoStrength','shadowStrength','aoRadius','shadowBias','sampleIndex','keyDirection'].map(k=>[k,gl.getUniformLocation(qualityProgram,k)]));
 let normalFbo=null,normalTexture=null,depthTexture=null,shadowFbo=null,shadowTexture=null,w=0,h=0;const SHADOW_RES=1024;
 function reset(){} // Raster quality has no progressive state; Beauty owns its own accumulation.
 function releaseSize(){if(normalFbo)gl.deleteFramebuffer(normalFbo);if(normalTexture)gl.deleteTexture(normalTexture);if(depthTexture)gl.deleteTexture(depthTexture);normalFbo=normalTexture=depthTexture=null;}
 function ensureSize(width,height){width=Math.min(1600,Math.max(1,Math.round(width*.72)));height=Math.min(1200,Math.max(1,Math.round(height*.72)));if(w===width&&h===height&&normalFbo)return;releaseSize();w=width;h=height;
  normalTexture=texture(gl,w,h,gl.RGBA8,gl.RGBA,gl.UNSIGNED_BYTE);depthTexture=texture(gl,w,h,gl.DEPTH_COMPONENT24,gl.DEPTH_COMPONENT,gl.UNSIGNED_INT);
  normalFbo=gl.createFramebuffer();gl.bindFramebuffer(gl.FRAMEBUFFER,normalFbo);gl.framebufferTexture2D(gl.FRAMEBUFFER,gl.COLOR_ATTACHMENT0,gl.TEXTURE_2D,normalTexture,0);gl.framebufferTexture2D(gl.FRAMEBUFFER,gl.DEPTH_ATTACHMENT,gl.TEXTURE_2D,depthTexture,0);fboComplete(gl,normalFbo);

 }
 function ensureShadow(){if(shadowFbo)return;shadowTexture=texture(gl,SHADOW_RES,SHADOW_RES,gl.DEPTH_COMPONENT24,gl.DEPTH_COMPONENT,gl.UNSIGNED_INT);shadowFbo=gl.createFramebuffer();gl.bindFramebuffer(gl.FRAMEBUFFER,shadowFbo);gl.framebufferTexture2D(gl.FRAMEBUFFER,gl.DEPTH_ATTACHMENT,gl.TEXTURE_2D,shadowTexture,0);gl.drawBuffers([gl.NONE]);gl.readBuffer(gl.NONE);fboComplete(gl,shadowFbo);}
 function drawScene(programLoc,meshes,transforms,identity,projection){gl.uniformMatrix4fv(programLoc.vp,false,new Float32Array(projection));for(const m of meshes){const model=transforms.get(m.id)||identity;gl.uniformMatrix4fv(programLoc.model,false,new Float32Array(model));gl.bindBuffer(gl.ARRAY_BUFFER,m.vb);gl.enableVertexAttribArray(programLoc.p);gl.vertexAttribPointer(programLoc.p,3,gl.FLOAT,false,0,0);
  if(programLoc.n>=0){gl.bindBuffer(gl.ARRAY_BUFFER,m.nb);gl.enableVertexAttribArray(programLoc.n);gl.vertexAttribPointer(programLoc.n,3,gl.FLOAT,false,0,0);}
  gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER,m.tri);gl.drawElements(gl.TRIANGLES,m.triCount,gl.UNSIGNED_INT,0);
 }}
 function render({meshes,transforms,identity,vp,width,height,lightDirection,lighting}){
  const doAO=lighting.ao>0,doShadows=lighting.mode==='LIGHTS'&&lighting.shadows&&lighting.key>0;
  if(!meshes.length||(!doAO&&!doShadows)){reset();return {hasShadows:false,hasAO:false};}
  ensureSize(width,height);if(doShadows)ensureShadow();
  const lightVP=doShadows?directionalLightView(meshes,transforms,identity,lightDirection):null;
  gl.disable(gl.BLEND);gl.enable(gl.DEPTH_TEST);gl.depthMask(true);gl.depthFunc(gl.LEQUAL);
  gl.bindFramebuffer(gl.FRAMEBUFFER,normalFbo);gl.viewport(0,0,w,h);gl.clearColor(.5,.5,1,1);gl.clear(gl.COLOR_BUFFER_BIT|gl.DEPTH_BUFFER_BIT);
  gl.useProgram(meshProgram);drawScene(meshLoc,meshes,transforms,identity,vp);
  if(lightVP){gl.bindFramebuffer(gl.FRAMEBUFFER,shadowFbo);gl.viewport(0,0,SHADOW_RES,SHADOW_RES);gl.clearDepth(1);gl.clear(gl.DEPTH_BUFFER_BIT);
   gl.enable(gl.POLYGON_OFFSET_FILL);gl.polygonOffset(1.25,2.0);
   gl.useProgram(shadowProgram);drawScene(shadowLoc,meshes,transforms,identity,lightVP);gl.disable(gl.POLYGON_OFFSET_FILL);
  }
  gl.bindFramebuffer(gl.FRAMEBUFFER,null);gl.viewport(0,0,width,height);gl.disable(gl.DEPTH_TEST);gl.depthMask(false);gl.useProgram(qualityProgram);
  gl.activeTexture(gl.TEXTURE2);gl.bindTexture(gl.TEXTURE_2D,depthTexture);gl.uniform1i(loc.sceneDepth,2);
  gl.activeTexture(gl.TEXTURE3);gl.bindTexture(gl.TEXTURE_2D,normalTexture);gl.uniform1i(loc.sceneNormal,3);
  gl.activeTexture(gl.TEXTURE4);gl.bindTexture(gl.TEXTURE_2D,shadowTexture||depthTexture);gl.uniform1i(loc.lightDepth,4);
  gl.uniformMatrix4fv(loc.inverseView,false,new Float32Array(matInverse(vp)));gl.uniformMatrix4fv(loc.lightView,false,new Float32Array(lightVP||identity));
  gl.uniform2f(loc.resolution,w,h);gl.uniform1f(loc.aoStrength,doAO?lighting.ao:0);
  // Cast Shadows is strictly independent from AO, material BRDF and surface shading.
  const share=(lighting.key||0)/Math.max(0.01,(lighting.key||0)+(lighting.fill||0)+(lighting.rim||0)+(lighting.ambient||0));
  gl.uniform1f(loc.shadowStrength,lightVP?Math.min(.95,share):0);
  gl.uniform3fv(loc.keyDirection,new Float32Array(lightDirection));
  gl.uniform1f(loc.aoRadius,Math.max(6,Math.min(40,lighting.aoRadius||18)));
  gl.uniform1f(loc.shadowBias,.0025);gl.uniform1i(loc.sampleIndex,0);
  gl.enable(gl.BLEND);gl.blendFuncSeparate(gl.SRC_ALPHA,gl.ONE_MINUS_SRC_ALPHA,gl.ONE,gl.ONE_MINUS_SRC_ALPHA);
  gl.drawArrays(gl.TRIANGLES,0,3);gl.disable(gl.BLEND);
  gl.depthMask(true);gl.enable(gl.DEPTH_TEST);gl.activeTexture(gl.TEXTURE0);
  return {hasShadows:!!lightVP,hasAO:doAO};
 }
 return {render,reset,dispose(){releaseSize();if(shadowFbo)gl.deleteFramebuffer(shadowFbo);if(shadowTexture)gl.deleteTexture(shadowTexture);[meshProgram,shadowProgram,qualityProgram].forEach(p=>gl.deleteProgram(p));}};
}
