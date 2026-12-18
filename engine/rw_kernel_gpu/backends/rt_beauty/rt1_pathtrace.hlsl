// RC83-RT1A: OFFLINE/standalone experimental DXR proof for RW_KERNEL_GPU.
// Imports the established GPU material + HDR ABI. Never shipped as the
// default BEAUTY pipeline. No editor/geometry kernel assumptions.
#include "../dxr/dxr_first_frame.hlsl"

// Reuse the existing 16-byte HitPayload so the accepted D3D12 shader table,
// global root signature and native beauty resources remain unmodified.
// This first proof uses a bounded cosine-hemisphere / glossy mixture. It is
// NOT yet MIS/GGX-VNDF/NRD quality; RT2 owns those physical-quality gates.
float rwRtRandom(uint seed) {
    return float(rwHash(seed) & 0x00ffffffu) * (1.0f / 16777216.0f);
}
float3 rwRtCosineDirection(float3 normal,uint seed) {
    float u1=rwRtRandom(seed);
    float u2=rwRtRandom(seed^0x68bc21ebu);
    float phi=2.0f*RW_PI*u1;
    float radius=sqrt(u2);
    float z=sqrt(max(0.0f,1.0f-u2));
    float3 basis=abs(normal.z)<0.9f?float3(0,0,1):float3(0,1,0);
    float3 tangent=normalize(cross(basis,normal));
    float3 bitangent=cross(normal,tangent);
    return normalize(tangent*(radius*cos(phi))+bitangent*(radius*sin(phi))+normal*z);
}

[shader("raygeneration")]
void RW_RT_RayGen() {
    uint2 pixel=DispatchRaysIndex().xy;
    float2 extent=float2(DispatchRaysDimensions().xy);
    uint sampleIndex=(uint)CameraOrigin.w;
    uint seed=rwHash(pixel.x*1973u ^ pixel.y*9277u ^ sampleIndex*26699u);
    float2 jitter=(sampleIndex==0u)?float2(0.0f,0.0f):
        float2(rwRtRandom(seed),rwRtRandom(seed^0xa511e9b3u))-0.5f;
    float2 ndc=(float2(pixel)+0.5f+jitter)/extent*2.0f-1.0f;
    ndc.y=-ndc.y;
    bool ortho=CameraForward.w>0.5f;
    RayDesc ray;
    ray.Origin=ortho?CameraOrigin.xyz+ndc.x*CameraRight.xyz+ndc.y*CameraUp.xyz:
                     CameraOrigin.xyz;
    ray.Direction=ortho?normalize(CameraForward.xyz):
                        normalize(CameraForward.xyz+ndc.x*CameraRight.xyz+ndc.y*CameraUp.xyz);
    ray.TMin=0.01f;ray.TMax=1.0e9f; // canonical native scene units: millimetres
    HitPayload payload;
    payload.color=0.0f;payload.rayDepth=0u;
    TraceRay(Scene,RAY_FLAG_FORCE_OPAQUE,0xff,0,1,0,ray,payload);
    float3 radiance=max(payload.color,0.0f);
    // Shared native HDR accumulation; no host readback between samples.
    if(CameraUp.w>0.5f){
        float3 previous=sampleIndex>0u?LinearHDRAccum[pixel].xyz:0.0f;
        float3 mean=previous+(radiance-previous)/float(sampleIndex+1u);
        LinearHDRAccum[pixel]=float4(mean,1.0f);
        if(CameraRight.w>0.5f){
            Frame[pixel]=float4(rwDisplayLinear(mean,BeautyLight0.y),1.0f);
        }
    } else {
        Frame[pixel]=float4(rwDisplayLinear(radiance,BeautyLight0.y),1.0f);
    }
}

[shader("miss")]
void RW_RT_Miss(inout HitPayload payload) {
    // A true ray miss, including from offscreen secondary bounces.
    payload.color=BeautyLight0.x<0.5f?
        rwStudioSpec(WorldRayDirection(),0.0f)*BeautyLight0.z:
        float3(0.04f,0.048f,0.057f);
}

[shader("closesthit")]
void RW_RT_ClosestHit(inout HitPayload payload,
                      in BuiltInTriangleIntersectionAttributes attributes) {
    RWBeautySurface surf=BeautySurfaces[InstanceID()];
    float3 bary=float3(1.0f-attributes.barycentrics.x-attributes.barycentrics.y,
                       attributes.barycentrics.x,attributes.barycentrics.y);
    uint normalOffset=surf.normalStart+PrimitiveIndex()*3u;
    float3 localNormal=normalize(BeautyNormals[normalOffset].xyz*bary.x+
        BeautyNormals[normalOffset+1u].xyz*bary.y+
        BeautyNormals[normalOffset+2u].xyz*bary.z);
    float3 normal=normalize(mul(localNormal,(float3x3)WorldToObject3x4()));
    float3 view=normalize(-WorldRayDirection());
    if(dot(normal,view)<0.0f)normal=-normal;
    float3 base=max(surf.baseMetallic.xyz,0.0f);
    float metallic=saturate(surf.baseMetallic.w);
    float roughness=clamp(surf.roughCoat.x,0.04f,1.0f);
    float3 f0=lerp(float3(0.04f,0.04f,0.04f),base,metallic);
    float3 fresnel=rwFresnel(saturate(dot(normal,view)),f0);
    float3 hit=WorldRayOrigin()+RayTCurrent()*WorldRayDirection();
    float epsilon=max(0.05f,RayTCurrent()*1.0e-4f);

    // First-stage bounded direct evaluation and real visibility rays.
    float3 direct=0.0f;
    if(BeautyLight0.x<0.5f){
        direct=rwStudioDiffuse(normal)*base*(1.0f-metallic)*BeautyLight0.z;
    }else{
        float3 key=normalize(float3(-0.65f,-0.45f,1.2f));
        float3 fill=normalize(float3(0.8f,0.25f,0.65f));
        float3 rim=normalize(float3(0.15f,0.9f,0.75f));
        direct=base*(1.0f-metallic)*BeautyLight0.w*0.22f;
        direct+=rwDirectBRDF(normal,view,key,base,f0,metallic,roughness,
            float3(1,0.96f,0.91f)*BeautyLight1.x)*rwShadowVisibility(hit,normal,key,epsilon);
        direct+=rwDirectBRDF(normal,view,fill,base,f0,metallic,roughness,
            float3(0.76f,0.84f,1)*BeautyLight1.y)*rwShadowVisibility(hit,normal,fill,epsilon);
        direct+=rwDirectBRDF(normal,view,rim,base,f0,metallic,roughness,
            float3(1,1,1)*BeautyLight1.z)*rwShadowVisibility(hit,normal,rim,epsilon);
    }
    // Two additional indirect segments: primary -> bounce1 -> bounce2.
    // RT2 replaces the approximate glossy sampling with exact GGX/MIS.
    if(payload.rayDepth<2u){
        uint seed=rwHash(asuint(hit.x)^(asuint(hit.y)*0x9e3779b9u)^
            (asuint(hit.z)*0x85ebca6bu)^((uint)CameraOrigin.w*0xc2b2ae35u)^
            (payload.rayDepth*0x27d4eb2fu)^PrimitiveIndex());
        float3 cosine=rwRtCosineDirection(normal,seed);
        float specProbability=clamp(0.15f+0.55f*metallic,0.1f,0.7f);
        bool glossy=rwRtRandom(seed^0xa341316cu)<specProbability;
        float3 direction=cosine;
        float3 weight=base*(1.0f-metallic)/max(0.01f,1.0f-specProbability);
        if(glossy){
            float3 mirror=reflect(-view,normal);
            direction=normalize(mirror+roughness*roughness*cosine);
            weight=fresnel/max(0.01f,specProbability);
        }
        if(dot(direction,normal)>0.001f){
            RayDesc secondary;
            secondary.Origin=hit+normal*epsilon;
            secondary.Direction=direction;
            secondary.TMin=epsilon*0.5f;
            secondary.TMax=1.0e9f;
            HitPayload indirect;
            indirect.color=0.0f;
            indirect.rayDepth=payload.rayDepth+1u;
            TraceRay(Scene,RAY_FLAG_FORCE_OPAQUE,0xff,0,1,0,secondary,indirect);
            direct+=weight*max(indirect.color,0.0f);
        }
    }
    payload.color=max(direct,0.0f);
}
