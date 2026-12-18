#ifndef RW_PBR_UNIFORM_LAYOUT_INCLUDED
#define RW_PBR_UNIFORM_LAYOUT_INCLUDED
// Private MG02R v1. Keep ordered indexes in exact parity with surface_profile.rs.
#define RW_PBR_ABI 0x00010001u
#define RW_PBR_COUNT 41u
#define RW_PBR_BASE_WEIGHT 0u
#define RW_PBR_BASE_METALNESS 2u
#define RW_PBR_SPECULAR_WEIGHT 4u
#define RW_PBR_SPECULAR_COLOR 5u
#define RW_PBR_SPECULAR_ROUGHNESS 6u
#define RW_PBR_SPECULAR_IOR 8u
#define RW_PBR_TRANSMISSION_WEIGHT 9u
#define RW_PBR_TRANSMISSION_COLOR 10u
#define RW_PBR_TRANSMISSION_DEPTH 11u
#define RW_PBR_GEOMETRY_OPACITY 35u
#define RW_PBR_GEOMETRY_THIN_WALLED 36u
struct RW_PbrUniformRow { uint4 header; float4 values[RW_PBR_COUNT]; };
struct RW_PbrOpticalQuery { RW_PbrUniformRow material; float4 context; };
// Exact eleven-property smooth diagnostic admission. Other profiles are NOT
// admitted just because the row can carry them. No missing-value defaults.
bool rwPbrSmoothAdmitted(RW_PbrUniformRow row){
    if(any(row.header!=uint4(RW_PBR_ABI,0xf75u,0x18u,0u)))return false;
    [loop] for(uint i=0;i<RW_PBR_COUNT;i++){
        uint mask=i<32u?row.header.y:row.header.z;
        bool present=(mask&(1u<<(i%32u)))!=0;
        float4 v=row.values[i];
        if(!all(isfinite(v))||any(asuint(v)==0x80000000u)||v.w!=0||(!present&&any(v!=0)))return false;
        if(present&&i!=RW_PBR_SPECULAR_COLOR&&i!=RW_PBR_TRANSMISSION_COLOR&&any(v.yz!=0))return false;
    }
    return row.values[RW_PBR_BASE_WEIGHT].x==1&&row.values[RW_PBR_BASE_METALNESS].x==0&&
        row.values[RW_PBR_SPECULAR_WEIGHT].x==1&&all(row.values[RW_PBR_SPECULAR_COLOR].xyz==1)&&
        row.values[RW_PBR_SPECULAR_ROUGHNESS].x==0&&row.values[RW_PBR_TRANSMISSION_WEIGHT].x==1;
}
#endif
