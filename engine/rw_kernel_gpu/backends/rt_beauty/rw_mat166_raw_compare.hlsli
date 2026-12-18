// S166: presentation-only same-dispatch RAW107 comparison. No vendor calls.
// Four panels use identical source coordinates; no tone-mapped subtraction.
uint2 rwMat166Quadrant(uint2 pixel,uint2 extent){
    const uint2 split=(extent+1u)/2u;
    return uint2(pixel.x>=split.x?1u:0u,pixel.y>=split.y?1u:0u);
}
int2 rwMat166Source(uint2 pixel,uint2 extent,uint2 sourceExtent,uint2 quadrant){
    const uint2 split=(extent+1u)/2u;
    const uint2 origin=quadrant*split;
    const uint2 size=uint2(quadrant.x!=0u?extent.x-origin.x:split.x,
                           quadrant.y!=0u?extent.y-origin.y:split.y);
    const float2 uv=(float2(pixel-origin)+0.5f)/float2(max(size,uint2(1u,1u)));
    return clamp(int2(uv*float2(sourceExtent)),int2(0,0),int2(sourceExtent)-1);
}
float3 rwMat166Error(float3 physical,float3 reconstructed){
    const float3 delta=abs(physical-reconstructed);
    const float error=max(delta.x,max(delta.y,delta.z));
    const float reference=max(0.01f,max(physical.x,max(physical.y,physical.z)));
    // R=relative error / 10%; G=absolute linear HDR error / 0.1.
    return float3(saturate(10.0f*error/reference),saturate(10.0f*error),0.0f);
}
float3 rwMat166Mask(float2 cov,uint instance,bool invalidDepth){
    if(instance==0xffffffffu || invalidDepth)return float3(0.0f,0.0f,0.65f);
    if((cov.x>0.000001f && cov.x<0.999999f)||cov.y<0.999999f)return float3(0.75f,0.45f,0.0f);
    return float3(0.0f,0.55f,0.0f);
}
