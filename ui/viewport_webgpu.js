/** RW_KERNEL_MAX Stage A native WebGPU shaded mesh backend.
 * Shares the existing viewport's camera, mesh snapshots and appearance state.
 * Never owns picking, overlays, Document or Transform gizmos. If WebGPU init
 * fails, the existing WebGL2 shaded path is the complete supported fallback.
 */
import {hexToLinear} from './preview_materials.js';
import {createWebGPUStudioIBL} from './studio_ibl.js';
import {eyeDirectionFromViewDepth} from './viewport_shading_directions.js';
import {cameraStudioLightDirections,lightModeCode} from './lighting_mode.js';

const WGSL = /* wgsl */ `
struct Uniforms {
 vp:mat4x4<f32>,
 model:mat4x4<f32>,
 base:vec4<f32>,
 params:vec4<f32>, // metallic, roughness, coat, exposure
 lights:vec4<f32>, // key, fill, rim, ambient
 environment:vec4<f32>, // envStrength, technical, opacity, lightingMode
 cameraDir:vec4<f32>,
 keyDir:vec4<f32>,
 fillDir:vec4<f32>,
 rimDir:vec4<f32>,
};
@group(0) @binding(0) var<uniform> u:Uniforms;
@group(0) @binding(1) var iblSpecular:texture_2d<f32>;
@group(0) @binding(2) var iblDiffuse:texture_2d<f32>;
@group(0) @binding(3) var iblSampler:sampler;

struct VertOut {
 @builtin(position) pos:vec4<f32>,
 @location(0) worldNormal:vec3<f32>,
};
@vertex fn vs(@location(0) p:vec3<f32>,@location(1) n:vec3<f32>)->VertOut{
 var o:VertOut;
 o.pos=u.vp*u.model*vec4<f32>(p,1.0);
 let m=mat3x3<f32>(u.model[0].xyz,u.model[1].xyz,u.model[2].xyz);
 o.worldNormal=transpose(inverse(m))*n;
 return o;
}
const PI:f32 = 3.14159265359;
fn fresnel(vh:f32,f0:vec3<f32>)->vec3<f32>{
 return f0+(vec3<f32>(1.0)-f0)*pow(1.0-vh,5.0);
}
fn brdf(n:vec3<f32>,v:vec3<f32>,l:vec3<f32>,f0:vec3<f32>,albedo:vec3<f32>,metal:f32,rough:f32,radiance:vec3<f32>)->vec3<f32>{
 let nl=max(dot(n,l),0.0);
 if(nl<0.0001){return vec3<f32>(0.0);}
 let nv=max(dot(n,v),0.0001);
 let h=normalize(v+l);
 let nh=max(dot(n,h),0.0);
 let vh=max(dot(v,h),0.0);
 let alpha=max(0.002,rough*rough);
 let a2=alpha*alpha;
 let d0=nh*nh*(a2-1.0)+1.0;
 let d=a2/max(PI*d0*d0,0.00001);
 let k=(rough+1.0)*(rough+1.0)/8.0;
 let g=(nv/max(nv*(1.0-k)+k,0.00001))*(nl/max(nl*(1.0-k)+k,0.00001));
 let f=fresnel(vh,f0);
 let spec=d*g*f/max(4.0*nv*nl,0.0001);
 let diffuse=(vec3<f32>(1.0)-f)*(1.0-metal)*albedo/PI;
 return (diffuse+spec)*radiance*nl;
}
fn aces(c:vec3<f32>)->vec3<f32>{return clamp((c*(2.51*c+vec3<f32>(0.03)))/(c*(2.43*c+vec3<f32>(0.59))+vec3<f32>(0.14)),vec3<f32>(0.0),vec3<f32>(1.0));}
fn srgb(c:vec3<f32>)->vec3<f32>{let x=max(c,vec3<f32>(0.0));return select(12.92*x,1.055*pow(x,vec3<f32>(1.0/2.4))-vec3<f32>(0.055),x>=vec3<f32>(0.0031308));}
@fragment fn fs(input:VertOut,@builtin(front_facing) facing:bool)->@location(0) vec4<f32>{
 var n=normalize(input.worldNormal);
 if(!facing){n=-n;}
 let v=normalize(u.cameraDir.xyz);
 let base=u.base.xyz;
 let metal=u.params.x;
 let rough=u.params.y;
 let f0=mix(vec3<f32>(0.04),base,vec3<f32>(metal));
 let key=normalize(u.keyDir.xyz);
 let fill=normalize(u.fillDir.xyz);
 let rim=normalize(u.rimDir.xyz);
 let useLights=u.environment.w>0.5;
 let useHDRI=u.environment.w<0.5||u.environment.w>1.5;
 var rgb=vec3<f32>(0.0);
 if(useLights){
  rgb=brdf(n,v,key,f0,base,metal,rough,vec3<f32>(1.0,0.95,0.87)*u.lights.x);
  rgb+=brdf(n,v,fill,f0,base,metal,rough,vec3<f32>(0.78,0.86,1.0)*u.lights.y);
  rgb+=brdf(n,v,rim,f0,base,metal,rough,vec3<f32>(1.0)*u.lights.z);
  rgb+=base*(1.0-metal)*u.lights.w*vec3<f32>(0.12,0.13,0.15);
 }
 let r=reflect(-v,n);
 // Generated HDR radiance image, GGX-filtered offline for roughness mips.
 // Canonical HDR rows are north-to-south in both WebGPU and WebGL2.
 let uvN=vec2<f32>(0.5+atan2(n.y,n.x)/(2.0*PI),0.5-asin(clamp(n.z,-1.0,1.0))/PI);
 let uvR=vec2<f32>(0.5+atan2(r.y,r.x)/(2.0*PI),0.5-asin(clamp(r.z,-1.0,1.0))/PI);
 let irr=textureSampleLevel(iblDiffuse,iblSampler,uvN,0.0).rgb;
 let envSpec=textureSampleLevel(iblSpecular,iblSampler,uvR,rough*8.0).rgb;
 let nv=max(dot(n,v),0.001);
 let c0=vec4<f32>(-1.0,-0.0275,-0.572,0.022);
 let c1=vec4<f32>(1.0,0.0425,1.04,-0.04);
 let rr=rough*c0+c1;
 let a004=min(rr.x*rr.x,exp2(-9.28*nv))*rr.x+rr.y;
 let ab=vec2<f32>(-1.04,1.04)*a004+rr.zw;
 if(useHDRI){rgb+=u.environment.x*(irr*base*(1.0-metal)+envSpec*(f0*ab.x+vec3<f32>(ab.y)));}
 let coat=u.params.z;
 if(coat>0.0){
  let coatF=0.04+0.96*pow(1.0-max(dot(n,v),0.0),5.0);
  var coatLight=vec3<f32>(0.0);
  if(useLights){coatLight+=vec3<f32>(1.0,0.95,0.87)*u.lights.x*pow(max(dot(n,normalize(v+key)),0.0),mix(4.0,160.0,1.0-rough));}
  if(useHDRI){coatLight+=textureSampleLevel(iblSpecular,iblSampler,uvR,max(0.5,rough*8.0)).rgb*u.environment.x;}
  rgb=rgb*(1.0-coat*coatF)+coatLight*coat*coatF;
 }
 if(u.environment.y>0.5&&useLights){rgb=mix(rgb,base*(0.4+max(dot(n,key),0.0)),0.4);}
 return vec4<f32>(srgb(aces(rgb*u.params.w)),u.environment.z);
}
`;
const LINE_WGSL=/* wgsl */ `
struct LineUniform { vp:mat4x4<f32>, color:vec4<f32> };
@group(0) @binding(0) var<uniform> line:LineUniform;
@vertex fn vs(@location(0) position:vec3<f32>)->@builtin(position) vec4<f32>{return line.vp*vec4<f32>(position,1.0);}
@fragment fn fs()->@location(0) vec4<f32>{return line.color;}
`;
const normalize=v=>{const length=Math.hypot(...v)||1;return v.map(n=>n/length)};
const rgb=color=>[1,3,5].map(i=>parseInt(color.slice(i,i+2),16)/255);
const pad4=a=>[...a,0].slice(0,4);
export async function createViewportWebGPU(host,overlayCanvas,{onBackendChange=()=>{}}={}){
 if(!globalThis.navigator?.gpu)throw Error('WEBGPU_UNAVAILABLE');
 const adapter=await navigator.gpu.requestAdapter({powerPreference:'high-performance'});
 if(!adapter)throw Error('WEBGPU_ADAPTER_UNAVAILABLE');
 const device=await adapter.requestDevice();
 const canvas=document.createElement('canvas');canvas.className='rw-gpu-stage';canvas.setAttribute('aria-hidden','true');
 canvas.style.cssText='position:absolute;inset:0;width:100%;height:100%;pointer-events:none;z-index:0';
 const context=canvas.getContext('webgpu');if(!context)throw Error('WEBGPU_CONTEXT_UNAVAILABLE');
 const format=navigator.gpu.getPreferredCanvasFormat();
 const shader=device.createShaderModule({label:'RW Stage A PBR WGSL',code:WGSL});
 // Surface compilation and pipeline validation happens before the canvas is shown.
 if(typeof shader.getCompilationInfo==='function'){
  const info=await shader.getCompilationInfo();
  const errors=info.messages.filter(m=>m.type==='error');
  if(errors.length)throw Error('WEBGPU_SHADER_INVALID: '+errors.map(e=>e.message).join('; ').slice(0,500));
 }
 const pipeline=device.createRenderPipeline({
  label:'RW Stage A WebGPU PBR',
  layout:'auto',
  vertex:{module:shader,entryPoint:'vs',buffers:[
   {arrayStride:12,attributes:[{shaderLocation:0,offset:0,format:'float32x3'}]},
   {arrayStride:12,attributes:[{shaderLocation:1,offset:0,format:'float32x3'}]}]},
  fragment:{module:shader,entryPoint:'fs',targets:[{format}]},
  primitive:{topology:'triangle-list',cullMode:'none'},
  depthStencil:{format:'depth24plus',depthWriteEnabled:true,depthCompare:'less-equal'},
 });
 const lineModule=device.createShaderModule({code:LINE_WGSL});
 const linePipeline=device.createRenderPipeline({label:'RW Stage A depth-tested grid',layout:'auto',
  vertex:{module:lineModule,entryPoint:'vs',buffers:[{arrayStride:12,attributes:[{shaderLocation:0,offset:0,format:'float32x3'}]}]},
  fragment:{module:lineModule,entryPoint:'fs',targets:[{format,blend:{color:{srcFactor:'src-alpha',dstFactor:'one-minus-src-alpha',operation:'add'},alpha:{srcFactor:'one',dstFactor:'one-minus-src-alpha',operation:'add'}}}]},
  primitive:{topology:'line-list'},depthStencil:{format:'depth24plus',depthWriteEnabled:false,depthCompare:'less-equal'}});
 const ibl=createWebGPUStudioIBL(device);
 const stage={canvas,device,context,pipeline,ibl,active:true,meshes:new Map(),depth:null,width:0,height:0};
 const usage=globalThis.GPUBufferUsage;
 function buffer(data,flag){const b=device.createBuffer({size:Math.max(4,Math.ceil(data.byteLength/4)*4),usage:flag|usage.COPY_DST});device.queue.writeBuffer(b,0,data);return b;}
 const gridVertices=[];for(let i=-20;i<=20;i++)gridVertices.push(-200,i*10,0,200,i*10,0,i*10,-200,0,i*10,200,0);
 const createLine=(points,color)=>{const vertex=buffer(new Float32Array(points),usage.VERTEX);
  const uniform=device.createBuffer({size:80,usage:usage.UNIFORM|usage.COPY_DST});
  const bind=device.createBindGroup({layout:linePipeline.getBindGroupLayout(0),entries:[{binding:0,resource:{buffer:uniform}}]});
  return {vertex,uniform,bind,count:points.length/3,color};};
 const lines=[createLine(gridVertices,[.23,.24,.26,.45]),
  createLine([0,0,0,4,0,0],[.87,.36,.30,.88]),
  createLine([0,0,0,0,4,0],[.36,.75,.45,.88]),
  createLine([0,0,0,0,0,4],[.37,.62,.92,.88])];
 function release(id){const m=stage.meshes.get(id);if(!m)return;for(const k of ['p','n','idx','uniform'])m[k]?.destroy();stage.meshes.delete(id);}
 function upsert(m){release(m.id);if(!m.shaded)return;
  const entry={id:m.id,count:m.triCount};entry.p=buffer(m.shaded.vertices,usage.VERTEX);entry.n=buffer(m.shaded.normals,usage.VERTEX);entry.idx=buffer(m.shaded.indices,usage.INDEX);
  entry.shadeSource=m.shaded;entry.uniform=device.createBuffer({size:256,usage:usage.UNIFORM|usage.COPY_DST});
  entry.bind=device.createBindGroup({layout:pipeline.getBindGroupLayout(0),entries:[{binding:0,resource:{buffer:entry.uniform}},
   {binding:1,resource:ibl.specularView},{binding:2,resource:ibl.diffuseView},{binding:3,resource:ibl.sampler}]});
  stage.meshes.set(m.id,entry);
 }
 function sync(meshes){const current=new Set(meshes.map(m=>m.id));for(const id of stage.meshes.keys())if(!current.has(id))release(id);
  for(const m of meshes)if(stage.meshes.get(m.id)?.shadeSource!==m.shaded)upsert(m);
 }
 function resize(w,h){if(w===stage.width&&h===stage.height)return;
  stage.width=w;stage.height=h;canvas.width=w;canvas.height=h;
  context.configure({device,format,alphaMode:'opaque'});
  stage.depth?.destroy();stage.depth=device.createTexture({size:[w,h],format:'depth24plus',usage:GPUTextureUsage.RENDER_ATTACHMENT});
 }
 function render({meshes,objects,transforms,view,lighting,materials,assignments,mode,previewOnly,previewObjectId,identity}){
  if(!stage.active)return;
  const dpr=Math.min(2,globalThis.devicePixelRatio||1),w=Math.max(1,Math.round(host.clientWidth*dpr)),h=Math.max(1,Math.round(host.clientHeight*dpr));
  resize(w,h);sync(meshes);
  const command=device.createCommandEncoder();
  const bg=rgb(lighting.background);
  const pass=command.beginRenderPass({colorAttachments:[{view:context.getCurrentTexture().createView(),loadOp:'clear',storeOp:'store',clearValue:{r:bg[0],g:bg[1],b:bg[2],a:1}}],
   depthStencilAttachment:{view:stage.depth.createView(),depthClearValue:1,depthLoadOp:'clear',depthStoreOp:'store'}});
  pass.setPipeline(pipeline);pass.setViewport(0,0,w,h,0,1);
  const {key,fill,rim}=cameraStudioLightDirections(view);
  const objectMap=new Map(objects.map(o=>[o.id,o]));
  if(['solid','solid_bound'].includes(mode))for(const m of meshes){
   if(previewOnly&&previewObjectId&&m.id!==previewObjectId)continue;
   const gpu=stage.meshes.get(m.id);if(!gpu)continue;
   const obj=objectMap.get(m.id),mat=materials.get(assignments.get(m.id));
   const fallback=(obj?.displayColor||[.58,.60,.63]).map(v=>v<=.04045?v/12.92:((v+.055)/1.055)**2.4);
   const base=lighting.clay?[.38,.40,.42]:mat?hexToLinear(mat.color):fallback;
   const uniforms=new Float32Array(64);
   const gpuVP=[...view.vp];for(let i=2;i<16;i+=4)gpuVP[i]=(view.vp[i]+view.vp[i+1])*.5; // GL [-1,1] to WebGPU [0,1] depth
   uniforms.set(gpuVP,0);uniforms.set(transforms.get(m.id)||identity,16);
   uniforms.set(pad4(base),32);
   uniforms.set([lighting.clay?0:mat?.metallic??.2,lighting.clay?.8:(mat?.roughness??.55),lighting.clay?0:(mat?.clearcoat??0),lighting.exposure],36);
   uniforms.set([lighting.key,lighting.fill,lighting.rim,lighting.ambient],40);
   uniforms.set([lighting.environment,lighting.preset==='Technical'?1:0,1,lightModeCode(lighting.mode)],44);
   uniforms.set(pad4(eyeDirectionFromViewDepth(view.depth)),48);uniforms.set(pad4(key),52);uniforms.set(pad4(fill),56);uniforms.set(pad4(rim),60);
   device.queue.writeBuffer(gpu.uniform,0,uniforms);
   pass.setBindGroup(0,gpu.bind);pass.setVertexBuffer(0,gpu.p);pass.setVertexBuffer(1,gpu.n);pass.setIndexBuffer(gpu.idx,'uint32');pass.drawIndexed(gpu.count);
  }
  pass.setPipeline(linePipeline);
  const gridVP=new Float32Array(20);gridVP.set(view.vp);
  for(let i=2;i<16;i+=4)gridVP[i]=(view.vp[i]+view.vp[i+1])*.5;
  for(const line of lines){const uniforms=new Float32Array(20);uniforms.set(gridVP.subarray(0,16));uniforms.set(line.color,16);
   device.queue.writeBuffer(line.uniform,0,uniforms);pass.setBindGroup(0,line.bind);pass.setVertexBuffer(0,line.vertex);pass.draw(line.count);}
  pass.end();device.queue.submit([command.finish()]);
 }
 stage.sync=sync;stage.render=render;
 stage.dispose=()=>{stage.active=false;for(const id of stage.meshes.keys())release(id);stage.depth?.destroy();ibl.dispose();for(const line of lines){line.vertex.destroy();line.uniform.destroy();}canvas.remove();};
 host.insertBefore(canvas,overlayCanvas);overlayCanvas.style.zIndex='1';
 device.lost.then(info=>{stage.dispose();onBackendChange('WEBGL2','WEBGPU_DEVICE_LOST: '+(info?.reason||'unknown'))});
 onBackendChange('WEBGPU');
 return stage;
}
