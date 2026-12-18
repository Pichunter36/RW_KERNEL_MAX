#ifndef RW_OPTICAL_REFERENCE_CORE_INCLUDED
#define RW_OPTICAL_REFERENCE_CORE_INCLUDED
#include "../../shared/rw_dielectric_core.hlsli"
// MG02R arithmetic candidate only. FP32 power fractions, not a radiance
// transport estimator. No scene/ray visibility admission or material ABI.
struct RW_OpticalQuery {float4 interfaceValues;float4 colorDepth;float4 pathThin;};
struct RW_OpticalResult {float4 powers;float4 attenuation;float4 transmitted;float4 absorbed;};
RW_OpticalResult rwOpticalReference(RW_OpticalQuery q){
    RW_OpticalResult r;
    r.powers=0;r.attenuation=0;r.transmitted=float4(0,0,0,-1);r.absorbed=0;
    float c=q.interfaceValues.x,ei=q.interfaceValues.y,et=q.interfaceValues.z,coverage=q.interfaceValues.w;
    float3 tint=q.colorDepth.xyz;float depth=q.colorDepth.w,path=q.pathThin.x,thin=q.pathThin.y;
    if(!all(isfinite(q.interfaceValues))||!all(isfinite(q.colorDepth))||!all(isfinite(q.pathThin))||c<0||c>1||ei<1e-4||ei>1e4||et<1e-4||et>1e4||coverage<0||coverage>1||any(tint<=0)||any(tint>1)||depth<=0||path<0||(thin!=0&&thin!=1)||q.pathThin.z!=0||q.pathThin.w!=0||(thin==1&&(path!=0||any(tint!=1))))return r;
    float ratio=path/depth;if(!isfinite(ratio))return r;
    const RW_DielInterface interfaceResult=rwDielInterface(c,ei,et);
    float f=interfaceResult.reflectance,ct=interfaceResult.tir?-1.0f:interfaceResult.cosineT,tir=interfaceResult.tir?1.0f:0.0f;
    float reflected=thin==1?rwDielSheetR(f):f;
    float t=coverage*(thin==1?rwDielSheetT(f):1-f);
    float3 attenuation=float3(rwDielAbsorption(tint.x,depth,path),rwDielAbsorption(tint.y,depth,path),rwDielAbsorption(tint.z,depth,path));
    r.powers=float4(1-coverage,coverage*reflected,t,f);
    r.attenuation=float4(attenuation,ct);
    r.transmitted=float4(t*attenuation,1);
    r.absorbed=float4(t*(1-attenuation),tir);
    return r;
}
#endif
