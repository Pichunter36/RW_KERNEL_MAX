// RW_KERNEL_GPU RT_AA_0C.4 — true closest-hit triangle normals + 2x2 surface coverage.
// Interactive RT post-RELAX ONLY; no temporal jitter, no NRI/NRD or editor UI.
// RayQuery returns the NEAREST TLAS triangle and its actual geometric normal.
// Normal data are borrowed from the *same* existing buffers as DXR closest-hit;
// a cap/side edge is not inferred from InstanceID or a fitted plane alone.
// No new lighting samples: reconstructed neighboring color is an approximation,
// NOT path-traced shading at four subpixels and NOT DLAA.
Texture2D<float4> InputComposed : register(t0);
Texture2D<uint> InputInstance : register(t1);
Texture2D<float4> InputGeometry : register(t2); // geometric world normal XYZ, viewZ mm W
RaytracingAccelerationStructure Scene : register(t3);
// Borrowed RT1B GPU buffers (root SRV t4/t5); same layouts as DXR CHS.
struct RWBeautySurface {
    float4 baseMetallic;
    float4 roughCoat;
    uint normalStart;
    uint3 padding;
};
StructuredBuffer<RWBeautySurface> BeautySurfaces : register(t4);
StructuredBuffer<float4> BeautyNormals : register(t5); // xyz smooth, w face-normal XYZ in 3 corners
StructuredBuffer<uint> SurfaceGroups : register(t6); // local crease island per PrimitiveIndex
RWTexture2D<float4> OutputAA : register(u0);
cbuffer CameraAndExtent : register(b0) {
    float4 CameraOrigin;
    float4 CameraForward;
    float4 CameraRight;
    float4 CameraUp;
    // Root DWORDs are integer width and height; never cast from float bits.
    uint Width;
    uint Height;
    float SmoothCosine;
};
static const uint kMiss = 0xffffffffu;
static const float2 kSubpixel[4] = {
    float2(0.25f,0.25f),float2(0.75f,0.25f),
    float2(0.25f,0.75f),float2(0.75f,0.75f)
};
float3 Decode(float3 c){return pow(saturate(c),float3(2.2f,2.2f,2.2f));}
float3 Encode(float3 c){return pow(saturate(c),float3(1.0f/2.2f,1.0f/2.2f,1.0f/2.2f));}
struct PrimaryHit {uint instanceId; uint groupId; float rayT; float3 geometricNormal;};
bool SameIsland(PrimaryHit a,PrimaryHit b){
    return a.instanceId==b.instanceId&&
        (a.instanceId==kMiss || (a.groupId!=0u&&a.groupId==b.groupId));
}
static const float kSurfaceNormalMatch=0.92f; // >23 deg = a different hard face
bool SameSurfaceNormal(float3 a,float3 b){
    return dot(a,a)>0.5f && dot(b,b)>0.5f &&
        dot(normalize(a),normalize(b))>=kSurfaceNormalMatch;
}
RayDesc MakePrimaryRay(uint2 pixel,float2 subpixel){
    float2 ndc=(float2(pixel)+subpixel)/float2(Width,Height)*2.0f-1.0f;
    ndc.y=-ndc.y;
    const bool ortho=CameraForward.w>0.5f;
    RayDesc ray;
    ray.Origin=ortho?CameraOrigin.xyz+ndc.x*CameraRight.xyz+ndc.y*CameraUp.xyz:CameraOrigin.xyz;
    ray.Direction=ortho?normalize(CameraForward.xyz):
        normalize(CameraForward.xyz+ndc.x*CameraRight.xyz+ndc.y*CameraUp.xyz);
    ray.TMin=0.01f;
    ray.TMax=1.0e9f;
    return ray;
}
PrimaryHit TracePrimaryInstance(uint2 pixel,float2 subpixel){
    const RayDesc ray=MakePrimaryRay(pixel,subpixel);
    // IMPORTANT: ACCEPT_FIRST_HIT is valid for shadows but NOT for color
    // visibility. It may stop on an occluded surface before the closest hit.
    RayQuery<RAY_FLAG_FORCE_OPAQUE> query;
    query.TraceRayInline(Scene,RAY_FLAG_SKIP_PROCEDURAL_PRIMITIVES,0xff,ray);
    while(query.Proceed()){}
    const bool found=query.CommittedStatus()==COMMITTED_TRIANGLE_HIT;
    PrimaryHit hit;
    hit.instanceId=found?query.CommittedInstanceID():kMiss;
    hit.groupId=0u;
    hit.rayT=found?query.CommittedRayT():0.0f;
    hit.geometricNormal=float3(0.0f,0.0f,0.0f);
    if(found){
        // SAME normal index contract as rt3c2_pathtrace.hlsl CHS:
        //   surface.normalStart + PrimitiveIndex()*3, face XYZ in w lanes.
        const RWBeautySurface surface=BeautySurfaces[hit.instanceId];
        const uint corner=surface.normalStart+query.CommittedPrimitiveIndex()*3u;
        hit.groupId=SurfaceGroups[surface.normalStart/3u+query.CommittedPrimitiveIndex()];
        const float3 localFace=float3(BeautyNormals[corner].w,
            BeautyNormals[corner+1u].w,BeautyNormals[corner+2u].w);
        if(dot(localFace,localFace)>1.0e-12f){
            // Inverse-transpose normal transform, identical to DXR CHS.
            const float3 worldFace=mul(normalize(localFace),
                (float3x3)query.CommittedWorldToObject3x4());
            if(dot(worldFace,worldFace)>1.0e-12f){
                hit.geometricNormal=normalize(worldFace);
                // The canonical geometry atlas is viewer-facing too.
                if(dot(hit.geometricNormal,-ray.Direction)<0.0f)
                    hit.geometricNormal=-hit.geometricNormal;
            }
        }
    }
    return hit;
}
bool SurfaceDiscontinuity(int2 p,uint centerId,float4 centerGeometry){
    const bool centerVisible=centerId!=kMiss;
    const float3 n0=centerGeometry.xyz;
    const bool centerNormalValid=centerVisible&&dot(n0,n0)>0.1f;
    [unroll]for(int oy=-1;oy<=1;++oy){
        [unroll]for(int ox=-1;ox<=1;++ox){
            const int2 q=p+int2(ox,oy);
            if(any(q<int2(0,0))||q.x>=int(Width)||q.y>=int(Height))continue;
            const uint id=InputInstance.Load(int3(q,0));
            if(id!=centerId)return true;
            if(!centerNormalValid||id==kMiss)continue;
            const float4 g=InputGeometry.Load(int3(q,0));
            if(!isfinite(g.w)||g.w<=0.0f)continue;
            if(dot(g.xyz,g.xyz)>0.1f &&
               dot(normalize(n0),normalize(g.xyz))<SmoothCosine)return true;
            if(abs(g.w-centerGeometry.w)>max(0.5f,min(g.w,centerGeometry.w)*0.015f))
                return true;
        }
    }
    return false;
}
// Crease-aware color matching. The group is from actual RayQuery triangles;
// normals/depth only shortlist candidate pixels, never establish identity.
// 5x5 search (up to two confirmed candidate probes) prevents the common case
// where the other side of a cap/side edge has no representative in 3x3.
float3 ReconstructedColor(PrimaryHit hit,RayDesc subRay,float2 at,
                          float3 centerLinear,uint centerId,float4 centerGeometry,
                          PrimaryHit centerHit,int2 p){
    if(SameIsland(hit,centerHit))return centerLinear;
    float score0=1.0e9f,score1=1.0e9f;
    int2 best0=int2(-1,-1),best1=int2(-1,-1);
    const float3 forward=normalize(CameraForward.xyz);
    [unroll]for(int oy=-2;oy<=2;++oy){
        [unroll]for(int ox=-2;ox<=2;++ox){
            const int2 q=p+int2(ox,oy);
            if(any(q<int2(0,0))||q.x>=int(Width)||q.y>=int(Height))continue;
            if(InputInstance.Load(int3(q,0))!=hit.instanceId)continue;
            const float2 diff=float2(q)+0.5f-at;
            float score=dot(diff,diff);
            if(hit.instanceId!=kMiss){
                const float4 geom=InputGeometry.Load(int3(q,0));
                if(!isfinite(geom.w)||geom.w<=0.0f||dot(geom.xyz,geom.xyz)<0.1f)continue;
                const float similarity=dot(normalize(hit.geometricNormal),normalize(geom.xyz));
                if(similarity<min(kSurfaceNormalMatch,SmoothCosine))continue;
                const RayDesc centerRay=MakePrimaryRay(uint2(q),float2(0.5f,0.5f));
                const float centerDenom=dot(centerRay.Direction,forward);
                if(centerDenom<=0.001f)continue;
                const float3 planeAnchorWorld=centerRay.Origin+centerRay.Direction*(geom.w/centerDenom);
                const float3 normal=normalize(geom.xyz);
                const float planeDenom=dot(subRay.Direction,normal);
                if(abs(planeDenom)<0.04f)continue;
                const float predictedT=dot(planeAnchorWorld-subRay.Origin,normal)/planeDenom;
                if(!isfinite(predictedT)||predictedT<=0.0f)continue;
                const float error=abs(predictedT-hit.rayT);
                // Relax the old excessive rejection; group ID validation below
                // is authoritative for shading provenance.
                const float tolerance=max(2.0f,hit.rayT*0.015f);
                if(error>tolerance)continue;
                score+=0.08f*error/tolerance;
            }
            if(score<score0){score1=score0;best1=best0;score0=score;best0=q;}
            else if(score<score1){score1=score;best1=q;}
        }
    }
    float3 bestColor=centerLinear;
    bool found=false;
    [unroll]for(int candidate=0;candidate<2;++candidate){
        const int2 q=candidate==0?best0:best1;
        if(q.x<0||found)continue;
        if(hit.instanceId==kMiss){
            bestColor=Decode(InputComposed.Load(int3(q,0)).rgb);
            found=true;continue;
        }
        const PrimaryHit pixelHit=TracePrimaryInstance(uint2(q),float2(0.5f,0.5f));
        if(!SameIsland(hit,pixelHit))continue; // fail closed on wrong crease
        bestColor=Decode(InputComposed.Load(int3(q,0)).rgb);
        found=true;
    }
    // For a genuinely unrepresented subpixel-thin feature, do not invent a
    // material/lighting value. This case needs actual secondary shading later.
    return found?bestColor:centerLinear;
}
[numthreads(8,8,1)]
void main(uint3 dispatchId:SV_DispatchThreadID){
    if(dispatchId.x>=Width||dispatchId.y>=Height)return;
    const uint2 pixel=dispatchId.xy;
    const int2 p=int2(pixel);
    const float4 center=InputComposed.Load(int3(p,0));
    const uint centerId=InputInstance.Load(int3(p,0));
    const float4 centerGeometry=InputGeometry.Load(int3(p,0));
    const float centerZ=centerGeometry.w;
    if(centerId!=kMiss && (!isfinite(centerZ) || centerZ<=0.0f)){
        OutputAA[p]=center;return;
    }
    const bool isEdge=SurfaceDiscontinuity(p,centerId,centerGeometry);
    if(!isEdge){OutputAA[p]=center;return;} // interior remains BIT IDENTICAL
    const PrimaryHit centerHit=TracePrimaryInstance(pixel,float2(0.5f,0.5f));
    if(centerHit.instanceId!=centerId||
       (centerHit.instanceId!=kMiss&&centerHit.groupId==0u)){
        OutputAA[p]=center;return; // mismatched scene or invalid group
    }
    const float3 centerLinear=Decode(center.rgb);
    float3 sum=0.0f;
    [unroll]for(uint i=0u;i<4u;++i){
        const PrimaryHit hit=TracePrimaryInstance(pixel,kSubpixel[i]);
        const float2 at=float2(pixel)+kSubpixel[i];
        const RayDesc ray=MakePrimaryRay(pixel,kSubpixel[i]);
        sum+=ReconstructedColor(hit,ray,at,centerLinear,centerId,centerGeometry,centerHit,p);
    }
    OutputAA[p]=float4(Encode(sum*0.25f),center.a);
}
