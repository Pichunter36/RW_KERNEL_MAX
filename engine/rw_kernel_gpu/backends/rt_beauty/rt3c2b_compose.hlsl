// RC83 RT3C2B: post-RELAX GPU composition, no CPU readback.
// Matching front-end NRD_MaterialFactors are stored as GPU AOVs u7/u8.
#include "NRD.hlsli"
RWTexture2D<float4> OutColor : register(u0);
Texture2D<float4> DiffuseDenoised : register(t0);
Texture2D<float4> SpecularDenoised : register(t1);
Texture2D<float4> DiffFactor : register(t2);
Texture2D<float4> SpecFactor : register(t3);
Texture2D<float4> OriginalColor : register(t4);
Texture2D<float> ViewZ : register(t5);
// S10: diagnostic-only SRVs of exact buffers handed to NVIDIA NRD.
Texture2D<float4> PackedNormalGuide : register(t6);
Texture2D<float4> ReferenceNormal : register(t7);
Texture2D<float4> MotionGuide : register(t8);
Texture2D<float4> RawSpecularAov : register(t9);
// S15 dedicated FP32 source bypass: never route through the packed FP16 NRD AOV.
Texture2D<float4> AccumulatedSpecularFP32 : register(t10);
// S19H: genuine NVIDIA OUT_VALIDATION resource, no vendor source modification.
Texture2D<float4> NrdValidation : register(t11);
Texture2D<float4> AccumulatedDiffuseFP32 : register(t12);
// S20B canonical RW GPU textures, never processed by NRD frontend.
Texture2D<float4> CanonicalShading : register(t13);  // world N, roughness
Texture2D<float4> CanonicalGeometry : register(t14); // world face N, +ViewZ
Texture2D<uint> CanonicalInstance : register(t15);   // UINT_MAX means sky
Texture2D<float2> CanonicalHitT : register(t16);     // raw mm hit distances
Texture2D<float2> Coverage : register(t17);           // hit%, stable first-ID%
Texture2D<uint> IdentityAnchor : register(t18);       // epoch first-sample ID
Texture2D<float4> PhysicalMeanHDR : register(t19);    // correctly mixed AA linear mean
Texture2D<float4> CurrentDiffuseSample : register(t20); // QA109 diagnostic RAW sample
Texture2D<float4> CurrentSpecularSample : register(t21);
// QA161 only: linearly accumulated, demodulated Studio and Other signals.
Texture2D<float4> Qa161StudioDirectMean : register(t22);
Texture2D<float4> Qa161OtherSpecularMean : register(t23);
Texture2D<float4> PrimaryEmissionMean : register(t24);
cbuffer FrameData : register(b0) {
    uint Width; uint Height; float Exposure; uint DebugView;
    uint SourceWidth; uint SourceHeight; float PlaneDepthThreshold; uint Reserved;
    column_major float4x4 ClipToView;
    column_major float4x4 WorldToView;
};
// Reference evaluation of the A-trous geometry gate for its first 3x3 stencil.
// This is NOT a capture of gDepthThreshold or taps from NVIDIA's executed
// internal shader; the threshold matches default RelaxSettings::depthThreshold.
float3 rwS19HViewPosition(int2 p,float z){
    const float2 uv=(float2(p)+0.5f)/float2(SourceWidth,SourceHeight);
    const float4 v=mul(ClipToView,float4(uv.x*2.0f-1.0f,1.0f-uv.y*2.0f,0.5f,1.0f));
    const float3 q=v.xyz/max(abs(v.w),1.0e-7f);
    const bool ortho=((Reserved & 1u) != 0u); // original projection matrix P[3][3]
    return ortho?float3(q.xy,z):q*(z/max(abs(q.z),1.0e-7f));
}
float4 rwS19HGeometryGate(int2 p){
    const int2 extent=int2(SourceWidth,SourceHeight);
    const float z=ViewZ.Load(int3(p,0));
    if(!isfinite(z)||z<=0.0f||z>=500000.0f)return float4(0,0,0,1);
    const float3 center=rwS19HViewPosition(p,z);
    const float3 nWorld=normalize(NRD_FrontEnd_UnpackNormalAndRoughness(PackedNormalGuide.Load(int3(p,0))).xyz);
    const float3 n=normalize(mul((float3x3)WorldToView,nWorld));
    const float threshold=PlaneDepthThreshold*z;
    uint accepted=0,valid=0; float maxRatio=0.0f;
    [unroll]for(int dy=-1;dy<=1;++dy){
        [unroll]for(int dx=-1;dx<=1;++dx){
            if(dx==0&&dy==0)continue;
            const int2 q=p+int2(dx,dy);
            if(any(q<0)||any(q>=extent))continue;
            const float nz=ViewZ.Load(int3(q,0));
            if(!isfinite(nz)||nz<=0.0f||nz>=500000.0f)continue;
            const float3 neighbor=rwS19HViewPosition(q,nz);
            const float dist=abs(dot(neighbor-center,n));
            valid++;
            accepted+=(dist<threshold)?1u:0u;
            maxRatio=max(maxRatio,dist/max(threshold,1.0e-8f));
        }
    }
    if(valid==0u)return float4(0.0f,0.0f,0.0f,1.0f);
    const float coverage=float(accepted)/float(valid);
    // R = rejection fraction; G = accepted fraction; B = max ratio / 4.
    return float4(1.0f-coverage,coverage,saturate(maxRatio*0.25f),1.0f);
}

float3 encode(float3 rgb){
    // Match accepted RT3C2A rwDisplayLinear: ACES-fitted + exact sRGB encoding.
    float3 x=max(rgb,0.0f)*max(Exposure,0.001f);
    x=saturate((x*(2.51f*x+0.03f))/(x*(2.43f*x+0.59f)+0.14f));
    float3 low=x*12.92f;
    float3 high=1.055f*pow(max(x,0.0f),1.0f/2.4f)-0.055f;
    return saturate(lerp(low,high,step(0.0031308f,x)));
}
// S19H-HF1: inspect native NVIDIA Validation atlas without changing RELAX.
// NVIDIA v4.18 documents 7 = virtual, 8 = diffuse frames, 11 = specular frames.
// The old report that 7 and 11 were incorrectly numbered was mistaken.
// Screenshot S19H showed vendor viewports spaced by ~height/3 in its visible
// output, while NVIDIA documents a 4x4 normalized atlas. Thus each QA 81/82
// deliberately exposes BOTH possible crop rectangles (diagnostic-only):
// LEFT = documented height/4 crop, RIGHT = observed height/3 crop.
// TOP = native RGB, BOTTOM = display-only visibility gain x16.
// The right crop is an empirical cross-check, NOT an NRD format declaration.
// No history data are reconstructed or altered before the vendor algorithm.
float3 rwS19HHistoryCrop(int2 p, uint tileIndex){
    const int2 size=int2(SourceWidth,SourceHeight);
    const uint col=tileIndex%4u;
    const uint row=tileIndex/4u;
    const int halfWidth=max(size.x/2,1);
    const int halfHeight=max(size.y/2,1);
    const bool observedCrop=(p.x>=halfWidth);
    const bool enhanced=(p.y>=halfHeight);
    const int rows=observedCrop?3:4;
    const int2 tileStart=int2((size.x*int(col))/4,(size.y*int(row))/rows);
    const int2 tileEnd=int2((size.x*(int(col)+1))/4,(size.y*(int(row)+1))/rows);
    const int2 tileSize=max(tileEnd-tileStart,int2(1,1));
    const int2 local=int2(observedCrop?p.x-halfWidth:p.x,
        enhanced?p.y-halfHeight:p.y);
    const int2 displaySize=int2(observedCrop?max(size.x-halfWidth,1):halfWidth,
        enhanced?max(size.y-halfHeight,1):halfHeight);
    const float2 uv=(float2(local)+float2(0.5f,0.5f))/float2(displaySize);
    const int2 offset=clamp(int2(uv*float2(tileSize)),int2(0,0),tileSize-int2(1,1));
    const float3 native=NrdValidation.Load(int3(tileStart+offset,0)).rgb;
    return enhanced?saturate(native*16.0f):native;
}

// RW_KERNEL_GPU native spatial reconstruction (S20A).
// Own independent deterministic backend: no NRD runtime, temporal vendor state,
// camera motion or CUDA required. Input is the FP32 progressive linear mean.
// This is an intentionally conservative 5x5 cross-bilateral, not production AI.
float3 rwMeanSignal(int2 p,bool specular){
    return specular?AccumulatedSpecularFP32.Load(int3(p,0)).rgb:
        AccumulatedDiffuseFP32.Load(int3(p,0)).rgb;
}
float3 rwMeanFactor(int2 p,bool specular){
    return specular?SpecFactor.Load(int3(p,0)).rgb:DiffFactor.Load(int3(p,0)).rgb;
}
float3 rwReconstructMean(int2 p,bool specular){
    const float3 center=max(rwMeanSignal(p,specular),0.0f);
    const float2 centerCoverage=Coverage.Load(int3(p,0));
    if((centerCoverage.x>0.000001f && centerCoverage.x<0.999999f) ||
       centerCoverage.y<0.999999f)return center; // physical AA mixture, no blur
    const float4 centerShading=CanonicalShading.Load(int3(p,0));
    const float4 centerGeometry=CanonicalGeometry.Load(int3(p,0));
    const uint centerId=CanonicalInstance.Load(int3(p,0));
    const float centerZ=centerGeometry.w;
    if(centerId==0xffffffffu||!isfinite(centerZ)||centerZ<=0.0f||centerZ>=500000.0f)return center;
    const float3 centerN=normalize(centerShading.xyz);
    const float3 centerFace=normalize(centerGeometry.xyz);
    const float centerRoughness=centerShading.w;
    const float3 centerMat=rwMeanFactor(p,specular);
    const float count=max(1.0f,AccumulatedSpecularFP32.Load(int3(p,0)).w);
    const float centerLum=dot(center,float3(0.2126f,0.7152f,0.0722f));
    float3 sum=0.0f;
    float sumW=0.0f;
    // S20F71: independent eligible neighbors measure local positive HDR spikes.
    // The center must not validate itself. RAW FP32 is never modified.
    float otherLumSum=0.0f;
    float otherLumMax=0.0f;
    uint otherCount=0u;
    uint comparableBrightCount=0u;
    const int2 maxPixel=int2(SourceWidth-1,SourceHeight-1);
    [unroll]for(int y=-2;y<=2;++y){
       [unroll]for(int x=-2;x<=2;++x){
         const int2 q=p+int2(x,y);
         if(any(q<0)||any(q>maxPixel))continue;
         // Denoise only within one GPU scene instance. A depth or material
         // similarity is NOT enough to cross a CAD solid / material boundary.
         if(CanonicalInstance.Load(int3(q,0))!=centerId)continue;
         const float2 neighborCoverage=Coverage.Load(int3(q,0));
         if((neighborCoverage.x>0.000001f && neighborCoverage.x<0.999999f) ||
            neighborCoverage.y<0.999999f)continue;
         if(IdentityAnchor.Load(int3(q,0))!=IdentityAnchor.Load(int3(p,0)))continue;
         const float4 geometry=CanonicalGeometry.Load(int3(q,0));
         const float z=geometry.w;
         if(!isfinite(z)||z<=0.0f||z>=500000.0f)continue;
         const float4 guide=CanonicalShading.Load(int3(q,0));
         const float3 n=normalize(guide.xyz);
         const float dotN=saturate(dot(centerN,n));
         if(dotN<0.85f||abs(z-centerZ)>max(0.5f,centerZ*0.005f))continue;
         // Explicit hard-edge guard: avoid joining unrelated faces of the same
         // instance while allowing tessellated smooth cylinders/spheres.
         if(dot(centerFace,normalize(geometry.xyz))<0.65f)continue;
         if(abs(guide.w-centerRoughness)>0.08f)continue;
         // For offsets beyond one pixel, ensure the path is not occluded by
         // a different instance in screen space (5x5 support).
         const int2 midpoint=p+int2(x/2,y/2);
         if(CanonicalInstance.Load(int3(midpoint,0))!=centerId)continue;
         const float3 mat=rwMeanFactor(q,specular);
         if(length(mat-centerMat)>0.12f*max(length(centerMat),0.1f))continue;
         const float3 raw=max(rwMeanSignal(q,specular),0.0f);
         const float lum=dot(raw,float3(0.2126f,0.7152f,0.0722f));
         if((x!=0 || y!=0) && all(isfinite(raw))){
             otherLumSum+=lum;
             otherLumMax=max(otherLumMax,lum);
             comparableBrightCount+=(lum>=0.60f*centerLum)?1u:0u;
             ++otherCount;
         }
         const float spatial=exp(-0.30f*float(x*x+y*y));
         const float normalWeight=pow(dotN,24.0f);
         const float depthWeight=exp(-abs(z-centerZ)/max(0.5f,centerZ*0.003f));
         const float luminanceWeight=exp(-abs(log(1.0f+lum)-log(1.0f+centerLum))*
             (1.0f+0.2f*sqrt(count)));
         const float weight=spatial*normalWeight*depthWeight*luminanceWeight;
         sum+=raw*weight;
         sumW+=weight;
       }
    }
    float3 result=sumW>1.0e-6f?sum/sumW:center;
    // At a polished surface, an isolated rare bright FP32 sample can reject
    // its own ordinary neighbors via the luminance bilateral gate. Compare
    // against independent same-instance neighbors excluding their maximum.
    // Only strongly isolated positive spikes are limited; ordinary Studio
    // highlights and sparse silhouette pixels remain untouched.
    // S20F72: the old 4x-neighbor trigger missed moderate bright speckles.
    // A Studio-light reflection occupies a contiguous neighborhood; only a
    // solitary positive spike is limited. Keep same-instance eligibility and
    // leave sparse silhouettes / mixed coverage untouched.
    if(specular && centerRoughness<0.22f && count>=32.0f &&
       otherCount>=4u && comparableBrightCount<=1u){
        const float baseline=max(0.0f,(otherLumSum-otherLumMax)/float(otherCount-1u));
        const float trigger=0.06f+1.75f*baseline;
        if(centerLum>trigger){
            const float resultLum=dot(max(result,0.0f),float3(0.2126f,0.7152f,0.0722f));
            const float limit=0.05f+1.45f*baseline;
            result*=min(1.0f,limit/max(resultLum,1.0e-6f));
        }
    }
    return max(result,0.0f);
}

// One low-resolution composite sample. AOV inputs and NRD share SourceWidth/Height.
// The color is encoded before upscale, preserving native composition at 100%.
// S20C/F1+F5: common physically linear signal for all new reconstructors.
// Sky is a primary environment sample, has no material factors and must never
// be evaluated as NRD/mean surface radiance multiplied by zero factors.
// S20E_10: canonical geometry-guided RELAX safety region.  This is a
// deterministic edge FALLBACK, not a modification of the NVIDIA vendor output.
// Strong inter-instance, silhouette, occlusion, and genuinely hard-edge regions
// use RW Native 5x5 mean; smooth surface interiors use NVIDIA RELAX with its
// historical plane-distance rejection disabled (QA135/136 only).
float rwRelaxEdgeReliability(int2 p){
    const uint centerId=CanonicalInstance.Load(int3(p,0));
    const float2 coverage=Coverage.Load(int3(p,0));
    if(centerId==0xffffffffu || coverage.x<0.999999f || coverage.y<0.999999f)
        return 0.0f;
    const float4 base=CanonicalShading.Load(int3(p,0));
    const float4 geometry=CanonicalGeometry.Load(int3(p,0));
    const float z0=geometry.w;
    if(!isfinite(z0)||z0<=0.0f||z0>=500000.0f)return 0.0f;
    const float3 n0=normalize(base.xyz);
    const float3 f0=normalize(geometry.xyz);
    const uint anchor=IdentityAnchor.Load(int3(p,0));
    const int2 maxPixel=int2(SourceWidth,SourceHeight)-int2(1,1);
    const int2 dirs[8]={int2(1,0),int2(-1,0),int2(0,1),int2(0,-1),
                        int2(1,1),int2(-1,1),int2(1,-1),int2(-1,-1)};
    float nearestUnsafe=48.0f;
    [unroll]for(int ring=0;ring<6;++ring){
        const int stride=int(1u<<ring); // 1,2,4,8,16,32 pixels: last 5x5 A-trous support
        [unroll]for(int k=0;k<8;++k){
            const int2 q=p+stride*dirs[k];
            if(any(q<0)||any(q>maxPixel)){
                nearestUnsafe=min(nearestUnsafe,float(stride));continue;
            }
            bool unsafeTap=CanonicalInstance.Load(int3(q,0))!=centerId ||
                IdentityAnchor.Load(int3(q,0))!=anchor;
            const float2 qc=Coverage.Load(int3(q,0));
            unsafeTap=unsafeTap || qc.x<0.999999f || qc.y<0.999999f;
            const float4 g=CanonicalGeometry.Load(int3(q,0));
            const float4 n=CanonicalShading.Load(int3(q,0));
            const float zz=g.w;
            unsafeTap=unsafeTap || !isfinite(zz) ||
                abs(zz-z0)>max(0.75f,0.006f*z0) ||
                abs(n.w-base.w)>0.08f;
            const float faceDot=dot(f0,normalize(g.xyz));
            const float shadeDot=dot(n0,normalize(n.xyz));
            // A low-poly smooth cylinder may have adjacent polygon face
            // normals differing strongly; retain it if shading stays smooth.
            unsafeTap=unsafeTap || shadeDot<0.70f ||
                (faceDot<0.65f && shadeDot<0.90f);
            if(unsafeTap)nearestUnsafe=min(nearestUnsafe,float(stride));
        }
    }
    const float t=saturate((nearestUnsafe-2.0f)/30.0f);
    return t*t*(3.0f-2.0f*t);
}
float3 rwRelaxLinear(int2 p){
    const float3 d=max(RELAX_BackEnd_UnpackRadiance(
        DiffuseDenoised.Load(int3(p,0))).xyz,0.0f)*DiffFactor.Load(int3(p,0)).xyz;
    const float3 s=max(RELAX_BackEnd_UnpackRadiance(
        SpecularDenoised.Load(int3(p,0))).xyz,0.0f)*SpecFactor.Load(int3(p,0)).xyz;
    return max(d+s,0.0f);
}
// S20F55 / 0P3-2: paired-current VNDF/Studio sample remains THE NRD input.
// The running FP32 specular mean is NOT passed to RELAX with an unrelated hitT.
// Recover stable Studio reflections AFTER NRD as a convex blend on fully
// covered smooth metal. Not an additive second light or an AA filter.
float3 rwProgressiveStudioHybridSpecular(int2 p,float3 nrdSpec){
    if((DebugView!=159u && DebugView!=160u) || (Reserved&4u)==0u)return nrdSpec;
    const float4 centerGuide=CanonicalShading.Load(int3(p,0));
    const float rough=centerGuide.w;
    if(rough>=0.16f || !isfinite(rough))return nrdSpec;
    // DiffFactor of a near-perfect metal is at the material-factor floor 0.02;
    // this is a material proxy, NOT an authored metallic parameter.
    const float3 diffFactor=DiffFactor.Load(int3(p,0)).rgb;
    if(max(diffFactor.r,max(diffFactor.g,diffFactor.b))>0.055f)return nrdSpec;
    const float sampleCount=AccumulatedSpecularFP32.Load(int3(p,0)).w;
    if(!isfinite(sampleCount) || sampleCount<=8.0f)return nrdSpec;
    const float3 meanSpec=max(AccumulatedSpecularFP32.Load(int3(p,0)).rgb,0.0f);
    if(!all(isfinite(meanSpec)))return nrdSpec;
    const uint id=CanonicalInstance.Load(int3(p,0));
    const float centerZ=CanonicalGeometry.Load(int3(p,0)).w;
    if(id==0xffffffffu || !isfinite(centerZ) || centerZ<=0.0f)return nrdSpec;
    const float3 n=normalize(centerGuide.xyz);
    float neighborSum=0.0f,neighborMaximum=0.0f;
    uint neighborCount=0u;
    const int2 extent=int2(SourceWidth,SourceHeight);
    [unroll]for(int y=-1;y<=1;++y){
        [unroll]for(int x=-1;x<=1;++x){
            if(x==0 && y==0)continue;
            const int2 q=p+int2(x,y);
            if(any(q<int2(0,0)) || any(q>=extent))continue;
            if(CanonicalInstance.Load(int3(q,0))!=id)continue;
            const float4 g=CanonicalShading.Load(int3(q,0));
            const float z=CanonicalGeometry.Load(int3(q,0)).w;
            if(!isfinite(z) || abs(z-centerZ)>max(0.5f,0.005f*centerZ) ||
               abs(g.w-rough)>0.025f || dot(n,normalize(g.xyz))<0.965f)continue;
            const float3 m=max(AccumulatedSpecularFP32.Load(int3(q,0)).rgb,0.0f);
            if(!all(isfinite(m)))continue;
            const float lum=dot(m,float3(0.2126f,0.7152f,0.0722f));
            neighborSum+=lum;
            neighborMaximum=max(neighborMaximum,lum);
            ++neighborCount;
        }
    }
    // Exclude one neighbor maximum, otherwise a single other firefly can
    // validate an isolated central outlier. Sparse boundaries stay untouched.
    float3 stableMean=meanSpec;
    if(neighborCount>=4u){
        const float reference=(neighborSum-neighborMaximum)/float(neighborCount-1u);
        const float centerLum=dot(meanSpec,float3(0.2126f,0.7152f,0.0722f));
        // Very permissive 8x HDR tolerance, preserves broad/small softboxes
        // while trimming isolated bright spikes in the cumulative mean.
        const float limit=0.05f+8.0f*reference;
        stableMean*=min(1.0f,limit/max(centerLum,1.0e-6f));
    }
    const float polish=saturate((0.16f-rough)/0.10f);
    const float settled=saturate((sampleCount-8.0f)/56.0f);
    const float weight=0.72f*polish*settled*settled*(3.0f-2.0f*settled);
    // Convex combination, NEVER current + mean; avoids double-counting Studio.
    return lerp(nrdSpec,stableMean,weight);
}

// PFC-3 / QA163: screen-space, source-linear Studio Direct reconstruction.
// RELAX has denoised ONLY Other (current-sample input) for this QA; Studio
// is not present in the vendor signal and is restored exactly ONCE here.
// The physical HDR mean and QA158/159/161 reconstruction remain unchanged.
float3 rwPfc3StudioDirect(int2 p){
    const float4 studioCenter=Qa161StudioDirectMean.Load(int3(p,0));
    if(studioCenter.a<0.5f || !all(isfinite(studioCenter)))
        return float3(1.0e5f,0.0f,1.0e5f); // explicit magenta error downstream
    const float3 center=max(studioCenter.rgb,0.0f);
    // Do not spatially invent light where we lack valid geometry/coverage.
    if(studioCenter.a<8.0f)return center;
    const uint id=CanonicalInstance.Load(int3(p,0));
    const float2 cv=Coverage.Load(int3(p,0));
    const float4 sh=CanonicalShading.Load(int3(p,0));
    const float4 geo=CanonicalGeometry.Load(int3(p,0));
    if(id==0xffffffffu || cv.x<0.999999f || cv.y<0.999999f ||
       !isfinite(geo.w) || geo.w<=0.0f)return center;
    const float3 n=normalize(sh.xyz);
    const float3 face=normalize(geo.xyz);
    const int2 extent=int2(SourceWidth,SourceHeight);
    const uint anchor=IdentityAnchor.Load(int3(p,0));
    const float3 centerFactor=SpecFactor.Load(int3(p,0)).rgb;
    const float3 lumWeights=float3(0.2126f,0.7152f,0.0722f);
    float3 weighted=0.0f;
    float weightSum=0.0f;
    float neighborLuminance=0.0f;
    uint neighbors=0u;
    [loop]for(int y=-2;y<=2;++y){
        [loop]for(int x=-2;x<=2;++x){
            const int2 q=p+int2(x,y);
            if(any(q<0)||any(q>=extent))continue;
            if(CanonicalInstance.Load(int3(q,0))!=id ||
               IdentityAnchor.Load(int3(q,0))!=anchor)continue;
            const float2 coverage=Coverage.Load(int3(q,0));
            if(coverage.x<0.999999f || coverage.y<0.999999f)continue;
            const float4 guide=CanonicalShading.Load(int3(q,0));
            const float4 g=CanonicalGeometry.Load(int3(q,0));
            if(!isfinite(g.w) || abs(g.w-geo.w)>max(0.5f,0.005f*geo.w) ||
               abs(guide.w-sh.w)>0.025f || dot(n,normalize(guide.xyz))<0.965f ||
               dot(face,normalize(g.xyz))<0.65f)continue;
            if(length(SpecFactor.Load(int3(q,0)).rgb-centerFactor)>
               max(length(centerFactor)*0.10f,0.015f))continue;
            const float4 st=Qa161StudioDirectMean.Load(int3(q,0));
            if(st.a<0.5f || !all(isfinite(st)))continue;
            const float3 sample=max(st.rgb,0.0f);
            const float w=exp(-0.40f*float(x*x+y*y))*
                pow(saturate(dot(n,normalize(guide.xyz))),48.0f);
            weighted+=w*sample;
            weightSum+=w;
            if(x!=0 || y!=0){neighborLuminance+=dot(sample,lumWeights);neighbors++;}
        }
    }
    if(weightSum<=1.0e-5f)return center;
    float3 reconstructed=weighted/weightSum;
    // Sparse surface boundaries: no unproven luminance clipping.
    // With valid neighbors, trim a local isolated positive spike only;
    // this is a reconstruction policy, never a mutation of RAW FP32.
    if(neighbors>=4u){
        const float neighborReference=neighborLuminance/float(neighbors);
        const float limit=0.05f+3.0f*neighborReference;
        const float resultLum=dot(reconstructed,lumWeights);
        reconstructed*=min(1.0f,limit/max(resultLum,1.0e-6f));
    }
    return reconstructed;
}
float3 rwPfc3ReconstructionLinear(int2 p){
    const float2 coverage=Coverage.Load(int3(p,0));
    if((coverage.x>0.000001f && coverage.x<0.999999f) ||
        coverage.y<0.999999f || CanonicalInstance.Load(int3(p,0))==0xffffffffu)
        return max(PhysicalMeanHDR.Load(int3(p,0)).rgb,0.0f);
    const float4 studio=Qa161StudioDirectMean.Load(int3(p,0));
    const float4 other=Qa161OtherSpecularMean.Load(int3(p,0));
    if(studio.a<0.5f || other.a<0.5f)return float3(100000.0f,0.0f,100000.0f);
    const float3 diffuse=max(RELAX_BackEnd_UnpackRadiance(
        DiffuseDenoised.Load(int3(p,0))).xyz,0.0f)*DiffFactor.Load(int3(p,0)).rgb;
    const float3 otherDenoised=max(RELAX_BackEnd_UnpackRadiance(
        SpecularDenoised.Load(int3(p,0))).xyz,0.0f);
    const float3 studioReconstructed=rwPfc3StudioDirect(p);
    // Conservation of ESTIMATOR before filtering: Studio+Other=Total.
    // Final denoised result is intentionally not identical to noisy Total.
    // No post-RELAX full FP32 mean and no double-counted Studio.
    return max(diffuse+(otherDenoised+studioReconstructed)*
        SpecFactor.Load(int3(p,0)).rgb,0.0f);
}

// S20F72: extremely local post-REBLUR dark pinhole guard for polished surfaces.
// No global blur: a true reflection boundary has dark neighbors and therefore
// fails the 6-of-8 independent-support requirement. The physical FP32 mean
// also has to support a brighter signal; this guard cannot create light from
// neighbor output alone. Only QA105 calls it, never QA158 or Interactive.
float3 rwReblurSpecularPinholeGuard(int2 p){
    const float3 denoised=max(REBLUR_BackEnd_UnpackRadianceAndNormHitDist(
        SpecularDenoised.Load(int3(p,0))).rgb,0.0f);
    const float4 centerGuide=CanonicalShading.Load(int3(p,0));
    if(centerGuide.w>=0.22f || !all(isfinite(denoised)))return denoised;
    const uint id=CanonicalInstance.Load(int3(p,0));
    const float2 coverage=Coverage.Load(int3(p,0));
    const float4 geometry=CanonicalGeometry.Load(int3(p,0));
    if(id==0xffffffffu || coverage.x<0.999999f || coverage.y<0.999999f ||
       !isfinite(geometry.w) || geometry.w<=0.0f)return denoised;
    const float3 lumW=float3(0.2126f,0.7152f,0.0722f);
    const float centerLum=dot(denoised,lumW);
    const float rawLum=dot(max(AccumulatedSpecularFP32.Load(int3(p,0)).rgb,0.0f),lumW);
    if(rawLum<max(0.20f,centerLum*1.70f))return denoised;
    const float3 factor=SpecFactor.Load(int3(p,0)).rgb;
    const int2 extent=int2(SourceWidth,SourceHeight);
    const uint anchor=IdentityAnchor.Load(int3(p,0));
    const float3 n=normalize(centerGuide.xyz);
    float3 brightSum=0.0f;
    uint brightCount=0u;
    [unroll]for(int dy=-1;dy<=1;++dy){
        [unroll]for(int dx=-1;dx<=1;++dx){
            if(dx==0 && dy==0)continue;
            const int2 q=p+int2(dx,dy);
            if(any(q<0)||any(q>=extent))continue;
            if(CanonicalInstance.Load(int3(q,0))!=id ||
               IdentityAnchor.Load(int3(q,0))!=anchor)continue;
            const float2 cv=Coverage.Load(int3(q,0));
            if(cv.x<0.999999f || cv.y<0.999999f)continue;
            const float4 guide=CanonicalShading.Load(int3(q,0));
            const float4 geo=CanonicalGeometry.Load(int3(q,0));
            if(!isfinite(geo.w) ||
               abs(geo.w-geometry.w)>max(0.5f,0.005f*geometry.w) ||
               dot(n,normalize(guide.xyz))<0.965f ||
               abs(guide.w-centerGuide.w)>0.025f)continue;
            if(length(SpecFactor.Load(int3(q,0)).rgb-factor)>
               max(0.015f,0.10f*length(factor)))continue;
            const float3 sample=max(REBLUR_BackEnd_UnpackRadianceAndNormHitDist(
                SpecularDenoised.Load(int3(q,0))).rgb,0.0f);
            if(!all(isfinite(sample)))continue;
            if(dot(sample,lumW)>=max(0.3f,centerLum*2.3f)){
                brightSum+=sample;
                ++brightCount;
            }
        }
    }
    if(brightCount<6u)return denoised;
    // Reinstate only a fraction; preserve REBLUR as the principal estimator.
    return lerp(denoised,brightSum/float(brightCount),0.65f);
}

float3 rwPrimaryEmission(int2 p){
    if((Reserved&16u)==0u)return 0.0f;
    return PrimaryEmissionMean.Load(int3(p,0)).rgb;
}
float3 rwReconstructionLinear(int2 p){
    // S20E_19A/B: coherent metric RELAX excludes sky in vendor pack.
    // The existing GPU PhysicalMeanHDR is the authoritative LINEAR radiance
    // for misses and fractional/multi-identity coverage. Never remodulate
    // NVIDIA's zero sky AOV, and never blend different canonical instances.
    // Evaluate BEFORE ordinary RELAX and BEFORE exposure/ACES/sRGB.
    if(DebugView==0u || DebugView==152u || DebugView==157u || DebugView==158u || DebugView==159u || DebugView==160u){
        const float2 coverage=Coverage.Load(int3(p,0));
        const bool mixed=(coverage.x>0.000001f && coverage.x<0.999999f) ||
            coverage.y<0.999999f;
        if(mixed || CanonicalInstance.Load(int3(p,0))==0xffffffffu)
            return max(PhysicalMeanHDR.Load(int3(p,0)).rgb,0.0f);
        if(DebugView==159u || DebugView==160u){
            const float3 diffuse=max(RELAX_BackEnd_UnpackRadiance(
                DiffuseDenoised.Load(int3(p,0))).xyz,0.0f)*DiffFactor.Load(int3(p,0)).rgb;
            const float3 currentSpec=max(RELAX_BackEnd_UnpackRadiance(
                SpecularDenoised.Load(int3(p,0))).xyz,0.0f);
            const float3 hybridSpec=rwProgressiveStudioHybridSpecular(p,currentSpec);
            return max(diffuse+hybridSpec*SpecFactor.Load(int3(p,0)).rgb,0.0f);
        }
        return rwRelaxLinear(p)+rwPrimaryEmission(p);
    }
    // S20F90: genuine Interactive REBLUR, one paired current sample, native
    // HDR unpack BEFORE display mapping. Mixed subpixel coverage and misses
    // use the physical signal, exactly as accepted RELAX does.
    if((DebugView>=165u && DebugView<=168u) || (DebugView==170u || DebugView==172u || DebugView==174u)){
        const float2 cov=Coverage.Load(int3(p,0));
        const bool mixed=(cov.x>0.000001f && cov.x<0.999999f) || cov.y<0.999999f;
        if(mixed || CanonicalInstance.Load(int3(p,0))==0xffffffffu)
            return max(PhysicalMeanHDR.Load(int3(p,0)).rgb,0.0f);
        const float3 d=max(REBLUR_BackEnd_UnpackRadianceAndNormHitDist(
            DiffuseDenoised.Load(int3(p,0))).rgb,0.0f)*DiffFactor.Load(int3(p,0)).rgb;
        const float3 s=max(REBLUR_BackEnd_UnpackRadianceAndNormHitDist(
            SpecularDenoised.Load(int3(p,0))).rgb,0.0f)*SpecFactor.Load(int3(p,0)).rgb;
        return max(d+s,0.0f)+rwPrimaryEmission(p);
    }
    if(DebugView==163u)return rwPfc3ReconstructionLinear(p);
    // S20E_10: 3-way RELAX A/B shares the SAME progressive FP32 signal,
    // jitter, material factors, and temporal reset policy. Only plane gate
    // and canonical boundary fallback differ; 000 remains legacy baseline.
    if(DebugView>=134u && DebugView<=152u){
        if(DebugView==135u || DebugView==136u){
            // The vendor A-trous patch writes this sentinel on its LAST pass.
            // A stale or unpatched NVIDIA cache MUST fail visibly (magenta).
            const float proof=SpecularDenoised.Load(int3(p,0)).a;
            if(abs(proof-1793.0f)>0.25f)return float3(1.0f,0.0f,1.0f);
        }
        const float3 relax=rwRelaxLinear(p);
        if(DebugView!=136u)return relax;
        const float3 nativeD=rwReconstructMean(p,false)*DiffFactor.Load(int3(p,0)).rgb;
        const float3 nativeS=rwReconstructMean(p,true)*SpecFactor.Load(int3(p,0)).rgb;
        const float3 safe=max(nativeD+nativeS,0.0f);
        return lerp(safe,relax,rwRelaxEdgeReliability(p));
    }
    // QA125: read the TRUE progressive linear radiance, never mean(L/F)*F(last).
    // Sky, mixed-pixel coverage and ordinary primary hits use the SAME mean.
    if(DebugView==125u || (DebugView>=126u && DebugView<=132u))
        return max(PhysicalMeanHDR.Load(int3(p,0)).rgb,0.0f);
    const float2 coverage=Coverage.Load(int3(p,0));
    if((coverage.x>0.000001f && coverage.x<0.999999f) ||
       coverage.y<0.999999f)
        return max(PhysicalMeanHDR.Load(int3(p,0)).rgb,0.0f); // correct multi-ID AA

    if(CanonicalInstance.Load(int3(p,0))==0xffffffffu ||
       ViewZ.Load(int3(p,0))>500000.0f)
        return max(rwMeanSignal(p,false),0.0f); // primary miss, linear HDRI
    if(DebugView==119u || DebugView==120u || DebugView==124u)
        return saturate(rwMeanSignal(p,false)); // categorical RGB, no BRDF factors
    if(DebugView==106u || DebugView==107u || (DebugView>=110u && DebugView<=123u)){
        // 107 uses exactly the same FP32 mean, but WITHOUT spatial filtering.
        const bool filter=(DebugView==106u);
        const float3 d=(filter?rwReconstructMean(p,false):max(rwMeanSignal(p,false),0.0f))*
            DiffFactor.Load(int3(p,0)).rgb;
        const float3 s=(filter?rwReconstructMean(p,true):max(rwMeanSignal(p,true),0.0f))*
            SpecFactor.Load(int3(p,0)).rgb;
        return max(d+s,0.0f)+rwPrimaryEmission(p);
    }
    if(DebugView==109u){
        // REBLUR per-dispatch input vs denoised output, in demodulated
        // LINEAR radiance before factor/exposure. Left half: DIFFUSE delta;
        // right half: SPECULAR delta. Display gain 4 is diagnostic only.
        const bool spec=(p.x>=int(SourceWidth/2u));
        const float3 incoming=max(spec?CurrentSpecularSample.Load(int3(p,0)).rgb:
            CurrentDiffuseSample.Load(int3(p,0)).rgb,0.0f);
        const float3 reconstructed=max(REBLUR_BackEnd_UnpackRadianceAndNormHitDist(
            (spec?SpecularDenoised.Load(int3(p,0)):DiffuseDenoised.Load(int3(p,0)))).rgb,0.0f);
        const float3 material=spec?SpecFactor.Load(int3(p,0)).rgb:DiffFactor.Load(int3(p,0)).rgb;
        return abs(incoming-reconstructed)*max(material,0.0f)*4.0f;
    }
    if(DebugView==105u || DebugView==108u || DebugView==133u){
        const float3 d=max(REBLUR_BackEnd_UnpackRadianceAndNormHitDist(
            DiffuseDenoised.Load(int3(p,0))).rgb,0.0f)*DiffFactor.Load(int3(p,0)).rgb;
        const float3 s=(DebugView==105u ? rwReblurSpecularPinholeGuard(p) :
            max(REBLUR_BackEnd_UnpackRadianceAndNormHitDist(
                SpecularDenoised.Load(int3(p,0))).rgb,0.0f)) *
            SpecFactor.Load(int3(p,0)).rgb;
        return max(d+s,0.0f)+rwPrimaryEmission(p);
    }
    return 0.0f; // only QA105..107 can call this helper
}
// S20E_16: QA148 forensic atlas (temporarily replaces its black beauty image).
// The same metric NRD dispatch still runs. Panel data are sampled from the
// ACTUAL GPU resources bound to the NVIDIA reconstruction pass. No guessed
// CPU values, artificial NRD fallback, tone-map over a diagnostic color, or
// extra UAV is introduced. QA134 and all regular production views are intact.
float4 rwS20E16MetricAtlas(int2 p){
    const int2 total=int2(SourceWidth,SourceHeight);
    const int2 half=max(total/2,int2(1,1));
    const bool right=p.x>=half.x;
    const bool bottom=p.y>=half.y;
    const int2 local=p-int2(right?half.x:0,bottom?half.y:0);
    const int2 panelExtent=int2(right?total.x-half.x:half.x,bottom?total.y-half.y:half.y);
    const int2 src=clamp(int2((float2(local)+0.5f)*float2(total)/
        float2(max(panelExtent,int2(1,1)))),int2(0,0),total-1);
    if(!right&&!bottom){
        // TOP LEFT: ACTUAL NRD IN_VIEWZ in metres. Green = valid + in range;
        // red = outside 500 m denoising range, yellow = zero/negative depth,
        // magenta = non-finite. This tests the NVIDIA viewZ gate directly.
        const float z=ViewZ.Load(int3(src,0));
        if(!isfinite(z))return float4(1.0f,0.0f,1.0f,1.0f);
        if(z<=0.0f)return float4(1.0f,1.0f,0.0f,1.0f);
        if(z>=(DebugView==148u || DebugView==151u?500.0f:500000.0f))return float4(1.0f,0.0f,0.0f,1.0f);
        return float4(0.0f,0.25f+0.75f*sqrt(saturate(z/(DebugView==148u || DebugView==151u?500.0f:500000.0f))),0.0f,1.0f);
    }
    if(right&&!bottom){
        // TOP RIGHT: independent physical FP32 mean BEFORE vendor packing.
        return float4(encode(max(PhysicalMeanHDR.Load(int3(src,0)).rgb,0.0f)),1.0f);
    }
    if(!right&&bottom){
        // BOTTOM LEFT: genuine NRD RELAX output AFTER vendor unpack / factors.
        return float4(encode(rwRelaxLinear(src)),1.0f);
    }
    // BOTTOM RIGHT: NVIDIA OUT_VALIDATION tile 2: linear ViewZ validation.
    // Native NRD atlas is 4x4; tile 2 is at column=2,row=0.
    const int2 tileStart=int2(total.x/2,0);
    const int2 tileSize=max(total/4,int2(1,1));
    const int2 tileCoord=clamp(tileStart+int2(float2(src)*float2(tileSize)/
        float2(total)),int2(0,0),total-1);
    return float4(NrdValidation.Load(int3(tileCoord,0)).rgb,1.0f);
}
// S20F57 QA160.1: readable full-beauty forensic atlas (NO tracing changes).
// The first three tiles are COMPLETE, remodulated images rather than isolated
// specular, which may be black on metallic/low-signal pixels. Source pixels
// are remapped from DISPLAY space independently of the native RT resolution.
// TL QA158-equivalent (RELAX + correct mixed/sky physical fallback)
// TR RAW PhysicalMeanHDR (including sky / diffuse), unchanged accumulated data
// BL QA159-equivalent full hybrid beauty, including mixed/sky fallback
// BR absolute-gated, surface-local specular FP32/RELAX outlier map (linear HDR).
float3 rwQa1601RelaxBeauty(int2 p){
    const float2 coverage=Coverage.Load(int3(p,0));
    const bool mixed=(coverage.x>0.000001f && coverage.x<0.999999f) ||
        coverage.y<0.999999f;
    if(mixed || CanonicalInstance.Load(int3(p,0))==0xffffffffu)
        return max(PhysicalMeanHDR.Load(int3(p,0)).rgb,0.0f);
    return rwRelaxLinear(p);
}
float3 rwQa1601FireflyMap(int2 p){
    const uint identity=CanonicalInstance.Load(int3(p,0));
    if(identity==0xffffffffu)return float3(0.035f,0.035f,0.035f);
    const float3 factor=max(SpecFactor.Load(int3(p,0)).rgb,0.0f);
    const float3 relax=max(RELAX_BackEnd_UnpackRadiance(
        SpecularDenoised.Load(int3(p,0))).xyz,0.0f)*factor;
    const float3 mean=AccumulatedSpecularFP32.Load(int3(p,0)).rgb*factor;
    if(!all(isfinite(relax)) || !all(isfinite(mean)))
        return float3(1.0f,0.0f,1.0f);
    const float3 luminosity=float3(0.2126f,0.7152f,0.0722f);
    const float baseLum=dot(relax,luminosity);
    const float meanLum=dot(max(mean,0.0f),luminosity);
    const float ratio=(meanLum+0.0001f)/(baseLum+0.0001f);
    // A 3x3 surface-consistent local reference distinguishes an isolated
    // outlier from a broad real Studio reflection. Display threshold only:
    // it DOES NOT change FP32, RELAX, or the QA159 hybrid.
    const float4 center=CanonicalShading.Load(int3(p,0));
    const float zCenter=CanonicalGeometry.Load(int3(p,0)).w;
    float neighborSum=0.0f;
    float brightest=0.0f;
    uint valid=0u;
    [unroll]for(int y=-1;y<=1;++y){
        [unroll]for(int x=-1;x<=1;++x){
            if(x==0 && y==0)continue;
            const int2 q=p+int2(x,y);
            if(any(q<int2(0,0)) || any(q>=int2(SourceWidth,SourceHeight)))continue;
            if(CanonicalInstance.Load(int3(q,0))!=identity)continue;
            const float4 guide=CanonicalShading.Load(int3(q,0));
            const float z=CanonicalGeometry.Load(int3(q,0)).w;
            if(!isfinite(z) || !isfinite(zCenter) ||
               abs(z-zCenter)>max(0.5f,0.005f*zCenter) ||
               abs(guide.w-center.w)>0.025f ||
               dot(guide.xyz,center.xyz)<0.965f)continue;
            const float3 nearby=AccumulatedSpecularFP32.Load(int3(q,0)).rgb *
                max(SpecFactor.Load(int3(q,0)).rgb,0.0f);
            if(!all(isfinite(nearby)))continue;
            const float brightness=dot(max(nearby,0.0f),luminosity);
            neighborSum+=brightness;
            brightest=max(brightest,brightness);
            ++valid;
        }
    }
    const float reference=valid>=4u?
        (neighborSum-brightest)/float(valid-1u):0.0f;
    const bool enoughNeighbors=valid>=4u;
    const bool brightEnough=meanLum>0.25f;
    const bool excessive=ratio>4.0f;
    const bool spatialSpike=enoughNeighbors &&
        meanLum>max(0.25f,8.0f*reference+0.05f);
    if(brightEnough && excessive && spatialSpike)
        return lerp(float3(0.25f,0.01f,0.0f),float3(1.0f,0.06f,0.0f),
            saturate(log2(max(ratio,1.0f))/10.0f));
    // Yellow means a potential strong FP32/RELAX mismatch, but the 3x3
    // validity test was inconclusive. Keep it separate from verified spikes.
    if(brightEnough && excessive && !enoughNeighbors)
        return float3(0.45f,0.32f,0.02f);
    // Muted blue = RELAX brighter; muted grey = no isolated outlier.
    if(baseLum>0.25f && ratio<0.25f)
        return float3(0.035f,0.08f,0.20f);
    return float3(0.035f,0.035f,0.035f);
}
// QA161: compare independently accumulated pre-NRD specular channels.
// Red in bottom-right indicates a conservation error, not a firefly.
float4 rwQa161Atlas(uint2 displayPixel){
    const uint2 split=uint2((Width+1u)/2u,(Height+1u)/2u);
    const uint2 quadrant=uint2(displayPixel.x>=split.x?1u:0u,
                               displayPixel.y>=split.y?1u:0u);
    const uint2 origin=quadrant*split;
    const uint2 extent=uint2(quadrant.x!=0u?Width-origin.x:split.x,
                             quadrant.y!=0u?Height-origin.y:split.y);
    const float2 uv=(float2(displayPixel-origin)+0.5f)/
        float2(max(extent,uint2(1u,1u)));
    const int2 p=clamp(int2(uv*float2(SourceWidth,SourceHeight)),
        int2(0,0),int2(SourceWidth-1,SourceHeight-1));
    if(CanonicalInstance.Load(int3(p,0))==0xffffffffu)return float4(0,0,0,1);
    // S20F60: distinguish a missing/unwritten Studio/Other AOV from
    // a real conservation failure. Alpha is the sample count written by DXR.
    const float4 studioAov=Qa161StudioDirectMean.Load(int3(p,0));
    const float4 otherAov=Qa161OtherSpecularMean.Load(int3(p,0));
    if(studioAov.a<0.5f || otherAov.a<0.5f)
        return float4(1.0f,0.0f,1.0f,1.0f); // magenta: AOV NOT WRITTEN
    const float3 f=SpecFactor.Load(int3(p,0)).rgb;
    const float3 studio=studioAov.rgb*f;
    const float3 other=otherAov.rgb*f;
    const float3 total=AccumulatedSpecularFP32.Load(int3(p,0)).rgb*f;
    float3 selected=0.0f;
    if(quadrant.x==0u && quadrant.y==0u)selected=studio;
    else if(quadrant.x==1u && quadrant.y==0u)selected=other;
    else if(quadrant.x==0u)selected=total;
    else {
        const float discrepancy=dot(abs((studio+other)-total),float3(0.2126f,0.7152f,0.0722f));
        const float reference=max(1.0e-5f,dot(abs(total),float3(0.2126f,0.7152f,0.0722f)));
        const float relative=discrepancy/reference;
        return float4(saturate(relative*16.0f),0.0f,0.0f,1.0f);
    }
    if(!all(isfinite(selected)))return float4(1,0,1,1);
    return float4(encode(max(selected,0.0f)),1.0f);
}

float4 rwQa160Atlas(uint2 displayPixel){
    const uint2 split=uint2((Width+1u)/2u,(Height+1u)/2u);
    const uint2 quadrant=uint2(displayPixel.x>=split.x?1u:0u,
                               displayPixel.y>=split.y?1u:0u);
    const uint2 origin=quadrant*split;
    const uint2 extent=uint2(quadrant.x!=0u?Width-origin.x:split.x,
                             quadrant.y!=0u?Height-origin.y:split.y);
    const float2 uv=(float2(displayPixel-origin)+0.5f)/
        float2(max(extent,uint2(1u,1u)));
    const int2 p=clamp(int2(uv*float2(SourceWidth,SourceHeight)),
        int2(0,0),int2(SourceWidth-1,SourceHeight-1));
    if(quadrant.x==1u && quadrant.y==1u)
        return float4(rwQa1601FireflyMap(p),1.0f);
    float3 linearColor=0.0f;
    if(quadrant.y==0u && quadrant.x==0u)
        linearColor=rwQa1601RelaxBeauty(p);
    else if(quadrant.y==0u)
        linearColor=max(PhysicalMeanHDR.Load(int3(p,0)).rgb,0.0f);
    else
        linearColor=rwReconstructionLinear(p); // exact QA159 full-beauty path
    if(!all(isfinite(linearColor)))return float4(1.0f,0.0f,1.0f,1.0f);
    return float4(encode(linearColor),1.0f);
}

float4 sampleComposed(int2 p){
    // RT_TEMPORAL_0A: private GPU mask, no editor controls or readback.
    // R: TRUE subpixel/multi-surface coverage uses physical HDR (may be noisy).
    // G: ordinary surface uses remodulated NVIDIA RELAX.
    // B: primary motion validity missing (raw guide.w); it is NOT a vendor
    // history-confidence signal and does not itself imply the red/raw path.
    if(DebugView==0u && (Reserved & 2u)!=0u){
        const float2 cov=Coverage.Load(int3(p,0));
        const bool realMix=(cov.x>0.000001f && cov.x<0.999999f) ||
            cov.y<0.999999f;
        const bool hasPrimaryHit=CanonicalInstance.Load(int3(p,0))!=0xffffffffu;
        const bool validMv=MotionGuide.Load(int3(p,0)).w>0.5f;
        return float4(realMix?1.0f:0.0f,
            (hasPrimaryHit && !realMix)?1.0f:0.0f,
            (hasPrimaryHit && !validMv)?1.0f:0.0f,1.0f);
    }
    if(DebugView>=148u && DebugView<=151u)return rwS20E16MetricAtlas(p);
    if(DebugView==119u || DebugView==120u || DebugView==124u ||
       DebugView==127u || DebugView==128u)
        return float4(rwReconstructionLinear(p),1.0f); // pure diagnostic colors
    // NVIDIA's OUT_VALIDATION is a color-coded diagnostic atlas. It must
    // bypass RELAX remodulation, the tone mapper, and display exposure.
    if(DebugView==145u)return float4(NrdValidation.Load(int3(p,0)).rgb,1.0f);
    if(DebugView==0u || DebugView==157u || DebugView==158u || DebugView==159u || DebugView==163u || (DebugView>=105u && DebugView<=152u) || ((DebugView>=165u && DebugView<=168u) || (DebugView==170u || DebugView==172u || DebugView==174u)))
        return float4(encode(rwReconstructionLinear(p)),1.0f);
    // RAW/normal/hit-distance QA signal was written directly into Frame u0.
    if(DebugView==3u||DebugView==52u||DebugView==53u||DebugView==58u||DebugView==70u||DebugView==71u||DebugView==73u||DebugView==74u)
        return OriginalColor.Load(int3(p,0));
    // NVIDIA validation 4x4 atlas is always shown byte-for-byte in QA 80.
    if(DebugView==80u)return float4(NrdValidation.Load(int3(p,0)).rgb,1.0f);
    // NVIDIA documented indices: 8 = diffuse frames, 11 = specular frames.
    // Left vs right: documented 4-row vs screenshot-aligned 3-row crop.
    // Top = native colors; bottom = display-only RGB x16.
    if(DebugView==81u)return float4(rwS19HHistoryCrop(p,8u),1.0f);
    if(DebugView==82u)return float4(rwS19HHistoryCrop(p,11u),1.0f);
    if(DebugView==83u)return rwS19HGeometryGate(p);
    // S19J: fail closed. The green marker is authored ONLY by the instrumented
    // NVIDIA final A-trous pass with active plane gate bypass (probe 8).
    if(DebugView==91u){
        const float4 proof=SpecularDenoised.Load(int3(p,0));
        return abs(proof.a-769.0f)<0.25f?float4(0.0f,1.0f,0.0f,1.0f):
            float4(1.0f,0.0f,1.0f,1.0f);
    }
    // S19M: fail-closed marker from real final NVIDIA A-trous pass.
    if(DebugView==104u){
        const float4 proof=SpecularDenoised.Load(int3(p,0));
        return abs(proof.a-1537.0f)<0.25f?float4(0.0f,1.0f,0.0f,1.0f):
            float4(1.0f,0.0f,1.0f,1.0f);
    }
    // S19L: proof comes from the executed NVIDIA final A-trous pass.
    // The vendor path must use two separate normal fields: face for geometry,
    // shading normal for all remaining RELAX weights.
    if(DebugView==101u){
        const float4 proof=SpecularDenoised.Load(int3(p,0));
        return abs(proof.a-1281.0f)<0.25f?float4(0.0f,1.0f,0.0f,1.0f):
            float4(1.0f,0.0f,1.0f,1.0f);
    }
    // S19K: GREEN confirms the genuine edge-protected vendor branch (probe 13),
    // absent instrumentation or stale vendor binaries MUST fail MAGENTA.
    if(DebugView==96u){
        const float4 proof=SpecularDenoised.Load(int3(p,0));
        return abs(proof.a-1025.0f)<0.25f?float4(0.0f,1.0f,0.0f,1.0f):
            float4(1.0f,0.0f,1.0f,1.0f);
    }
    // S19I: these values originate from the executed NVIDIA RELAX A-trous
    // shader in its final pass, not a RW-side reconstruction of the gate.
    // RGB is already 0..1 diagnostic data; NO RELAX unpack, remod or tonemap.
    if(DebugView>=84u && DebugView<=88u){
        const float4 internalWeights=SpecularDenoised.Load(int3(p,0));
        // Fail visibly when instrumented NVIDIA DLL or diagnostic frame marker is missing.
        // The QA-only vendor last pass writes an FP16-exact sentinel to alpha.
        if(abs(internalWeights.a-513.0f)>0.25f)return float4(1.0f,0.0f,1.0f,1.0f);
        return float4(saturate(internalWeights.rgb),1.0f);
    }
    if(ViewZ.Load(int3(p,0))>500000.0f)return OriginalColor.Load(int3(p,0));
    // S19G / 75..79: inspect the REAL R32_FLOAT SRV consumed by RELAX,
    // not an idealized debug value written into Frame by closest hit.
    // ReferenceNormal.w contains an independent FP32 copy of the *raw* hit Z.
    // No special NRD depth mode or depth format change is made in these views.
    if(DebugView>=75u && DebugView<=79u){
        const float z=ViewZ.Load(int3(p,0));
        const float raw=ReferenceNormal.Load(int3(p,0)).w;
        // Fixed monotone diagnostic display, identical for 75 and 76.
        // Not a comparison metric by itself: use 79 for bit-exact integrity.
        if(DebugView==75u || DebugView==76u){
            const float displayed=(DebugView==75u)?raw:z;
            const float t=saturate(log2(1.0f+max(displayed,0.0f))/16.0f);
            return float4(t,t,t,1.0f);
        }
        // 79: pixelwise IEEE-754 comparison after two INDEPENDENT FP32 stores.
        // BLACK = bit-identical; RED = not bit-identical, even if difference
        // is too small for a visible grayscale depth delta. GREEN = relative
        // magnitude >=1e-6. BLUE = invalid/nonfinite input.
        if(DebugView==79u){
            const bool finite=isfinite(raw) && isfinite(z);
            const bool equal=asuint(raw)==asuint(z);
            const float relative=finite?abs(raw-z)/max(max(abs(raw),abs(z)),1.0f):0.0f;
            return float4(finite&&!equal?1.0f:0.0f,
                saturate(relative*1.0e6f),finite?0.0f:1.0f,1.0f);
        }
        if(DebugView==77u){
            const int2 end=int2(SourceWidth,SourceHeight)-1;
            const int2 xl=max(p-int2(1,0),int2(0,0));
            const int2 xr=min(p+int2(1,0),end);
            const int2 yl=max(p-int2(0,1),int2(0,0));
            const int2 yr=min(p+int2(0,1),end);
            const float a=ViewZ.Load(int3(xl,0));
            const float b=ViewZ.Load(int3(xr,0));
            const float c=ViewZ.Load(int3(yl,0));
            const float d=ViewZ.Load(int3(yr,0));
            const float scale=max(abs(z),1.0f);
            // Reject occlusions/sky so silhouettes do not obscure curvature.
            const bool valid=all(isfinite(float4(a,b,c,d))) &&
                all(abs(float4(a,b,c,d)-z)<scale*0.05f) &&
                all(float4(a,b,c,d)<500000.0f);
            if(!valid)return float4(0.0f,0.0f,0.4f,1.0f);
            const float dx=abs(b-a)/(2.0f*scale);
            const float curvatureX=abs(b-2.0f*z+a)/scale;
            const float curvatureY=abs(d-2.0f*z+c)/scale;
            // RGB: X first derivative, X second derivative, Y second derivative.
            return float4(saturate(dx*300.0f),saturate(curvatureX*30000.0f),
                saturate(curvatureY*30000.0f),1.0f);
        }
        // 78: depth-derived reprojection in the compositor, AFTER ViewZ
        // storage. QA51 stores homogeneous ray coefficients in FP32 AOVs.
        // The result checks current R32 depth + camera matrix + MV agreement,
        // NOT NRD's unavailable previous-frame history-depth rejection.
        const float4 base=ReferenceNormal.Load(int3(p,0));
        const float4 slope=AccumulatedSpecularFP32.Load(int3(p,0));
        const float4 mv=MotionGuide.Load(int3(p,0));
        const float2 clipXY=base.xy+z*slope.xy;
        const float clipW=base.z+z*slope.z;
        const bool ok=mv.w>0.5f && isfinite(clipW) && clipW>1.0e-6f &&
            all(isfinite(clipXY)) && all(isfinite(mv.xy)) &&
            all(isfinite(slope.xyz));
        if(!ok)return float4(0.0f,0.0f,1.0f,1.0f);
        const float2 prev=(clipXY/clipW*float2(0.5f,-0.5f)+0.5f)*
            float2(SourceWidth,SourceHeight);
        const float2 expected=float2(p)+0.5f+mv.xy;
        const float errorPx=length(prev-expected);
        return float4(saturate(errorPx*10.0f),saturate(errorPx*100.0f),
            0.0f,1.0f); // R=0.1px, G=0.01px, B=invalid
    }
    // S10: all guide modes read the actual UAV contents AFTER GPU storage and
    // AFTER the NRD dispatch. Do not confuse an idealized pre-store normal with
    // the exact typed normal guide that RELAX really receives (S19C: format A/B).
    if(DebugView>=10u){
        const float4 packed=PackedNormalGuide.Load(int3(p,0));
        const float4 decoded=NRD_FrontEnd_UnpackNormalAndRoughness(packed);
        const float4 reference=ReferenceNormal.Load(int3(p,0));
        const float3 original=normalize(reference.xyz);
        const float3 guide=normalize(decoded.xyz);
        const float4 rawSpec=RawSpecularAov.Load(int3(p,0));
        const float3 accumSpec=AccumulatedSpecularFP32.Load(int3(p,0)).xyz;
        const float4 nrdSpec=RELAX_BackEnd_UnpackRadiance(SpecularDenoised.Load(int3(p,0)));
        const float3 factor=SpecFactor.Load(int3(p,0)).xyz;
        // C1 / view54: packed-guide derivative discrepancy, computed from
        // actual neighboring GPU texels (no texture filtering / no ddx).
        // Reference normal is FP32 shader normal; Guide is NRD unpacked R10.
        // Red reports max normalized first-derivative error at 2 deg scale;
        // green reports mean derivative error; blue reports angular quantization
        // of center normal at 1 deg scale. Edges are clamped, sky is masked.
        if(DebugView==54u || DebugView==55u){
            const int2 limit=int2(SourceWidth,SourceHeight)-int2(1,1);
            const int2 px=clamp(p+int2(1,0),int2(0,0),limit);
            const int2 py=clamp(p+int2(0,1),int2(0,0),limit);
            const float3 gx=normalize(NRD_FrontEnd_UnpackNormalAndRoughness(
                PackedNormalGuide.Load(int3(px,0))).xyz);
            const float3 gy=normalize(NRD_FrontEnd_UnpackNormalAndRoughness(
                PackedNormalGuide.Load(int3(py,0))).xyz);
            const float3 rx=normalize(ReferenceNormal.Load(int3(px,0)).xyz);
            const float3 ry=normalize(ReferenceNormal.Load(int3(py,0)).xyz);
            const float dx=length((gx-guide)-(rx-original));
            const float dy=length((gy-guide)-(ry-original));
            if(DebugView==54u){
                const float angular=acos(clamp(dot(original,guide),-1.0f,1.0f));
                return float4(saturate(max(dx,dy)*28.6478898f),
                    saturate((dx+dy)*14.3239449f),
                    saturate(angular*57.2957795f),1.0f);
            }
            // View55: geometry-related normal and depth gradients. Red=
            // shading-normal angle to +X neighbor normalized at 5 degrees,
            // Green=angle to +Y neighbor at 5 degrees, blue=maximum normalized
            // adjacent ViewZ delta relative to center Z at 1% scale.
            const float nx=acos(clamp(dot(guide,gx),-1.0f,1.0f));
            const float ny=acos(clamp(dot(guide,gy),-1.0f,1.0f));
            const float z=max(abs(ViewZ.Load(int3(p,0))),1.0e-4f);
            const float zx=abs(ViewZ.Load(int3(px,0))-ViewZ.Load(int3(p,0)));
            const float zy=abs(ViewZ.Load(int3(py,0))-ViewZ.Load(int3(p,0)));
            return float4(saturate(nx*11.4591559f),
                saturate(ny*11.4591559f),
                saturate(max(zx,zy)*100.0f/z),1.0f);
        }
        // S19B / C1: same FD stencil, same gain across FP32 vs R10 guide.
        // ReferenceNormal is RGBA32F; packed is the actual NRD normal AOV.
        // Sky neighbors are masked to avoid silhouette discontinuities.
        if((DebugView>=59u && DebugView<=61u)||(DebugView>=66u && DebugView<=68u)){
            const int2 end=int2(SourceWidth,SourceHeight)-int2(1,1);
            const int2 px=min(p+int2(1,0),end);
            const int2 py=min(p+int2(0,1),end);
            const bool validX=ViewZ.Load(int3(px,0))<500000.0f;
            const bool validY=ViewZ.Load(int3(py,0))<500000.0f;
            const float3 rx=normalize(ReferenceNormal.Load(int3(px,0)).xyz);
            const float3 ry=normalize(ReferenceNormal.Load(int3(py,0)).xyz);
            const float3 gx=normalize(NRD_FrontEnd_UnpackNormalAndRoughness(
                PackedNormalGuide.Load(int3(px,0))).xyz);
            const float3 gy=normalize(NRD_FrontEnd_UnpackNormalAndRoughness(
                PackedNormalGuide.Load(int3(py,0))).xyz);
            const float3 rdX=validX?(rx-original):float3(0.0f,0.0f,0.0f);
            const float3 rdY=validY?(ry-original):float3(0.0f,0.0f,0.0f);
            const float3 gdX=validX?(gx-guide):float3(0.0f,0.0f,0.0f);
            const float3 gdY=validY?(gy-guide):float3(0.0f,0.0f,0.0f);
            if(DebugView==59u)return float4(saturate(float3(length(rdX),length(rdY),
                max(length(rdX),length(rdY)))*40.0f),1.0f);
            if(DebugView==60u)return float4(saturate(float3(length(gdX),length(gdY),
                max(length(gdX),length(gdY)))*40.0f),1.0f);
            // S19D: all comparison views use the same RGBA32F guide and NRD
            // encoding 4. Both derivatives normalize decoded normals.
            const float errX=length(gdX-rdX),errY=length(gdY-rdY);
            return float4(saturate(float3(errX,errY,max(errX,errY))*256.0f),1.0f);
        }
        // S19B / C1: shading and geometric guide receive IDENTICAL
        // radiance/roughness/depth/motion. Only view57 changes NRD normal.
        if(DebugView==56u||DebugView==57u||DebugView==69u||DebugView==72u||DebugView==89u||DebugView==90u||(DebugView>=92u&&DebugView<=95u)||(((DebugView>=97u&&DebugView<=100u)||(DebugView>=102u&&DebugView<=103u)))||(DebugView>=62u&&DebugView<=65u))
            return float4(encode(max(nrdSpec.xyz,0.0f)*factor),1.0f);
        if(DebugView==10u)return float4(guide*0.5f+0.5f,1.0f); // decoded NRD guide
        if(DebugView==11u){
            float degrees=acos(clamp(dot(original,guide),-1.0f,1.0f))*57.2957795f;
            float error=saturate(degrees/1.0f); // 0deg black, >=1deg red
            return float4(error,error*0.15f,0.0f,1.0f);
        }
        if(DebugView==12u)return float4(decoded.www,1.0f); // packed roughness decoded
        if(DebugView==13u){float z=saturate(ViewZ.Load(int3(p,0))/15.0f);return float4(z,z,z,1.0f);}
        if(DebugView==14u){float4 mv=MotionGuide.Load(int3(p,0));
            return float4(saturate(abs(mv.xy)/8.0f),mv.w>0.5f?0.25f:0.0f,1.0f);}
        if(DebugView==15u){float t=saturate(rawSpec.w/12.0f);return float4(t,t,t,1.0f);}
        if(DebugView==16u){float t=saturate(nrdSpec.w/12.0f);return float4(t,t,t,1.0f);}
        if(DebugView==17u)return float4(encode(factor),1.0f);
        if(DebugView==18u)return float4(encode(max(rawSpec.xyz,0.0f)),1.0f); // input demodulated radiance
        if(DebugView==19u)return float4(encode(max(nrdSpec.xyz,0.0f)),1.0f); // output demodulated radiance
        if(DebugView==20u)return float4(encode(abs(max(rawSpec.xyz,0.0f)-max(nrdSpec.xyz,0.0f))*factor*4.0f),1.0f);
        if(DebugView==21u)return float4(original*0.5f+0.5f,1.0f);
        // 22 = NRD SPEC NO MV; 23 = NRD SPEC constant roughness guide
        if(DebugView==22u||DebugView==23u)return float4(encode(max(nrdSpec.xyz,0.0f)*factor),1.0f);
        if(DebugView==24u)return float4(encode(max(nrdSpec.xyz,0.0f)),1.0f); // no remod diagnostic
        // S11 controlled A/B: raw mean passed to NRD, corresponding NRD output,
        // and full composed result. FINAL=0 retains one noisy sample/dispatch.
        if(DebugView==25u)return float4(encode(max(rawSpec.xyz,0.0f)),1.0f);
        if(DebugView==26u)return float4(encode(max(nrdSpec.xyz,0.0f)*factor),1.0f);
        // S15: mean demodulated SPEC is in RawSpecularAov, identical AOV
        // definition and remodulation for pre/post RELAX. ENV/STUDIO select
        // illumination at the integrator; neither path includes vendor output.
        if(DebugView==32u||DebugView==34u||DebugView==35u)
            return float4(encode(max(accumSpec,0.0f)*factor),1.0f);
        if(DebugView==33u)
            return float4(encode(max(nrdSpec.xyz,0.0f)*factor),1.0f);
        // S16 view 36 is the actual R16G16B16A16_FLOAT pre-NRD AOV.
        // Compare 36 vs S15 view 32 to isolate the FP16 storage/pack path.
        if(DebugView==36u)return float4(encode(max(rawSpec.xyz,0.0f)*factor),1.0f);
        // S16 views 37/38/39: identical NRD output/remodulation;
        // only the selected frontend NRD input changes.
        if(DebugView>=37u&&DebugView<=39u)
            return float4(encode(max(nrdSpec.xyz,0.0f)*factor),1.0f);
        // S16 view 40: no material factor, reveal a constant-0.5 input
        // through RELAX on the actual cylinder guides.
        if(DebugView==40u)return float4(encode(max(nrdSpec.xyz,0.0f)),1.0f);
        // S17 synthetic gradient/lobe: demodulated output, no spatial SpecFactor.
        if(DebugView==41u||DebugView==42u)
            return float4(encode(max(nrdSpec.xyz,0.0f)),1.0f);
        // S17 reset/spatial-min: exactly the same remodulated comparison as 33.
        if(DebugView==43u||DebugView==44u|| (DebugView>=46u&&DebugView<=50u))
            return float4(encode(max(nrdSpec.xyz,0.0f)*factor),1.0f);
        // S17 linear-space pre-/post-RELAX absolute delta, amplified for visibility.
        // rawSpec and nrdSpec are both demodulated radiance in this mode.
        // S19 view 51: linear-space hybrid FINAL. The RELAX input is independent
        // per-frame radiance, while the FP32 mean is accumulated in parallel.
        // Alpha of the FP32 specular mean stores the completed sample count for
        // this view only. Blend BEFORE exposure, ACES and sRGB conversion.
        if(DebugView==51u){
            const float sampleCount=AccumulatedSpecularFP32.Load(int3(p,0)).w;
            const float phase=saturate((sampleCount-32.0f)/96.0f);
            const float meanWeight=phase*phase*(3.0f-2.0f*phase);
            const float3 diffuseLinear=max(0.0f,
                RELAX_BackEnd_UnpackRadiance(DiffuseDenoised.Load(int3(p,0))).xyz)
                *DiffFactor.Load(int3(p,0)).xyz;
            const float3 specularLinear=max(0.0f,
                lerp(nrdSpec.xyz,accumSpec,meanWeight))*factor;
            return float4(encode(diffuseLinear+specularLinear),1.0f);
        }
        if(DebugView==45u){
            const float3 linearDelta=abs(max(rawSpec.xyz,0.0f)-max(nrdSpec.xyz,0.0f));
            return float4(encode(linearDelta*factor*4.0f),1.0f);
        }
        if(DebugView==27u){
            const float3 diff=RELAX_BackEnd_UnpackRadiance(DiffuseDenoised.Load(int3(p,0))).xyz;
            const float3 df=DiffFactor.Load(int3(p,0)).xyz;
            return float4(encode(max(diff,0.0f)*df+max(nrdSpec.xyz,0.0f)*factor),1.0f);
        }
    }
    float3 radianceD=RELAX_BackEnd_UnpackRadiance(DiffuseDenoised.Load(int3(p,0))).xyz;
    float3 radianceS=RELAX_BackEnd_UnpackRadiance(SpecularDenoised.Load(int3(p,0))).xyz;
    float3 diffuse=max(0.0f,radianceD)*DiffFactor.Load(int3(p,0)).xyz;
    float3 specular=max(0.0f,radianceS)*SpecFactor.Load(int3(p,0)).xyz;
    float3 color=(DebugView==1u)?diffuse:((DebugView==2u)?specular:(diffuse+specular));
    return float4(encode(color),1.0f);
}
// PFC-2 / QA162: GPU-only comparison of NRD inputs. These values are
// visual diagnostics, NOT numeric ROI readback and NOT a vendor history probe.
// The raygen and vendor RGB policy are QA0-identical (84.0 + cumulative mean).
// Quadrants: TL CURRENT demodulated sample; TR FP32 cumulative mean;
// BL current paired hitT classification (mm -> visual log, no fabricated hits);
// BR current-vs-mean luminance difference, absolute-luminance gated.
float4 rwPfc2InputAtlas(uint2 displayPixel){
    const uint2 split=uint2((Width+1u)/2u,(Height+1u)/2u);
    const uint2 quadrant=uint2(displayPixel.x>=split.x?1u:0u,
                               displayPixel.y>=split.y?1u:0u);
    const uint2 origin=quadrant*split;
    const uint2 extent=uint2(quadrant.x!=0u?Width-origin.x:split.x,
                             quadrant.y!=0u?Height-origin.y:split.y);
    const float2 uv=(float2(displayPixel-origin)+0.5f)/float2(max(extent,uint2(1u,1u)));
    const int2 p=clamp(int2(uv*float2(SourceWidth,SourceHeight)),
        int2(0,0),int2(SourceWidth-1,SourceHeight-1));
    if(CanonicalInstance.Load(int3(p,0))==0xffffffffu)return float4(0,0,0,1);
    const float3 df=max(DiffFactor.Load(int3(p,0)).rgb,0.0f);
    const float3 sf=max(SpecFactor.Load(int3(p,0)).rgb,0.0f);
    const float3 current=CurrentDiffuseSample.Load(int3(p,0)).rgb*df+
                         CurrentSpecularSample.Load(int3(p,0)).rgb*sf;
    const float3 mean=AccumulatedDiffuseFP32.Load(int3(p,0)).rgb*df+
                      AccumulatedSpecularFP32.Load(int3(p,0)).rgb*sf;
    if(quadrant.y==0u){
        const float3 value=(quadrant.x==0u)?current:mean;
        if(!all(isfinite(value)))return float4(1,0,1,1);
        return float4(encode(max(value,0.0f)),1.0f);
    }
    const float2 h=CanonicalHitT.Load(int3(p,0)); // raw mm: paired current dispatch
    if(quadrant.x==0u){
        if(!all(isfinite(h)) || any(h<0.0f))return float4(1,0,1,1);
        // R: diffuse hit detected; G: specular hit detected; B: log distance.
        // Zero may mean a true miss; it is NOT classified as an error here.
        const float depth=saturate(log2(1.0f+max(h.x,h.y)*0.001f)/12.0f);
        return float4(h.x>0.0f?0.85f:0.04f,h.y>0.0f?0.85f:0.04f,depth,1);
    }
    if(!all(isfinite(current)) || !all(isfinite(mean)))return float4(1,0,1,1);
    const float3 lum=float3(0.2126f,0.7152f,0.0722f);
    const float a=dot(max(current,0.0f),lum),b=dot(max(mean,0.0f),lum);
    const float delta=abs(a-b),reference=max(max(a,b),1.0e-3f);
    const float disagreement=(max(a,b)>0.05f)?saturate(delta/reference):0.0f;
    return float4(disagreement,0.04f,0.04f,1.0f);
}

#include "rw_mat166_raw_compare.hlsli"
float4 rwMat166Atlas(uint2 pixel){
    const uint2 quadrant=rwMat166Quadrant(pixel,uint2(Width,Height));
    const int2 q=rwMat166Source(pixel,uint2(Width,Height),uint2(SourceWidth,SourceHeight),quadrant);
    const float3 physical=max(PhysicalMeanHDR.Load(int3(q,0)).rgb,0.0f);
    const float3 reconstructed=rwReconstructionLinear(q);
    if(!all(isfinite(physical))||!all(isfinite(reconstructed)))return float4(1,0,1,1);
    if(quadrant.y==0u)return float4(encode(quadrant.x==0u?physical:reconstructed),1.0f);
    if(quadrant.x==0u)return float4(rwMat166Error(physical,reconstructed),1.0f);
    return float4(rwMat166Mask(Coverage.Load(int3(q,0)),CanonicalInstance.Load(int3(q,0)),ViewZ.Load(int3(q,0))>500000.0f),1.0f);
}

[numthreads(8,8,1)]
void main(uint3 id : SV_DispatchThreadID){
    uint2 p=id.xy;
    if(p.x>=Width||p.y>=Height)return;
    if(DebugView==107u && (Reserved&32u)!=0u){
        OutColor[p]=float4(encode(max(PhysicalMeanHDR.Load(int3(p,0)).rgb,0.0f)),1.0f);return;
    }
    if(DebugView==107u && (Reserved&8u)!=0u){OutColor[p]=rwMat166Atlas(p);return;}
    if(DebugView==160u){OutColor[p]=rwQa160Atlas(p);return;}
    if(DebugView==161u){OutColor[p]=rwQa161Atlas(p);return;}
    if(DebugView==162u){OutColor[p]=rwPfc2InputAtlas(p);return;}
    if(SourceWidth==Width&&SourceHeight==Height){OutColor[p]=sampleComposed(int2(p));return;}
    // Preserve categorical diagnostic colors under non-native display scaling.
    if(DebugView==0u && (Reserved & 2u)!=0u){
        const int2 nearest=clamp(int2((float2(p)+0.5f)*
            float2(SourceWidth,SourceHeight)/float2(Width,Height)),
            int2(0,0),int2(SourceWidth-1,SourceHeight-1));
        OutColor[p]=sampleComposed(nearest);
        return;
    }
    // GPU bilinear upscale in the EXISTING NRD compositor; no extra device,
    // PSO, presenter, queue, CPU readback or mismatched CopyResource dimensions.
    float2 source=(float2(p)+0.5f)*float2(SourceWidth,SourceHeight)/float2(Width,Height)-0.5f;
    int2 lo=int2(floor(source));float2 t=saturate(source-float2(lo));
    int2 maximum=int2(SourceWidth,SourceHeight)-int2(1,1);
    int2 p00=clamp(lo,int2(0,0),maximum);
    int2 p10=clamp(lo+int2(1,0),int2(0,0),maximum);
    int2 p01=clamp(lo+int2(0,1),int2(0,0),maximum);
    int2 p11=clamp(lo+int2(1,1),int2(0,0),maximum);
    // S20E_19B: QA000 joins QA152 in the canonical edge-safe LINEAR upscale.
    // S20C/F5: QA105..107 upscale in LINEAR color before ACES/sRGB. Protect
    // true silhouette/contact edges by retaining only the nearest source
    // surface's instance, depth and shading continuity. Legacy FINAL/QA are
    // deliberately unchanged until their own hardware acceptance.
    if(DebugView==145u || (DebugView>=148u && DebugView<=151u)){
        // Nearest-source sampling preserves the diagnostic atlas colors.
        OutColor[p]=sampleComposed(clamp(int2(floor(source+0.5f)),int2(0,0),maximum));
        return;
    }
    if(DebugView==0u || DebugView==157u || DebugView==158u || DebugView==159u || DebugView==163u || (DebugView>=105u && DebugView<=152u)){
        const int2 center=clamp(int2(floor(source+0.5f)),int2(0,0),maximum);
        const uint centerId=CanonicalInstance.Load(int3(center,0));
        const float centerZ=CanonicalGeometry.Load(int3(center,0)).w;
        const float3 centerN=CanonicalShading.Load(int3(center,0)).xyz;
        const int2 taps[4]={p00,p10,p01,p11};
        const float weights[4]={(1.0f-t.x)*(1.0f-t.y),t.x*(1.0f-t.y),
                                (1.0f-t.x)*t.y,t.x*t.y};
        float3 rgb=0.0f;
        float weightSum=0.0f;
        [unroll]for(uint i=0u;i<4u;++i){
            const int2 q=taps[i];
            if(CanonicalInstance.Load(int3(q,0))!=centerId)continue;
            if(centerId!=0xffffffffu){
                const float z=CanonicalGeometry.Load(int3(q,0)).w;
                if(!isfinite(z)||abs(z-centerZ)>max(0.5f,0.005f*centerZ))continue;
                const float3 n=CanonicalShading.Load(int3(q,0)).xyz;
                if(dot(centerN,n)<0.65f)continue; // guide is unit normalized
            }
            rgb+=weights[i]*rwReconstructionLinear(q);
            weightSum+=weights[i];
        }
        OutColor[p]=float4(encode(weightSum>1.0e-7f?
            rgb/weightSum:rwReconstructionLinear(center)),1.0f);
        return;
    }
    float4 a=lerp(sampleComposed(p00),sampleComposed(p10),t.x);
    float4 b=lerp(sampleComposed(p01),sampleComposed(p11),t.x);
    OutColor[p]=lerp(a,b,t.y);
}

// RT_AA_0E-2 TEST: a second entry point of the SAME accepted compositor.
// Production main() is unchanged. Export linear HDR before exposure/ACES/sRGB.
// The host binds u0 to a TEST-only RGBA16F UAV; t0..t21 are identical.
[numthreads(8,8,1)]
void rtAaHdrExport(uint3 id:SV_DispatchThreadID){
    const uint2 pixel=id.xy;
    if(pixel.x>=Width||pixel.y>=Height)return;
    // This experimental path is strictly native 100% / DebugView=0.
    // Fail visibly if incorrectly routed to a scaled or diagnostic viewport.
    // S20F92: QA165 is the independent Interactive REBLUR + Temporal lane.
    // The HDR export is shared by Temporal AA and must read the SELECTED
    // denoiser, not silently reject a valid nonzero reconstruction view.
    // Other diagnostic views still fail closed rather than masquerading as AA.
    if((DebugView!=0u && DebugView!=165u && DebugView!=169u && DebugView!=170u && DebugView!=171u && DebugView!=172u) ||
       SourceWidth!=Width || SourceHeight!=Height){
        OutColor[pixel]=float4(1.0f,0.0f,1.0f,1.0f);return;
    }
    const float3 hdr=rwReconstructionLinear(int2(pixel));
    OutColor[pixel]=float4(all(isfinite(hdr))?min(max(hdr,0.0f),60000.0f):float3(0,0,0),1.0f); // FP16 finite guard
}

// VIEW-0D3: capture-only BEAUTY at internal DXR resolution.
// The same rwReconstructionLinear() used by the accepted compositor, after
// NVIDIA RELAX and remodulation, before exposure/ACES/sRGB. Never dispatched
// by normal production frames; does not replace or modify compositor main().
[numthreads(8,8,1)]
void viewerHdrBeautyExport(uint3 id:SV_DispatchThreadID){
    const uint2 pixel=id.xy;
    if(pixel.x>=Width||pixel.y>=Height)return;
    // The host explicitly uses internal DXR extent for both dimensions.
    if(SourceWidth!=Width || SourceHeight!=Height){
        OutColor[pixel]=float4(1.0f,0.0f,1.0f,1.0f);return;
    }
    const float3 sceneRadiance=rwReconstructionLinear(int2(pixel));
    // Preserve FP32 magnitude for diagnosis; NaN/Inf retained for EXR/statistics.
    OutColor[pixel]=float4(sceneRadiance,1.0f);
}
