#ifndef RW_PROPERTY_INDEX_READ_INCLUDED
#define RW_PROPERTY_INDEX_READ_INCLUDED
// Match rw_property_index_table.h / property_index_table.rs, ABI 0x00020002.
// 41 Surface properties plus two typed auxiliary execution records.
// S206: shared owner boundary. The 32-byte all-zero RT dummy and null
// Raster/Reflection SRV are explicit absence, never an unknown ABI fallback.
#ifdef __cplusplus
#include <cstdint>
#include <cmath>
using uint = std::uint32_t;
#define RW_INDEX_INLINE inline
#define RW_INDEX_FINITE std::isfinite
#else
#define RW_INDEX_INLINE
#define RW_INDEX_FINITE isfinite
#endif
static const uint RW_INDEX_ABI=0x00020002u,RW_INDEX_COUNT=43u,RW_INDEX_NONE=0xffffffffu;
static const uint RW_INDEX_OWNER_ABSENT=0u,RW_INDEX_OWNER_ACTIVE=1u,RW_INDEX_OWNER_INVALID=2u;
RW_INDEX_INLINE uint rwIndexedHeaderState(uint bytes,uint abi,uint kinds,uint owners,uint rows,uint uniforms,uint fixedCount,uint programs,uint images){
    // Null raw SRV may expose zero dimensions. RT uploads eight zero words.
    if(bytes==0u)return RW_INDEX_OWNER_ABSENT;
    if(bytes<32u||bytes>33554432u)return RW_INDEX_OWNER_INVALID;
    if(bytes==32u&&(abi|kinds|owners|rows|uniforms|fixedCount|programs|images)==0u)return RW_INDEX_OWNER_ABSENT;
    if(abi!=RW_INDEX_ABI||kinds!=RW_INDEX_COUNT||owners==0u||owners>20000u||rows>owners||uniforms>bytes/16u||fixedCount>768u||programs>64u||images>112u)return RW_INDEX_OWNER_INVALID;
    // All terms are bounded before multiplication; the sum cannot wrap uint.
    const uint expected=32u+4u*owners+16u*RW_INDEX_COUNT*rows+16u*uniforms+44u*fixedCount;
    return expected==bytes?RW_INDEX_OWNER_ACTIVE:RW_INDEX_OWNER_INVALID;
}
RW_INDEX_INLINE uint rwIndexedRowState(uint owner,uint owners,uint row,uint rows){
    if(owner>=owners)return RW_INDEX_OWNER_INVALID;
    if(row==RW_INDEX_NONE)return RW_INDEX_OWNER_ABSENT;
    return row<rows?RW_INDEX_OWNER_ACTIVE:RW_INDEX_OWNER_INVALID;
}
// S207: actual ordinary scalar/color value boundary. Only sampled normalized
// values admit a tiny FP32 affine roundoff margin; IOR is physical, not RGB.
RW_INDEX_INLINE bool rwIndexedOrdinaryValueValid(uint semantic,uint kind,float x,float y,float z,float w,bool fixedSample){
    if(!RW_INDEX_FINITE(x)||!RW_INDEX_FINITE(y)||!RW_INDEX_FINITE(z)||!RW_INDEX_FINITE(w)||w!=0.0f)return false;
    if(kind!=1u&&kind!=2u&&kind!=6u)return false;
    if(semantic==8u||semantic==25u)return kind==1u&&x>=1.0f&&x<=3.0f&&y==0.0f&&z==0.0f;
    const float tolerance=fixedSample?2.0e-7f:0.0f;
    if(x < -tolerance||x > 1.0f+tolerance)return false;
    if(kind==1u)return y==0.0f&&z==0.0f;
    return y>=-tolerance&&y<=1.0f+tolerance&&z>=-tolerance&&z<=1.0f+tolerance;
}
// S208: validate the actual packet-local Fixed descriptor before sampling.
// Matches native valid_fixed; this does not authenticate the bound SRV.
RW_INDEX_INLINE bool rwIndexedInRange(float v,float lo,float hi){return RW_INDEX_FINITE(v)&&v>=lo&&v<=hi;}
RW_INDEX_INLINE bool rwIndexedFixedDescriptorValid(uint semantic,uint image,uint images,uint channel,float repeatU,float repeatV,float factor,float bias,float c,float s,float offsetU,float offsetV,uint address){
    if(image>=images||address>2u||(channel!=0u&&(semantic!=41u||channel!=1u)))return false;
    if((semantic==8u||semantic==25u)&&(factor!=1.0f||bias!=0.0f))return false;
    if(semantic==41u&&(!rwIndexedInRange(factor,0.0f,1.0f)||bias!=0.0f))return false;
    return rwIndexedInRange(repeatU,1.0f,10000.0f)&&rwIndexedInRange(repeatV,1.0f,10000.0f)&&
        rwIndexedInRange(bias,0.0f,1.0f)&&rwIndexedInRange(factor+bias,-1.0e-7f,1.0000001f)&&
        RW_INDEX_FINITE(c)&&RW_INDEX_FINITE(s)&&rwIndexedInRange(c*c+s*s-1.0f,-1.0e-5f,1.0e-5f)&&
        rwIndexedInRange(offsetU,-1.0f,1.0f)&&rwIndexedInRange(offsetV,-1.0f,1.0f);
}
RW_INDEX_INLINE bool rwIndexedNeutralNormalValid(float x,float y,float z,float w){return x==0.0f&&y==0.0f&&z==1.0f&&w==0.0f;}
RW_INDEX_INLINE bool rwIndexedDirectionValid(float x,float y,float z,float w){
    if(!RW_INDEX_FINITE(x)||!RW_INDEX_FINITE(y)||!RW_INDEX_FINITE(z)||w!=0.0f)return false;
    // Native admission uses FP64 norm error <=4e-7; allow FP32 dot roundoff.
    return rwIndexedInRange(x*x+y*y+z*z-1.0f,-1.0e-6f,1.0e-6f);
}
RW_INDEX_INLINE bool rwIndexedEncodedNormalValid(float x,float y,float z,uint channel){
    return channel<=1u&&rwIndexedInRange(x,0.0f,1.0f)&&rwIndexedInRange(y,0.0f,1.0f)&&rwIndexedInRange(z,0.0f,1.0f);
}
#undef RW_INDEX_FINITE
#undef RW_INDEX_INLINE
#ifndef __cplusplus
// Native packet admission remains authoritative for full semantic validation.
// This read-side boundary additionally prevents malformed/stale bindings from
// selecting compatibility physics or producing out-of-range byte addresses.
// S226-R2: one compact validated address packet, no owner macro and no
// nested out parameters. Internal uint4 only, never persisted or uploaded.
// x=row address (0 absent, NONE invalid), y=uniform address, z=uniform
// count, w=packed Fixed/Program/Image counts (10/7/7 bits). No field is
// consumed until the physical byte extent and canonical row are validated.
uint4 rwIndexedOwnerAddress(uint owner){
    uint bytes;RW_PROPERTY_INDEX_BUFFER.GetDimensions(bytes);
    if(bytes==0u)return uint4(0u,0u,0u,0u);
    if(bytes<32u||bytes>33554432u)return uint4(RW_INDEX_NONE,0u,0u,0u);
    const uint4 h=RW_PROPERTY_INDEX_BUFFER.Load4(0u);
    const uint4 counts=RW_PROPERTY_INDEX_BUFFER.Load4(16u);
    const uint state=rwIndexedHeaderState(bytes,h.x,h.y,h.z,h.w,counts.x,counts.y,counts.z,counts.w);
    if(state==RW_INDEX_OWNER_ABSENT)return uint4(0u,0u,0u,0u);
    if(state!=RW_INDEX_OWNER_ACTIVE||owner>=h.z)return uint4(RW_INDEX_NONE,0u,0u,0u);
    const uint row=RW_PROPERTY_INDEX_BUFFER.Load(32u+owner*4u);
    const uint rowState=rwIndexedRowState(owner,h.z,row,h.w);
    if(rowState==RW_INDEX_OWNER_ABSENT)return uint4(0u,0u,0u,0u);
    if(rowState!=RW_INDEX_OWNER_ACTIVE)return uint4(RW_INDEX_NONE,0u,0u,0u);
    const uint start=32u+4u*h.z;
    return uint4(start+688u*row,start+688u*h.w,counts.x,counts.y|(counts.z<<10u)|(counts.w<<17u));
}
uint4 rwIndexedAddressCounts(uint4 address){
    return uint4(address.z,address.w&1023u,(address.w>>10u)&127u,(address.w>>17u)&127u);
}
uint rwIndexedOwnerStatus(uint owner){
    const uint address=rwIndexedOwnerAddress(owner).x;
    return address==0u?RW_INDEX_OWNER_ABSENT:(address==RW_INDEX_NONE?RW_INDEX_OWNER_INVALID:RW_INDEX_OWNER_ACTIVE);
}
static const uint RW_INDEX_BASE_WEIGHT=0u,RW_INDEX_COAT_COLOR=22u,RW_INDEX_COAT_DARKENING=26u,RW_INDEX_COAT_ROUGHNESS=23u,RW_INDEX_COAT_IOR=25u,RW_INDEX_NORMAL_TS=41u,RW_INDEX_LEGACY_EMISSION_COLOR=42u;
#include "rw_opaque_coat.hlsli"
#include "rw_opaque_base_specular.hlsli"
static const uint RW_INDEX_DIFFUSE_ROUGHNESS=3u,RW_INDEX_SPECULAR_WEIGHT=4u,RW_INDEX_SPECULAR_COLOR=5u,RW_INDEX_SPECULAR_IOR=8u;
// Base Weight affects diffuse and metallic reflectance, not dielectric F0 or emission.
float3 rwIndexedWeightedBase(float3 base,float4 weight){
    if(weight.w<0.0f)return float3(1,0,1);
    return base*saturate(weight.x);
}
bool rwIndexedRecord(uint owner,uint semantic,out uint4 r,out uint4 counts,out uint uniformStart){
    r=0u;counts=0u;uniformStart=0u;
    const uint4 address=rwIndexedOwnerAddress(owner);
    if(address.x==0u)return false;
    if(address.x==RW_INDEX_NONE||semantic>=RW_INDEX_COUNT)return true;
    r=RW_PROPERTY_INDEX_BUFFER.Load4(address.x+semantic*16u);
    counts=rwIndexedAddressCounts(address);uniformStart=address.y;
    return true;
}
// Canonical owner determines footprint demand; malformed is bound-invalid.
bool rwIndexedOwnerSpatial(uint owner,out bool spatial){
    spatial=false;
    const uint4 address=rwIndexedOwnerAddress(owner);
    if(address.x==0u)return false;
    if(address.x==RW_INDEX_NONE)return true;
    if((address.w&0x1ffffu)==0u)return true;
    [loop] for(uint id=0u;id<RW_INDEX_COUNT;++id){
        uint tag=RW_PROPERTY_INDEX_BUFFER.Load(address.x+id*16u+8u);
        if(tag==2u||tag==3u){spatial=true;break;}
    }
    return true;
}
RW_MaterialMapV8 rwIndexedFixedMap(uint semantic,uint index,uint4 counts,uint uniformStart){
    RW_MaterialMapV8 m=(RW_MaterialMapV8)0;
    if(index>=counts.y)return m;
    uint offset=uniformStart+counts.x*16u+index*44u;
    uint4 a=RW_PROPERTY_INDEX_BUFFER.Load4(offset),b=RW_PROPERTY_INDEX_BUFFER.Load4(offset+16u);uint3 c=RW_PROPERTY_INDEX_BUFFER.Load3(offset+32u);
    if(a.x>=counts.w)return m;
    m.imageIndex=a.x;m.repeatMM=asfloat(a.y);m.channel=a.z;m.factor=asfloat(a.w);m.bias=asfloat(b.x);
    m.cosRotation=asfloat(b.y);m.sinRotation=asfloat(b.z);m.offset=asfloat(uint2(b.w,c.x));m.addressMode=c.y;m.repeatVMM=asfloat(c.z);
    if(!rwIndexedFixedDescriptorValid(semantic,m.imageIndex,counts.w,m.channel,m.repeatMM,m.repeatVMM,m.factor,m.bias,m.cosRotation,m.sinRotation,m.offset.x,m.offset.y,m.addressMode))return (RW_MaterialMapV8)0;
    return m;
}
// Exact typed record resolution. A bound but invalid source is distinct from
// an absent owner; callers must not fall through to a legacy material.
static const uint RW_INDEX_KINDS[43]={1,2,1,1,1,2,1,1,1,1,2,1,2,1,1,1,1,2,1,2,1,1,2,1,1,1,1,1,2,1,1,2,1,1,1,1,3,4,4,4,4,5,6};
struct RW_IndexedSource { uint tag; uint kind; uint index; uint programCount; float4 uniformValue; RW_MaterialMapV8 map; };
bool rwIndexedSpatial(uint id){
    return id==0u||id==1u||id==2u||id==3u||id==4u||id==5u||id==6u||id==7u||id==8u||id==9u||id==16u||id==21u||id==22u||id==23u||id==24u||id==25u||id==26u||id==27u||id==28u||id==29u||id==31u||id==32u||id==35u||id==41u||id==42u;
}
bool rwIndexedResolve(uint owner,uint semantic,out RW_IndexedSource source){
    source=(RW_IndexedSource)0; uint4 r,counts; uint uniformStart;
    if(!rwIndexedRecord(owner,semantic,r,counts,uniformStart))return false;
    if(semantic>=RW_INDEX_COUNT)return true;
    if(r.x!=semantic||r.y!=RW_INDEX_KINDS[semantic])return true;
    source.kind=r.y; source.index=r.w; source.programCount=counts.z;
    if(r.z==1u&&r.w<counts.x){source.uniformValue=asfloat(RW_PROPERTY_INDEX_BUFFER.Load4(uniformStart+r.w*16u));source.tag=1u;}
    else if(r.z==2u&&r.w<counts.y&&rwIndexedSpatial(semantic)){source.map=rwIndexedFixedMap(semantic,r.w,counts,uniformStart);if(source.map.repeatMM>0.0f)source.tag=2u;}
    else if(r.z==3u&&r.w<counts.z&&rwIndexedSpatial(semantic)&&semantic!=RW_INDEX_NORMAL_TS)source.tag=3u;
    else if(r.z==4u&&r.y==4u&&semantic>=37u&&semantic<=40u&&r.w==(semantic-37u)%2u)source.tag=4u;
    return true;
}
RW_OpaqueBaseSpec rwIndexedBaseSpecParameters(float4 diffuse,float4 color,float4 weight,float4 ior){
    return rwCanonicalBaseSpec(diffuse,color,weight,ior);
}
static const uint RW_INDEX_SPECULAR_ANISOTROPY=7u,RW_INDEX_COAT_ANISOTROPY=24u;
#ifdef RW_EXEC_ENABLE_GAS_CONTEXT
bool rwIndexedStrictTangent(float3 n,float3 preferred,out float3 t){
    t=0.0f;
    if(!rwHitDirectionValid(preferred))return false;
    t=normalize(preferred);t-=n*dot(n,t);
    if(!rwHitDirectionValid(t)||dot(t,t)<=1.0e-12f)return false;
    t=normalize(t);return true;
}
#endif
bool rwIndexedDirectionalTangent(uint owner,uint semantic,float3 n,float3 contextT,out float3 t){
    t=0.0f;RW_IndexedSource source;
    if(!rwIndexedResolve(owner,semantic,source)||source.kind!=4u||!rwHitDirectionValid(n)||!all(isfinite(contextT))||!isfinite(dot(contextT,contextT)))return false;
#ifdef RW_EXEC_ENABLE_GAS_CONTEXT
    // Explicit Base World uses exactly the same strict tangent projection as
    // the frame resolver; do not reintroduce the ordinary fallback in BSDF.
    if(semantic==38u){
        RW_IndexedSource baseNormal;
        if(!rwIndexedResolve(owner,37u,baseNormal)||baseNormal.kind!=4u)return false;
        if(baseNormal.tag==1u){
            if(source.tag==4u)return rwIndexedStrictTangent(n,contextT,t);
            if(source.tag!=1u||!rwIndexedDirectionValid(source.uniformValue.x,source.uniformValue.y,source.uniformValue.z,source.uniformValue.w))return false;
            return rwIndexedStrictTangent(n,source.uniformValue.xyz,t);
        }
    }
#endif
    if(source.tag==4u){t=rwAnisoTangent(n,contextT,contextT);return true;}
    if(source.tag!=1u||!rwIndexedDirectionValid(source.uniformValue.x,source.uniformValue.y,source.uniformValue.z,source.uniformValue.w))return false;
    t=rwAnisoTangent(n,source.uniformValue.xyz,contextT);return true;
}
#ifdef RW_EXEC_ENABLE_GAS_CONTEXT
// Direction is explicitly World or the original unperturbed shading context.
// Do not inherit the Base NormalTS or silently replace a degenerate tangent.
bool rwIndexedIndependentFrame(uint owner,uint normalId,uint tangentId,float3 contextN,float3 contextT,float3 geomN,float3 view,out float3 n,out float3 t){
    n=0.0f;t=0.0f;RW_IndexedSource normalSource,tangentSource;
    if(!rwIndexedResolve(owner,normalId,normalSource)||normalSource.kind!=4u||!rwIndexedResolve(owner,tangentId,tangentSource)||tangentSource.kind!=4u)return false;
    if(normalSource.tag==4u)n=contextN;
    else if(normalSource.tag==1u&&rwIndexedDirectionValid(normalSource.uniformValue.x,normalSource.uniformValue.y,normalSource.uniformValue.z,normalSource.uniformValue.w))n=normalSource.uniformValue.xyz;
    else return false;
    if(!rwHitDirectionValid(n)||!rwHitDirectionValid(geomN)||!rwHitDirectionValid(view))return false;
    // Context is already normalized by the caller. Preserve the exact common
    // frame for Base/Coat parity; normalize only an explicit World direction.
    if(normalSource.tag==1u)n=normalize(n);
    if(dot(n,geomN)<=1.0e-5f||dot(n,view)<=1.0e-5f)return false;
    if(tangentSource.tag==4u)t=contextT;
    else if(tangentSource.tag==1u&&rwIndexedDirectionValid(tangentSource.uniformValue.x,tangentSource.uniformValue.y,tangentSource.uniformValue.z,tangentSource.uniformValue.w))t=tangentSource.uniformValue.xyz;
    else return false;
    const float3 preferred=t;
    return rwIndexedStrictTangent(n,preferred,t);
}
bool rwIndexedIndependentCoatFrame(uint owner,float3 contextN,float3 contextT,float3 geomN,float3 view,out float3 n,out float3 t){
    return rwIndexedIndependentFrame(owner,39u,40u,contextN,contextT,geomN,view,n,t);
}
// Explicit Base World N accepts neutral or validated Fixed NormalTS. Context
// Base keeps the existing normal-map path. Invalid World frames are diagnostic.
bool rwIndexedExplicitBaseNormal(uint owner,out bool explicitWorld){
    RW_IndexedSource source;explicitWorld=false;
    if(!rwIndexedResolve(owner,37u,source)||source.kind!=4u)return false;
    if(source.tag==4u)return true;
    if(source.tag!=1u||!rwIndexedDirectionValid(source.uniformValue.x,source.uniformValue.y,source.uniformValue.z,source.uniformValue.w))return false;
    RW_IndexedSource normalTS;
    if(!rwIndexedResolve(owner,RW_INDEX_NORMAL_TS,normalTS)||normalTS.kind!=5u||
       !(normalTS.tag==2u||(normalTS.tag==1u&&rwIndexedNeutralNormalValid(normalTS.uniformValue.x,normalTS.uniformValue.y,normalTS.uniformValue.z,normalTS.uniformValue.w))))return false;
    explicitWorld=true;return true;
}
bool rwIndexedIndependentBaseFrame(uint owner,float3 contextN,float3 contextT,float3 geomN,float3 view,out float3 n,out float3 t){
    return rwIndexedIndependentFrame(owner,37u,38u,contextN,contextT,geomN,view,n,t);
}
#endif
bool rwIndexedNormalMap(uint owner,out RW_MaterialMapV8 map){
    map=(RW_MaterialMapV8)0; RW_IndexedSource source;
    if(!rwIndexedResolve(owner,RW_INDEX_NORMAL_TS,source))return false;
    if(source.tag==2u&&source.kind==5u)map=source.map;
    else if(source.tag!=1u||source.kind!=5u||!rwIndexedNeutralNormalValid(source.uniformValue.x,source.uniformValue.y,source.uniformValue.z,source.uniformValue.w))map.repeatMM=-1.0f;
    // true + negative repeat is INVALID active NormalTS; zero is neutral.
    // Never sample the invalid descriptor or fall back to compatibility.
    return true;
}
bool rwIndexedEvaluatedValid(float4 v){return all(isfinite(v))&&v.w==0.0f;}
bool rwIndexedOrdinaryValue(uint semantic,uint kind,float4 v,bool fixedSample){
    return rwIndexedOrdinaryValueValid(semantic,kind,v.x,v.y,v.z,v.w,fixedSample);
}
// All ordinary targets share U/F/D dispatch and type checks. Only the
// footprint-specific image sample and VM invocation are supplied by a target.
// Context and encoded normals are deliberately not scalar/color sampling.
#define RW_INDEX_EVALUATE(OWNER,SEMANTIC,FIXED_SAMPLE,DYNAMIC_EVAL) \
    value=0.0f; RW_IndexedSource source; \
    if(!rwIndexedResolve(OWNER,SEMANTIC,source))return false; \
    value=float4(1,0,1,-1); \
    if(source.kind!=1u&&source.kind!=2u&&source.kind!=6u)return true; \
    if(source.tag==1u){if(rwIndexedOrdinaryValue(SEMANTIC,source.kind,source.uniformValue,false))value=source.uniformValue;return true;} \
    if(source.tag==2u&&source.map.channel==0u){ \
        RW_MaterialMapV8 m=source.map; float4 rawSample=(FIXED_SAMPLE); if(!rwHitSampleValid(rawSample))return true; float4 sampled=rawSample*m.factor+m.bias; \
        float4 candidate=(source.kind==2u||source.kind==6u)?float4(sampled.rgb,0):float4(sampled.r,0,0,0); \
        if(rwIndexedOrdinaryValue(SEMANTIC,source.kind,candidate,true))value=candidate;return true;} \
    if(source.tag==3u){float4 evaluated;if(DYNAMIC_EVAL){if(rwIndexedOrdinaryValue(SEMANTIC,source.kind,evaluated,false))value=evaluated;}return true;} \
    return true;
#endif // HLSL-only reader
#endif // include guard
