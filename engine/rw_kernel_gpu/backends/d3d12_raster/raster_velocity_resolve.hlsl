// R8-RC62 / VS4-AA1C-C. Exact 4x depth-covered velocity representative.
// Matching native PSResolveDepth: closest depth (< tie keeps first sample).
Texture2DMS<float2> Velocity4 : register(t0);
Texture2DMS<float> Depth4 : register(t1);
static const float RW_INVALID=65504.0;
struct ResolveInput {float4 position:SV_POSITION;};
struct ResolveOutput {
    float2 velocity:SV_TARGET0;
    float2 coverage:SV_TARGET1; // count / 4; closestDepthSample / 3
};
ResolveOutput PSResolveVelocity4(ResolveInput input){
    const int2 pixel=int2(input.position.xy);
    uint count=0u,closestSample=0u;
    float closest=1.0;
    [unroll]for(uint i=0u;i<4u;++i){
        const float d=Depth4.Load(pixel,i);
        if(d<0.99999){
            ++count;
            if(d<closest){closest=d;closestSample=i;}
        }
    }
    ResolveOutput result;
    result.velocity=count>0u?Velocity4.Load(pixel,closestSample):float2(RW_INVALID,RW_INVALID);
    result.coverage=float2(float(count)*0.25,float(closestSample)/3.0);
    return result;
}
