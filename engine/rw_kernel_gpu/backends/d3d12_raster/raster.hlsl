#include "rw_raster_studio_rig.h"
#include "rw_material_normal_frame.hlsli"
// RC54-HF2: diagnostic shaders are separate DXIL builds. The shipped/default
// PSBeautyHDR path retains the same default shading math; no runtime branch.
#ifndef RW_HDRI_DIAG_VARIANT
#define RW_HDRI_DIAG_VARIANT 0
#endif
// I2 independent raster shaders. Public matrices are column-major; provider
// converts them to row-major root constants before upload.
cbuffer DrawConstants : register(b0) {
    row_major float4x4 model;
    row_major float4x4 viewProjection;
    float4 baseColor;
    // S158: consumed only by Beauty with a 57-DWORD root constant block.
    float4 beautySurface; // x=metallic, y=roughness, z=clearcoat, w=exposure
    float4 beautyLight;   // x=ambient, y=environment, z=key, w=fill
    float4 beautyRim;     // x=rim, y=studio mode, z=environment yaw radians, w=SSR max roughness (0=off)
    float4 cameraPosition; // w = material record enabled
    float4 beautyEmission; // rgb, signed strength (negative = inherit)
    float dynamicOwner; // private material owner + 1 for indexed/VM, zero = legacy fixed
};
// Additive VS3-B shader inputs. b0 is 52 DWORD; b1 is an upload CBV.
// t0=RWIB byte-address buffer, t1=1024/2048^2 depth shadow map.
cbuffer ShadowConstants : register(b1) {
    row_major float4x4 shadowVP;
    float4 shadowControl; // x=enabled, y=strength, z=map size, w=reserved
};
Texture2D<float> StudioKeyShadow : register(t1);
Texture2D<float4> MaterialBaseColor : register(t2);
Texture2D<float4> MaterialMetalness : register(t3);
Texture2D<float4> MaterialRoughness : register(t4);
Texture2D<float4> MaterialCoat : register(t5);
Texture2D<float4> MaterialNormal : register(t6);
// Exact V3 structured record shared with the Beauty reflection pass.
struct RW_PrimaryMaterialRecord {RW_MaterialMapV8 slots[6];};
Texture2D<float4> MaterialEmission : register(t7);
StructuredBuffer<RW_PrimaryMaterialRecord> PrimaryMaterialMaps : register(t8);
SamplerState MaterialBaseColorSampler : register(s0);
SamplerState MaterialClampSampler : register(s1);
SamplerState MaterialMirrorSampler : register(s2);
ByteAddressBuffer RW_DynamicData : register(t9);
Texture2D<float4> RW_DynamicImages[8] : register(t10);
ByteAddressBuffer RW_RasterPropertyIndex : register(t18);
Texture2D<float4> RW_RasterPropertyImages[112] : register(t19);
#define RW_PROPERTY_INDEX_BUFFER RW_RasterPropertyIndex
#include "../shared/rw_property_index_read.hlsli"
#undef RW_PROPERTY_INDEX_BUFFER
#include "../shared/rw_opaque_lobes.hlsli"
#define RW_EXEC_WRAP MaterialBaseColorSampler
#define RW_EXEC_CLAMP MaterialClampSampler
#define RW_EXEC_MIRROR MaterialMirrorSampler
#include "material_execution/rw_material_execution_dynamic.hlsli"
#undef RW_EXEC_WRAP
#undef RW_EXEC_CLAMP
#undef RW_EXEC_MIRROR
#ifdef RW_EXEC_ENABLE_GAS_CONTEXT
// Private candidate only: the native draw must bind the admitted original span.
ByteAddressBuffer RW_RasterGas : register(t131);
cbuffer RW_GasDrawConstants : register(b2) { uint4 RW_GasDraw; };
#define RW_RASTER_GAS_PARAM ,RWGasHit gasHit
#define RW_RASTER_GAS_ARG ,gasHit
#else
#define RW_RASTER_GAS_PARAM
#define RW_RASTER_GAS_ARG
#endif
float4 rwMaterialSampleGrad(Texture2D<float4> tex,uint mode,float2 uv,float2 dx,float2 dy){
    if(!rwHitTextureCoordsValid(uv,dx,dy))return float4(1,0,1,-1);
    if(mode==1u)return tex.SampleGrad(MaterialClampSampler,uv,dx,dy);
    if(mode==2u)return tex.SampleGrad(MaterialMirrorSampler,uv,dx,dy);
    return tex.SampleGrad(MaterialBaseColorSampler,uv,dx,dy);
}
// Indexed Fixed sources address the exact shared packet image bank. Legacy
// textures remain available only to the explicitly unbound compatibility path.
float4 rwRasterIndexedSample(RW_MaterialMapV8 m,float2 metricUV){
    float2 uv=rwMaterialRepeatUV(metricUV,m);
    return rwMaterialSampleGrad(RW_RasterPropertyImages[NonUniformResourceIndex(m.imageIndex)],m.addressMode,uv+m.offset,ddx(uv),ddy(uv));
}
bool rwRasterIndexedEvaluate(uint owner,uint semantic,float2 metricUV,float2 dx,float2 dy,out float4 value RW_RASTER_GAS_PARAM){
#ifdef RW_EXEC_ENABLE_GAS_CONTEXT
    RW_INDEX_EVALUATE(owner,semantic,rwRasterIndexedSample(m,metricUV),rwDynamicEvaluateGasProgram(source.index,source.programCount,rwDynamicExpectedKind(semantic,source.kind),metricUV,dx,dy,false,false,RW_RasterGas,gasHit,evaluated))
#else
    RW_INDEX_EVALUATE(owner,semantic,rwRasterIndexedSample(m,metricUV),rwDynamicEvaluateProgram(source.index,source.programCount,rwDynamicExpectedKind(semantic,source.kind),metricUV,dx,dy,false,false,evaluated))
#endif
}
bool rwRasterIndexedNormal(uint owner,out RW_MaterialMapV8 map){
    return rwIndexedNormalMap(owner,map);
}
struct VertexInput { float3 position : POSITION; float3 normal : NORMAL; float2 metricUV : TEXCOORD0; float3 tangent : TANGENT0; float3 bitangent : BINORMAL0; float authoredSign : TEXCOORD1; };
struct VertexOutput {
    float4 position : SV_POSITION;
    float3 worldPosition : TEXCOORD0;
    float3 worldNormal : TEXCOORD1;
    float4 color : COLOR0;
    float2 metricUV : TEXCOORD2;
    nointerpolation float3 worldTangent : TEXCOORD3;
    nointerpolation float3 worldBitangent : TEXCOORD4;
    float3 authoredLocalN : TEXCOORD5;
    float3 authoredLocalT : TEXCOORD6;
    nointerpolation float authoredSign : TEXCOORD7;
};
VertexOutput VSMain(VertexInput input) {
    VertexOutput o;
    float4 world = mul(model, float4(input.position, 1.0));
    o.worldPosition = world.xyz;
    // Cofactor / adjugate normal transform. Correct for nonuniform scale,
    // negative (mirrored) determinant and nested authored world transforms.
    // The public root constants ABI remains 36 floats.
    const float3 c0 = float3(model[0][0], model[1][0], model[2][0]);
    const float3 c1 = float3(model[0][1], model[1][1], model[2][1]);
    const float3 c2 = float3(model[0][2], model[1][2], model[2][2]);
    const float3 co0 = cross(c1,c2);
    const float3 co1 = cross(c2,c0);
    const float3 co2 = cross(c0,c1);
    const float determinant = dot(c0,co0);
    const float orientation = determinant < 0.0 ? -1.0 : 1.0;
    o.worldNormal = normalize(orientation * (input.normal.x*co0 + input.normal.y*co1 + input.normal.z*co2));
    if(input.authoredSign!=0.0f)o.worldNormal=orientation*(input.normal.x*co0 + input.normal.y*co1 + input.normal.z*co2);
    o.authoredLocalN=input.normal;
    o.authoredLocalT=input.tangent;
    o.authoredSign=input.authoredSign;
    o.position = mul(viewProjection, world);
    o.color = baseColor;
    o.metricUV=input.metricUV;
    o.worldTangent=mul((float3x3)model,input.tangent);
    o.worldBitangent=mul((float3x3)model,input.bitangent);
    return o;
}
float4 PSSolid(VertexOutput input) : SV_TARGET0 {
    float3 n = normalize(input.worldNormal);
    float shade = 0.24 + 0.76 * abs(dot(n, normalize(float3(0.4, -0.6, 0.7))));
    return float4(input.color.rgb * shade, input.color.a);
}
float4 PSWire(VertexOutput input) : SV_TARGET0 {
    return float4(0.80, 0.90, 0.97, 1.0);
}
float4 PSDepth(VertexOutput input) : SV_TARGET0 {
    float d = saturate(input.position.z);
    return float4(d, d, d, 1.0);
}

// II3-B2C: working modes use the same autosmoothed vertex normals and scene depth.
// Transparent modes do not write depth; overlapping/intersecting meshes are
// ordered by instance origin (not per-triangle OIT). This is a documented limit.
float4 PSXRay(VertexOutput input) : SV_TARGET0 {
    float3 n=normalize(input.worldNormal);
    float shade=0.42+0.58*abs(dot(n,normalize(float3(0.4,-0.6,0.7))));
    return float4(lerp(float3(0.22,0.53,0.68),input.color.rgb,0.38)*shade,0.46);
}
float4 PSGhost(VertexOutput input) : SV_TARGET0 {
    float3 n=normalize(input.worldNormal);
    float shade=0.48+0.52*abs(dot(n,normalize(float3(0.4,-0.6,0.7))));
    return float4(input.color.rgb*shade,0.20);
}
float4 PSClay(VertexOutput input) : SV_TARGET0 {
    float3 n=normalize(input.worldNormal);
    float shade=0.26+0.74*abs(dot(n,normalize(float3(0.4,-0.6,0.7))));
    return float4(float3(0.65,0.67,0.69)*shade,1.0);
}

// II4-VS2 native Studio IBL: shared offline GGX/RGBA16F RWIB source with DXR.
// Reads the original Studio HDR radiance (not artist-imported HDRI). No shadows,
// GI, physical transmission or production RW_SURFACE data are implied.
ByteAddressBuffer StudioRadiance : register(t0);
static const uint RW_SPEC_WIDTH=256u, RW_SPEC_HEIGHT=128u, RW_SPEC_LEVELS=9u;
static const uint RW_DIFF_WIDTH=32u, RW_DIFF_HEIGHT=16u;
static const uint RW_DIFF_BYTE_OFFSET=349528u;
float3 rwHalfRGB(uint byteOffset) {
    uint2 h=StudioRadiance.Load2(byteOffset);
    return max(float3(f16tof32(h.x & 65535u),f16tof32(h.x >> 16u),
                      f16tof32(h.y & 65535u)),0.0f);
}
float3 rwStudioTexel(uint offset,uint w,uint h,int x,int y){
    int wrapX=(x%int(w)+int(w))%int(w);
    uint safeY=uint(clamp(y,0,int(h)-1));
    return rwHalfRGB(offset+(safeY*w+uint(wrapX))*8u);
}
float3 rwStudioLevel(float3 direction,uint w,uint h,uint offset){
    float3 d=normalize(direction);
    float u=atan2(d.y,d.x)/(2.0f*3.14159265f)+0.5f;
    float v=acos(clamp(d.z,-1.0f,1.0f))/3.14159265f;
    float x=u*float(w)-0.5f,y=v*float(h)-0.5f;
    int ix=int(floor(x)),iy=int(floor(y));
    float fx=frac(x),fy=frac(y);
    float3 a=lerp(rwStudioTexel(offset,w,h,ix,iy),
                  rwStudioTexel(offset,w,h,ix+1,iy),fx);
    float3 b=lerp(rwStudioTexel(offset,w,h,ix,iy+1),
                  rwStudioTexel(offset,w,h,ix+1,iy+1),fx);
    return lerp(a,b,fy);
}
float3 rwStudioSpecMip(float3 dir,uint mip){
    uint w=RW_SPEC_WIDTH,h=RW_SPEC_HEIGHT,base=0u;
    [loop]for(uint i=0;i<mip;i++){base+=w*h*8u;w=max(1u,w/2u);h=max(1u,h/2u);}
    return rwStudioLevel(dir,w,h,base);
}
float3 rwEnvironmentDirection(float3 dir){
    // Rotate the environment ONLY, never the authored object or camera.
    // A positive yaw rotates the HDRI around world Z. Both irradiance and
    // specular lookups receive the same rotation, including clearcoat.
    float sn,cs;sincos(beautyRim.z,sn,cs);
    return float3(cs*dir.x+sn*dir.y,-sn*dir.x+cs*dir.y,dir.z);
}
float3 rwStudioSpec(float3 dir,float roughness){
    dir=rwEnvironmentDirection(dir);
    float lod=saturate(roughness)*float(RW_SPEC_LEVELS-1u);
    uint lo=uint(floor(lod)),hi=min(lo+1u,RW_SPEC_LEVELS-1u);
    return lerp(rwStudioSpecMip(dir,lo),rwStudioSpecMip(dir,hi),frac(lod));
}
float3 rwStudioSpecAnisotropic(float3 n,float3 v,float roughness,float anisotropy,float3 t){
    if(anisotropy<=0.0f)return rwStudioSpec(reflect(-v,n),roughness);
    const float2 axes=rwAnisoAxes(max(0.0016f,roughness*roughness),anisotropy);
    const float minor=saturate(sqrt(axes.y));
    const float offset=sqrt(max(0.0f,axes.x*axes.x-axes.y*axes.y));
    return 0.5f*rwStudioSpec(reflect(-v,n),minor)+0.25f*(rwStudioSpec(rwAnisoIblDirection(n,v,t,offset),minor)+rwStudioSpec(rwAnisoIblDirection(n,v,t,-offset),minor));
}
float3 rwStudioDiffuse(float3 dir){
    return rwStudioLevel(rwEnvironmentDirection(dir),RW_DIFF_WIDTH,RW_DIFF_HEIGHT,RW_DIFF_BYTE_OFFSET);
}
static const float RW_PI=3.14159265;
float rwDistributionGGX(float ndoth,float alpha) {
    float a2=alpha*alpha;
    float denom=ndoth*ndoth*(a2-1.0)+1.0;
    return a2/max(1.0e-5,RW_PI*denom*denom);
}
float rwGeometrySchlick(float ndot,float roughness) {
    float k=(roughness+1.0)*(roughness+1.0)*0.125;
    return ndot/max(1.0e-5,ndot*(1.0-k)+k);
}
float3 rwSchlick(float cosTheta,float3 f0) {
    return f0+(1.0-f0)*pow(1.0-saturate(cosTheta),5.0);
}
float3 rwDirect(float3 n,float3 v,float3 l,float3 albedo,
                float metallic,float roughness,float clearcoat,RW_OpaqueCoat coatParams,RW_OpaqueBaseSpec baseSpec,float3 intensity) {
    if(baseSpec.canonical){
        const RW_OpaqueLobes r=rwOpaqueEvaluate(n,v,l,albedo,metallic,roughness,clearcoat,coatParams,baseSpec);
        return (r.diffuse+r.specular)*intensity*max(0.0f,dot(n,l));
    }
    float nl=saturate(dot(n,l));
    if(nl<=0.0)return 0.0;
    // RC54-HF1: do not normalize a vanishing half-vector at grazing angles.
    float3 halfVector=v+l;
    float halfLengthSq=dot(halfVector,halfVector);
    if(halfLengthSq<1.0e-8)return 0.0;
    float3 h=halfVector*rsqrt(halfLengthSq);
    float nv=max(0.001,saturate(dot(n,v)));
    float nh=saturate(dot(n,h));
    float vh=saturate(dot(v,h));
    float alpha=max(0.04,roughness*roughness);
    float D=rwDistributionGGX(nh,alpha);
    float G=rwGeometrySchlick(nv,roughness)*rwGeometrySchlick(nl,roughness);
    if(baseSpec.anisotropy>0.0f){
        const float2 axes=rwAnisoAxes(alpha,baseSpec.anisotropy);
        D=rwAnisoD(n,baseSpec.tangent,h,axes);
        G=1.0f/(1.0f+rwAnisoLambda(n,baseSpec.tangent,v,axes)+rwAnisoLambda(n,baseSpec.tangent,l,axes));
    }
    float3 F=rwBaseFresnel(vh,albedo,metallic,baseSpec);
    float3 spec=D*G*F/max(0.001,4.0*nv*nl);
    float3 diffuse=rwBaseDiffuseTransmission(vh,albedo,metallic,baseSpec)*(1.0-metallic)*albedo/RW_PI*rwBaseDiffuseFactor(n,v,l,baseSpec);
    float coat=clearcoat*0.11*rwCoatRasterStrength(coatParams)*rwDistributionGGX(nh,rwCoatRasterAlpha(coatParams))*
               rwGeometrySchlick(nv,rwCoatRasterGeometryRoughness(coatParams))*rwGeometrySchlick(nl,rwCoatRasterGeometryRoughness(coatParams))/max(0.001,4.0*nv*nl);
    if(coatParams.anisotropy>0.0f){
        const float2 axes=rwAnisoAxes(rwCoatRasterAlpha(coatParams),coatParams.anisotropy);
        const float dc=rwAnisoD(n,coatParams.tangent,h,axes);
        const float gc=1.0f/(1.0f+rwAnisoLambda(n,coatParams.tangent,v,axes)+rwAnisoLambda(n,coatParams.tangent,l,axes));
        coat=clearcoat*0.11f*rwCoatRasterStrength(coatParams)*dc*gc/max(0.001f,4.0f*nv*nl);
    }
    return (rwCoatRasterBaseAttenuation(nv,nl,albedo,metallic,roughness,rwBaseF0(albedo,metallic,baseSpec),baseSpec.dielectricF0,clearcoat,coatParams)*(diffuse+spec)+coat)*intensity*nl;
}
// Studio is expressed in view space, never in authored/world coordinates.
// The first two rows of projection * view contain camera right/up directions
// (scaled by projection). Normalizing removes perspective/ortho scale.
// Their cross product yields the camera-facing depth direction. This method
// needs no new root constants or changes to the public Raster Beauty ABI.
float3 rwCameraRigLight(float3 local){
    float3 right=normalize(float3(viewProjection[0][0],viewProjection[0][1],viewProjection[0][2]));
    float3 up=normalize(float3(viewProjection[1][0],viewProjection[1][1],viewProjection[1][2]));
    float3 towardCamera=normalize(cross(right,up));
    return normalize(local.x*right+local.y*up+local.z*towardCamera);
}
float rwStudioKeyVisibility(float3 worldPosition,float3 n,float3 key){
    if(shadowControl.x<0.5)return 1.0;
    float4 lightClip=mul(shadowVP,float4(worldPosition,1.0));
    float3 projected=lightClip.xyz/max(1.e-8,lightClip.w);
    float2 uv=float2(projected.x*0.5+0.5,0.5-projected.y*0.5);
    if(any(uv<=0.002)||any(uv>=0.998)||projected.z<=0.0||projected.z>=1.0)return 1.0;
    // Real depth comparison with slope-dependent bias and 3x3 PCF.
    float bias=0.00065+0.0018*(1.0-saturate(dot(n,key)));
    int mapSize=int(shadowControl.z);
    int2 center=int2(uv*float(mapSize));
    float visibility=0.0;
    [unroll] for(int dy=-1;dy<=1;++dy){
        [unroll] for(int dx=-1;dx<=1;++dx){
            int2 xy=clamp(center+int2(dx,dy),int2(0,0),int2(mapSize-1,mapSize-1));
            float blocker=StudioKeyShadow.Load(int3(xy,0));
            visibility+=(projected.z-bias<=blocker)?1.0:0.0;
        }
    }
    return lerp(1.0,visibility/9.0,saturate(shadowControl.y));
}
// S151: use the shared derived triangle frame; derivatives are only for LOD.
#ifdef RW_EXEC_ENABLE_GAS_CONTEXT
float3 rwBeautyMappedNormal(VertexOutput input,float3 geometricCross,out float3 explicitT){
    explicitT=0.0f;
#else
float3 rwBeautyMappedNormal(VertexOutput input){
#endif
    if(!rwHitDirectionValid(input.worldNormal))return float3(0,0,0);
    float3 n=normalize(input.worldNormal);
    if(cameraPosition.w<=0.0)return n;
#ifdef RW_EXEC_ENABLE_GAS_CONTEXT
    bool worldBase;
    const uint owner=dynamicOwner>0.0f?uint(dynamicOwner)-1u:RW_INDEX_NONE;
    if(!rwIndexedExplicitBaseNormal(owner,worldBase))return float3(0,0,0);
    if(worldBase){
        float3 geomN=geometricCross;
        float3 view=cameraPosition.xyz-input.worldPosition;
        if(!rwHitDirectionValid(geomN)||!rwHitDirectionValid(view))return float3(0,0,0);
        geomN=normalize(geomN);view=normalize(view);if(dot(geomN,view)<0.0f)geomN=-geomN;
        const float3 contextT=input.authoredSign!=0.0f?mul((float3x3)model,input.authoredLocalT):input.worldTangent;
        float3 resolvedN,resolvedT;
        if(!rwIndexedIndependentBaseFrame(owner,n,contextT,geomN,view,resolvedN,resolvedT))return float3(0,0,0);
        RW_MaterialMapV8 worldMap;
        if(!rwRasterIndexedNormal(owner,worldMap)||worldMap.repeatMM<0.0f)return float3(0,0,0);
        if(worldMap.repeatMM>0.0f){
            float2 uv=rwMaterialRepeatUV(input.metricUV,worldMap)+worldMap.offset;
            const float4 raw=rwRasterIndexedSample(worldMap,input.metricUV);
            if(!rwHitSampleValid(raw)||!rwIndexedEncodedNormalValid(raw.r,raw.g,raw.b,worldMap.channel))return float3(0,0,0);
            float3 m=rwMaterialDecodeNormal(raw.rgb,worldMap.channel);
            m.xy*=worldMap.factor*rwMaterialAddressNormalSign(uv,worldMap.addressMode);
            const float3 contextB=input.authoredSign!=0.0f?mul((float3x3)model,input.authoredSign*cross(input.authoredLocalN,input.authoredLocalT)):input.worldBitangent;
            if(!rwMaterialComposeWorldNormal(n,contextT,contextB,geomN,view,m,worldMap.cosRotation,worldMap.sinRotation,resolvedN,resolvedT))return float3(0,0,0);
        }
        explicitT=resolvedT;return resolvedN;
    }
#endif
    if(!all(isfinite(input.metricUV))||!rwHitFrameInputValid(n,input.worldTangent,input.worldBitangent,input.authoredSign)||!all(isfinite(input.authoredLocalN))||!all(isfinite(input.authoredLocalT)))return float3(0,0,0);
    RW_MaterialMapV8 map;
    const bool indexed=rwRasterIndexedNormal(dynamicOwner>0.0f?uint(dynamicOwner)-1u:RW_INDEX_NONE,map);
    if(!indexed)map=PrimaryMaterialMaps[0].slots[4];
    if(indexed&&map.repeatMM<0.0f)return float3(0,0,0);
    if(map.repeatMM<=0.0)return n;
    float2 uv=rwMaterialRepeatUV(input.metricUV,map);
    float2 dx=ddx(uv),dy=ddy(uv);uv+=map.offset;
    if(!all(isfinite(uv))||!all(isfinite(dx))||!all(isfinite(dy)))return float3(0,0,0);
    float4 sampled;
    [branch] if(indexed)sampled=rwMaterialSampleGrad(RW_RasterPropertyImages[NonUniformResourceIndex(map.imageIndex)],map.addressMode,uv,dx,dy);
    else sampled=rwMaterialSampleGrad(MaterialNormal,map.addressMode,uv,dx,dy);
    if(!rwHitSampleValid(sampled)||(indexed&&!rwIndexedEncodedNormalValid(sampled.r,sampled.g,sampled.b,map.channel)))return float3(0,0,0);
    float3 m=rwMaterialDecodeNormal(sampled.rgb,map.channel);
    m.xy*=map.factor;
    m.xy*=rwMaterialAddressNormalSign(uv,map.addressMode);
    if(input.authoredSign!=0.0f){
        // Interpolate local N/T before orthogonalization, then transform directions.
        float3 ln=input.authoredLocalN;
        float nn=dot(ln,ln);if(!isfinite(nn)||nn<1.0e-12f)return n;
        ln*=rsqrt(nn);
        return rwMaterialApplyAuthoredNormal(n,ln,input.authoredLocalT,input.authoredSign,(float3x3)model,m,map.cosRotation,map.sinRotation);
    }
    return rwMaterialApplyMappedNormal(n,input.worldTangent,input.worldBitangent,m,map.cosRotation,map.sinRotation);
}
#ifdef RW_EXEC_ENABLE_GAS_CONTEXT
float3 rwBeautyMappedNormal(VertexOutput input){float3 unusedT;return rwBeautyMappedNormal(input,cross(ddx(input.worldPosition),ddy(input.worldPosition)),unusedT);}
#endif
#ifdef RW_EXEC_ENABLE_GAS_CONTEXT
float2 rwOctEncode(float3 n);
#endif
float4 rwBeautyLinear(VertexOutput input RW_RASTER_GAS_PARAM
#ifdef RW_EXEC_ENABLE_GAS_CONTEXT
    ,float3 geometricCross,out float4 reflectionFrames,out float2 reflectionWeights
#endif
) {
#ifdef RW_EXEC_ENABLE_GAS_CONTEXT
    reflectionFrames=0.0f;reflectionWeights=float2(-1.0f,0.0f);
#endif
    // A live indexed bank must resolve this exact draw owner. Only explicit
    // absence may enter the legacy path; an invalid bank is diagnostic.
    if(cameraPosition.w>0.0f&&rwIndexedOwnerStatus(dynamicOwner>0.0f?uint(dynamicOwner)-1u:RW_INDEX_NONE)==RW_INDEX_OWNER_INVALID)return float4(1,0,1,1);
#ifdef RW_EXEC_ENABLE_GAS_CONTEXT
    float3 explicitT;
    float3 n=rwBeautyMappedNormal(input,geometricCross,explicitT);
#else
    float3 n=rwBeautyMappedNormal(input);
#endif
    if(!all(isfinite(n))||dot(n,n)<1.0e-12f)return float4(1,0,1,1);
    if(!all(isfinite(input.worldPosition))||!all(isfinite(cameraPosition.xyz)))return float4(1,0,1,1);
    float3 v=normalize(cameraPosition.xyz-input.worldPosition);
    // Orthographic cameras may be distant; guard coincident positions.
    if(!rwHitDirectionValid(v)||dot(v,v)<1e-5)v=float3(0.0,0.0,1.0);
    float3 albedo=saturate(input.color.rgb);
    float metallic=saturate(beautySurface.x);
    float roughness=clamp(beautySurface.y,0.04,1.0);
    float clearcoat=saturate(beautySurface.z);
    float2 dynamicDx=ddx(input.metricUV)*1000.0f,dynamicDy=ddy(input.metricUV)*1000.0f;
    if(cameraPosition.w>0.0f&&(!all(isfinite(dynamicDx))||!all(isfinite(dynamicDy))))return float4(1,0,1,1);
    uint dynamicRow=dynamicOwner>0.0f?uint(dynamicOwner)-1u:0xffffffffu;float4 dv;
    // UV0 is metres; repeat is authored millimetres. Unbound slots keep
    // constants. Hardware derivatives and linear sample semantics unchanged.
    if(cameraPosition.w>0.0){
        const RW_PrimaryMaterialRecord maps=PrimaryMaterialMaps[0];
        if(rwRasterIndexedEvaluate(dynamicRow,1u,input.metricUV,dynamicDx,dynamicDy,dv RW_RASTER_GAS_ARG)){if(!rwIndexedEvaluatedValid(dv)){return float4(1,0,1,1);}albedo=saturate(dv.rgb);}
        else if(dynamicOwner>0.0f&&rwDynamicEvaluate(dynamicRow,0u,input.metricUV,dynamicDx,dynamicDy,false,false,dv)){if(!rwIndexedEvaluatedValid(dv))return float4(1,0,1,1);albedo=saturate(dv.rgb);}
        else if(maps.slots[0].repeatMM>0.0){float2 uv=rwMaterialRepeatUV(input.metricUV,maps.slots[0]);float4 raw=rwMaterialSampleGrad(MaterialBaseColor,maps.slots[0].addressMode,uv+maps.slots[0].offset,ddx(uv),ddy(uv));if(!rwHitSampleValid(raw))return float4(1,0,1,1);albedo=saturate(raw.rgb*maps.slots[0].factor+maps.slots[0].bias);}
        if(rwRasterIndexedEvaluate(dynamicRow,2u,input.metricUV,dynamicDx,dynamicDy,dv RW_RASTER_GAS_ARG)){if(!rwIndexedEvaluatedValid(dv)){return float4(1,0,1,1);}metallic=saturate(dv.x);}
        else if(dynamicOwner>0.0f&&rwDynamicEvaluate(dynamicRow,1u,input.metricUV,dynamicDx,dynamicDy,false,false,dv)){if(!rwIndexedEvaluatedValid(dv))return float4(1,0,1,1);metallic=saturate(dv.x);}
        else if(maps.slots[1].repeatMM>0.0){float2 uv=rwMaterialRepeatUV(input.metricUV,maps.slots[1]);float4 raw=rwMaterialSampleGrad(MaterialMetalness,maps.slots[1].addressMode,uv+maps.slots[1].offset,ddx(uv),ddy(uv));if(!rwHitSampleValid(raw))return float4(1,0,1,1);metallic=saturate(raw[maps.slots[1].channel]*maps.slots[1].factor+maps.slots[1].bias);}
        if(rwRasterIndexedEvaluate(dynamicRow,6u,input.metricUV,dynamicDx,dynamicDy,dv RW_RASTER_GAS_ARG)){if(!rwIndexedEvaluatedValid(dv)){return float4(1,0,1,1);}roughness=clamp(dv.x,0.04,1.0);}
        else if(dynamicOwner>0.0f&&rwDynamicEvaluate(dynamicRow,2u,input.metricUV,dynamicDx,dynamicDy,false,false,dv)){if(!rwIndexedEvaluatedValid(dv))return float4(1,0,1,1);roughness=clamp(dv.x,0.04,1.0);}
        else if(maps.slots[2].repeatMM>0.0){float2 uv=rwMaterialRepeatUV(input.metricUV,maps.slots[2]);float4 raw=rwMaterialSampleGrad(MaterialRoughness,maps.slots[2].addressMode,uv+maps.slots[2].offset,ddx(uv),ddy(uv));if(!rwHitSampleValid(raw))return float4(1,0,1,1);roughness=clamp(raw[maps.slots[2].channel]*maps.slots[2].factor+maps.slots[2].bias,0.04,1.0);}
        if(rwRasterIndexedEvaluate(dynamicRow,21u,input.metricUV,dynamicDx,dynamicDy,dv RW_RASTER_GAS_ARG)){if(!rwIndexedEvaluatedValid(dv)){return float4(1,0,1,1);}clearcoat=saturate(dv.x);}
        else if(dynamicOwner>0.0f&&rwDynamicEvaluate(dynamicRow,3u,input.metricUV,dynamicDx,dynamicDy,false,false,dv)){if(!rwIndexedEvaluatedValid(dv))return float4(1,0,1,1);clearcoat=saturate(dv.x);}
        else if(maps.slots[3].repeatMM>0.0){float2 uv=rwMaterialRepeatUV(input.metricUV,maps.slots[3]);float4 raw=rwMaterialSampleGrad(MaterialCoat,maps.slots[3].addressMode,uv+maps.slots[3].offset,ddx(uv),ddy(uv));if(!rwHitSampleValid(raw))return float4(1,0,1,1);clearcoat=saturate(raw[maps.slots[3].channel]*maps.slots[3].factor+maps.slots[3].bias);}
    }
    RW_OpaqueCoat coatParams=rwLegacyCoat();
    if(clearcoat>0.0f&&cameraPosition.w>0.0f&&rwRasterIndexedEvaluate(dynamicRow,RW_INDEX_COAT_ROUGHNESS,input.metricUV,dynamicDx,dynamicDy,dv RW_RASTER_GAS_ARG)){
        float4 coatIor;
        if(!rwRasterIndexedEvaluate(dynamicRow,RW_INDEX_COAT_IOR,input.metricUV,dynamicDx,dynamicDy,coatIor RW_RASTER_GAS_ARG))return float4(1,0,1,1);
        coatParams=rwCanonicalCoat(dv,coatIor);
        float4 coatColor,coatDarkening;
        if(!rwRasterIndexedEvaluate(dynamicRow,RW_INDEX_COAT_COLOR,input.metricUV,dynamicDx,dynamicDy,coatColor RW_RASTER_GAS_ARG)||!rwRasterIndexedEvaluate(dynamicRow,RW_INDEX_COAT_DARKENING,input.metricUV,dynamicDx,dynamicDy,coatDarkening RW_RASTER_GAS_ARG)||!rwCoatLayerParameters(coatParams,coatColor,coatDarkening))return float4(1,0,1,1);
    }
    // Keep the unweighted source available to the legacy emission carrier.
    const float3 emissionBase=albedo;
    if(cameraPosition.w>0.0f&&rwRasterIndexedEvaluate(dynamicRow,RW_INDEX_BASE_WEIGHT,input.metricUV,dynamicDx,dynamicDy,dv RW_RASTER_GAS_ARG)){if(!rwIndexedEvaluatedValid(dv)){return float4(1,0,1,1);}albedo=rwIndexedWeightedBase(albedo,dv);}
    RW_OpaqueBaseSpec baseSpec=rwLegacyBaseSpec();
    float4 diffuseValue,colorValue,weightValue,iorValue;
    if(cameraPosition.w>0.0f&&rwRasterIndexedEvaluate(dynamicRow,RW_INDEX_DIFFUSE_ROUGHNESS,input.metricUV,dynamicDx,dynamicDy,diffuseValue RW_RASTER_GAS_ARG)){
        if(!rwRasterIndexedEvaluate(dynamicRow,RW_INDEX_SPECULAR_COLOR,input.metricUV,dynamicDx,dynamicDy,colorValue RW_RASTER_GAS_ARG)||!rwRasterIndexedEvaluate(dynamicRow,RW_INDEX_SPECULAR_WEIGHT,input.metricUV,dynamicDx,dynamicDy,weightValue RW_RASTER_GAS_ARG)||!rwRasterIndexedEvaluate(dynamicRow,RW_INDEX_SPECULAR_IOR,input.metricUV,dynamicDx,dynamicDy,iorValue RW_RASTER_GAS_ARG))return float4(1,0,1,1);
        baseSpec=rwIndexedBaseSpecParameters(diffuseValue,colorValue,weightValue,iorValue);if(!baseSpec.valid)return float4(1,0,1,1);
#ifndef RW_EXEC_ENABLE_GAS_CONTEXT
    // One static VM callsite; do not evaluate inactive Fuzz properties.
    [loop] for(uint fuzzId=27u;fuzzId<=29u;++fuzzId){
        float4 fuzzValue;
        if(!rwRasterIndexedEvaluate(dynamicRow,fuzzId,input.metricUV,dynamicDx,dynamicDy,fuzzValue RW_RASTER_GAS_ARG)||!rwFuzzSetProperty(baseSpec,fuzzId,fuzzValue)){return float4(1,0,1,1);}
        if(fuzzId==27u&&baseSpec.fuzzWeight==0.f)break;
    }
#endif
    }
    float3 contextT=input.authoredSign!=0.0f?mul((float3x3)model,input.authoredLocalT):input.worldTangent;
    if(cameraPosition.w>0.0f&&rwRasterIndexedEvaluate(dynamicRow,RW_INDEX_SPECULAR_ANISOTROPY,input.metricUV,dynamicDx,dynamicDy,dv RW_RASTER_GAS_ARG)){
        if(!rwAnisoValid(dv))return float4(1,0,1,1);
#ifdef RW_EXEC_ENABLE_GAS_CONTEXT
        if(rwHitDirectionValid(explicitT))baseSpec.tangent=explicitT;
        else
#endif
        if(!rwIndexedDirectionalTangent(dynamicRow,38u,n,contextT,baseSpec.tangent))return float4(1,0,1,1);
        baseSpec.anisotropy=dv.x;
    }
#ifdef RW_EXEC_ENABLE_GAS_CONTEXT
    if(clearcoat>0.0f){
        float3 geomN=geometricCross;
        if(!rwHitDirectionValid(geomN))return float4(1,0,1,1);
        geomN=normalize(geomN);if(dot(geomN,v)<0.0f)geomN=-geomN;
        if(!rwIndexedIndependentCoatFrame(dynamicRow,normalize(input.worldNormal),contextT,geomN,v,coatParams.frameNormal,coatParams.tangent)||
           !rwRasterIndexedEvaluate(dynamicRow,RW_INDEX_COAT_ANISOTROPY,input.metricUV,dynamicDx,dynamicDy,dv RW_RASTER_GAS_ARG)||!rwAnisoValid(dv))return float4(1,0,1,1);
        coatParams.anisotropy=dv.x;
    }
#else
    if(clearcoat>0.0f&&cameraPosition.w>0.0f&&rwRasterIndexedEvaluate(dynamicRow,RW_INDEX_COAT_ANISOTROPY,input.metricUV,dynamicDx,dynamicDy,dv RW_RASTER_GAS_ARG)){
        if(!rwAnisoValid(dv)||!rwIndexedDirectionalTangent(dynamicRow,40u,n,contextT,coatParams.tangent))return float4(1,0,1,1);
        coatParams.anisotropy=dv.x;
    }
#endif
    // Three explicit lighting policies. Disabled sources do no shader sampling.
    // 0 = HDRI, 1 = Studio, 2 = Studio + HDRI.
    uint lightingMode=uint(round(beautyRim.y));
    bool useStudio=lightingMode==1u||lightingMode==2u;
    bool useHDRI=(lightingMode==0u||lightingMode==2u)&&beautyLight.y>0.0;
    float3 result=float3(0.0,0.0,0.0);
    const float3 layerAmbient=rwCoatRasterGuideAttenuation(saturate(dot(rwCoatFrameNormal(n,coatParams),v)),albedo,metallic,roughness,rwBaseF0(albedo,metallic,baseSpec),baseSpec.dielectricF0,clearcoat,coatParams);
    if(useStudio){
#ifndef RW_EXEC_ENABLE_GAS_CONTEXT
        if(baseSpec.fuzzWeight>0.f)result+=rwFuzzAmbient(layerAmbient*albedo*(1.0-metallic)*rwBaseDiffuseAmbient(baseSpec),float3(1,1,1),dot(n,v),baseSpec)*beautyLight.x*0.35;
        else
#endif
        result+=layerAmbient*albedo*(1.0-metallic)*beautyLight.x*0.35*rwBaseDiffuseAmbient(baseSpec);
        // All three local vectors are D3D12 camera axes (screen X/Y,
        // toward-camera Z), NOT the obsolete WebGL world-light directions.
        float3 key=rwCameraRigLight(float3(RW_STUDIO_KEY_X,RW_STUDIO_KEY_Y,RW_STUDIO_KEY_Z));
        float3 fill=rwCameraRigLight(float3(RW_STUDIO_FILL_X,RW_STUDIO_FILL_Y,RW_STUDIO_FILL_Z));
        float3 rim=rwCameraRigLight(float3(RW_STUDIO_RIM_X,RW_STUDIO_RIM_Y,RW_STUDIO_RIM_Z));
        float keyVisibility=rwStudioKeyVisibility(input.worldPosition,normalize(input.worldNormal),key);
        // Finite-area Key: band-limit its direct GGX lobe before HDR/MSAA.
        // The IBL and authored roughness retain full polished detail.
        result+=rwDirect(n,v,key,albedo,metallic,
            max(roughness,RW_STUDIO_KEY_MIN_ROUGHNESS),clearcoat,coatParams,baseSpec,
            float3(1.0,0.955,0.88)*beautyLight.z*keyVisibility);
        // Broad softbox fill: lower-left, weaker, no second clearcoat hotspot.
        // No change to the artist material; only this source's effective spread.
        result+=rwDirect(n,v,fill,albedo,metallic,
            max(roughness,RW_STUDIO_FILL_MIN_ROUGHNESS),0.0,coatParams,baseSpec,
            float3(0.76,0.84,1.0)*beautyLight.w*RW_STUDIO_FILL_ENERGY*rwCoatRasterBaseAttenuation(saturate(dot(rwCoatFrameNormal(n,coatParams),v)),saturate(dot(rwCoatFrameNormal(n,coatParams),fill)),albedo,metallic,roughness,rwBaseF0(albedo,metallic,baseSpec),baseSpec.dielectricF0,clearcoat,coatParams));
        // The upper-left rear source lights the silhouette, not the front face.
        result+=rwDirect(n,v,rim,albedo,metallic,
            max(roughness,RW_STUDIO_RIM_MIN_ROUGHNESS),clearcoat,coatParams,baseSpec,
            float3(0.94,0.96,1.0)*beautyRim.x);
    }
    if(useHDRI){
        float3 f0=rwBaseF0(albedo,metallic,baseSpec);
        // HF2-F: revert the unaccepted HF2-E visual patch. The Windows A/B
        // showed fireflies with both LEGACY_NV and abs(N.V) production. Do not
        // ship a changed PBR policy until pixel-level GPU evidence validates it.
        float3 F=rwBaseFresnel(saturate(dot(n,v)),albedo,metallic,baseSpec);
        float3 reflected=reflect(-v,n);
        // Environment samples use WORLD normals/reflections and a separate yaw.
#if RW_HDRI_DIAG_VARIANT == 1
        // CONSTANT: bypass ALL RWIB reads and world-normal-based irradiance.
        // HDRI Strength still controls the branch; no clamp or blur is applied.
        result+=float3(0.18,0.18,0.18)*beautyLight.y;
#elif RW_HDRI_DIAG_VARIANT == 2
        // DIFFUSE: eliminate the specular and clearcoat IBL terms.
        result+=rwStudioDiffuse(n)*albedo*(1.0-metallic)*rwBaseDiffuseTransmission(saturate(dot(n,v)),albedo,metallic,baseSpec)*rwBaseDiffuseAmbient(baseSpec)*beautyLight.y;
#elif RW_HDRI_DIAG_VARIANT == 3
        // SPECULAR: isolate the authored-roughness IBL term, excluding clearcoat.
        result+=rwStudioSpecAnisotropic(n,v,roughness,baseSpec.anisotropy,baseSpec.tangent)*F*beautyLight.y;
#elif RW_HDRI_DIAG_VARIANT == 5
        // HF2-B SPEC_CONST: preserve Fresnel, normal/view interpolation, strength,
        // exposure, MSAA and post. Only specular IBL radiance is constant.
        // If SPECULAR has artifacts but this does not, a RWIB/directional lookup
        // is required, rather than merely Fresnel/coverage on the silhouette.
        result+=float3(0.18,0.18,0.18)*F*beautyLight.y;
#elif RW_HDRI_DIAG_VARIANT == 6
        // HF2-B MIP4: filter the very same specular reflection direction
        // through precomputed level 4 (16x8). Diagnostic only; not a fix.
        result+=rwStudioSpecMip(rwEnvironmentDirection(reflected),4u)*F*beautyLight.y;
#elif RW_HDRI_DIAG_VARIANT == 7
        // HF2-B MIP8: sample the 1x1 specular RWIB level using the normal
        // texture access path. Fresnel, exposure and geometry stay unchanged.
        result+=rwStudioSpecMip(rwEnvironmentDirection(reflected),8u)*F*beautyLight.y;
#elif RW_HDRI_DIAG_VARIANT == 8
        // HF2-C F0_CONST: same shaded pixels/material f0, no angular Fresnel,
        // no view-dependent factor and NO RWIB sampling. Diagnostic only.
        result+=float3(0.18,0.18,0.18)*f0*beautyLight.y;
#elif RW_HDRI_DIAG_VARIANT == 9
        // HF2-C FIXED_NV: retain exact Schlick/F0, replace geometric n.v by 0.5.
        // Excludes the camera/normal-dependent grazing angle, no RWIB reads.
        result+=float3(0.18,0.18,0.18)*rwBaseFresnel(0.5,albedo,metallic,baseSpec)*beautyLight.y;
#elif RW_HDRI_DIAG_VARIANT == 13
        // HF2-D ABS_NV: retain the exact SPEC_CONST intensity, Fresnel/F0,
        // exposure and post; only handle negative shading N.V as two-sided.
        // A change relative to SPEC_CONST isolates negative shading normals,
        // not a missing HDRI mip or the GGX BRDF.
        result+=float3(0.18,0.18,0.18)*rwBaseFresnel(saturate(abs(dot(n,v))),albedo,metallic,baseSpec)*beautyLight.y;
#elif RW_HDRI_DIAG_VARIANT == 14
        // HF2-D GEO_NV: replace the SHADING normal only for the Fresnel angle
        // with the triangle geometric normal reconstructed from view-space
        // derivatives. Preserve authored f0/strength and the same radiance.
        // abs() avoids a winding-dependent sign; invalid derivative falls
        // back to the hemisphere-corrected shading normal.
        const float3 dxp=ddx_fine(input.worldPosition);
        const float3 dyp=ddy_fine(input.worldPosition);
        const float3 gCross=cross(dxp,dyp);
        const float gLenSq=dot(gCross,gCross);
        float geometricNV=saturate(abs(dot(n,v)));
        if(all(isfinite(gCross))&&gLenSq>1.0e-12){
            geometricNV=saturate(abs(dot(gCross*rsqrt(gLenSq),v)));
        }
        result+=float3(0.18,0.18,0.18)*rwBaseFresnel(geometricNV,albedo,metallic,baseSpec)*beautyLight.y;
#elif RW_HDRI_DIAG_VARIANT == 16
        // HF2-E LEGACY_NV: exact pre-fix Primary IBL for Windows A/B on the
        // same scene with the old signed Schlick and all real RWIB lookups.
        // Never use as a production shader.
        const float3 legacyF=rwBaseFresnel(saturate(dot(n,v)),albedo,metallic,baseSpec);
        result+=(rwStudioDiffuse(n)*albedo*(1.0-metallic)*rwBaseDiffuseTransmission(saturate(dot(n,v)),albedo,metallic,baseSpec)*rwBaseDiffuseAmbient(baseSpec)
            +rwStudioSpecAnisotropic(n,v,roughness,baseSpec.anisotropy,baseSpec.tangent)*legacyF
            +clearcoat*0.16*rwCoatRasterStrength(coatParams)*rwStudioSpecAnisotropic(rwCoatFrameNormal(n,coatParams),v,rwCoatRasterIblRoughness(coatParams),coatParams.anisotropy,coatParams.tangent))*beautyLight.y;
#elif RW_HDRI_DIAG_VARIANT == 10
        // HF2-C FACING_MAP: red=near grazing; green=front; blue=back-facing.
        // Finite normal/view guards are tested separately by FINITE.
        const float nDotV=dot(n,v);
        result+=float3(1.0-saturate(nDotV),saturate(nDotV),nDotV<0.0?1.0:0.0)*0.35*beautyLight.y;
#elif RW_HDRI_DIAG_VARIANT == 4
        // FINITE: unmistakable, finite channel-coded diagnostics BEFORE FP16 MRT.
        // Magenta=input/normal; cyan=view; yellow=reflection direction;
        // red=diffuse RWIB; green=specular RWIB; blue=coat RWIB;
        // orange=overflow after HDRI accumulation. No automatic correction.
        const float3 viewDelta=cameraPosition.xyz-input.worldPosition;
        if(!all(isfinite(input.worldNormal))||dot(input.worldNormal,input.worldNormal)<1.e-12||
           !all(isfinite(n)))return float4(32.0,0.0,32.0,1.0);
        if(!all(isfinite(input.worldPosition))||!all(isfinite(viewDelta))||
           !all(isfinite(v)))return float4(0.0,32.0,32.0,1.0);
        if(!all(isfinite(reflected))||dot(reflected,reflected)<1.e-12)
            return float4(32.0,32.0,0.0,1.0);
        const float3 hdriDiffuse=rwStudioDiffuse(n);
        const float3 hdriSpecular=rwStudioSpecAnisotropic(n,v,roughness,baseSpec.anisotropy,baseSpec.tangent);
        const float3 hdriCoat=clearcoat>0.0?rwStudioSpecAnisotropic(rwCoatFrameNormal(n,coatParams),v,rwCoatRasterIblRoughness(coatParams),coatParams.anisotropy,coatParams.tangent):float3(0.0,0.0,0.0);
        if(!all(isfinite(hdriDiffuse)))return float4(32.0,0.0,0.0,1.0);
        if(!all(isfinite(hdriSpecular)))return float4(0.0,32.0,0.0,1.0);
        if(!all(isfinite(hdriCoat)))return float4(0.0,0.0,32.0,1.0);
        result+=(layerAmbient*(hdriDiffuse*albedo*(1.0-metallic)*rwBaseDiffuseTransmission(saturate(dot(n,v)),albedo,metallic,baseSpec)*rwBaseDiffuseAmbient(baseSpec)
            +hdriSpecular*F)+clearcoat*0.16*rwCoatRasterStrength(coatParams)*hdriCoat)*beautyLight.y;
        if(!all(isfinite(result)))return float4(32.0,0.0,32.0,1.0);
        if(any(abs(result*beautySurface.w)>65504.0))
            return float4(32.0,8.0,0.0,1.0);
#else
#ifndef RW_EXEC_ENABLE_GAS_CONTEXT
        if(baseSpec.fuzzWeight>0.f)result+=rwFuzzAmbient((layerAmbient*(rwStudioDiffuse(n)*albedo*(1.0-metallic)*rwBaseDiffuseTransmission(saturate(dot(n,v)),albedo,metallic,baseSpec)*rwBaseDiffuseAmbient(baseSpec)
            +rwStudioSpecAnisotropic(n,v,roughness,baseSpec.anisotropy,baseSpec.tangent)*F)
            +clearcoat*0.16*rwCoatRasterStrength(coatParams)*rwStudioSpecAnisotropic(rwCoatFrameNormal(n,coatParams),v,rwCoatRasterIblRoughness(coatParams),coatParams.anisotropy,coatParams.tangent)),rwStudioDiffuse(n),dot(n,v),baseSpec)*beautyLight.y;
        else
#endif
        result+=(layerAmbient*(rwStudioDiffuse(n)*albedo*(1.0-metallic)*rwBaseDiffuseTransmission(saturate(dot(n,v)),albedo,metallic,baseSpec)*rwBaseDiffuseAmbient(baseSpec)
            +rwStudioSpecAnisotropic(n,v,roughness,baseSpec.anisotropy,baseSpec.tangent)*F)
            +clearcoat*0.16*rwCoatRasterStrength(coatParams)*rwStudioSpecAnisotropic(rwCoatFrameNormal(n,coatParams),v,rwCoatRasterIblRoughness(coatParams),coatParams.anisotropy,coatParams.tangent))*beautyLight.y;
#endif
    }
    if(beautyEmission.w!=0.0){
        float3 emissionColor=beautyEmission.w<0.0?emissionBase:beautyEmission.rgb;
        if(cameraPosition.w>0.0){
            const RW_MaterialMapV8 m=PrimaryMaterialMaps[0].slots[5];
            if(rwRasterIndexedEvaluate(dynamicRow,RW_INDEX_LEGACY_EMISSION_COLOR,input.metricUV,dynamicDx,dynamicDy,dv RW_RASTER_GAS_ARG)){if(!rwIndexedEvaluatedValid(dv)){return float4(1,0,1,1);}emissionColor=saturate(dv.rgb);}
        else if(dynamicOwner>0.0f&&rwDynamicEvaluate(dynamicRow,5u,input.metricUV,dynamicDx,dynamicDy,false,false,dv)){if(!rwIndexedEvaluatedValid(dv))return float4(1,0,1,1);emissionColor=saturate(dv.rgb);}
            else if(m.repeatMM>0.0){float2 uv=rwMaterialRepeatUV(input.metricUV,m);float4 raw=rwMaterialSampleGrad(MaterialEmission,m.addressMode,uv+m.offset,ddx(uv),ddy(uv));if(!rwHitSampleValid(raw))return float4(1,0,1,1);emissionColor=saturate(raw.rgb*m.factor+m.bias);}
        }
        result+=emissionColor*abs(beautyEmission.w);
    }
    result*=beautySurface.w;
    // RC52: linear exposure-weighted radiance; HDR path defers display encoding.
    // ACES-style approximation, then linear-to-display transfer.
    // VS3-C1: Beauty-only transient alpha = SSR material response.
    // The fullscreen post pass restores alpha=1 before DirectComposition.
    // Existing color/geometry ABI and root constant count remain unchanged.
    float reflectionMask=1.0;
    if(beautyRim.w>0.0){
        float reflectivity=saturate(max(metallic*.95,clearcoat*.68)+.10);
        float smoothGate=saturate((beautyRim.w-roughness)/max(.04,beautyRim.w*.35));
        reflectionMask=saturate(reflectivity*smoothGate);
        if(!rwBaseSpecNeutral(baseSpec)){
            const float3 angular=layerAmbient*rwBaseFresnel(saturate(abs(dot(n,v))),albedo,metallic,baseSpec);
            const float baseResponse=max(angular.r,max(angular.g,angular.b))*smoothGate;
            const float coatGate=saturate((beautyRim.w-rwCoatRoughness(coatParams))/max(.04,beautyRim.w*.35));
            reflectionMask=saturate(max(baseResponse,clearcoat*.68*rwCoatRasterStrength(coatParams)*coatGate));
        }else if(coatParams.roughness>=0.0f){
            float coatGate=saturate((beautyRim.w-coatParams.roughness)/max(.04,beautyRim.w*.35));
            reflectionMask=saturate(max(max(layerAmbient.r,max(layerAmbient.g,layerAmbient.b))*(metallic*.95+.10)*smoothGate,clearcoat*.68*rwCoatRasterStrength(coatParams)*coatGate));
        }
    }
#ifdef RW_EXEC_ENABLE_GAS_CONTEXT
    // Active Coat replaces the combined guide with two bounded lobe weights.
    // This is the existing single-bounce Beauty approximation, not a path integral.
    if(clearcoat>0.0f&&beautyRim.w>0.0f){
        const float3 cn=rwCoatFrameNormal(n,coatParams);
        if(!rwHitDirectionValid(geometricCross))return float4(1,0,1,1);
        float3 gn=normalize(geometricCross);if(dot(gn,v)<0.0f)gn=-gn;
        const float smoothGate=saturate((beautyRim.w-roughness)/max(.04,beautyRim.w*.35));
        const float coatGate=saturate((beautyRim.w-rwCoatRoughness(coatParams))/max(.04,beautyRim.w*.35));
        const float3 angular=layerAmbient*rwBaseFresnel(saturate(dot(n,v)),albedo,metallic,baseSpec);
        const float baseResponse=rwBaseSpecNeutral(baseSpec)?max(layerAmbient.r,max(layerAmbient.g,layerAmbient.b))*(metallic*.95+.10):max(angular.r,max(angular.g,angular.b));
        const float coatResponse=clearcoat*.68*rwCoatRasterStrength(coatParams)*coatGate;
        reflectionFrames=float4(rwOctEncode(cn),rwOctEncode(gn));
        reflectionWeights=saturate(float2(baseResponse*smoothGate,coatResponse));
    }
#endif
    return float4(max(result,0.0),reflectionMask);
}
#ifdef RW_EXEC_ENABLE_GAS_CONTEXT
// The ordinary entry is never a contextual admission route.
float4 rwBeautyLinear(VertexOutput input){return float4(1,0,1,1);}
#endif
#ifdef RW_BEAUTY_HDR
struct BeautyHDRTargets {
    float4 radiance:SV_TARGET0; // linear HDR + material reflection weight
    float2 normalOct:SV_TARGET1; // geometric normal, octahedral encoded
};
float2 rwOctEncode(float3 n){
    n/=max(1.e-7,abs(n.x)+abs(n.y)+abs(n.z));
    float2 xy=n.xy;
    if(n.z<0.0)xy=(1.0-abs(xy.yx))*float2(xy.x<0?-1:1,xy.y<0?-1:1);
    return xy;
}
BeautyHDRTargets PSBeautyHDR(VertexOutput input){
    BeautyHDRTargets outValue;
    outValue.radiance=rwBeautyLinear(input);
    outValue.normalOct=rwOctEncode(rwBeautyMappedNormal(input));
    return outValue;
}
#ifdef RW_EXEC_ENABLE_GAS_CONTEXT
// Requires a barycentrics-capable PSO and an exact scene-bound draw span.
// Selected only by the explicit engineering-only native workbench ingress.
struct GasBeautyHDRTargets {
    float4 radiance:SV_TARGET0;
    float2 normalOct:SV_TARGET1;
    float4 reflectionFrames:SV_TARGET2; // Coat N and geometric N, oct encoded
    float2 reflectionWeights:SV_TARGET3; // Base/Coat; negative Base = ordinary guide
};
GasBeautyHDRTargets PSBeautyHDRGas(VertexOutput input,uint primitive:SV_PrimitiveID,float3 bary:SV_Barycentrics){
    // Derivatives belong to the full pixel quad, before divergent owner/hit checks.
    const float3 geometricCross=cross(ddx(input.worldPosition),ddy(input.worldPosition));
    GasBeautyHDRTargets o;o.radiance=float4(1,0,1,1);o.normalOct=0;o.reflectionFrames=0;o.reflectionWeights=float2(-1,0);
    if(cameraPosition.w<=0.0f||dynamicOwner<=0.0f||!rwHitBaryValid(bary.x,bary.y,bary.z))return o;
    uint owner=uint(dynamicOwner)-1u;
    RWGasHit hit=rwGasRasterHit(RW_RasterGas,RW_GasDraw.x,RW_GasDraw.y,RW_GasDraw.z,RW_GasDraw.w,primitive,owner,bary.x,bary.y,bary.z);
    if(hit.mesh==0xffffffffu||hit.originalPrimitive==0xffffffffu||rwIndexedOwnerStatus(owner)!=RW_INDEX_OWNER_ACTIVE)return o;
    float3 unusedT;const float3 resolvedN=rwBeautyMappedNormal(input,geometricCross,unusedT);
    if(!rwHitDirectionValid(resolvedN))return o;
    o.radiance=rwBeautyLinear(input,hit,geometricCross,o.reflectionFrames,o.reflectionWeights);o.normalOct=rwOctEncode(resolvedN);return o;
}
#endif
// HF2-C: separate MSAA-only diagnostic pixel input. Changing an input
// interpolation modifier does not change the authoritative geometry/ABI.
// Compiled with RW_HDRI_DIAG_VARIANT=5 (SPEC_CONST) so the ONLY variable is
// the location/frequency of interpolated worldPosition/worldNormal/color.
struct BeautyCentroidInput {
    float4 position:SV_POSITION;
    centroid float3 worldPosition:TEXCOORD0;
    centroid float3 worldNormal:TEXCOORD1;
    centroid float4 color:COLOR0;
    centroid float2 metricUV:TEXCOORD2;
    nointerpolation float3 worldTangent:TEXCOORD3;
    nointerpolation float3 worldBitangent:TEXCOORD4;
    centroid float3 authoredLocalN:TEXCOORD5;
    centroid float3 authoredLocalT:TEXCOORD6;
    nointerpolation float authoredSign:TEXCOORD7;
};
struct BeautySampleInput {
    float4 position:SV_POSITION;
    sample float3 worldPosition:TEXCOORD0;
    sample float3 worldNormal:TEXCOORD1;
    sample float4 color:COLOR0;
    sample float2 metricUV:TEXCOORD2;
    nointerpolation float3 worldTangent:TEXCOORD3;
    nointerpolation float3 worldBitangent:TEXCOORD4;
    sample float3 authoredLocalN:TEXCOORD5;
    sample float3 authoredLocalT:TEXCOORD6;
    nointerpolation float authoredSign:TEXCOORD7;
    uint sampleIndex:SV_SampleIndex;
};
// HF2-D FACE_CLASS maps *raster* front/back classification and shading N.V.
// Does not assume triangle winding encodes the authored external shell.
// Front+positive=muted green, Front+negative=orange, Back+positive=blue,
// Back+negative=magenta. Bright isolated pixels should be compared spatially
// with the unchanged SPEC_CONST reference (same camera/scene).
// HF2-H: same-frame primitive attribution, stored in the EXISTING normal MRT.
// Only for diagnostic mode 19 with AA OFF and Scene Reflections OFF.
// RGB stays the production rwBeautyLinear() output. The R16G16 normal MRT
// is repurposed as (signed shading N.V, signed PrimitiveID+1).
// Sign of the second channel: + means raster front-facing; - means back-facing.
// Half-float IDs <= 2048 are exact; 2048 is an overflow sentinel when clamped.
BeautyHDRTargets PSBeautyHDRFaceProbe(VertexOutput input,
    bool isFrontFace:SV_IsFrontFace,uint primitiveID:SV_PrimitiveID){
    BeautyHDRTargets o;
    o.radiance=rwBeautyLinear(input);
    const float3 delta=cameraPosition.xyz-input.worldPosition;
    const float n2=dot(input.worldNormal,input.worldNormal);
    const float v2=dot(delta,delta);
    const float nv=(n2>1.0e-16&&v2>1.0e-16&&
        all(isfinite(input.worldNormal))&&all(isfinite(delta)))?
        clamp(dot(input.worldNormal*rsqrt(n2),delta*rsqrt(v2)),-1.0,1.0):-2.0;
    const float encodedId=min(float(primitiveID)+1.0,2048.0);
    o.normalOct=float2(nv,isFrontFace?encodedId:-encodedId);
    return o;
}
BeautyHDRTargets PSBeautyHDRFaceClass(VertexOutput input,bool frontFace:SV_IsFrontFace){
    BeautyHDRTargets outValue;
    float3 viewDelta=cameraPosition.xyz-input.worldPosition;
    const float nSq=dot(input.worldNormal,input.worldNormal);
    const float vSq=dot(viewDelta,viewDelta);
    float3 n=nSq>1.e-12?input.worldNormal*rsqrt(nSq):float3(0,0,1);
    float3 v=vSq>1.e-12?viewDelta*rsqrt(vSq):float3(0,0,1);
    const float nv=dot(n,v);
    // Yellow means invalid normal/view input; 0/1 as regular HDR display data.
    float3 classified=(!all(isfinite(input.worldNormal))||!all(isfinite(viewDelta)))?
        float3(1.6,1.6,0.0):
        (frontFace?(nv>=0.0?float3(0.03,0.38,0.06):float3(1.6,0.27,0.0)):
                   (nv>=0.0?float3(0.0,0.15,1.4):float3(1.3,0.0,1.3)));
    outValue.radiance=float4(classified,1.0);
    outValue.normalOct=rwOctEncode(n);
    return outValue;
}
BeautyHDRTargets PSBeautyHDRCentroid(BeautyCentroidInput s){
    VertexOutput p;
    p.position=s.position;
    p.worldPosition=s.worldPosition;
    p.worldNormal=s.worldNormal;
    p.color=s.color;
    p.metricUV=s.metricUV;
    p.worldTangent=s.worldTangent;
    p.worldBitangent=s.worldBitangent;
    p.authoredLocalN=s.authoredLocalN;
    p.authoredLocalT=s.authoredLocalT;
    p.authoredSign=s.authoredSign;
    return PSBeautyHDR(p);
}
BeautyHDRTargets PSBeautyHDRSample(BeautySampleInput s){
    VertexOutput p;
    p.position=s.position;
    p.worldPosition=s.worldPosition;
    p.worldNormal=s.worldNormal;
    p.color=s.color;
    p.metricUV=s.metricUV;
    p.worldTangent=s.worldTangent;
    p.worldBitangent=s.worldBitangent;
    p.authoredLocalN=s.authoredLocalN;
    p.authoredLocalT=s.authoredLocalT;
    p.authoredSign=s.authoredSign;
    return PSBeautyHDR(p);
}
#else
float4 PSBeauty(VertexOutput input):SV_TARGET0{
    float4 hdr=rwBeautyLinear(input);
    float3 radiance=hdr.rgb;
    float3 mapped=saturate((radiance*(2.51*radiance+0.03))/(radiance*(2.43*radiance+0.59)+0.14));
    float3 srgb=lerp(12.92*mapped,1.055*pow(max(mapped,0.0),1.0/2.4)-0.055,
        step(0.0031308,mapped));
    return float4(saturate(srgb),hdr.a);
}
#endif
