// RW_KERNEL_GPU RR-1B — independent per-frame RT primary-hit guide pack.
// Active RR backend only. NO Streamline evaluation in this producer.
// No neighbor sampling, no NRD input mutation, no DXR root signature changes.
// All inputs are written by the SAME RT3C2B primary dispatch. Unit = RW world mm.
#include "../shared/rw_opaque_coat.hlsli"
struct RWBeautySurface {
    float4 baseMetallic;
    float4 roughCoat;
    uint normalStart;
    uint3 padding;
};
Texture2D<float4> SourceShading : register(t0); // xyz shading normal, w linear roughness
Texture2D<float4> SourceGeometry : register(t1); // xyz geometric normal, w ViewZ in world mm
Texture2D<uint> SourceIdentity : register(t2); // 0xffffffff = sky / no primary hit
Texture2D<float2> SourceHitDistance : register(t3); // spec in .y, world mm
Texture2D<float4> SourceMotion : register(t4); // prev-current pixel xy, validity .w
Texture2D<float4> SourceNoisyHDR : register(t5); // DXR current one-frame linear radiance
StructuredBuffer<RWBeautySurface> SourceMaterials : register(t6); // instance indexed, stride 48
Texture2D<float4> SourcePrimaryMaterial : register(t7); // tag 0: base RGB / metalness; tag 1: diffuse guide / guide roughness
Texture2D<float4> SourcePrimaryCoat : register(t8); // tag 0: coat weight/roughness/F0; tag 1: specular guide RGB
RWTexture2D<float4> OutDiffuseAlbedo : register(u0);
RWTexture2D<float4> OutSpecularAlbedo : register(u1);
RWTexture2D<float4> OutNormalRoughness : register(u2);
RWTexture2D<float> OutLinearDepth : register(u3);
RWTexture2D<float2> OutMotion : register(u4); // CURRENT-PREVIOUS px (matches signed SL adapter)
RWTexture2D<float> OutSpecularHitT : register(u5);
RWTexture2D<uint> OutValidity : register(u6); // DEBUG ONLY, never tag as a DLSS input
cbuffer RR1B : register(b0) {
    float4 ExtentHistoryOrtho; // width, height, history valid, ortho
    float4 CurrentJitter; // xy sample offset in source pixels, zw positive camera near/far mm
    float4 CameraOrigin;
    float4 CameraForward;
    float4 CameraRight;
    float4 CameraUp;
    float3 PreviousCameraOrigin;
    uint MaterialCount; // explicit CPU-validated count, c6.w
    column_major float4x4 PreviousWorldToClip;
};
// NVIDIA DLSS RR guide: specular albedo approximates the directional integral
// of the GGX BRDF; raw Fresnel F0 and NRD demodulation factors are NOT RR albedo.
// Matrix polynomial from NVIDIA Streamline ProgrammingGuideDLSS_RR §4.2.1.
#include "rw_rr_opaque_guide.hlsli"
float3 rr1bRayDirection(uint2 pixel,float2 extent){
    float2 ndc=(float2(pixel)+0.5f+CurrentJitter.xy)/extent*2.0f-1.0f;
    ndc.y=-ndc.y;
    if(ExtentHistoryOrtho.w>0.5f)return normalize(CameraForward.xyz);
    return normalize(CameraForward.xyz+ndc.x*CameraRight.xyz+ndc.y*CameraUp.xyz);
}
float2 rr1bSkyMotion(uint2 pixel,float2 extent){
    // Sky/HDRI is infinitely far away: translation must not move it.
    // Anchor at the PREVIOUS camera, project only the current world direction.
    // Normalization of clip (perspective) removes this arbitrary large distance.
    const float3 ray=rr1bRayDirection(pixel,extent);
    const float4 clip=mul(PreviousWorldToClip,
        float4(PreviousCameraOrigin.xyz+ray*1000000.0f,1.0f));
    if(!all(isfinite(clip))||clip.w<=1.0e-6f)return 0.0f;
    const float2 previous=(clip.xy/clip.w*float2(0.5f,-0.5f)+0.5f)*extent;
    const float2 current=float2(pixel)+0.5f+CurrentJitter.xy;
    // Existing Streamline adapter uses a NEGATIVE normalized mvecScale.
    return current-previous;
}
[numthreads(8,8,1)]
void main(uint3 thread : SV_DispatchThreadID){
    const uint2 pixel=thread.xy;
    const uint2 size=uint2(ExtentHistoryOrtho.xy);
    if(any(pixel>=size))return;
    // Defaults include every miss: never leave old material or motion in sky.
    OutDiffuseAlbedo[pixel]=0.0f;
    OutSpecularAlbedo[pixel]=0.0f;
    OutNormalRoughness[pixel]=0.0f;
    // Miss has no primary hit: finite far-plane depth, not a surface at the eye.
    OutLinearDepth[pixel]=CurrentJitter.w;
    OutMotion[pixel]=0.0f;
    OutSpecularHitT[pixel]=0.0f;
    OutValidity[pixel]=0u;
    const uint id=SourceIdentity[pixel];
    const float3 noisy=SourceNoisyHDR[pixel].rgb;
    if(!all(isfinite(noisy))){OutValidity[pixel]=32u;return;}
    if(id==0xffffffffu){
        OutValidity[pixel]=4u; // sky, independently of motion history
        if(ExtentHistoryOrtho.z>0.5f && ExtentHistoryOrtho.w<0.5f){
            const float2 m=rr1bSkyMotion(pixel,float2(size));
            if(all(isfinite(m))){OutMotion[pixel]=m;OutValidity[pixel]=4u|2u;}
        }
        return;
    }
    // Never query size from a root SRV. t6 is bounded and count is explicit.
    if(id>=MaterialCount){OutValidity[pixel]=16u;return;}
    const float4 nr=SourceShading[pixel];
    const float4 geom=SourceGeometry[pixel];
    const RWBeautySurface surface=SourceMaterials[id];
    const float roughness=clamp(nr.w,0.04f,1.0f);
    const float len2=dot(nr.xyz,nr.xyz);
    if(!all(isfinite(nr))||len2<0.25f){OutValidity[pixel]=64u;return;}
    if(!isfinite(geom.w)||geom.w<=0.0f){OutValidity[pixel]=128u;return;}
    if(!all(isfinite(surface.baseMetallic))){OutValidity[pixel]=512u;return;}
    const float3 n=nr.xyz*rsqrt(max(len2,1.0e-6f));
    const float4 evaluated=SourcePrimaryMaterial[pixel];
    if(!all(isfinite(evaluated))){OutValidity[pixel]=512u;return;}
    const float3 base=saturate(evaluated.rgb);
    const float metal=saturate(evaluated.a);
    const float3 f0=lerp(float3(0.04f,0.04f,0.04f),base,metal);
    const float3 view=-rr1bRayDirection(pixel,float2(size));
    float3 diffuse=base*(1.0f-metal);
    float3 spec=rr1bIntegratedSpecular(f0,roughness,dot(n,view));
    const float4 coatState=SourcePrimaryCoat[pixel];
    if(!all(isfinite(coatState))||(coatState.w!=0.0f&&coatState.w!=1.0f)){OutValidity[pixel]=512u;return;}
    if(coatState.w==0.0f&&(coatState.y<0.04f||coatState.y>1.0f||coatState.z<0.0f||coatState.z>1.0f)){OutValidity[pixel]=512u;return;}
    if(coatState.w==1.0f&&(any(coatState.rgb<0.0f)||any(coatState.rgb>1.0f)||any(evaluated.rgb<0.0f)||any(evaluated.rgb>1.0f)||evaluated.w<0.04f||evaluated.w>1.0f)){OutValidity[pixel]=512u;return;}
    const float coat=saturate(coatState.x);RW_OpaqueCoat coatParams=rwLegacyCoat();coatParams.roughness=coatState.y;coatParams.f0=coatState.z;
    float guideRoughness=roughness;
    if(coatState.w==1.0f){diffuse=evaluated.rgb;spec=coatState.rgb;guideRoughness=evaluated.w;}
    else if(coat>0.0f&&coatParams.f0>0.0f){
        // S170 candidate: separate directional GGX integrals, approximate
        // base transmission by view Fresnel and cosine-weighted light Fresnel.
        // Keep physical BSDF and paired specular hitT untouched.
        const float nv=saturate(abs(dot(n,view)));
        const float fresnelV=rwCoatFresnel(nv,coatParams);
        const float attenuation=(1.0f-coat*fresnelV)*(1.0f-coat*rwCoatMeanFresnel(coatParams));
        const float3 baseSpec=attenuation*spec;
        const float3 coatSpec=coat*rr1bIntegratedSpecular(coatParams.f0.xxx,rwCoatRoughness(coatParams),nv);
        const float baseWeight=dot(baseSpec,float3(0.2126f,0.7152f,0.0722f));
        const float coatEnergy=dot(coatSpec,float3(0.2126f,0.7152f,0.0722f));
        guideRoughness=sqrt(lerp(roughness*roughness,rwCoatAlpha(coatParams),saturate(coatEnergy/max(1.0e-8f,baseWeight+coatEnergy))));
        diffuse=saturate(attenuation*diffuse);
        spec=saturate(baseSpec+coatSpec);
    }
    OutDiffuseAlbedo[pixel]=float4(diffuse,1.0f);
    OutSpecularAlbedo[pixel]=float4(spec,1.0f);
    OutNormalRoughness[pixel]=float4(n,guideRoughness);
    // Ortho ray origin is on the near plane; SDK ViewZ is measured from camera origin.
    OutLinearDepth[pixel]=geom.w+(ExtentHistoryOrtho.w>0.5f?CurrentJitter.z:0.0f);
    const float specT=SourceHitDistance[pixel].y;
    if(isfinite(specT)&&specT>0.0f){
        OutSpecularHitT[pixel]=specT; // world distance from spec ray origin in mm
    }
    uint flags=1u; // valid primary-hit guide
    const float4 motion=SourceMotion[pixel];
    if(ExtentHistoryOrtho.z>0.5f && motion.w>0.5f && all(isfinite(motion.xy))){
        OutMotion[pixel]=-motion.xy; // RT internal prev-current -> SL adapter current-prev
        flags|=2u;
    }else if(ExtentHistoryOrtho.z>0.5f){flags|=256u;}
    if(specT>0.0f&&isfinite(specT))flags|=8u;
    OutValidity[pixel]=flags;
}
