// R8-RC66 / VS4-AA1D-C1: opt-in conservative ghosting / silhouette stability PSO.
// RC65 reconstruction shader is retained byte-for-byte for A/B.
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
    // Never accumulate across partially covered foreground boundaries. The
    // HDR alpha is the original geometry coverage, NOT the RC64 probe mask.
    if(!isfinite(current.a)||current.a<0.995)return fallback;
    if(msaa4>0.5){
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
            const float4 sampleHDR=AcceptedHDR.Load(int3(q,0));
            const float3 sampleColor=sampleHDR.rgb;
            if(!isfinite(sampleDepth)||sampleDepth<=0.0||sampleDepth>=0.99999||
               !all(isfinite(sampleHDR))||any(sampleColor<0)||sampleHDR.a<0.995)continue;
            // Tight depth gate; a wrong surface must never borrow history.
            if(abs(sampleDepth-depth)>max(depthTolerance,0.008*max(depth,sampleDepth)))continue;
            const float w=(ox==0?1.0-f.x:f.x)*(oy==0?1.0-f.y:f.y);
            accumulated+=sampleColor*w;
            accumulatedWeight+=w;
        }
    }
    if(accumulatedWeight<0.5)return fallback; // reject unreliable disocclusion
    const float3 oldColor=accumulated/max(accumulatedWeight,0.0001);
    // RC66: Current-frame neighborhood must refer to the SAME visible
    // surface. Do not grow the HDR clamp box with background or foreground.
    float3 lo=current.rgb,hi=current.rgb;
    float meanL=0.0;
    float meanL2=0.0;
    float support=0.0;
    float edgeDivergence=0.0;
    const float motionPx=length(motion);
    const float depthNeighborhood=max(depthTolerance,0.008*depth);
    [unroll]for(int y=-1;y<=1;++y){
        [unroll]for(int x=-1;x<=1;++x){
            const int2 q=clamp(p+int2(x,y),int2(0,0),size-int2(1,1));
            const float candidateDepth=CurrentDepth.Load(int3(q,0));
            const float4 candidateHDR=CurrentHDR.Load(int3(q,0));
            if(!isfinite(candidateDepth)||abs(candidateDepth-depth)>depthNeighborhood||
               !all(isfinite(candidateHDR))||any(candidateHDR.rgb<0)||candidateHDR.a<0.995)continue;
            if(msaa4>0.5){
                const float covered=Coverage.Load(int3(q,0)).x;
                if(!isfinite(covered)||covered<0.995)continue;
            }
            lo=min(lo,candidateHDR.rgb);
            hi=max(hi,candidateHDR.rgb);
            const float lum=luminance(candidateHDR.rgb);
            meanL+=lum;
            meanL2+=lum*lum;
            support+=1.0;
            const float2 neighborMotion=Velocity.Load(int3(q,0));
            if(all(isfinite(neighborMotion))&&all(abs(neighborMotion)<INVALID_VELOCITY*0.5)){
                edgeDivergence=max(edgeDivergence,length(neighborMotion-motion));
            }
        }
    }
    if(support<3.0)return fallback; // thin or disoccluded silhouettes
    if(edgeDivergence>max(2.0,0.5*motionPx+1.0))return fallback;
    const float3 bounded=clamp(oldColor,lo,hi);
    const float newLuma=luminance(current.rgb);
    const float oldLuma=luminance(oldColor);
    const float delta=abs(newLuma-oldLuma);
    const float baseline=max(0.04,max(newLuma,oldLuma));
    if(delta>0.28*baseline)return fallback;
    // Color-changing metallic reflections may keep similar luminance. Check
    // RGB/chroma independently to suppress trails after lighting changes.
    const float3 chromaDelta=abs(oldColor-current.rgb);
    const float3 chromaBase=max(max(oldColor,current.rgb),float3(0.05,0.05,0.05));
    if(any(chromaDelta/chromaBase>0.38))return fallback;
    meanL/=support;
    const float variance=max(0.0,meanL2/support-meanL*meanL);
    const float sigma=sqrt(variance);
    const float boundedLuma=luminance(bounded);
    const float envelope=max(0.025,1.25*sigma);
    if(abs(boundedLuma-meanL)>envelope)return fallback;
    // Reduced maximum feedback and movement response compared with RC65.
    const float motionAttenuation=1.0/(1.0+0.40*motionPx);
    const float reactive=1.0-saturate(delta/(0.28*baseline));
    const float historyWeight=clamp(0.72*motionAttenuation*reactive,0.0,0.72);
    const float3 reconstructed=lerp(current.rgb,bounded,historyWeight);
    if(!all(isfinite(reconstructed)))return fallback;
    return float4(min(reconstructed,float3(65504.0,65504.0,65504.0)),current.a);
}
