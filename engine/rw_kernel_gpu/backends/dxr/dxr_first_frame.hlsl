// RW_KERNEL_GPU N1.2a — hardware DXR debug image, no editor dependencies.
// Screen-space ray generation uses canonical RW +Z-up world coordinates.
RaytracingAccelerationStructure Scene : register(t0);
RWTexture2D<float4> Frame : register(u0);
// Bound only for Native Beauty (u1); reference/debug path remains u0-only.
RWTexture2D<float4> LinearHDRAccum : register(u1);
cbuffer DebugCamera : register(b0) {
    float4 CameraOrigin;
    float4 CameraForward;
    float4 CameraRight;
    float4 CameraUp;
};
struct HitPayload { float3 color; uint rayDepth; };
[shader("raygeneration")]
void RW_DXR_RayGen() {
    uint2 pixel = DispatchRaysIndex().xy;
    float2 dimensions = float2(DispatchRaysDimensions().xy);
    // Sample 0 reproduces the accepted N1.2a reference image.
    // Later samples jitter primary rays deterministically (temporal AA).
    uint sampleIndex = (uint)CameraOrigin.w;
    uint seed = pixel.x * 1973u ^ pixel.y * 9277u ^ sampleIndex * 26699u ^ 0x9e3779b9u;
    seed ^= seed << 13; seed ^= seed >> 17; seed ^= seed << 5;
    float jx = (float(seed & 0x00ffffffu) / 16777216.0f) - 0.5f;
    seed ^= seed << 13; seed ^= seed >> 17; seed ^= seed << 5;
    float jy = (float(seed & 0x00ffffffu) / 16777216.0f) - 0.5f;
    float2 jitter = sampleIndex == 0 ? float2(0.0f, 0.0f) : float2(jx, jy);
    float2 p = ((float2(pixel) + 0.5f + jitter) / dimensions) * 2.0f - 1.0f;
    p.y = -p.y;
    RayDesc ray;
    bool ortho = CameraForward.w > 0.5f;
    ray.Origin = ortho ? CameraOrigin.xyz + p.x * CameraRight.xyz + p.y * CameraUp.xyz
                       : CameraOrigin.xyz;
    ray.Direction = ortho ? normalize(CameraForward.xyz)
                          : normalize(CameraForward.xyz + p.x * CameraRight.xyz + p.y * CameraUp.xyz);
    ray.TMin = 0.01f;
    ray.TMax = 1.0e9f;
    HitPayload payload;
    payload.color = float3(1.0f, 0.0f, 1.0f);
    payload.rayDepth = 0u;
    TraceRay(Scene, RAY_FLAG_NONE, 0xff, 0, 1, 0, ray, payload);
    Frame[pixel] = float4(payload.color, 1.0f);
}
[shader("miss")]
void RW_DXR_Miss(inout HitPayload payload) {
    payload.color = float3(0.055f, 0.070f, 0.095f);
}
[shader("closesthit")]
void RW_DXR_ClosestHit(inout HitPayload payload, in BuiltInTriangleIntersectionAttributes attributes) {
    float2 b = attributes.barycentrics;
    float3 barycentric = float3(1.0f - b.x - b.y, b.x, b.y);
    // Color proves a real triangle hit and barycentric interpolation from RT cores.
    payload.color = float3(0.12f, 0.12f, 0.12f) + barycentric * 0.82f;
}

// R6-RC19: production-facing preview appearance path. This is still a
// single-bounce raster-like PBR preview (not multibounce path tracing).
// t1: instance-indexed materials, t2: triangle-corner smooth normals,
// t3: offline-baked original Studio HDR environment (RGBA16F equirectangular).
// No editor-specific shader data or textures cross the native backend ABI.
struct RWBeautySurface {
    float4 baseMetallic;  // linear RGB + metallic
    float4 roughCoat;     // roughness, clearcoat, reserved, reserved
    uint normalStart;
    uint3 padding;
};
StructuredBuffer<RWBeautySurface> BeautySurfaces : register(t1);
StructuredBuffer<float4> BeautyNormals : register(t2);
ByteAddressBuffer StudioRadiance : register(t3);
cbuffer RWBeautyLights : register(b1) {
    float4 BeautyLight0; // mode (0=HDRI, 1=LIGHTS), exposure, environment, ambient
    float4 BeautyLight1; // key, fill, rim, reserved
};
static const float RW_PI = 3.14159265358979323846f;
static const uint RW_SPEC_WIDTH=256u, RW_SPEC_HEIGHT=128u, RW_SPEC_LEVELS=9u;
static const uint RW_DIFF_WIDTH=32u, RW_DIFF_HEIGHT=16u;
static const uint RW_DIFF_BYTE_OFFSET=349528u;

float3 rwHalfRGB(uint byteOffset) {
    uint2 h=StudioRadiance.Load2(byteOffset);
    return max(float3(f16tof32(h.x & 65535u), f16tof32(h.x >> 16u),
                      f16tof32(h.y & 65535u)),0.0f);
}
float3 rwStudioTexel(uint offset,uint w,uint h,int x,int y) {
    int wrapX=(x%int(w)+int(w))%int(w);
    uint safeY=uint(clamp(y,0,int(h)-1));
    return rwHalfRGB(offset+(safeY*w+uint(wrapX))*8u);
}
float3 rwStudioLevel(float3 dir,uint width,uint height,uint baseBytes) {
    float3 d=normalize(dir);
    float u=atan2(d.y,d.x)/(2.0f*RW_PI)+0.5f;
    float v=acos(clamp(d.z,-1.0f,1.0f))/RW_PI;
    // UV = pixel centers with continuous horizontal wrap; row 0 is +Z.
    float x=u*float(width)-0.5f, y=v*float(height)-0.5f;
    int ix=int(floor(x)), iy=int(floor(y));
    float fx=frac(x), fy=frac(y);
    float3 a=lerp(rwStudioTexel(baseBytes,width,height,ix,iy),
                  rwStudioTexel(baseBytes,width,height,ix+1,iy),fx);
    float3 b=lerp(rwStudioTexel(baseBytes,width,height,ix,iy+1),
                  rwStudioTexel(baseBytes,width,height,ix+1,iy+1),fx);
    return lerp(a,b,fy);
}
float3 rwStudioSpecMip(float3 dir,uint mip){
    uint w=RW_SPEC_WIDTH,h=RW_SPEC_HEIGHT,base=0u;
    [loop]for(uint i=0;i<mip;i++){
        base+=w*h*8u;w=max(1u,w/2u);h=max(1u,h/2u);
    }
    return rwStudioLevel(dir,w,h,base);
}
float3 rwStudioSpec(float3 dir,float roughness){
    float lod=saturate(roughness)*float(RW_SPEC_LEVELS-1u);
    uint lo=uint(floor(lod));
    uint hi=min(lo+1u,RW_SPEC_LEVELS-1u);
    return lerp(rwStudioSpecMip(dir,lo),rwStudioSpecMip(dir,hi),frac(lod));
}
float3 rwStudioDiffuse(float3 dir){
    return rwStudioLevel(dir,RW_DIFF_WIDTH,RW_DIFF_HEIGHT,RW_DIFF_BYTE_OFFSET);
}
float3 rwFresnel(float cosTheta,float3 f0){
    return f0+(1.0f-f0)*pow(1.0f-saturate(cosTheta),5.0f);
}
float rwSmithG(float nDotV,float nDotL,float roughness){
    float r=roughness+1.0f;
    float k=(r*r)/8.0f;
    float gv=nDotV/max(1.0e-5f,nDotV*(1.0f-k)+k);
    float gl=nDotL/max(1.0e-5f,nDotL*(1.0f-k)+k);
    return gv*gl;
}
float3 rwDirectBRDF(float3 n,float3 v,float3 l,float3 base,float3 f0,
                    float metallic,float roughness,float3 radiance){
    float nDotL=saturate(dot(n,l)),nDotV=saturate(dot(n,v));
    if(nDotL<=0.0f||nDotV<=0.0f)return 0.0f;
    float3 h=normalize(v+l);
    float nDotH=saturate(dot(n,h)),vDotH=saturate(dot(v,h));
    float a=roughness*roughness,a2=a*a;
    float denom=nDotH*nDotH*(a2-1.0f)+1.0f;
    float D=a2/(RW_PI*denom*denom+1.0e-6f);
    float G=rwSmithG(nDotV,nDotL,roughness);
    float3 F=rwFresnel(vDotH,f0);
    float3 spec=(D*G*F)/max(1.0e-4f,4.0f*nDotV*nDotL);
    float3 diffuse=(1.0f-F)*(1.0f-metallic)*base/RW_PI;
    return (diffuse+spec)*radiance*nDotL;
}
float3 rwDisplayLinear(float3 linearColor,float exposure){
    float3 c=max(linearColor*exposure,0.0f);
    // ACES fitted approximation followed by sRGB output transfer.
    c=saturate((c*(2.51f*c+0.03f))/(c*(2.43f*c+0.59f)+0.14f));
    float3 low=c*12.92f;
    float3 high=1.055f*pow(max(c,0.0f),1.0f/2.4f)-0.055f;
    return saturate(lerp(low,high,step(0.0031308f,c)));
}
// R7-RC9: independent DXR light-transport helpers. Native Beauty v2 only;
// the accepted v1 primary-hit appearance path is unchanged.
uint rwHash(uint value){
    value^=value>>16u;value*=0x7feb352du;
    value^=value>>15u;value*=0x846ca68bu;
    return value^(value>>16u);
}
float rwUnitHash(uint value){return float(rwHash(value)&0x00ffffffu)/16777216.0f;}
float3 rwLightConeSample(float3 center,float angularRadius,float3 position,uint sampleIndex,uint salt){
    if(sampleIndex==0u||angularRadius<=0.0f)return center;
    uint seed=asuint(position.x)^(asuint(position.y)*0x9e3779b9u)^
        (asuint(position.z)*0x85ebca6bu)^(sampleIndex*0xc2b2ae35u)^salt;
    float radius=sqrt(rwUnitHash(seed))*angularRadius;
    float angle=6.28318530718f*rwUnitHash(seed^0x68bc21ebu);
    float3 axis=abs(center.z)>0.9f?float3(0,1,0):float3(0,0,1);
    float3 tangent=normalize(cross(axis,center));
    float3 bitangent=cross(center,tangent);
    return normalize(center+radius*(cos(angle)*tangent+sin(angle)*bitangent));
}
// Shadow rays stop at the first opaque hit. The closest-hit shader is skipped:
// our payload retains -1 on occlusion; a miss is assigned nonnegative radiance
// by the existing beauty miss shader. No additional SBT record is required.
float rwShadowVisibility(float3 p,float3 n,float3 lightDir,float rayEpsilon){
    if(dot(n,lightDir)<=0.0f)return 0.0f;
    RayDesc shadow;
    shadow.Origin=p+n*rayEpsilon;
    shadow.Direction=lightDir;
    shadow.TMin=rayEpsilon*0.5f;
    shadow.TMax=1.0e9f;
    HitPayload blocked;
    blocked.color=float3(-1.0f,-1.0f,-1.0f);
    blocked.rayDepth=2u;
#ifdef RW_RT3C2B
    if(rwRtOpticalEnabled()){
        blocked.rayDepth=RW_OPT_SHADOW;
        TraceRay(Scene,RAY_FLAG_ACCEPT_FIRST_HIT_AND_END_SEARCH |
            RAY_FLAG_SKIP_CLOSEST_HIT_SHADER | RAY_FLAG_FORCE_NON_OPAQUE,
            0xff,0,1,0,shadow,blocked);
        return blocked.color.x>=0.0f?1.0f:0.0f;
    }
#endif
    TraceRay(Scene,RAY_FLAG_ACCEPT_FIRST_HIT_AND_END_SEARCH |
        RAY_FLAG_SKIP_CLOSEST_HIT_SHADER | RAY_FLAG_FORCE_OPAQUE,
        0xff,0,1,0,shadow,blocked);
    return blocked.color.x>=0.0f?1.0f:0.0f;
}
float3 rwObjectReflection(float3 p,float3 n,float3 direction,float rayEpsilon){
    RayDesc reflected;
    reflected.Origin=p+n*rayEpsilon;
    reflected.Direction=direction;
    reflected.TMin=rayEpsilon*0.5f;
    reflected.TMax=1.0e9f;
    HitPayload secondary;
    secondary.color=0.0f;
    secondary.rayDepth=1u;
    TraceRay(Scene,RAY_FLAG_FORCE_OPAQUE,0xff,0,1,0,reflected,secondary);
    return max(secondary.color,0.0f);
}
[shader("raygeneration")]
void RW_DXR_RayGen_Beauty() {
    uint2 pixel=DispatchRaysIndex().xy;
    float2 dimensions=float2(DispatchRaysDimensions().xy);
    uint sampleIndex=(uint)CameraOrigin.w;
    uint seed=pixel.x*1973u ^ pixel.y*9277u ^ sampleIndex*26699u ^ 0x9e3779b9u;
    seed^=seed<<13;seed^=seed>>17;seed^=seed<<5;
    float jx=float(seed&0x00ffffffu)/16777216.0f-0.5f;
    seed^=seed<<13;seed^=seed>>17;seed^=seed<<5;
    float jy=float(seed&0x00ffffffu)/16777216.0f-0.5f;
    float2 jitter=sampleIndex==0u?float2(0.0f,0.0f):float2(jx,jy);
    float2 p=((float2(pixel)+0.5f+jitter)/dimensions)*2.0f-1.0f;
    p.y=-p.y;
    RayDesc ray;
    bool ortho=CameraForward.w>0.5f;
    ray.Origin=ortho?CameraOrigin.xyz+p.x*CameraRight.xyz+p.y*CameraUp.xyz:CameraOrigin.xyz;
    ray.Direction=ortho?normalize(CameraForward.xyz):
        normalize(CameraForward.xyz+p.x*CameraRight.xyz+p.y*CameraUp.xyz);
    ray.TMin=0.01f;ray.TMax=1.0e9f;
    HitPayload payload;payload.color=0.0f;payload.rayDepth=0u;
    TraceRay(Scene,RAY_FLAG_NONE,0xff,0,1,0,ray,payload);
    // Scene-linear HDR running mean, never gamma/ACES/8-bit byte averaging.
    // The camera/appearance/history epoch restarts at sampleIndex == 0.
    if(CameraUp.w>0.5f){
        float3 prior=0.0f;
        if(sampleIndex>0u)prior=LinearHDRAccum[pixel].xyz;
        float count=float(sampleIndex+1u);
        float3 average=prior+(payload.color-prior)/count;
        LinearHDRAccum[pixel]=float4(average,1.0f);
        // In a multi-sample GPU batch, intermediate samples stay GPU-resident.
        // Only the terminal DispatchRays writes the SDR presentation texture.
        if(CameraRight.w>0.5f)
            Frame[pixel]=float4(rwDisplayLinear(average,BeautyLight0.y),1.0f);
    }else{
        // Legacy v1 callers still receive a fresh standalone sample.
        Frame[pixel]=float4(rwDisplayLinear(payload.color,BeautyLight0.y),1.0f);
    }
}
[shader("miss")]
void RW_DXR_Miss_Beauty(inout HitPayload payload){
    if(BeautyLight0.x<0.5f)payload.color=rwStudioSpec(WorldRayDirection(),0.0f)*BeautyLight0.z;
    else payload.color=float3(0.04f,0.048f,0.057f);
}
[shader("closesthit")]
void RW_DXR_ClosestHit_Beauty(inout HitPayload payload,
                             in BuiltInTriangleIntersectionAttributes attributes){
    const RWBeautySurface surf=BeautySurfaces[InstanceID()];
    float3 bary=float3(1.0f-attributes.barycentrics.x-attributes.barycentrics.y,
                       attributes.barycentrics.x,attributes.barycentrics.y);
    uint index=surf.normalStart+PrimitiveIndex()*3u;
    float3 localN=normalize(BeautyNormals[index].xyz*bary.x+
            BeautyNormals[index+1u].xyz*bary.y+BeautyNormals[index+2u].xyz*bary.z);
    // Inverse-transpose keeps smooth normals correct under nonuniform scaling.
    float3 n=normalize(mul(localN,(float3x3)WorldToObject3x4()));
    float3 v=normalize(-WorldRayDirection());
    if(dot(n,v)<0.0f)n=-n;
    const float metallic=saturate(surf.baseMetallic.w);
    const float rough=clamp(surf.roughCoat.x,0.04f,1.0f);
    const float coat=saturate(surf.roughCoat.y);
    const float3 base=max(surf.baseMetallic.xyz,0.0f);
    const float3 f0=lerp(float3(0.04f,0.04f,0.04f),base,metallic);
    const bool advanced=(CameraUp.w>0.5f && payload.rayDepth==0u);
    float3 color=0.0f;
    float3 reflected=reflect(-v,n);
    float3 F=rwFresnel(saturate(dot(n,v)),f0);
    if(BeautyLight0.x<0.5f){
        float3 diffuse=rwStudioDiffuse(n)*base*(1.0f-metallic)*(1.0f-F);
        float3 specular=rwStudioSpec(reflected,rough)*F;
        color=(diffuse+specular+coat*0.16f*rwStudioSpec(reflected,0.12f))*BeautyLight0.z;
    }else{
        // Legacy v1 preserves the accepted camera-relative studio rig.
        // v2 uses world-fixed directions, so the lighting does not orbit with camera.
        float3 key=normalize(-CameraForward.xyz+normalize(CameraUp.xyz)*1.1f+normalize(CameraRight.xyz)*0.45f);
        float3 fill=normalize(-CameraForward.xyz+normalize(CameraUp.xyz)*0.35f-normalize(CameraRight.xyz)*1.2f);
        float3 rim=normalize(CameraForward.xyz+normalize(CameraUp.xyz)*0.85f+normalize(CameraRight.xyz)*0.25f);
        if(CameraUp.w>0.5f){
            key=normalize(float3(-0.65f,-0.45f,1.2f));
            fill=normalize(float3(0.8f,0.25f,0.65f));
            rim=normalize(float3(0.15f,0.9f,0.75f));
        }
        float keyVisibility=1.0f,fillVisibility=1.0f,rimVisibility=1.0f;
        if(advanced){
            float3 hitPosition=WorldRayOrigin()+WorldRayDirection()*RayTCurrent();
            // World units are millimetres. Scale the bias with travel distance
            // while retaining a minimum to avoid precision-dependent shadow acne.
            float epsilon=max(0.05f,RayTCurrent()*1.0e-4f);
            uint sampleIndex=(uint)CameraOrigin.w;
            key=rwLightConeSample(key,0.042f,hitPosition,sampleIndex,17u);
            fill=rwLightConeSample(fill,0.080f,hitPosition,sampleIndex,29u);
            rim=rwLightConeSample(rim,0.060f,hitPosition,sampleIndex,43u);
            keyVisibility=rwShadowVisibility(hitPosition,n,key,epsilon);
            fillVisibility=rwShadowVisibility(hitPosition,n,fill,epsilon);
            rimVisibility=rwShadowVisibility(hitPosition,n,rim,epsilon);
        }
        color=base*(1.0f-metallic)*BeautyLight0.w*0.22f;
        color+=rwDirectBRDF(n,v,key,base,f0,metallic,rough,
            float3(1.0f,0.96f,0.91f)*BeautyLight1.x)*keyVisibility;
        color+=rwDirectBRDF(n,v,fill,base,f0,metallic,rough,
            float3(0.76f,0.84f,1.0f)*BeautyLight1.y)*fillVisibility;
        color+=rwDirectBRDF(n,v,rim,base,f0,metallic,rough,
            float3(1.0f,1.0f,1.0f)*BeautyLight1.z)*rimVisibility;
        color+=coat*0.08f*rwDirectBRDF(n,v,key,float3(1.0f,1.0f,1.0f),
            float3(0.04f,0.04f,0.04f),0.0f,0.13f,
            float3(BeautyLight1.x,BeautyLight1.x,BeautyLight1.x))*keyVisibility;
    }
    // One bounded glossy reflection ray, only on primary v2 surfaces. At depth
    // one the hit shader evaluates direct environment/PBR without further rays:
    // the DXR stack is strictly capped at two (primary + shadow OR reflection).
    if(advanced && rough<0.38f && dot(reflected,n)>0.001f){
        float3 hitPosition=WorldRayOrigin()+WorldRayDirection()*RayTCurrent();
        float epsilon=max(0.05f,RayTCurrent()*1.0e-4f);
        float3 reflectedRadiance=rwObjectReflection(hitPosition,n,normalize(reflected),epsilon);
        float blend=saturate((0.38f-rough)/0.34f);
        if(BeautyLight0.x<0.5f){
            // Replace the corresponding HDRI specular term rather than double-count.
            float3 original=rwStudioSpec(reflected,rough)*F*BeautyLight0.z;
            color+=blend*(F*reflectedRadiance-original);
        }else{
            // In studio-lights mode existing direct highlights are retained.
            color+=blend*F*reflectedRadiance;
        }
    }
    payload.color=max(color,0.0f);
}
