/* Stage A — WebGL2 PBR shading path. GLSL ES 3.00, roughness/metallic GGX,
 * offline-prefiltered HDR environment image-based lighting (IBL). Not a path tracer. Geometry/picking/gizmos remain owned by viewport3d.js.
 */
export const PBR_VERTEX_SHADER=`#version 300 es
precision highp float;
in vec3 p;in vec3 n;
uniform mat4 vp;uniform mat4 model;
out vec3 vNormal;out vec3 vWorld;
void main(){vec4 w=model*vec4(p,1.0);vWorld=w.xyz;vNormal=mat3(transpose(inverse(model)))*n;gl_Position=vp*w;}`;
export const PBR_FRAGMENT_SHADER=`#version 300 es
precision highp float;
in vec3 vNormal;in vec3 vWorld;
out vec4 frag;
uniform vec3 baseLinear;
uniform float metallic,roughness,clearcoat,alpha,exposure;
uniform float ambientStrength,environmentStrength;
uniform vec3 cameraDirection,keyDirection,fillDirection,rimDirection;
uniform vec3 keyTint,fillTint,rimTint;
uniform float keyStrength,fillStrength,rimStrength;
uniform int technicalMode;
uniform sampler2D iblSpecular,iblDiffuse;
uniform int iblEnabled;
// 0=world-locked HDRI, 1=camera-relative analytic studio lights.
uniform int lightingMode;
// 0: RW +Z-up world; 1: independent Material Preview +Y-up scene.
uniform int iblYAxisUp;
const float PI=3.14159265359;
float Dggx(float nh,float a){float a2=a*a;float d=nh*nh*(a2-1.0)+1.0;return a2/max(PI*d*d,0.00001);}
float G1(float nv,float k){return nv/max(nv*(1.0-k)+k,0.00001);}
vec3 Fschlick(float hv,vec3 f0){return f0+(1.0-f0)*pow(1.0-hv,5.0);}
vec3 lightBRDF(vec3 N,vec3 V,vec3 L,vec3 f0,vec3 radiance,float a){
 float nl=max(dot(N,L),0.0),nv=max(dot(N,V),0.0001);
 if(nl<0.0001)return vec3(0.0);
 vec3 H=normalize(V+L);
 float nh=max(dot(N,H),0.0),vh=max(dot(V,H),0.0);
 vec3 F=Fschlick(vh,f0);
 float D=Dggx(nh,a),k=pow(roughness+1.0,2.0)/8.0;
 float G=G1(nv,k)*G1(nl,k);
 vec3 spec=D*G*F/max(4.0*nv*nl,0.0001);
 vec3 diffuse=(1.0-F)*(1.0-metallic)*baseLinear/PI;
 return (diffuse+spec)*radiance*nl;
}
vec3 aces(vec3 x){return clamp((x*(2.51*x+0.03))/(x*(2.43*x+0.59)+0.14),0.0,1.0);}
vec3 toSRGB(vec3 c){return mix(12.92*c,1.055*pow(max(c,vec3(0.0)),vec3(1.0/2.4))-0.055,step(vec3(.0031308),c));}
void main(){
 vec3 N=normalize(vNormal);if(!gl_FrontFacing)N=-N;
 vec3 V=normalize(cameraDirection);
 float a=max(0.002,pow(roughness,2.0));
 vec3 f0=mix(vec3(.04),baseLinear,metallic);
 bool useLights=lightingMode==1||lightingMode==2, useHDRI=lightingMode==0||lightingMode==2;
 vec3 rgb=vec3(0.0);
 if(useLights){
  rgb=lightBRDF(N,V,normalize(keyDirection),f0,keyTint*keyStrength,a)
   +lightBRDF(N,V,normalize(fillDirection),f0,fillTint*fillStrength,a)
   +lightBRDF(N,V,normalize(rimDirection),f0,rimTint*rimStrength,a);
  rgb+=baseLinear*(1.0-metallic)*ambientStrength*vec3(.12,.13,.15);
 }
 // Environment IBL: independent HDR map baked offline with GGX specular convolution.
 vec3 R=reflect(-V,N);
 if(useHDRI&&iblEnabled==1){
  // Convert preview +Y-up into the RW canonical +Z-up Studio environment frame.
  // Only the environment lookup uses this frame; BRDF geometry stays world-local.
  vec3 envN=iblYAxisUp==1?vec3(N.x,-N.z,N.y):N;
  vec3 envR=iblYAxisUp==1?vec3(R.x,-R.z,R.y):R;
  vec2 uvN=vec2(.5+atan(envN.y,envN.x)/(2.0*PI),.5-asin(clamp(envN.z,-1.,1.))/PI);
  vec2 uvR=vec2(.5+atan(envR.y,envR.x)/(2.0*PI),.5-asin(clamp(envR.z,-1.,1.))/PI);
  vec3 irr=texture(iblDiffuse,uvN).rgb;
  vec3 spec=textureLod(iblSpecular,uvR,roughness*8.0).rgb;
  float nv=max(dot(N,V),.001);
  vec4 c0=vec4(-1.0,-.0275,-.572,.022),c1=vec4(1.0,.0425,1.04,-.04);
  vec4 rr=roughness*c0+c1;
  float a004=min(rr.x*rr.x,exp2(-9.28*nv))*rr.x+rr.y;
  vec2 ab=vec2(-1.04,1.04)*a004+rr.zw;
  rgb+=environmentStrength*(irr*baseLinear*(1.0-metallic)
       +spec*(f0*ab.x+ab.y));
 }else if(useHDRI){
  // Safety fallback if a GPU cannot create HDR texture resources.
  float sky=smoothstep(-.4,.8,R.z);
  vec3 environment=mix(vec3(.11,.11,.13),vec3(.70,.75,.80),sky);
  // A missing HDR texture must not resurrect camera-relative analytic highlights.
  vec3 envSpec=environment*.55;
  rgb+=envSpec*environmentStrength*Fschlick(max(dot(N,V),0.0),f0)*(.42+.58*(1.0-roughness));
 }
 if(clearcoat>0.0){
  float coatF=0.04+0.96*pow(1.0-max(dot(N,V),0.0),5.0);
  vec3 coatLight=vec3(0.0);
  if(useLights){
   vec3 H=normalize(V+normalize(keyDirection));
   coatLight+=keyTint*keyStrength*pow(max(dot(N,H),0.0),mix(4.0,160.0,1.0-roughness));
  }
  if(useHDRI&&iblEnabled==1){
   vec3 envR=iblYAxisUp==1?vec3(R.x,-R.z,R.y):R;
   vec2 uvR=vec2(.5+atan(envR.y,envR.x)/(2.0*PI),.5-asin(clamp(envR.z,-1.,1.))/PI);
   coatLight+=textureLod(iblSpecular,uvR,max(.5,roughness*8.0)).rgb*environmentStrength;
  }
  rgb=rgb*(1.0-clearcoat*coatF)+coatLight*clearcoat*coatF;
 }
 if(technicalMode==1&&useLights)rgb=mix(rgb,baseLinear*(.4+max(dot(N,normalize(keyDirection)),0.0)),.4);
 frag=vec4(toSRGB(aces(rgb*exposure)),alpha);
}`;
export function shaderMaterialUniforms(material,lighting){return {
 color:material.color,metallic:material.metallic,roughness:material.roughness,clearcoat:material.clearcoat,
 exposure:lighting.exposure,ambient:lighting.ambient,environment:lighting.environment,
 key:lighting.key,fill:lighting.fill,rim:lighting.rim,technical:lighting.preset==='Technical'?1:0};}
