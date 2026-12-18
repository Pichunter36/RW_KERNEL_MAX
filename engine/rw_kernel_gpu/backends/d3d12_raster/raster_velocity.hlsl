// RC61 / VS4-AA1C-B: optional jittered primary Beauty, velocity remains unjittered.
// No texture reads, no RW state. +X right/+Y down, currentPx - previousPx.
// Root b0: 56 DWORD, row-major matrices; same model->VP order as raster.hlsl.
cbuffer VelocityConstants : register(b0) {
    row_major float4x4 currentModel;
    row_major float4x4 currentViewProjection;
    row_major float4x4 previousMVP;
    float4 velocityInfo; // width, height, historyValid, unused
    float4 jitterInfo; // raster projection displacement px x/y; z=RT DLAA valid-motion policy
};
struct VertexInput { float3 position:POSITION; float3 normal:NORMAL; };
struct VelocityVertex {
    float4 position:SV_POSITION;
    float4 previousClip:TEXCOORD0;
};
VelocityVertex VSVelocity(VertexInput input){
    VelocityVertex outv;
    const float4 local=float4(input.position,1.0);
    const float4 world=mul(currentModel,local);
    outv.position=mul(currentViewProjection,world);
    outv.previousClip=mul(previousMVP,local);
    return outv;
}
// IEEE 754 binary16 max finite is deliberately outside valid motion range.
static const float RW_VELOCITY_INVALID=65504.0;
float2 rwInvalidVelocity(){
    // RT DLAA never transfers the internal sentinel to NVIDIA Streamline.
    return jitterInfo.z>0.5?float2(0.0,0.0):
        float2(RW_VELOCITY_INVALID,RW_VELOCITY_INVALID);
}
float2 rwVelocityAtSample(float2 currentRasterPx,float4 previousClip) {
    if(velocityInfo.z<0.5)return rwInvalidVelocity();
    const float4 prev=previousClip;
    if(!all(isfinite(prev))||prev.w<=1.0e-6)
        return rwInvalidVelocity();
    const float3 prevNDC=prev.xyz/prev.w;
    // Offscreen previous XY is a valid motion vector for DLAA; keep it.
    if((jitterInfo.z<=0.5&&any(abs(prevNDC.xy)>1.0))||prevNDC.z<0.0||prevNDC.z>1.0)
        return rwInvalidVelocity();
    const float2 previousPx=float2((prevNDC.x+1.0)*0.5*velocityInfo.x,
                                  (1.0-prevNDC.y)*0.5*velocityInfo.y);
    // SV_POSITION is on the rasterized jittered sample. Remove that current
    // offset so velocity remains current UNJITTERED minus previous UNJITTERED.
    // Previous MVP is the Gateway-accepted unjittered matrix from RC59.
    const float2 currentUnjitteredPx=currentRasterPx-jitterInfo.xy;
    const float2 velocity=currentUnjitteredPx-previousPx;
    if(!all(isfinite(velocity))||any(abs(velocity)>32752.0))
        return rwInvalidVelocity();
    return velocity;
}

float2 PSVelocity(VelocityVertex input):SV_TARGET0 {
    return rwVelocityAtSample(input.position.xy,input.previousClip);
}
// RC62: sample-frequency PS. The sample modifier forces previous-clip
// interpolation at the same 4x location tested by the primary MSAA depth.
struct VelocityMSAAInput {
    float4 position:SV_POSITION;
    sample float4 previousClip:TEXCOORD0;
};
float2 PSVelocityMSAA(VelocityMSAAInput input,uint sampleIndex:SV_SampleIndex):SV_TARGET0 {
    // SV_SampleIndex requests one invocation per covered sample, not a per-pixel
    // average that would mix foreground and silhouette coverage.
    return rwVelocityAtSample(input.position.xy,input.previousClip);
}
