// GPU-private historical diagnostic carrier, not a material authoring contract.
// S19L DIAGNOSTIC ONLY: 12+12-bit octahedral face normal embedded in the
// lowest 8 IEEE754 mantissa bits of each RGB lane of the RGBA32F guide.
// NRD encoding=4 uses RGB as the smooth shading normal and A as roughness.
// The metadata changes smooth XYZ by at most 255 ULPs; roughness is untouched.
// All S19L A/B arms embed the same data so baseline comparisons are fair.
float4 rwS19LPackDualNormal(float4 packed,float3 faceNormal){
    float3 n=normalize(faceNormal);
    float2 oct=n.xy/max(abs(n.x)+abs(n.y)+abs(n.z),1.0e-8f);
    if(n.z<0.0f)oct=(1.0f-abs(oct.yx))*sign(oct.xy);
    uint2 q=(uint2)round(saturate(oct*0.5f+0.5f)*4095.0f);
    uint payload=(q.x&4095u)|((q.y&4095u)<<12u);
    // FTZ-safe carrier: a cylindrical shading normal often has Z=0 exactly.
    // Encoding into a zero/subnormal float risks dropping the 8 payload bits
    // when hardware flushes denormals. 1e-6 is normal FP32 and visually tiny.
    float3 carrier=packed.xyz;
    carrier.x=abs(carrier.x)<1.0e-6f?(carrier.x<0.0f?-1.0e-6f:1.0e-6f):carrier.x;
    carrier.y=abs(carrier.y)<1.0e-6f?(carrier.y<0.0f?-1.0e-6f:1.0e-6f):carrier.y;
    carrier.z=abs(carrier.z)<1.0e-6f?(carrier.z<0.0f?-1.0e-6f:1.0e-6f):carrier.z;
    uint3 bits=asuint(carrier);
    bits=(bits&uint3(0xFFFFFF00u,0xFFFFFF00u,0xFFFFFF00u))|
        uint3(payload&255u,(payload>>8u)&255u,(payload>>16u)&255u);
    packed.xyz=asfloat(bits);
    return packed;
}

