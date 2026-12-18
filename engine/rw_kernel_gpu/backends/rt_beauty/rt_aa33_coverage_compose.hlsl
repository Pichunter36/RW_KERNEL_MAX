// AA-3.4 S20F105: isolated, bounded coverage-aware TEST compositor.
// Compiled ONLY as -E aa33CoverageCompose. The accepted compose main()
// and its DXIL/PSO remain unchanged; no 5x5 search in cold startup.
#include "rt3c2b_compose.hlsl"

float3 aa33DecodedColor(int2 p) {
    if(DebugView==174u) {
        const float3 d=max(REBLUR_BackEnd_UnpackRadianceAndNormHitDist(
            DiffuseDenoised.Load(int3(p,0))).rgb,0.0f)*DiffFactor.Load(int3(p,0)).rgb;
        const float3 s=max(REBLUR_BackEnd_UnpackRadianceAndNormHitDist(
            SpecularDenoised.Load(int3(p,0))).rgb,0.0f)*SpecFactor.Load(int3(p,0)).rgb;
        return max(d+s,0.0f);
    }
    return rwRelaxLinear(p);
}
float3 aa33SurfaceColor(int2 p, bool sky) {
    return sky?max(PhysicalMeanHDR.Load(int3(p,0)).rgb,0.0f):aa33DecodedColor(p);
}

// Four immediate neighbors; no 5x5 nested search, no dynamic radius,
// no extra radiance rays, no temporal cross-surface RGB accumulation.
float3 aa33EdgeResolve(int2 p) {
    const float2 coverage=saturate(Coverage.Load(int3(p,0)));
    const uint id=CanonicalInstance.Load(int3(p,0));
    const bool centerSky=id==0xffffffffu;
    const float3 centerColor=aa33SurfaceColor(p,centerSky);
    if(!((coverage.x>0.000001f && coverage.x<0.999999f) ||
         coverage.y<0.999999f))return centerColor;
    const float3 centerFace=CanonicalGeometry.Load(int3(p,0)).xyz;
    const float3 centerDiffuse=DiffFactor.Load(int3(p,0)).rgb;
    const float3 centerSpec=SpecFactor.Load(int3(p,0)).rgb;
    float3 sameColor=centerColor,otherColor=centerColor,skyColor=centerColor;
    bool sameFound=false,otherFound=false,skyFound=false;
    // Ordered by spatial cardinal proximity; explicit four cases and
    // first eligible instance/face, avoiding a variable 25-tap search.
    [unroll]for(uint k=0u;k<4u;++k) {
        const int2 delta=k==0u?int2(-1,0):k==1u?int2(1,0):
                         k==2u?int2(0,-1):int2(0,1);
        const int2 q=p+delta;
        if(any(q<0) || any(q>=int2(SourceWidth,SourceHeight)))continue;
        const float2 covQ=Coverage.Load(int3(q,0));
        if(covQ.y<0.999999f)continue; // NEVER borrow mixed surface colors
        const uint qid=CanonicalInstance.Load(int3(q,0));
        const bool qSky=qid==0xffffffffu;
        if(qSky) {
            if(!skyFound && covQ.x<0.000001f){
                const float3 sample=aa33SurfaceColor(q,true);
                if(all(isfinite(sample))){skyColor=sample;skyFound=true;}
            }
            continue;
        }
        if(covQ.x<0.999999f)continue;
        bool sameClass=(!centerSky && qid==id);
        if(sameClass) {
            const float3 face=CanonicalGeometry.Load(int3(q,0)).xyz;
            const float denom=max(length(centerFace)*length(face),1.0e-7f);
            const float normalCos=dot(centerFace,face)/denom;
            const float materialDelta=length(DiffFactor.Load(int3(q,0)).rgb-centerDiffuse)+
                length(SpecFactor.Load(int3(q,0)).rgb-centerSpec);
            sameClass=normalCos>=0.85f && materialDelta<=0.20f;
        }
        if((sameClass && !sameFound) || (!sameClass && !otherFound)) {
            const float3 sample=aa33DecodedColor(q);
            if(all(isfinite(sample))) {
                if(sameClass){sameColor=sample;sameFound=true;}
                else{otherColor=sample;otherFound=true;}
            }
        }
    }
    const float surfaceWeight=coverage.x;
    const float skyWeight=1.0f-surfaceWeight;
    const float centerWeight=centerSky?skyWeight:min(coverage.y,surfaceWeight);
    const float secondaryWeight=centerSky?surfaceWeight:max(surfaceWeight-centerWeight,0.0f);
    const float otherSkyWeight=centerSky?0.0f:skyWeight;
    const float3 centerClass=centerSky?(skyFound?skyColor:centerColor):sameColor;
    const float3 surfaceOther=otherFound?otherColor:centerClass;
    // Missing class: reuse valid reconstructed surface, NEVER inject black.
    const float3 background=skyFound?skyColor:centerClass;
    return max(centerClass*centerWeight+surfaceOther*secondaryWeight+
        background*otherSkyWeight,0.0f);
}

[numthreads(8,8,1)]
void aa33CoverageCompose(uint3 id:SV_DispatchThreadID){
    const uint2 pixel=id.xy;
    if(pixel.x>=Width||pixel.y>=Height)return;
    // DebugView 173/174 is private TEST. Native 1x is mandatory.
    if((DebugView!=173u && DebugView!=174u) ||
       Width!=SourceWidth || Height!=SourceHeight) {
        OutColor[pixel]=float4(1,0,1,1);return;
    }
    const float3 hdr=aa33EdgeResolve(int2(pixel));
    OutColor[pixel]=float4(encode(all(isfinite(hdr))?hdr:float3(0,0,0)),1.0f);
}
