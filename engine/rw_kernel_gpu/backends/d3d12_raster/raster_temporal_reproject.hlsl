// R8-RC64 / VS4-AA1D-B1: non-publishing GPU reprojection probe.
// No visible Beauty output; alpha=1 for accepted history, alpha=0 for rejected.
Texture2D<float4> CurrentHDR : register(t0);
Texture2D<float> CurrentDepth : register(t1);
Texture2D<float2> Velocity : register(t2);
Texture2D<float4> AcceptedHDR : register(t3);
Texture2D<float> AcceptedDepth : register(t4);
Texture2D<float2> Coverage : register(t5);
cbuffer Probe : register(b0) {
    float2 imageSize;
    float2 currentJitterPx;
    float2 acceptedJitterPx;
    float msaa4;
    float depthTolerance;
};
static const float INVALID_VELOCITY=65504.0;
struct Input {float4 position:SV_POSITION;};
float4 PSReproject(Input input):SV_TARGET0 {
    const int2 p=int2(input.position.xy);
    const int2 size=int2(imageSize);
    if(any(p<0)||any(p>=size))return float4(0,0,0,0);
    const float4 current=CurrentHDR.Load(int3(p,0));
    const float depth=CurrentDepth.Load(int3(p,0));
    const float2 motion=Velocity.Load(int3(p,0));
    // Zero motion is valid. 65504 is the RC60 sentinel for untracked objects.
    if(!isfinite(depth)||depth>=0.99999||depth<=0.0||
       !all(isfinite(motion))||any(abs(motion)>=INVALID_VELOCITY*0.5)||
       !all(isfinite(current.rgb))||any(current.rgb<0))
        return float4(current.rgb,0);
    if(msaa4>0.5){
        const float covered=Coverage.Load(int3(p,0)).x;
        // Partial foreground coverage is disocclusion-prone. Fail closed.
        if(covered<0.995)return float4(current.rgb,0);
    }
    // Velocity is current-unJITTERED minus previous-unJITTERED pixels.
    // The two HDR textures were rasterized at their own jitter phases.
    const float2 previousPixel=input.position.xy-motion-currentJitterPx+acceptedJitterPx;
    const int2 q=int2(floor(previousPixel));
    if(any(q<0)||any(q>=size))return float4(current.rgb,0);
    const float oldDepth=AcceptedDepth.Load(int3(q,0));
    if(!isfinite(oldDepth)||oldDepth>=0.99999||oldDepth<=0.0||
       abs(oldDepth-depth)>max(depthTolerance,0.015*max(depth,oldDepth)))
        return float4(current.rgb,0);
    const float3 oldColor=AcceptedHDR.Load(int3(q,0)).rgb;
    if(!all(isfinite(oldColor))||any(oldColor<0))return float4(current.rgb,0);
    // Neighborhood clamp: prevent a moving metal highlight from being dragged
    // across the silhouette. Never mix an unrelated HDR radiance excursion.
    float3 lo=current.rgb,hi=current.rgb;
    [unroll]for(int y=-1;y<=1;++y){
        [unroll]for(int x=-1;x<=1;++x){
            const int2 v=clamp(p+int2(x,y),int2(0,0),size-int2(1,1));
            const float3 rgb=CurrentHDR.Load(int3(v,0)).rgb;
            if(all(isfinite(rgb))){lo=min(lo,rgb);hi=max(hi,rgb);}
        }
    }
    const float3 bounded=clamp(oldColor,lo,hi);
    const float currentLuma=dot(current.rgb,float3(0.2126,0.7152,0.0722));
    const float historyLuma=dot(oldColor,float3(0.2126,0.7152,0.0722));
    if(abs(currentLuma-historyLuma)>0.35*max(0.04,max(currentLuma,historyLuma)))
        return float4(current.rgb,0);
    const float weight=0.2;
    return float4(lerp(current.rgb,bounded,weight),1);
}
