// VS3-C2B1 — hardware ray intersection on the existing raster D3D12 device.
// Inline ray tracing avoids a second DXR pipeline/device/presenter and SBT.
// One dispatch = one true GPU ray against the same-session TLAS.
RaytracingAccelerationStructure sceneTlas : register(t0);
RWByteAddressBuffer rayResult : register(u0);
cbuffer QueryConstants : register(b0){
    float3 rayOrigin; float rayTMin;
    float3 rayDirection; float rayTMax;
};
[numthreads(1,1,1)]
void CSUnifiedRay(uint3 threadId:SV_DispatchThreadID){
    RayDesc ray;
    ray.Origin=rayOrigin;
    ray.Direction=rayDirection;
    ray.TMin=rayTMin;
    ray.TMax=rayTMax;
    RayQuery<RAY_FLAG_FORCE_OPAQUE> query;
    query.TraceRayInline(sceneTlas,RAY_FLAG_FORCE_OPAQUE,0xff,ray);
    while(query.Proceed()){}
    if(query.CommittedStatus()==COMMITTED_TRIANGLE_HIT){
        rayResult.Store4(0,uint4(query.CommittedInstanceID()+1u,
            query.CommittedPrimitiveIndex(),asuint(query.CommittedRayT()),1u));
    }else{
        rayResult.Store4(0,uint4(0u,0xffffffffu,0u,0u));
    }
}
