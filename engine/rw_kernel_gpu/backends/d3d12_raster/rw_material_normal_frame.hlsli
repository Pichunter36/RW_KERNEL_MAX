#ifndef RW_MATERIAL_NORMAL_FRAME_HLSLI
#define RW_MATERIAL_NORMAL_FRAME_HLSLI
// S210: shared hit boundary. Scalar helpers compile directly in portable C++.
#ifdef __cplusplus
#include <cmath>
#include <cstdint>
#define RW_HIT_INLINE inline
#define RW_HIT_FINITE std::isfinite
#define RW_HIT_ABS std::fabs
#define RW_HIT_SQRT std::sqrt
using uint = std::uint32_t;
#else
#define RW_HIT_INLINE
#define RW_HIT_FINITE isfinite
#define RW_HIT_ABS abs
#define RW_HIT_SQRT sqrt
#endif
RW_HIT_INLINE bool rwHitCornerAddressValid(uint start,uint primitive){
    // Reserve all three corners, even for an unbounded root SRV.
    return start<=0xfffffffdu&&primitive<=(0xfffffffdu-start)/3u;
}
RW_HIT_INLINE bool rwHitCornerSpanValid(uint count,uint corner){return count>=3u&&corner<=count-3u;}
RW_HIT_INLINE bool rwHitBaryValid(float x,float y,float z){
    const float e=2.0e-6f;
    return RW_HIT_FINITE(x)&&RW_HIT_FINITE(y)&&RW_HIT_FINITE(z)&&
        x>=-e&&y>=-e&&z>=-e&&x<=1.0f+e&&y<=1.0f+e&&z<=1.0f+e&&
        x+y+z>=1.0f-e&&x+y+z<=1.0f+e;
}
RW_HIT_INLINE bool rwHitChartTagValid(uint axis,float sign){
    return axis<=3u&&(sign==0.0f||(axis==3u&&(sign==1.0f||sign==-1.0f)));
}
RW_HIT_INLINE bool rwHitFinite3(float x,float y,float z){return RW_HIT_FINITE(x)&&RW_HIT_FINITE(y)&&RW_HIT_FINITE(z);}
RW_HIT_INLINE bool rwHitDirectionScalarValid(float x,float y,float z){
    const float q=x*x+y*y+z*z;
    return rwHitFinite3(x,y,z)&&RW_HIT_FINITE(q)&&q>0.0f;
}
RW_HIT_INLINE bool rwHitRawSampleValid(float x,float y,float z,float w){return rwHitFinite3(x,y,z)&&RW_HIT_FINITE(w)&&w>=0.0f;}
RW_HIT_INLINE bool rwHitSameFinite3(float ax,float ay,float az,float bx,float by,float bz){return rwHitFinite3(ax,ay,az)&&rwHitFinite3(bx,by,bz)&&ax==bx&&ay==by&&az==bz;}
RW_HIT_INLINE float rwHitInterpolate(float a,float b,float c,float x,float y,float z){return a*x+b*y+c*z;}
static const uint RW_HIT_PLANE_INVALID=0u,RW_HIT_PLANE_PROJECT=1u,RW_HIT_PLANE_COARSE=2u;
RW_HIT_INLINE uint rwHitPlaneState(float g2,float dlen,float denom){
    if(!RW_HIT_FINITE(g2)||!RW_HIT_FINITE(dlen)||!RW_HIT_FINITE(denom)||g2<0.0f||dlen<=0.0f)return RW_HIT_PLANE_INVALID;
    if(g2<1.0e-12f||RW_HIT_ABS(denom)<=1.0e-5f*RW_HIT_SQRT(g2)*dlen)return RW_HIT_PLANE_COARSE;
    return RW_HIT_PLANE_PROJECT;
}
// S236 explicit World N/T: local NormalTS orientation, independent of the
// old geometric frame. Shared with portable tests; no vector-layout ABI.
RW_HIT_INLINE float rwHitWorldNormalComponent(float n,float t,float b,float x,float y,float z,float sign){
    return t*x+b*(y*sign)+n*z;
}
RW_HIT_INLINE bool rwHitWorldNormalSupport(float base,float geom,float view){
    return RW_HIT_FINITE(base)&&RW_HIT_FINITE(geom)&&RW_HIT_FINITE(view)&&base>=0.0f&&geom>1.0e-5f&&view>1.0e-5f;
}
#undef RW_HIT_ABS
#undef RW_HIT_SQRT
#undef RW_HIT_INLINE
#undef RW_HIT_FINITE
#ifndef __cplusplus
bool rwHitDirectionValid(float3 d){return rwHitDirectionScalarValid(d.x,d.y,d.z);}
bool rwHitMatrixFinite(float3x3 m){return all(isfinite(m[0]))&&all(isfinite(m[1]))&&all(isfinite(m[2]));}
// Exact existing 76-byte descriptor layout, shared by both ray consumers.
struct RW_MaterialHitCorner {float2 uvMetric;uint axis;float3 tangent;float3 bitangent;float3 du;float3 dv;float3 shadingTangent;float authoredSign;};
bool rwHitCornerFinite(RW_MaterialHitCorner a){
    return rwHitChartTagValid(a.axis,a.authoredSign)&&all(isfinite(a.uvMetric))&&
        all(isfinite(a.tangent))&&all(isfinite(a.bitangent))&&all(isfinite(a.du))&&all(isfinite(a.dv))&&all(isfinite(a.shadingTangent));
}
bool rwHitCornerAgreement(RW_MaterialHitCorner a,RW_MaterialHitCorner b){
    // UV and authored shading tangent are per-corner; chart and derivative frame are per-triangle.
    return a.axis==b.axis&&a.authoredSign==b.authoredSign&&
        rwHitSameFinite3(a.tangent.x,a.tangent.y,a.tangent.z,b.tangent.x,b.tangent.y,b.tangent.z)&&
        rwHitSameFinite3(a.bitangent.x,a.bitangent.y,a.bitangent.z,b.bitangent.x,b.bitangent.y,b.bitangent.z)&&
        rwHitSameFinite3(a.du.x,a.du.y,a.du.z,b.du.x,b.du.y,b.du.z)&&
        rwHitSameFinite3(a.dv.x,a.dv.y,a.dv.z,b.dv.x,b.dv.y,b.dv.z);
}
bool rwHitTriangleContextValid(RW_MaterialHitCorner a,RW_MaterialHitCorner b,RW_MaterialHitCorner c){
    return rwHitCornerFinite(a)&&rwHitCornerFinite(b)&&rwHitCornerFinite(c)&&rwHitCornerAgreement(a,b)&&rwHitCornerAgreement(a,c);
}
bool rwHitInterpolateContext(RW_MaterialHitCorner a,RW_MaterialHitCorner b,RW_MaterialHitCorner c,float3 weights,out float2 uv,out float3 t){
    uv=0.0f;t=0.0f;
    if(!rwHitBaryValid(weights.x,weights.y,weights.z)||!rwHitTriangleContextValid(a,b,c))return false;
    uv=float2(rwHitInterpolate(a.uvMetric.x,b.uvMetric.x,c.uvMetric.x,weights.x,weights.y,weights.z),rwHitInterpolate(a.uvMetric.y,b.uvMetric.y,c.uvMetric.y,weights.x,weights.y,weights.z));
    t=float3(rwHitInterpolate(a.shadingTangent.x,b.shadingTangent.x,c.shadingTangent.x,weights.x,weights.y,weights.z),rwHitInterpolate(a.shadingTangent.y,b.shadingTangent.y,c.shadingTangent.y,weights.x,weights.y,weights.z),rwHitInterpolate(a.shadingTangent.z,b.shadingTangent.z,c.shadingTangent.z,weights.x,weights.y,weights.z));
    return all(isfinite(uv))&&all(isfinite(t));
}
// Raw texture alpha is not the scalar/color W channel. Negative W is the
// private invalid-sample sentinel; all admitted fixed carriers are nonnegative.
bool rwHitSampleValid(float4 v){return rwHitRawSampleValid(v.x,v.y,v.z,v.w);}
bool rwHitTextureCoordsValid(float2 uv,float2 dx,float2 dy){return all(isfinite(uv))&&all(isfinite(dx))&&all(isfinite(dy));}
// S151: shared normal-map frame. T/B are actual local UV derivatives transformed
// as directions (not inverse transpose); N is interpolated shading normal.
// Preserve independent U/V orientation after mirrored/nonuniform transforms.
// Normal slot channel=0: XYZ UNORM; channel=1: BC5 XY, positive Z.
// Clamp reconstruction under quantization and hardware filtering.
float3 rwMaterialDecodeNormal(float3 sampleValue,uint encodingTag){
    float3 m=sampleValue*2.0f-1.0f;
    if(encodingTag==1u)m.z=sqrt(saturate(1.0f-dot(m.xy,m.xy)));
    return m;
}
// Shared transient shading frame; n is the normalized world shading normal
// before NormalTS. No persistent attribute or GPU byte layout change.
struct RW_MaterialContextFrame {float3 normal;float3 tangent;float3 bitangent;};
bool rwMaterialWorldFrame(float3 n,float3 t,float3 rawB,out RW_MaterialContextFrame frame){
    frame=(RW_MaterialContextFrame)0;
    float ts=length(t),bs=length(rawB);
    if(!all(isfinite(n))||!isfinite(ts)||!isfinite(bs)||ts<=1.0e-12f||bs<=1.0e-12f)return false;
    t/=ts;rawB/=bs;
    t-=n*dot(n,t);
    float t2=dot(t,t);
    if(!isfinite(t2)||t2<1.0e-12f)return false;
    t*=rsqrt(t2);
    float3 bit=cross(n,t);
    float h=dot(bit,rawB);
    if(!isfinite(h)||abs(h)<1.0e-7f)return false;
    bit*=h<0.0f?-1.0f:1.0f;
    frame.normal=n;frame.tangent=t;frame.bitangent=bit;return true;
}
float3 rwMaterialApplyNormal(float3 n,float3 t,float3 rawB,float3 m){
    if(!rwHitDirectionValid(n)||!all(isfinite(t))||!all(isfinite(rawB))||!all(isfinite(m))||!isfinite(dot(t,t))||!isfinite(dot(rawB,rawB))||!isfinite(dot(m,m)))return float3(0,0,0);
    if(m.z<0.0f||dot(m,m)<1.0e-12f)return n;
    if(m.x==0.0f&&m.y==0.0f&&m.z>0.0f)return n;
    RW_MaterialContextFrame frame;if(!rwMaterialWorldFrame(n,t,rawB,frame))return n;
    float3 mapped=normalize(frame.tangent*m.x+frame.bitangent*m.y+frame.normal*m.z);
    return rwHitDirectionValid(mapped)?mapped:float3(0,0,0);
}
// S160: native V5 mapping. Rotation is counterclockwise in UV space about (0,0).
float2 rwMaterialRotateUV(float2 uv,float c,float s){
    if(c==1.0f&&s==0.0f)return uv;
    return float2(c*uv.x-s*uv.y,s*uv.x+c*uv.y);
}
float2 rwMaterialMappedUV(float2 uv,float c,float s,float2 offset){return rwMaterialRotateUV(uv,c,s)+offset;}
// Authored frames: local Gram-Schmidt, forward transform, then the common
// signed world frame. Ray hemisphere checks remain in the ray consumer.
float3 rwMaterialApplyAuthoredNormal(float3 n,float3 localNormal,float3 localTangent,float sign,float3x3 localToWorld,float3 m,float c,float s){
    if(!rwHitDirectionValid(localNormal)||!all(isfinite(localTangent))||!rwHitMatrixFinite(localToWorld)||(sign!=1.0f&&sign!=-1.0f))return float3(0,0,0);
    float3 lt=localTangent-localNormal*dot(localNormal,localTangent);
    float tt=dot(lt,lt);
    if(!isfinite(tt))return float3(0,0,0);
    if(tt<=1.0e-12f)return n;
    lt*=rsqrt(tt);
    float3 lb=sign*cross(localNormal,lt);
    m.xy=rwMaterialRotateUV(m.xy,c,-s);
    return rwMaterialApplyNormal(n,mul(localToWorld,lt),mul(localToWorld,lb),m);
}
// S201: private structured buffer V8, exact V7 prefix plus V repeat.
// Public ingress still V7; equal axes retain old arithmetic order.
struct RW_MaterialMapV8 {uint imageIndex;float repeatMM;uint channel;float factor;float bias;float cosRotation;float sinRotation;float2 offset;uint addressMode;float repeatVMM;};
float2 rwMaterialRepeatUV(float2 metricUV,RW_MaterialMapV8 m){
    if(m.repeatMM==m.repeatVMM)return rwMaterialRotateUV(metricUV*(1000.0f/m.repeatMM),m.cosRotation,m.sinRotation);
    return rwMaterialRotateUV(metricUV,m.cosRotation,m.sinRotation)*(1000.0f/float2(m.repeatMM,m.repeatVMM));
}
float2 rwMaterialRepeatTexelScale(float2 dimensions,RW_MaterialMapV8 m){
    if(m.repeatMM==m.repeatVMM)return dimensions/m.repeatMM;
    return dimensions/float2(m.repeatMM,m.repeatVMM);
}
// Chain rule: dP/dUV' = dP/dUV * R^-1 * D. Positive independent
// D scales the two resulting derivative vectors; their directions are
// unchanged after the independent normalization in rwMaterialApplyNormal.
// Authored orthonormal tangent normals likewise retain the rotation-only
// orientation policy; changing repeat is not a normal-strength operation. Do not rotate a normalized
// orthogonal TBN after transform: the raw UV derivative lengths matter.
float3 rwMaterialApplyMappedNormal(float3 n,float3 t,float3 b,float3 m,float c,float s){
    if(c==1.0f&&s==0.0f)return rwMaterialApplyNormal(n,t,b,m);
    return rwMaterialApplyNormal(n,c*t-s*b,s*t+c*b,m);
}
#ifdef RW_EXEC_ENABLE_GAS_CONTEXT
// Rebuild the signed frame from the unperturbed authored context, but apply
// the sampled normal in the explicitly resolved World frame. The UV rotation
// is inverted in that orthonormal frame (not the raw geometric derivatives).
// Return false for degeneracy or invalid support, never substitute Context N.
bool rwMaterialComposeWorldNormal(float3 contextN,float3 contextT,float3 contextB,
    float3 geomN,float3 view,float3 m,float c,float s,inout float3 n,inout float3 t){
    RW_MaterialContextFrame original;
    if(!rwHitDirectionValid(contextN)||!rwMaterialWorldFrame(normalize(contextN),contextT,contextB,original)||
       !rwHitDirectionValid(n)||!rwHitDirectionValid(t)||!rwHitDirectionValid(m)||m.z<0.0f)return false;
    const float sign=dot(cross(original.normal,original.tangent),original.bitangent)<0.0f?-1.0f:1.0f;
    const float3 b=cross(n,t);
    m.xy=rwMaterialRotateUV(m.xy,c,-s);
    if(m.x==0.0f&&m.y==0.0f&&m.z>0.0f)return true;
    float3 mapped=float3(rwHitWorldNormalComponent(n.x,t.x,b.x,m.x,m.y,m.z,sign),
                         rwHitWorldNormalComponent(n.y,t.y,b.y,m.x,m.y,m.z,sign),
                         rwHitWorldNormalComponent(n.z,t.z,b.z,m.x,m.y,m.z,sign));
    if(!rwHitDirectionValid(mapped))return false;
    mapped=normalize(mapped);
    if(!rwHitWorldNormalSupport(dot(mapped,n),dot(mapped,geomN),dot(mapped,view)))return false;
    float3 projected=t-mapped*dot(mapped,t);
    if(!rwHitDirectionValid(projected)||dot(projected,projected)<=1.0e-12f)return false;
    n=mapped;t=normalize(projected);return true;
}
#endif
// S162: derivative sign of mirrored UV tiles, including negative coordinates.
// Addressing and filtering remain hardware sampler operations on unwrapped UV.
// At a fold the tile on the positive side defines the pointwise normal frame.
float2 rwMaterialAddressNormalSign(float2 uv,uint addressMode){
    if(addressMode!=2u)return float2(1.0f,1.0f);
    return 1.0f-2.0f*step(1.0f,2.0f*frac(0.5f*uv));
}
// S180: same local-mm → UV-mm derivative in both ray consumers.
float2 rwMaterialChartDelta(float3 p,uint axis,float3 du,float3 dv){
    if(axis==3u)return float2(dot(du,p),dot(dv,p));
    return axis==0u?float2(p.y,-p.z):axis==1u?float2(p.x,-p.z):float2(p.x,-p.y);
}
// A finite degenerate frame is a legitimate geometric fallback. Nonfinite
// input is corruption and must not be hidden by that fallback.
bool rwHitFrameInputValid(float3 n,float3 t,float3 b,float sign){
    return rwHitDirectionValid(n)&&all(isfinite(t))&&all(isfinite(b))&&(sign==0.0f||sign==1.0f||sign==-1.0f);
}
// Shared ray-plane footprint; UV differential is in millimetres, UV0 in metres.
// A valid grazing/degenerate plane uses existing coarse LOD; bad inputs fail.
bool rwHitPlaneFootprint(float3 geom,float3 d,float3 x,float3 y,RW_MaterialHitCorner a,out float2 dx,out float2 dy,out bool coarse){
    dx=0.0f;dy=0.0f;coarse=false;
    if(!all(isfinite(geom))||!rwHitDirectionValid(d)||!all(isfinite(x))||!all(isfinite(y)))return false;
    float g2=dot(geom,geom),dlen=length(d),denom=dot(geom,d);
    const uint state=rwHitPlaneState(g2,dlen,denom);
    if(state==RW_HIT_PLANE_INVALID)return false;
    if(state==RW_HIT_PLANE_COARSE){coarse=true;return true;}
    dx=rwMaterialChartDelta(x-d*(dot(geom,x)/denom),a.axis,a.du,a.dv);
    dy=rwMaterialChartDelta(y-d*(dot(geom,y)/denom),a.axis,a.du,a.dv);
    if(!all(isfinite(dx))||!all(isfinite(dy))){dx=0.0f;dy=0.0f;coarse=true;}
    return true;
}
#endif // !__cplusplus
#endif
