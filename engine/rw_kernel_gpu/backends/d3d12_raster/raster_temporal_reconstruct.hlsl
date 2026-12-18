// R8-RC65 / VS4-AA1D-B2: experimental HDR color reconstruction BEFORE tone mapping.
// Opt-in only. Distinct from RC64 acceptance-mask probe; alpha is original
// Beauty material/coverage alpha and must never become the probe mask.
Texture2D<float4> CurrentHDR : register(t0);
Texture2D<float> CurrentDepth : register(t1);
Texture2D<float2> Velocity : register(t2);
Texture2D<float4> AcceptedHDR : register(t3);
Texture2D<float> AcceptedDepth : register(t4);
Texture2D<float2> Coverage : register(t5);
cbuffer Reconstruction : register(b0) {
    float2 imageSize;
    float2 currentJitterPx;
    float2 acceptedJitterPx;
    float msaa4;
    float depthTolerance;
};
static const float INVALID_VELOCITY=65504.0;
struct Input {float4 position:SV_POSITION;};
float luminance(float3 rgb){return dot(rgb,float3(0.2126,0.7152,0.0722));}
float4 PSReconstruct(Input input):SV_TARGET0 {
    const int2 p=int2(input.position.xy);
    const int2 size=int2(imageSize);
    if(any(p<0)||any(p>=size))return float4(0,0,0,0);
    const float4 current=CurrentHDR.Load(int3(p,0));
    // Keep the alpha used by postprocess for HDR geometry coverage and material.
    if(!all(isfinite(current))||any(current.rgb<0))return float4(0,0,0,0);
    const float4 fallback=current;
    const float depth=CurrentDepth.Load(int3(p,0));
    const float2 motion=Velocity.Load(int3(p,0));
    if(!isfinite(depth)||depth<=0.0||depth>=0.99999||
       !all(isfinite(motion))||any(abs(motion)>=INVALID_VELOCITY*0.5))return fallback;
    if(msaa4>0.5){
        // Subpixel silhouettes are disocclusion-prone: no temporal blending.
        const float covered=Coverage.Load(int3(p,0)).x;
        if(!isfinite(covered)||covered<0.995)return fallback;
    }
    // Motion is unjittered; source HDR/depth use their own jitter phases.
    const float2 previousPixel=input.position.xy-motion-currentJitterPx+acceptedJitterPx;
    // Pixel centers are at integer+0.5, so bilinear support is at x-0.5.
    const float2 grid=previousPixel-0.5;
    const int2 base=int2(floor(grid));
    const float2 f=frac(grid);
    if(any(base<0)||any(base+int2(1,1)>=size))return fallback;
    float3 accumulated=0;
    float accumulatedWeight=0;
    [unroll]for(int oy=0;oy<2;++oy){
        [unroll]for(int ox=0;ox<2;++ox){
            const int2 q=base+int2(ox,oy);
            const float sampleDepth=AcceptedDepth.Load(int3(q,0));
            const float3 sampleColor=AcceptedHDR.Load(int3(q,0)).rgb;
            if(!isfinite(sampleDepth)||sampleDepth<=0.0||sampleDepth>=0.99999||
               !all(isfinite(sampleColor))||any(sampleColor<0))continue;
            if(abs(sampleDepth-depth)>max(depthTolerance,0.015*max(depth,sampleDepth)))continue;
            const float w=(ox==0?1.0-f.x:f.x)*(oy==0?1.0-f.y:f.y);
            accumulated+=sampleColor*w;
            accumulatedWeight+=w;
        }
    }
    if(accumulatedWeight<0.5)return fallback; // reject unreliable disocclusion
    const float3 oldColor=accumulated/max(accumulatedWeight,0.0001);
    // 3x3 local color box: clamp the accepted HDR rather than dragging a
    // reflected highlight or leaking background across a moving silhouette.
    float3 lo=current.rgb,hi=current.rgb;
    [unroll]for(int y=-1;y<=1;++y){
        [unroll]for(int x=-1;x<=1;++x){
            const int2 q=clamp(p+int2(x,y),int2(0,0),size-int2(1,1));
            const float3 rgb=CurrentHDR.Load(int3(q,0)).rgb;
            if(all(isfinite(rgb))&&all(rgb>=0)){lo=min(lo,rgb);hi=max(hi,rgb);}
        }
    }
    const float3 bounded=clamp(oldColor,lo,hi);
    const float newLuma=luminance(current.rgb);
    const float oldLuma=luminance(oldColor);
    const float delta=abs(newLuma-oldLuma);
    const float baseline=max(0.04,max(newLuma,oldLuma));
    if(delta>0.35*baseline)return fallback; // reactive luminance rejection
    // Adaptive contribution: stable surfaces accumulate, moving highlights
    // use little history. Never require history to be accepted near contours.
    const float motionPx=length(motion);
    const float motionAttenuation=1.0/(1.0+0.25*motionPx);
    const float reactive=1.0-saturate(delta/(0.35*baseline));
    const float historyWeight=clamp(0.82*motionAttenuation*reactive,0.0,0.82);
    const float3 reconstructed=lerp(current.rgb,bounded,historyWeight);
    if(!all(isfinite(reconstructed)))return fallback;
    return float4(min(reconstructed,float3(65504.0,65504.0,65504.0)),current.a);
}
