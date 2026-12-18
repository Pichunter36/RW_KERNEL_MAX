// RW_KERNEL_GPU RT_AA_0A — interactive-only silhouette reconstruction.
// Independent AFTER RTX/RELAX compositing, BEFORE raster CAD overlays.
// No raster MSAA, no temporal jitter/history, no NRD input/opacity changes.
Texture2D<float4> InputComposed : register(t0);
Texture2D<uint> InputInstance : register(t1);
Texture2D<float4> InputGeometry : register(t2); // w: current ViewZ (mm)
RWTexture2D<float4> OutputAA : register(u0);
cbuffer Extent : register(b0) { uint Width; uint Height; };
static const uint kMiss = 0xffffffffu;
int2 ClampAt(int2 p){ return clamp(p,int2(0,0),int2(int(Width)-1,int(Height)-1)); }
float3 Decode(float3 c){ return pow(saturate(c),float3(2.2f,2.2f,2.2f)); }
float3 Encode(float3 c){ return pow(saturate(c),float3(1.0f/2.2f,1.0f/2.2f,1.0f/2.2f)); }
[numthreads(8,8,1)]
void main(uint3 dispatchId:SV_DispatchThreadID){
    if(dispatchId.x>=Width||dispatchId.y>=Height)return;
    const int2 p=int2(dispatchId.xy);
    const float4 center=InputComposed.Load(int3(p,0));
    const uint id=InputInstance.Load(int3(p,0));
    const float z=InputGeometry.Load(int3(p,0)).w;
    // Only cross-instance/silhouette coverage; metallic interior MUST be untouched.
    // Center-point DXR has no fractional coverage. This is a bounded spatial
    // approximation, NOT MSAA4 and NOT a substitute for native DLAA.
    const int2 offsets[8]={int2(-1,0),int2(1,0),int2(0,-1),int2(0,1),
                           int2(-1,-1),int2(1,-1),int2(-1,1),int2(1,1)};
    float3 crossColor=0.0f;
    float crossWeight=0.0f;
    float edgeWeight=0.0f;
    [unroll]for(uint i=0;i<8u;++i){
        const int2 q=p+offsets[i];
        if(any(q<0)||q.x>=int(Width)||q.y>=int(Height))continue;
        const uint other=InputInstance.Load(int3(q,0));
        if(other==id)continue;
        const float otherZ=InputGeometry.Load(int3(q,0)).w;
        // Cross-object and hit/miss transitions are real image-space edges.
        // Depth is an additional guard; it does not merge disjoint instances.
        const bool hit=(id!=kMiss && isfinite(z) && z>0.0f);
        const bool otherHit=(other!=kMiss && isfinite(otherZ) && otherZ>0.0f);
        if(id!=kMiss&&!hit)continue;
        if(other!=kMiss&&!otherHit)continue;
        const float weight=i<4u?1.0f:0.32f;
        crossColor+=Decode(InputComposed.Load(int3(q,0)).rgb)*weight;
        crossWeight+=weight;
        edgeWeight+=i<4u?0.095f:0.025f;
    }
    float3 outColor=center.rgb;
    if(crossWeight>0.0f){
        const float mixWeight=min(edgeWeight,0.24f);
        outColor=Encode(lerp(Decode(center.rgb),crossColor/crossWeight,mixWeight));
    }
    OutputAA[p]=float4(outColor,center.a);
}
