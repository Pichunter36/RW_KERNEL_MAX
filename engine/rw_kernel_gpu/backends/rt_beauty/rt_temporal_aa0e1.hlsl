// RT_AA_0E-2: TEST-only HDR-linear spatial/temporal reconstruction with
// Halton subpixel jitter. MAIN / Progressive remain unmodified. The input
// is the second entry point of the accepted RELAX compositor BEFORE tone map.
// This is a TAA candidate, NOT proprietary NVIDIA DLAA.
// Motion.xy = previous-current PIXELS, motion.z = prev-current ViewZ metres,
// motion.w = valid; own color/geometry/ID history is fenced ping-pong.
Texture2D<float4> CurrentColor:register(t0); // linear HDR, RGBA16F
Texture2D<float4> PreviousColor:register(t1); // linear RGB in RGBA16F
Texture2D<float4> Motion:register(t2);
Texture2D<uint> CurrentId:register(t3);
Texture2D<float> CurrentDepth:register(t4); // metres
Texture2D<float4> CurrentGeometry:register(t5); // world normal.xyz, depth mm
Texture2D<float4> PreviousGeometry:register(t6); // normal.xyz, depth metres
Texture2D<uint> PreviousId:register(t7);
RWTexture2D<float4> OutputColor:register(u0); // ACES + sRGB, R8G8B8A8
RWTexture2D<float4> NextColor:register(u1); // RGBA16F linear RGB
RWTexture2D<float4> NextGeometry:register(u2); // RGBA32F normal, ViewZ metres
RWTexture2D<uint> NextId:register(u3); // R32_UINT
cbuffer Params:register(b0){
 uint Width;uint Height;uint PreviousValid;float Exposure;
 float2 JitterCurrent;float2 JitterPrevious;
 uint StaticCoverageStable; // fenced, camera+scene identical; permits mixed foreground/sky accumulation
 uint MovingEdgeTest; // QA156 only; accepted QA153 = 0
};
static const uint MISS=0xffffffffu;
// Match the accepted RT3C2B compositor exposure, ACES fit and exact sRGB.
// Keep all AA/history operations LINEAR and only encode the final pixel.
float3 ToDisplay(float3 linearHdr){
 float3 x=max(linearHdr,0.0f)*max(Exposure,0.001f);
 x=saturate((x*(2.51f*x+0.03f))/(x*(2.43f*x+0.59f)+0.14f));
 const float3 low=x*12.92f;
 const float3 high=1.055f*pow(max(x,0.0f),float3(1.0f/2.4f,1.0f/2.4f,1.0f/2.4f))-0.055f;
 return saturate(lerp(low,high,step(float3(0.0031308f,0.0031308f,0.0031308f),x)));
}
float3 EdgeDisplay(float3 hdr){
 // Bounded display-referred luma ONLY for detecting visible geometry edges;
 // averaging and history stay in unclipped linear HDR.
 float3 x=max(hdr,0.0f)*max(Exposure,0.001f);
 return saturate((x*(2.51f*x+0.03f))/(x*(2.43f*x+0.59f)+0.14f));
}
float Luma(float3 c){return dot(c,float3(0.299f,0.587f,0.114f));}
float3 DisplayAt(int2 q){
 q=clamp(q,int2(0,0),int2(Width,Height)-1);
 return max(CurrentColor.Load(int3(q,0)).rgb,0.0f);
}
float3 DisplayBilinear(float2 q){
 q=clamp(q,float2(0,0),float2(Width,Height)-1.0f);
 const int2 base=int2(floor(q));
 const float2 t=frac(q);
 const float3 a=lerp(DisplayAt(base),DisplayAt(base+int2(1,0)),t.x);
 const float3 b=lerp(DisplayAt(base+int2(0,1)),DisplayAt(base+int2(1,1)),t.x);
 return lerp(a,b,t.y);
}
// Subpixel edge approximation: deterministic, independent of history validity.
// At hard diagonal edges, interpolate ALONG the edge inside a one-pixel reach;
// this removes visible jagged steps without four extra noisy primary rays.
// It is FXAA-like spatial AA, NOT jittered TAA or DLAA.
float3 ResolveSpatialEdge(int2 p,float3 center){
 const float3 nw=DisplayAt(p+int2(-1,-1)),n=DisplayAt(p+int2(0,-1));
 const float3 ne=DisplayAt(p+int2(1,-1)),w=DisplayAt(p+int2(-1,0));
 const float3 e=DisplayAt(p+int2(1,0)),sw=DisplayAt(p+int2(-1,1));
 const float3 so=DisplayAt(p+int2(0,1)),se=DisplayAt(p+int2(1,1));
 const float lm=Luma(EdgeDisplay(center)), ln=Luma(EdgeDisplay(n)), ls=Luma(EdgeDisplay(so));
 const float lw=Luma(EdgeDisplay(w)),le=Luma(EdgeDisplay(e));
 const float lmin=min(lm,min(min(ln,ls),min(lw,le)));
 const float lmax=max(lm,max(max(ln,ls),max(lw,le)));
 // Leave flat/low-contrast material regions pixel-identical to OFF.
 if(lmax-lmin<max(0.055f,lmax*0.115f))return center;
 const float lNW=Luma(EdgeDisplay(nw)),lNE=Luma(EdgeDisplay(ne));
 const float lSW=Luma(EdgeDisplay(sw)),lSE=Luma(EdgeDisplay(se));
 float2 dir=float2(-((lNW+lNE)-(lSW+lSE)),
                    ((lNW+lSW)-(lNE+lSE)));
 const float dirReduce=max((lNW+lNE+lSW+lSE)*(0.25f*0.03125f),1.0f/128.0f);
 const float rcpDir=1.0f/(min(abs(dir.x),abs(dir.y))+dirReduce);
 dir=clamp(dir*rcpDir,-2.0f,2.0f);
 if(dot(dir,dir)<0.01f)return center;
 const float2 xy=float2(p);
 const float3 a=0.5f*(DisplayBilinear(xy+dir*(-1.0f/6.0f))+
                       DisplayBilinear(xy+dir*(1.0f/6.0f)));
 const float3 b=0.5f*a+0.25f*(DisplayBilinear(xy-dir*0.5f)+
                              DisplayBilinear(xy+dir*0.5f));
 const float lb=Luma(EdgeDisplay(b));
 const float3 resolved=(lb<lmin||lb>lmax)?a:b;
 // Local extremum clamp + bounded subpixel footprint prevents long halos.
 const float3 lo=min(center,min(n,min(so,min(w,e))));
 const float3 hi=max(center,max(n,max(so,max(w,e))));
 return lerp(center,clamp(resolved,lo,hi),0.85f);
}
// RT_AA_0E-3 TEST-only current-frame silhouette coverage:
// Resolve a 1-pixel discontinuity from the four cardinal ID neighbours.
// No previous-frame object/sky mixing and no RT rays during motion. The
// accepted QA153 path does not enter this function. Diagonals influence
// the discontinuity orientation, not the colour (prevents long halos).
float3 ResolveMovingEdge(int2 p,uint currentId,float3 acceptedSpatial){
 const int2 extent=int2(Width,Height);
 const int2 offsets[4]={int2(-1,0),int2(1,0),int2(0,-1),int2(0,1)};
 float2 maskGradient=float2(0.0f,0.0f);
 float3 oppositeSum=0.0f;
 float oppositeCount=0.0f;
 [unroll]for(uint i=0u;i<4u;++i){
  const int2 q=p+offsets[i];
  if(any(q<0)||any(q>=extent))continue;
  if(CurrentId.Load(int3(q,0))==currentId)continue;
  const float3 other=max(CurrentColor.Load(int3(q,0)).rgb,0.0f);
  if(!all(isfinite(other)))continue;
  oppositeSum+=other;
  oppositeCount+=1.0f;
  maskGradient+=float2(offsets[i]);
 }
 if(oppositeCount<0.5f)return acceptedSpatial;
 // A straight edge has a coherent gradient; opposing neighbours (thin
 // structures) do not. The latter use the accepted FXAA-like resolver.
 if(dot(maskGradient,maskGradient)<0.5f)return acceptedSpatial;
 const float3 opposite=oppositeSum/oppositeCount;
 const float3 a=EdgeDisplay(acceptedSpatial);
 const float3 b=EdgeDisplay(opposite);
 const float contrast=abs(Luma(a)-Luma(b));
 if(contrast<0.07f)return acceptedSpatial;
 // Keep cross-ID interpolation in the current frame, <= 0.16 of one pixel.
 // At most one cardinal-neighbour's worth of coverage is reintroduced;
 // no diffuse/specular history is taken from a different object.
 const float coverage=0.16f*saturate(contrast*3.0f);
 return lerp(acceptedSpatial,opposite,coverage);
}
bool validFloat(float v){return isfinite(v);}
[numthreads(8,8,1)]
void main(uint3 pixel:SV_DispatchThreadID){
 if(pixel.x>=Width||pixel.y>=Height)return;
 const int2 p=int2(pixel.xy);
 const float4 current=CurrentColor.Load(int3(p,0));
 const uint id=CurrentId.Load(int3(p,0));
 const float z=CurrentDepth.Load(int3(p,0));
 const float3 n=CurrentGeometry.Load(int3(p,0)).xyz;
 // Same baseline as S20F48. QA156 adds bounded spatial coverage
 // only when static Halton accumulation is not eligible.
 const float3 baseline=ResolveSpatialEdge(p,max(current.rgb,0.0f));
 const float3 c=(MovingEdgeTest!=0u && StaticCoverageStable==0u)?
     ResolveMovingEdge(p,id,baseline):baseline;
 float3 result=c;
 float retainedCoverageSamples=1.0f;
 const float4 mv=Motion.Load(int3(p,0));
 // RT_AA_0E-2/HF1: jitter changes foreground/sky COVERAGE at a static
 // silhouette. A history gate requiring the same instance ID necessarily
 // alternates between accepting and discarding the entire edge. For an
 // *unchanged camera AND scene* blend all previous subpixel samples at the
 // SAME output pixel, including background; do not clamp to the current
 // foreground neighborhood (that would erase genuine subpixel coverage).
 // Never use this path during camera/object/light movement or NRD reset.
 if(StaticCoverageStable!=0u && PreviousValid!=0u){
  const float4 oldCoverage=PreviousColor.Load(int3(p,0));
  if(all(isfinite(oldCoverage)) && oldCoverage.a>=1.0f){
   retainedCoverageSamples=min(oldCoverage.a+1.0f,32.0f);
   const float blend=rcp(retainedCoverageSamples);
   result=lerp(max(oldCoverage.rgb,0.0f),c,blend);
  }
 }else if(PreviousValid!=0u && id!=MISS && mv.w>0.5f && all(isfinite(mv)) &&
    validFloat(z) && z>0.0f && all(isfinite(n))){
  // Raygen MV is prev_unjittered - (currentPixel+currentJitter).
  // Previous history samples were shaded at previousPixel+previousJitter.
  const float2 oldPx=float2(p)+mv.xy+JitterCurrent-JitterPrevious;
  const int2 base=int2(floor(oldPx));
  const float2 fracPx=frac(oldPx);
  const float predictedZ=z+mv.z;
  float sum=0.0f;float3 oldSum=0.0f;
  [unroll]for(uint i=0u;i<4u;++i){
   const int2 d=int2(int(i&1u),int(i>>1u));
   const int2 q=base+d;
   const float w=(d.x==0?1.0f-fracPx.x:fracPx.x)*
                 (d.y==0?1.0f-fracPx.y:fracPx.y);
   if(w<=0.0001f||any(q<0)||q.x>=int(Width)||q.y>=int(Height))continue;
   if(PreviousId.Load(int3(q,0))!=id)continue;
   const float4 prevGeom=PreviousGeometry.Load(int3(q,0));
   const float prevZ=prevGeom.w;
   if(!validFloat(prevZ)||!validFloat(predictedZ)||predictedZ<=0.0f||
      abs(prevZ-predictedZ)>max(0.025f,0.01f*predictedZ)||
      dot(normalize(prevGeom.xyz+1.0e-7f),normalize(n+1.0e-7f))<0.84f)continue;
   const float4 previousCoverage=PreviousColor.Load(int3(q,0));
   // The previous stationary pixel may contain a blended object+sky signal.
   // Never treat that mixture as the radiance of one identity after movement.
   if(previousCoverage.a>1.001f)continue;
   const float3 prev=previousCoverage.rgb;
   if(!all(isfinite(prev)))continue;
   oldSum+=max(prev,0.0f)*w;sum+=w;
  }
  if(sum>=0.5f){
   // Current-frame 3x3 color clamp: reject the long bright trails of a
   // specular highlight moving over otherwise dark metal pixels.
   float3 lo=c,hi=c;
   [unroll]for(int y=-1;y<=1;++y)[unroll]for(int x=-1;x<=1;++x){
    const int2 q=p+int2(x,y);
    if(any(q<0)||q.x>=int(Width)||q.y>=int(Height))continue;
    if(CurrentId.Load(int3(q,0))!=id)continue;
    const float3 sampleColor=max(CurrentColor.Load(int3(q,0)).rgb,0.0f);
    lo=min(lo,sampleColor);hi=max(hi,sampleColor);
   }
   // Log-HDR neighborhood clamp protects bright specular peaks without
   // truncating >1.0 radiance as an SDR clamp would.
   const float3 past=exp(clamp(log(1.0f+max(oldSum/sum,0.0f)),
       log(1.0f+lo),log(1.0f+hi)))-1.0f;
   const float speed=length(mv.xy);
   const float historyWeight=lerp(0.88f,0.30f,saturate(speed/12.0f));
   result=lerp(c,past,historyWeight);
  }
 }
 // Persist current FRAME's normal, depth and ID independently from NRD's
 // own previous atlas, which was already overwritten before this pass.
 // Store the sample count in INTERNAL linear HDR history alpha, not in
 // the displayed output alpha. This resource is not a public color target.
 NextColor[p]=float4(result,retainedCoverageSamples);
 NextGeometry[p]=float4(n,max(0.0f,z));
 NextId[p]=id;
 OutputColor[p]=float4(ToDisplay(result),current.a);
}
