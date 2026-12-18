// RC83 RT3B: separate GPU AOV signals from the accepted RT2B GGX/MIS integrator.
// This variant does not execute NRD or claim its signal-calibration acceptance.
// SAME DXR root signature, BLAS/TLAS, 16-byte payload, HDR history and D3D12
// session as RT1B. Private t4 alias SRV; no public host ABI change.
// Radiometry: GGX visible-normal sampling, Smith height-correlated masking,
// Fresnel-Schlick, cosine diffuse, uniform-hemisphere NEE with power-heuristic
// MIS against BSDF sampling. Environment is the original RWIB mip 0, NOT a
// prefiltered specular approximation. Studio directional-light rig retains its
// existing authored (non-photometric) intensity semantics.
#include "../dxr/dxr_first_frame.hlsl"

// Private AOV descriptors u2..u6 are live ONLY in this opt-in DXIL variant.
RWTexture2D<float4> RW_RT3B_DiffuseRadianceHitT : register(u2);
RWTexture2D<float4> RW_RT3B_SpecularRadianceHitT : register(u3);
RWTexture2D<float4> RW_RT3B_NormalRoughness    : register(u4);
RWTexture2D<float>  RW_RT3B_ViewZ              : register(u5);
RWTexture2D<float4> RW_RT3B_MotionVectors      : register(u6);
cbuffer RW_RT3B_Reprojection : register(b2) {
    column_major float4x4 RW_RT3B_PreviousWorldToClip;
    float4 RW_RT3B_Control; // width,height,previousGeometryValid,QA view[0..5]
};
uint rwRt3bQaView() {return uint(RW_RT3B_Control.w);}
float2 rwRt3bMotionPixels(float3 hit,out bool valid){
    valid=RW_RT3B_Control.z>0.5f;
    if(!valid)return 0.0f;
    float4 oldClip=mul(RW_RT3B_PreviousWorldToClip,float4(hit,1.0f));
    valid=all(isfinite(oldClip)) && oldClip.w>1.0e-6f;
    if(!valid)return 0.0f;
    float2 oldNdc=oldClip.xy/oldClip.w;
    valid=all(isfinite(oldNdc)) && all(abs(oldNdc)<4.0f);
    if(!valid)return 0.0f;
    // prevPixel-currentPixel, with both positions in UNJITTERED full-res pixels.
    float2 previous=(oldNdc*float2(0.5f,-0.5f)+0.5f)*RW_RT3B_Control.xy;
    float2 current=float2(DispatchRaysIndex().xy)+0.5f;
    return previous-current;
}
void rwRt3bWriteMiss(){
    uint2 p=DispatchRaysIndex().xy;
    RW_RT3B_DiffuseRadianceHitT[p]=0.0f;
    RW_RT3B_SpecularRadianceHitT[p]=0.0f;
    RW_RT3B_NormalRoughness[p]=0.0f;
    RW_RT3B_ViewZ[p]=0.0f; // zero = background, never a valid view depth
    RW_RT3B_MotionVectors[p]=0.0f; // alpha=0: invalid reprojection
    if(rwRt3bQaView()>0u)Frame[p]=float4(0,0,0,1);
}
static const uint RW_RT2_MAX_DEPTH=3u; // primary + three secondary segments
static const uint RW_RT2_MISS_FLAG=0x80000000u; // 16-byte payload ABI unchanged

// AliasEntry mirrors rw_rt2b::AliasEntry; each cell is one HDR mip0 texel.
struct RW_RT2B_AliasEntry {float threshold;uint alias;float probability;float solidAngle;};
StructuredBuffer<RW_RT2B_AliasEntry> RW_RT2B_EnvironmentAlias : register(t4);
static const uint RW_RT2B_ENV_WIDTH=256u,RW_RT2B_ENV_HEIGHT=128u;
static const uint RW_RT2B_ENV_COUNT=32768u;
float3 rwRt2bRotateZ(float3 d,float angle){
    float c=cos(angle),s=sin(angle);
    return float3(d.x*c-d.y*s,d.x*s+d.y*c,d.z);
}
float rwRt2bRotationRadians(){return BeautyLight1.w*(RW_PI/180.0f);}
float3 rwRt2bSampleEnvironment(float4 u,out float pdf){
    uint column=min(uint(u.x*float(RW_RT2B_ENV_COUNT)),RW_RT2B_ENV_COUNT-1u);
    RW_RT2B_AliasEntry selection=RW_RT2B_EnvironmentAlias[column];
    uint index=u.y<selection.threshold?column:selection.alias;
    RW_RT2B_AliasEntry entry=RW_RT2B_EnvironmentAlias[index];
    uint x=index%RW_RT2B_ENV_WIDTH,y=index/RW_RT2B_ENV_WIDTH;
    // Uniform solid angle WITHIN each equirectangular cell: sample cos(theta).
    float theta0=RW_PI*(float(y)/float(RW_RT2B_ENV_HEIGHT));
    float theta1=RW_PI*(float(y+1u)/float(RW_RT2B_ENV_HEIGHT));
    float z=lerp(cos(theta0),cos(theta1),u.w);
    float azimuth=2.0f*RW_PI*((float(x)+u.z)/float(RW_RT2B_ENV_WIDTH)-0.5f);
    float radius=sqrt(max(0.0f,1.0f-z*z));
    pdf=entry.probability/max(1.0e-12f,entry.solidAngle);
    return rwRt2bRotateZ(float3(radius*cos(azimuth),radius*sin(azimuth),z),rwRt2bRotationRadians());
}
float rwRt2bEnvironmentPdf(float3 direction){
    float3 d=normalize(rwRt2bRotateZ(direction,-rwRt2bRotationRadians()));
    float u=frac(atan2(d.y,d.x)/(2.0f*RW_PI)+0.5f);
    float v=acos(clamp(d.z,-1.0f,1.0f))/RW_PI;
    uint x=min(uint(u*float(RW_RT2B_ENV_WIDTH)),RW_RT2B_ENV_WIDTH-1u);
    uint y=min(uint(v*float(RW_RT2B_ENV_HEIGHT)),RW_RT2B_ENV_HEIGHT-1u);
    RW_RT2B_AliasEntry entry=RW_RT2B_EnvironmentAlias[y*RW_RT2B_ENV_WIDTH+x];
    return entry.probability/max(1.0e-12f,entry.solidAngle);
}
float rwRt2bCoatProbability(float amount){return saturate(amount)*0.25f;}

float rwRt2Random(uint s) {
    return (float(rwHash(s)&0x00ffffffu)+0.5f)*(1.0f/16777216.0f);
}
float rwRt2PowerWeight(float a,float b) {
    float a2=a*a,b2=b*b;
    return a2/max(1.0e-20f,a2+b2);
}
void rwRt2Basis(float3 n,out float3 t,out float3 b) {
    float3 a=abs(n.z)<0.9f?float3(0,0,1):float3(0,1,0);
    t=normalize(cross(a,n));b=cross(n,t);
}
float3 rwRt2CosineHemisphere(float3 n,float2 u) {
    float r=sqrt(u.x),phi=(2.0f*RW_PI)*u.y;
    float3 t,b;rwRt2Basis(n,t,b);
    return normalize(t*(r*cos(phi))+b*(r*sin(phi))+n*sqrt(max(0,1-u.x)));
}
float3 rwRt2UniformHemisphere(float3 n,float2 u) {
    float z=u.x,r=sqrt(max(0,1-z*z)),phi=(2.0f*RW_PI)*u.y;
    float3 t,b;rwRt2Basis(n,t,b);
    return normalize(t*(r*cos(phi))+b*(r*sin(phi))+n*z);
}
float rwRt2GGXD(float nh,float alpha) {
    float a2=alpha*alpha, d=nh*nh*(a2-1.0f)+1.0f;
    return a2/(RW_PI*d*d);
}
float rwRt2Lambda(float nd,float alpha) {
    float n=max(1.0e-5f,nd);
    float tan2=max(0,1.0f-n*n)/(n*n);
    return 0.5f*(sqrt(1.0f+alpha*alpha*tan2)-1.0f);
}
float rwRt2SpecProbability(float3 f0) {
    float avg=dot(f0,float3(0.2126f,0.7152f,0.0722f));
    return clamp(0.24f+0.62f*avg,0.10f,0.90f);
}
// Heitz GGX visible-normal distribution (isotropic VNDF), local V.z>0.
float3 rwRt2SampleVndf(float3 n,float3 v,float alpha,float2 u) {
    float3 t,b;rwRt2Basis(n,t,b);
    float3 vl=float3(dot(v,t),dot(v,b),dot(v,n));
    float3 vh=normalize(float3(alpha*vl.x,alpha*vl.y,max(1.0e-5f,vl.z)));
    float lensq=dot(vh.xy,vh.xy);
    float3 t1=lensq>1.0e-8f?float3(-vh.y,vh.x,0.0f)*rsqrt(lensq):float3(1,0,0);
    float3 t2=cross(vh,t1);
    float r=sqrt(u.x),phi=2.0f*RW_PI*u.y;
    float p1=r*cos(phi),p2=r*sin(phi);
    float s=0.5f*(1.0f+vh.z);
    p2=lerp(sqrt(max(0.0f,1.0f-p1*p1)),p2,s);
    float3 nh=p1*t1+p2*t2+sqrt(max(0,1.0f-p1*p1-p2*p2))*vh;
    float3 h=normalize(float3(alpha*nh.x,alpha*nh.y,max(0,nh.z)));
    float3 hw=normalize(t*h.x+b*h.y+n*h.z);
    return normalize(reflect(-v,hw));
}
// BRDF f (not f*cos) plus full mixture-direction PDF, consistent with VNDF.
float3 rwRt2BsdfSplit(float3 n,float3 v,float3 l,float3 base,float metallic,
                  float roughness,float coatAmount,out float pdf,
                  out float3 diffLobe,out float3 specLobe) {
    pdf=0.0f;
    diffLobe=0.0f;specLobe=0.0f;
    float nv=dot(n,v),nl=dot(n,l);
    if(nv<=1.0e-5f||nl<=1.0e-5f)return 0.0f;
    float3 h=v+l;
    if(dot(h,h)<=1.0e-12f)return 0.0f;
    h=normalize(h);
    float nh=max(0,dot(n,h)),vh=max(0,dot(v,h));
    if(nh<=0||vh<=0)return 0.0f;
    float alpha=max(0.0016f,roughness*roughness);
    float D=rwRt2GGXD(nh,alpha);
    float lambdaV=rwRt2Lambda(nv,alpha),lambdaL=rwRt2Lambda(nl,alpha);
    float G2=1.0f/(1.0f+lambdaV+lambdaL);
    float G1v=1.0f/(1.0f+lambdaV);
    float3 f0=lerp(float3(0.04f,0.04f,0.04f),base,metallic);
    float3 F=rwFresnel(vh,f0);
    float3 spec=F*(D*G2/max(1.0e-7f,4.0f*nv*nl));
    float3 diff=(1.0f-metallic)*(1.0f-F)*base/RW_PI;
    // VNDF half-vector PDF times reflection Jacobian: D*G1(v)/(4*n.v).
    float pdfSpec=D*G1v/max(1.0e-7f,4.0f*nv);
    float pdfDiff=nl/RW_PI;
    float pSpec=rwRt2SpecProbability(f0);
    float coat=saturate(coatAmount),pCoat=rwRt2bCoatProbability(coat);
    // A fixed smooth dielectric layer (F0=0.04). The available private
    // appearance surface exposes coat amount but no separate coat roughness.
    const float coatAlpha=0.0324f; // perceptual roughness 0.18
    float dCoat=rwRt2GGXD(nh,coatAlpha);
    float lambdaCV=rwRt2Lambda(nv,coatAlpha),lambdaCL=rwRt2Lambda(nl,coatAlpha);
    float gCoat=1.0f/(1.0f+lambdaCV+lambdaCL);
    float gCoatView=1.0f/(1.0f+lambdaCV);
    float fresnelH=0.04f+0.96f*pow(1.0f-vh,5.0f);
    float fresnelV=0.04f+0.96f*pow(1.0f-nv,5.0f);
    float fresnelL=0.04f+0.96f*pow(1.0f-nl,5.0f);
    // Approximate directional transmittance into/from the base layer.
    float attenuation=(1.0f-coat*fresnelV)*(1.0f-coat*fresnelL);
    float coatSpec=coat*fresnelH*dCoat*gCoat/max(1.0e-7f,4.0f*nv*nl);
    float pdfCoat=dCoat*gCoatView/max(1.0e-7f,4.0f*nv);
    pdf=(1.0f-pCoat)*(pSpec*pdfSpec+(1.0f-pSpec)*pdfDiff)+pCoat*pdfCoat;
    diffLobe=attenuation*diff;
    specLobe=attenuation*spec+float3(coatSpec,coatSpec,coatSpec);
    return diffLobe+specLobe;
}
float3 rwRt2Bsdf(float3 n,float3 v,float3 l,float3 base,float metallic,
                  float roughness,float coatAmount,out float pdf){
    float3 d,s;
    return rwRt2BsdfSplit(n,v,l,base,metallic,roughness,coatAmount,pdf,d,s);
}
float3 rwRt2Environment(float3 dir) {
    return max(0.0f,rwStudioSpec(rwRt2bRotateZ(dir,-rwRt2bRotationRadians()),0.0f))*max(0.0f,BeautyLight0.z);
}
uint rwRt2Seed(float3 hit,uint primitive,uint depth) {
    uint seed=rwHash(asuint(hit.x)^rwHash(asuint(hit.y))^
        rwHash(asuint(hit.z))^rwHash(primitive*0x9e3779b9u)^
        rwHash(depth*0x85ebca6bu)^rwHash((uint)CameraOrigin.w*0xc2b2ae35u));
    return seed;
}

[shader("raygeneration")]
void RW_RT_RayGen() {
    uint2 pixel=DispatchRaysIndex().xy;
    float2 dimensions=float2(DispatchRaysDimensions().xy);
    uint sampleIndex=(uint)CameraOrigin.w;
    uint seed=rwHash(pixel.x*1973u^pixel.y*9277u^sampleIndex*26699u);
    // RT3B guides use one deterministic pixel-center primary ray every frame.
    // Secondary samples still vary with sampleIndex; AA jitter can be restored
    // once the NRD temporal jitter convention is fully integrated.
    float2 jitter=float2(0.0f,0.0f);
    float2 p=(float2(pixel)+0.5f+jitter)/dimensions*2.0f-1.0f;
    p.y=-p.y;
    bool ortho=CameraForward.w>0.5f;
    RayDesc ray;
    ray.Origin=ortho?CameraOrigin.xyz+p.x*CameraRight.xyz+p.y*CameraUp.xyz:
                     CameraOrigin.xyz;
    ray.Direction=ortho?normalize(CameraForward.xyz):
        normalize(CameraForward.xyz+p.x*CameraRight.xyz+p.y*CameraUp.xyz);
    ray.TMin=0.01f;ray.TMax=1.0e9f;
    HitPayload payload;payload.color=0;payload.rayDepth=0;
    TraceRay(Scene,RAY_FLAG_FORCE_OPAQUE,0xff,0,1,0,ray,payload);
    float3 radiance=max(payload.color,0.0f);
    if(CameraUp.w>0.5f){
        float3 previous=sampleIndex>0u?LinearHDRAccum[pixel].xyz:0.0f;
        float3 mean=previous+(radiance-previous)/float(sampleIndex+1u);
        LinearHDRAccum[pixel]=float4(mean,1);
        if(CameraRight.w>0.5f && rwRt3bQaView()==0u)
            Frame[pixel]=float4(rwDisplayLinear(mean,BeautyLight0.y),1);
    }else if(rwRt3bQaView()==0u)
        Frame[pixel]=float4(rwDisplayLinear(radiance,BeautyLight0.y),1);
}

[shader("miss")]
void RW_RT_Miss(inout HitPayload payload) {
    payload.color=BeautyLight0.x<0.5f?rwRt2Environment(WorldRayDirection()):
        float3(0.04f,0.048f,0.057f);
    if((payload.rayDepth & ~RW_RT2_MISS_FLAG)==0u)rwRt3bWriteMiss();
    payload.rayDepth|=RW_RT2_MISS_FLAG;
}

[shader("closesthit")]
void RW_RT_ClosestHit(inout HitPayload payload,
                      in BuiltInTriangleIntersectionAttributes attributes) {
    uint depth=payload.rayDepth & ~RW_RT2_MISS_FLAG;
    RWBeautySurface surf=BeautySurfaces[InstanceID()];
    float3 bary=float3(1-attributes.barycentrics.x-attributes.barycentrics.y,
                       attributes.barycentrics.x,attributes.barycentrics.y);
    uint corner=surf.normalStart+PrimitiveIndex()*3u;
    float3 localN=normalize(BeautyNormals[corner].xyz*bary.x+
        BeautyNormals[corner+1u].xyz*bary.y+BeautyNormals[corner+2u].xyz*bary.z);
    float3 n=normalize(mul(localN,(float3x3)WorldToObject3x4()));
    float3 v=normalize(-WorldRayDirection());
    if(dot(n,v)<0)n=-n;
    float3 base=max(surf.baseMetallic.xyz,0.0f);
    float metallic=saturate(surf.baseMetallic.w);
    float roughness=clamp(surf.roughCoat.x,0.04f,1.0f);
    float coatAmount=saturate(surf.roughCoat.y);
    float3 f0=lerp(float3(0.04f,0.04f,0.04f),base,metallic);
    float3 hit=WorldRayOrigin()+RayTCurrent()*WorldRayDirection();
    float epsilon=max(0.05f,RayTCurrent()*1.0e-4f);
    uint seed=rwRt2Seed(hit,PrimitiveIndex(),depth);
    float3 direct=0.0f,diffuse=0.0f,specular=0.0f;
    if(BeautyLight0.x<0.5f){
        // GPU alias table samples HDR luminance * exact lat-long cell dOmega.
        // Direction and p_light are solid-angle densities on the full sphere.
        float pdfLight=0.0f;
        float3 lightDir=rwRt2bSampleEnvironment(float4(
            rwRt2Random(seed^0x51ed270bu),rwRt2Random(seed^0xc1b2d9abu),
            rwRt2Random(seed^0xf8312623u),rwRt2Random(seed^0x478d5c79u)),pdfLight);
        float pdfBsdf=0.0f;
        float3 diffF,specF;
        float3 f=rwRt2BsdfSplit(n,v,lightDir,base,metallic,roughness,coatAmount,pdfBsdf,diffF,specF);
        float mis=depth<RW_RT2_MAX_DEPTH?
            rwRt2PowerWeight(pdfLight,pdfBsdf):1.0f;
        float visibility=rwShadowVisibility(hit,n,lightDir,epsilon);
        float3 energy=rwRt2Environment(lightDir)*max(0,dot(n,lightDir))*
            (mis/max(pdfLight,1.0e-12f))*visibility;
        direct=f*energy;
        if(depth==0u){diffuse+=diffF*energy;specular+=specF*energy;}
    }else{
        // The existing Studio LIGHTS rig uses authored, non-photometric
        // intensities. Do not claim its radiometric calibration here.
        float3 key=normalize(float3(-0.65f,-0.45f,1.2f));
        float3 fill=normalize(float3(0.8f,0.25f,0.65f));
        float3 rim=normalize(float3(0.15f,0.9f,0.75f));
        float3 dirs[3]={key,fill,rim};
        float3 energy[3]={float3(1.0f,0.96f,0.91f)*BeautyLight1.x,
            float3(0.76f,0.84f,1.0f)*BeautyLight1.y,
            float3(1,1,1)*BeautyLight1.z};
        [unroll]for(uint i=0;i<3u;++i){
            float3 dir=rwLightConeSample(dirs[i],0.04f,hit,(uint)CameraOrigin.w,
                                         17u+13u*i);
            float pdf=0.0f;
            float3 diffF,specF;
            float3 f=rwRt2BsdfSplit(n,v,dir,base,metallic,roughness,coatAmount,pdf,diffF,specF);
            float3 light=energy[i]*max(0,dot(n,dir))*rwShadowVisibility(hit,n,dir,epsilon);
            direct+=f*light;
            if(depth==0u){diffuse+=diffF*light;specular+=specF*light;}
        }
    }
    if(depth<RW_RT2_MAX_DEPTH){
        float specProbability=rwRt2SpecProbability(f0);
        float coatProbability=rwRt2bCoatProbability(coatAmount);
        float choice=rwRt2Random(seed^0x7b7d159cu);
        bool isCoat=choice<coatProbability;
        bool spec=choice<coatProbability+(1.0f-coatProbability)*specProbability;
        float2 u=float2(rwRt2Random(seed^0x3193e55cu),
                        rwRt2Random(seed^0x6a09e667u));
        float3 l=isCoat?rwRt2SampleVndf(n,v,0.0324f,u):
                 (spec?rwRt2SampleVndf(n,v,max(0.0016f,roughness*roughness),u):
                       rwRt2CosineHemisphere(n,u));
        float pdf=0.0f;
        float3 diffF,specF;
        float3 f=rwRt2BsdfSplit(n,v,l,base,metallic,roughness,coatAmount,pdf,diffF,specF);
        float nl=max(0.0f,dot(n,l));
        if(nl>1.0e-5f&&pdf>1.0e-9f){
            RayDesc nextRay;
            nextRay.Origin=hit+n*epsilon;
            nextRay.Direction=l;
            nextRay.TMin=epsilon*0.5f;nextRay.TMax=1.0e9f;
            HitPayload indirect;indirect.color=0.0f;indirect.rayDepth=depth+1u;
            TraceRay(Scene,RAY_FLAG_FORCE_OPAQUE,0xff,0,1,0,nextRay,indirect);
            float3 incoming=max(0.0f,indirect.color);
            if(BeautyLight0.x<0.5f && (indirect.rayDepth&RW_RT2_MISS_FLAG)!=0u){
                float pLight=rwRt2bEnvironmentPdf(l);
                incoming*=rwRt2PowerWeight(pdf,pLight);
            }
            float3 energy=incoming*(nl/pdf);
            direct+=energy*f;
            if(depth==0u){diffuse+=energy*diffF;specular+=energy*specF;}
        }
    }
    if(depth==0u){
        const uint2 pixel=DispatchRaysIndex().xy;
        bool motionValid=false;
        float2 mv=rwRt3bMotionPixels(hit,motionValid);
        const float viewZ=dot(hit-CameraOrigin.xyz,normalize(CameraForward.xyz));
        RW_RT3B_DiffuseRadianceHitT[pixel]=float4(max(0.0f,diffuse),RayTCurrent());
        RW_RT3B_SpecularRadianceHitT[pixel]=float4(max(0.0f,specular),RayTCurrent());
        RW_RT3B_NormalRoughness[pixel]=float4(n,roughness);
        RW_RT3B_ViewZ[pixel]=max(0.0f,viewZ);
        RW_RT3B_MotionVectors[pixel]=float4(mv,0.0f,motionValid?1.0f:0.0f);
        // Debug preview does NOT read the AOV UAV (no read-after-write hazard).
        // It writes Frame directly from the same values in the primary hit.
        uint qa=rwRt3bQaView();
        if(qa==1u)Frame[pixel]=float4(rwDisplayLinear(diffuse,BeautyLight0.y),1);
        if(qa==2u)Frame[pixel]=float4(rwDisplayLinear(specular,BeautyLight0.y),1);
        if(qa==3u)Frame[pixel]=float4(n*0.5f+0.5f,1);
        if(qa==4u)Frame[pixel]=float4(float3(saturate(viewZ/15.0f),saturate(viewZ/15.0f),saturate(viewZ/15.0f)),1);
        if(qa==5u)Frame[pixel]=float4(saturate(abs(mv)/16.0f),motionValid?0.2f:0.0f,1);
    }
    payload.color=max(0.0f,direct);
    payload.rayDepth=depth; // only true miss shaders set the high-bit marker
}
