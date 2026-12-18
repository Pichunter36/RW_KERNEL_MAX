#include "rw_material_execution_poc.hlsli"
struct RW_A15_Query {uint owner;uint mip;float2 uv;};
StructuredBuffer<RW_A15_Query> Queries : register(t11);
RWByteAddressBuffer Results : register(u0);
cbuffer Args : register(b0) {uint QueryCount;uint RecordCount;uint ProgramCount;uint OwnerCount;uint ImageCount;}
[numthreads(64,1,1)]
void CSMain(uint3 id:SV_DispatchThreadID){
    if(id.x>=QueryCount)return;
    RW_A15_Query q=Queries[id.x];
    Results.Store4(id.x*16u,asuint(rwA15Evaluate(q.owner,q.uv,q.mip,RecordCount,ProgramCount,OwnerCount,ImageCount)));
}
