Texture2D<float4> InputTexture : register(t0);
SamplerState PointClamp : register(s0);
SamplerState LinearClamp : register(s1);
RWByteAddressBuffer Results : register(u0);
cbuffer Args : register(b0) { uint Width; uint Height; uint Mip; uint BaseIndex; }
[numthreads(8,8,1)]
void CSMain(uint3 id : SV_DispatchThreadID) {
    if (id.x >= Width || id.y >= Height) return;
    float2 extent = float2(Width, Height);
    float2 uv = (float2(id.xy)+0.5)/extent;
    uint offset = (BaseIndex + id.y*Width + id.x)*32;
    Results.Store4(offset, asuint(InputTexture.SampleLevel(PointClamp,uv,Mip)));
    // Midpoint between current texel and its right neighbour (clamp at edge).
    uv.x = (float(id.x)+1.0)/extent.x;
    Results.Store4(offset+16, asuint(InputTexture.SampleLevel(LinearClamp,uv,Mip)));
}
