#include "rw_optical_reference_core.hlsli"
#include "rw_pbr_uniform_layout.hlsli"
// Read the optical properties from the new full-census carrier, not duplicate
// scalar constants in the query. Only ray-local context remains out of band.
RW_OpticalResult rwOpticalReference(RW_PbrOpticalQuery q){
    RW_OpticalResult invalid;
    invalid.powers=0;invalid.attenuation=0;invalid.transmitted=float4(0,0,0,-1);invalid.absorbed=0;
    if(!rwPbrSmoothAdmitted(q.material)||!all(isfinite(q.context))||(q.context.z!=0&&q.context.z!=1))return invalid;
    float ior=q.material.values[RW_PBR_SPECULAR_IOR].x;
    float outside=q.context.y;bool exiting=q.context.z==1;
    float thin=q.material.values[RW_PBR_GEOMETRY_THIN_WALLED].x;
    if(thin==1&&exiting)return invalid;
    RW_OpticalQuery optical;
    optical.interfaceValues=float4(q.context.x,exiting?ior:outside,exiting?outside:ior,q.material.values[RW_PBR_GEOMETRY_OPACITY].x);
    optical.colorDepth=float4(q.material.values[RW_PBR_TRANSMISSION_COLOR].xyz,q.material.values[RW_PBR_TRANSMISSION_DEPTH].x);
    optical.pathThin=float4(q.context.w,thin,0,0);
    return rwOpticalReference(optical);
}
StructuredBuffer<RW_PbrOpticalQuery> Queries:register(t0);
RWByteAddressBuffer Results:register(u0);
cbuffer Args:register(b0){uint QueryCount;}
[numthreads(64,1,1)]
void CSMain(uint3 id:SV_DispatchThreadID){
    if(id.x>=QueryCount)return;
    RW_OpticalResult r=rwOpticalReference(Queries[id.x]);
    uint offset=id.x*64;
    Results.Store4(offset,asuint(r.powers));Results.Store4(offset+16,asuint(r.attenuation));
    Results.Store4(offset+32,asuint(r.transmitted));Results.Store4(offset+48,asuint(r.absorbed));
}
