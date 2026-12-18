// RC83 RT3C2A: candidate NRD RELAX front-end signals. NOT YET NRD GPU dispatch.
// Uses exact NVIDIA NRD 4.18.0 shader helpers from LOCAL installed SDK;
// never copy or vendor NVIDIA shader source into RW sources.
// RC83 RT3B: separate GPU AOV signals from the accepted RT2B GGX/MIS integrator.
// This variant does not execute NRD or claim its signal-calibration acceptance.
// SAME DXR root signature, BLAS/TLAS, 16-byte payload, HDR history and D3D12
// session as RT1B. HF1 uses a reserved payload probe marker and standard
// TraceRay for first-secondary hitT, avoiding inline RayQuery inside CHS. Private t4 alias SRV; no public host ABI change.
// Radiometry: GGX visible-normal sampling, Smith height-correlated masking,
// Fresnel-Schlick, cosine diffuse, uniform-hemisphere NEE with power-heuristic
// MIS against BSDF sampling. Environment is the original RWIB mip 0, NOT a
// prefiltered specular approximation. Studio directional-light rig retains its
// existing authored (non-photometric) intensity semantics.
#ifdef RW_RT3C2B
bool rwRtOpticalEnabled();
static const uint RW_OPT_QUERY=0x04000000u,RW_OPT_INSIDE=0x02000000u;
static const uint RW_OPT_EVENT=0x01000000u,RW_OPT_SHADOW=0x00800000u;
#endif
#include "../dxr/dxr_first_frame.hlsl"
// NVIDIA SDK - header is an explicitly resolved local include for this opt-in shader.
#include "rw_rt_material_factors.hlsli"
#include "../shared/rw_opaque_lobes.hlsli"
#include "rw_rr_opaque_guide.hlsli"
#ifdef RW_RT3C2B
#include "rw_rt_material_maps.hlsli"
#include "rw_rt_regional_surfaces.hlsli"
#endif

// Private AOV descriptors u2..u6 are live ONLY in this opt-in DXIL variant.
RWTexture2D<float4> RW_RT3B_DiffuseRadianceHitT : register(u2);
RWTexture2D<float4> RW_RT3B_SpecularRadianceHitT : register(u3);
RWTexture2D<float4> RW_RT3B_NormalRoughness    : register(u4);
RWTexture2D<float>  RW_RT3B_ViewZ              : register(u5);
RWTexture2D<float4> RW_RT3B_MotionVectors      : register(u6);
#ifdef RW_RT3C2B
RWTexture2D<float4> RW_RT3C2B_DiffFactor : register(u7);
RWTexture2D<float4> RW_RT3C2B_SpecFactor : register(u8);
// S10: high-precision reference for comparing actual NRD packed guide after GPU store.
RWTexture2D<float4> RW_RT6_ReferenceNormal : register(u9);
// RC88-S11: persistent FP32 means of demodulated radiance. Input AOVs u2/u3
// remain per-frame in production FINAL; these UAVs activate in QA=13 only.
RWTexture2D<float4> RW_RT6_ProgressiveDiffuseMean : register(u10);
RWTexture2D<float4> RW_RT6_ProgressiveSpecularMean : register(u11);
// S20B: independent typed RW_KERNEL_GPU canonical sidecars.
RWTexture2D<float4> RW_RT6_CanonicalShading : register(u12);
RWTexture2D<float4> RW_RT6_CanonicalGeometry : register(u13);
RWTexture2D<uint>   RW_RT6_CanonicalInstance : register(u14);
RWTexture2D<float2> RW_RT6_CanonicalHitT : register(u15);
// S20D: vendor-independent, per-dispatch physically linear demodulated radiance.
// Alpha is the associated RAW first-secondary hitT in world millimeters.
RWTexture2D<float4> RW_RT6_SampleDiffuse : register(u16);
RWTexture2D<float4> RW_RT6_SampleSpecular : register(u17);
// RAW vendor guide direction: adapter decides how to encode it.
RWTexture2D<float4> RW_RT6_SampleGuide : register(u18);
// Deterministic subpixel coverage & stable first-epoch instance identity.
RWTexture2D<float2> RW_RT6_Coverage : register(u19);
RWTexture2D<uint> RW_RT6_IdentityAnchor : register(u20);
// 0F-4B1 TEST: the *actual* primary NEE RNG seed is stored as UINT, without
// float-rounding a reconstructed world-space point. No writes in MAIN.
RWTexture2D<uint> RW_RT6_CurrentNeeSeed : register(u21);
// RT_MOTION_0F-4B2: scatter paired lighting gradients into PREVIOUS-pixel
// coordinates; NVIDIA RELAX samples confidence at prevUVSMB, never current UV.
// UINT atomic-max resolves multiple reprojected sources conservatively.
RWTexture2D<uint> RW_RT6_PreviousGradientDiffuse : register(u22);
RWTexture2D<uint> RW_RT6_PreviousGradientSpecular : register(u23);
// QA161: two private, independently accumulated demodulated FP32 specular signals.
RWTexture2D<float4> RW_RT6_StudioDirectMean : register(u24);
RWTexture2D<float4> RW_RT6_OtherSpecularMean : register(u25);
// RR-only same-primary-hit base RGB / metalness; no NRD signal alias.
RWTexture2D<float4> RW_RR_PrimaryMaterial : register(u26);
RWTexture2D<float4> RW_RR_PrimaryCoat : register(u27);
RWTexture2D<float4> RW_RT6_PrimaryEmissionMean : register(u28);
// RT_INTERACTIVE_0B private structured buffer t6, appended to existing UAV table.
// Supplied by the existing stable-object-UID temporal metadata; NOT an editor ABI.
struct RW_RT_PreviousInstance {
    column_major float4x4 previousModel;
    uint historyValid;
    uint3 reserved;
};
StructuredBuffer<RW_RT_PreviousInstance> RW_RT_PreviousInstances : register(t6);
// RT_MOTION_0F-2: previous accepted ViewZ in METRES, populated only for TEST.
Texture2D<float> RW_RT6_PreviousViewZ : register(t8);
// 0F-4B1 TEST: immutable previous GPU-fenced direct-NEE lobe samples + seed.
// History snapshots are copied only AFTER the current DXR dispatch, never
// read/write aliased in one dispatch. Values are demodulated linear radiance.
Texture2D<float4> RW_RT6_PreviousDirectDiffuse : register(t9);
Texture2D<float4> RW_RT6_PreviousDirectSpecular : register(t10);
Texture2D<uint> RW_RT6_PreviousNeeSeed : register(t11);
#endif
cbuffer RW_RT3B_Reprojection : register(b2) {
    column_major float4x4 RW_RT3B_PreviousWorldToClip;
    float4 RW_RT3B_Control; // width,height,previousGeometryValid,QA
#ifdef RW_RT3C2B
    float2 RW_RT3B_CurrentJitter; // [-0.5,0.5] px in source-resolution pixels
    float2 RW_RT3B_PreviousJitter; // previous ACCEPTED frame, not guessed SPP
#endif
};
#if defined(RW_RT_FINAL_LONG) || defined(RW_RT_FINAL_SHORT)
// WB30: the native FINAL admission requires exact QA84.0, opaque transport,
// no reconstruction and 100% scale. Preserve the same physical estimator.
uint rwRt3bQaView() {return 84u;}
#else
uint rwRt3bQaView() {return uint(RW_RT3B_Control.w);}
#endif
// Private GPU backend selector, not a user QA mode. RR receives primary-hit
// geometric motion BEFORE the NRD history acceptance filter.
bool rwRt6RayReconstruction(){
    return rwRt3bQaView()==86u && frac(RW_RT3B_Control.w)==0.15625f;
}
// S20F44: accepted polished-metal Studio rectangle path promoted to MAIN.
// Legacy TEST fractions retained; AA0E-1 differs only by its post-RELAX pass.
bool rwRt6ConfidenceLane(){
    if(rwRt3bQaView()!=86u)return false;
    const float f=frac(RW_RT3B_Control.w);
    return f==0.125f || f==0.75f || f==0.1875f || f==0.875f || f==0.9375f;
}
// 0P2 candidate: fractional QA84.25 retains the *exact same* metric
// Progressive accumulation/sky/NRD contract as QA84.0, while selecting
// the accepted Interactive specular estimator. QA157 is viewport-only.
bool rwRt6ProgressiveVndfStudioCandidate(){
#if defined(RW_RT_FINAL_LONG) || defined(RW_RT_FINAL_SHORT)
    return false; // exact QA84.0, never fractional Interactive/NRD candidates
#else
    return rwRt3bQaView()==84u && (frac(RW_RT3B_Control.w)==0.25f ||
        frac(RW_RT3B_Control.w)==0.375f ||
        frac(RW_RT3B_Control.w)==0.5f);
#endif
}
// Historical function name retained for source compatibility; no longer TEST-only.
// Accepted paired specular VNDF/radiance/hitT is identical in MAIN and TEST.
bool rwRt6SpecularTest(){
    if(rwRt6ProgressiveVndfStudioCandidate())return true;
    if(rwRt6RayReconstruction())return true;
    if(rwRt3bQaView()!=86u)return false;
    const float f=frac(RW_RT3B_Control.w);
    return f==0.125f || f==0.75f || f==0.1875f || f==0.875f || f==0.9375f;
}
// RT_SPECULAR_0A-2A: accepted in MAIN and TEST after RTX comparison.
// This geometric approximation remains restricted to polished metals.
bool rwRt6PolishedStudioTest(){
    if(rwRt6ProgressiveVndfStudioCandidate())return true;
    if(rwRt6RayReconstruction())return true;
    if(rwRt3bQaView()!=86u)return false;
    const float f=frac(RW_RT3B_Control.w);
    return f==0.125f || f==0.75f || f==0.1875f || f==0.875f || f==0.9375f;
}
float2 rwRt3bMotionPixels(float3 hit,out bool valid){
    valid=RW_RT3B_Control.z>0.5f;
    if(!valid)return 0.0f;
    float4 oldClip=mul(RW_RT3B_PreviousWorldToClip,float4(hit,1.0f));
    valid=all(isfinite(oldClip)) && oldClip.w>1.0e-6f;
    if(!valid)return 0.0f;
    float2 oldNdc=oldClip.xy/oldClip.w;
    valid=all(isfinite(oldNdc)) && all(abs(oldNdc)<4.0f);
    if(!valid)return 0.0f;
    // prevPixel-currentPixel, with both positions in UNJITTERED full-res pixels.
    float2 previous=(oldNdc*float2(0.5f,-0.5f)+0.5f)*RW_RT3B_Control.xy;
    float2 current=float2(DispatchRaysIndex().xy)+0.5f;
#ifdef RW_RT3C2B
    current+=RW_RT3B_CurrentJitter;
#endif
    return previous-current;
}
// Per-object motion: current hit -> object local -> PREVIOUS model -> PREVIOUS camera.
// The previous matrix is a verified runtime temporal packet, not a guessed
// transformation of the CURRENT world-space surface point.
#ifdef RW_RT3C2B
float2 rwRt6InteractiveObjectMotion(float3 worldHit,uint instanceId,out bool valid,
                                    out float depthDeltaMetres){
    depthDeltaMetres=0.0f;
    valid=RW_RT3B_Control.z>0.5f;
    if(!valid)return 0.0f;
    const RW_RT_PreviousInstance prior=RW_RT_PreviousInstances[instanceId];
    if(prior.historyValid==0u){valid=false;return 0.0f;}
    const float3 objectLocal=mul((float3x4)WorldToObject3x4(),float4(worldHit,1.0f));
    const float4 oldWorld=mul(prior.previousModel,float4(objectLocal,1.0f));
    const float4 oldClip=mul(RW_RT3B_PreviousWorldToClip,oldWorld);
    valid=all(isfinite(oldClip)) && oldClip.w>1.0e-6f;
    if(!valid)return 0.0f;
    const float2 oldNdc=oldClip.xy/oldClip.w;
    valid=all(isfinite(oldNdc))&&all(abs(oldNdc)<4.0f);
    if(!valid)return 0.0f;
    const float2 previous=(oldNdc*float2(0.5f,-0.5f)+0.5f)*RW_RT3B_Control.xy;
    const float2 current=float2(DispatchRaysIndex().xy)+0.5f+RW_RT3B_CurrentJitter;
    // RT_MOTION_0E: t6 has N previous object transforms followed by ONE
    // previous-view matrix in the same 80-byte structured record layout.
    // clip.w is not a view-space depth in orthographic projection. Using
    // the actual previous view yields the same metric depth convention in
    // both projections, including moving objects and moving cameras.
    uint recordCount=0u,recordStride=0u;
    RW_RT_PreviousInstances.GetDimensions(recordCount,recordStride);
    if(recordCount<2u || recordStride!=80u || instanceId>=recordCount-1u){
        valid=false;return 0.0f;
    }
    const RW_RT_PreviousInstance previousCamera=RW_RT_PreviousInstances[recordCount-1u];
    if(previousCamera.historyValid==0u){valid=false;return 0.0f;}
    const float4 oldView=mul(previousCamera.previousModel,oldWorld);
    const float previousViewZ=oldView.z;
    const float currentViewZ=dot(worldHit-CameraOrigin.xyz,
        normalize(CameraForward.xyz));
    const float delta=previousViewZ-currentViewZ;
    if(!isfinite(delta)||!isfinite(previousViewZ)||!isfinite(currentViewZ)||
       previousViewZ<=0.0f||currentViewZ<=0.0f){
        valid=false;return 0.0f;
    }
    depthDeltaMetres=delta*0.001f; // RW project units mm -> NRD metres
    return previous-current;
}
#endif
// HF1: use ordinary DXR TraceRay, already hardware-accepted in RT3B.
// This is a separate hit-distance-only secondary ray; no primary camera
// distance is ever used as NRD hitT. Marker is private to RT3C2 and fits
// the EXISTING 16-byte HitPayload {float3 color;uint rayDepth}.
static const uint RW_RT3C2_HITDIST_PROBE = 0x40000000u;
// S20E-2B: diagnostic-only first blocker probe. The 16-byte DXR payload
// carries original InstanceID as uint bits in color.y, without changing ABI.
// RT_AA_0D: full-radiance TraceRay with NO AOV writes. The flag follows
// indirect bounces and is masked out of physical path depth.
static const uint RW_RT_AA_RADIANCE_ONLY = 0x08000000u;
#ifdef RW_RT3C2B
StructuredBuffer<uint> RW_RT_AA_SurfaceGroups : register(t7); // crease islands, native mesh order
struct RW_RT_AA_Visibility {uint instanceId;uint groupId;};
RW_RT_AA_Visibility rwRtAaVisibility(RayDesc ray){
    RayQuery<RAY_FLAG_FORCE_OPAQUE> q;
    q.TraceRayInline(Scene,RAY_FLAG_SKIP_PROCEDURAL_PRIMITIVES,0xff,ray);
    while(q.Proceed()){}
    RW_RT_AA_Visibility value;
    value.instanceId=0xffffffffu;value.groupId=0u;
    if(q.CommittedStatus()==COMMITTED_TRIANGLE_HIT){
        value.instanceId=q.CommittedInstanceID();
        const RWBeautySurface surface=BeautySurfaces[value.instanceId];
        value.groupId=RW_RT_AA_SurfaceGroups[
            surface.normalStart/3u+q.CommittedPrimitiveIndex()];
    }
    return value;
}
RayDesc rwRtAaCameraRay(uint2 pixel,float2 offset,float2 dims){
    float2 uv=(float2(pixel)+offset)/dims*2.0f-1.0f;uv.y=-uv.y;
    const bool ortho=CameraForward.w>0.5f;
    RayDesc ray;
    ray.Origin=ortho?CameraOrigin.xyz+uv.x*CameraRight.xyz+uv.y*CameraUp.xyz:
        CameraOrigin.xyz;
    ray.Direction=ortho?normalize(CameraForward.xyz):
        normalize(CameraForward.xyz+uv.x*CameraRight.xyz+uv.y*CameraUp.xyz);
    ray.TMin=0.01f;ray.TMax=1.0e9f;
    return ray;
}
bool rwRtAaEqual(RW_RT_AA_Visibility a,RW_RT_AA_Visibility b){
    return a.instanceId==b.instanceId &&
        (a.instanceId==0xffffffffu || (a.groupId!=0u && a.groupId==b.groupId));
}
#endif
static const uint RW_RT6_BLOCKER_PROBE = 0x20000000u;
// S20E-2C: matched NEE shadow probe carries original InstanceID and epsilon.
static const uint RW_RT6_MATCHED_SHADOW_PROBE = 0x10000000u;
float3 rwRt6MatchedShadowBlocker(float3 hit,float3 originNormal,float3 direction,
                                  float epsilon,float tMax,uint originInstance){
    if(tMax<=epsilon*2.0f || dot(originNormal,direction)<=0.0f)
        return float3(-1.0f,0.0f,0.0f); // invalid/unsampled
    RayDesc ray;
    ray.Origin=hit+originNormal*epsilon;
    ray.Direction=direction;
    ray.TMin=epsilon*0.5f;
    ray.TMax=tMax;
    HitPayload probe;
    probe.color=float3(0.0f,asfloat(originInstance),epsilon);
    probe.rayDepth=RW_RT6_MATCHED_SHADOW_PROBE;
    TraceRay(Scene,RAY_FLAG_FORCE_OPAQUE,0xff,0,1,0,ray,probe);
    return probe.color; // x=0 clear,1 same instance,2 other; y=RayT / epsilon
}
float3 rwRt6MatchedBlockerColor(float3 probe){
    if(probe.x<0.0f)return 0.0f; // no valid NEE sample
    if(probe.x<0.5f)return float3(0.0f,0.0f,1.0f); // clear (blue)
    const bool close=probe.y<=4.0f;
    if(probe.x<1.5f)return close?float3(1.0f,0.0f,0.0f):float3(1.0f,0.0f,1.0f);
    return close?float3(1.0f,1.0f,0.0f):float3(0.0f,1.0f,0.0f);
}
float3 rwRt6FirstBlockerClass(float3 hit,float3 geomNormal,float3 direction,
                              float epsilon,float tMax,uint originInstance){
    if(tMax<=epsilon*2.0f)return 0.0f;
    RayDesc ray;
    ray.Origin=hit+geomNormal*epsilon;
    ray.Direction=direction;
    ray.TMin=epsilon*0.5f;
    ray.TMax=tMax;
    HitPayload probe;
    probe.color=float3(0.0f,asfloat(originInstance),0.0f);
    probe.rayDepth=RW_RT6_BLOCKER_PROBE;
    // Closest hit must execute, unlike the binary visibility path. This
    // accurately classifies the nearest opaque blocker for this probe ray.
    TraceRay(Scene,RAY_FLAG_FORCE_OPAQUE,0xff,0,1,0,ray,probe);
    return saturate(probe.color); // RED=self, GREEN=other instance, BLUE=clear.
}
// S20E_8: robust origin prototypes are needed by early probe declarations.
bool rwRt6UseRobustOrigin();
float rwRt6RobustTMin(float epsilon);
float3 rwRt6OffsetPoint(float3 hit,float3 normal,float epsilon);
// Paired hit distance must use exactly the origin, direction and TMin of the
// BSDF ray which produced this sample of radiance. A separate random probe
// is NOT a valid first-secondary distance for that radiance.
float rwRt3c2PairedSecondaryHitT(RayDesc pathRay) {
    HitPayload probe;
    probe.color=0.0f;
    probe.rayDepth=RW_RT3C2_HITDIST_PROBE;
    TraceRay(Scene,RAY_FLAG_FORCE_OPAQUE,0xff,0,1,0,pathRay,probe);
    return rwRt6RayReconstruction()?max(probe.color.x,0.0f):clamp(probe.color.x,0.0f,65504.0f);
}
// Archived non-production QA modes retain their historical independent probes.
float rwRt3c2FirstSecondaryHitT(float3 hit,float3 normal,float3 dir,float epsilon) {
    if(dot(normal,dir)<=1.0e-5f)return 0.0f;
    RayDesc ray;
    ray.Origin=rwRt6UseRobustOrigin()?rwRt6OffsetPoint(hit,normal,epsilon):
        hit+normal*epsilon;
    ray.Direction=dir;
    ray.TMin=rwRt6UseRobustOrigin()?rwRt6RobustTMin(epsilon):epsilon*0.5f;
    ray.TMax=1.0e6f;
    return rwRt3c2PairedSecondaryHitT(ray);
}
// S176: independent primary Le; progressive mean or current interactive sample.
#ifdef RW_RT3C2B
bool rwRt6PrimaryEmissionLane(){
    return rwRt3bQaView()==56u || RW_RT3B_Control.w==84.25f ||
        (rwRt3bQaView()==86u && !rwRt6RayReconstruction());
}
void rwRt6StorePrimaryEmission(uint2 p,float3 le){
    if(!rwRt6PrimaryEmissionLane())return;
    const uint index=(uint)CameraOrigin.w;
    if(rwRt3bQaView()==86u || index==0u)RW_RT6_PrimaryEmissionMean[p]=float4(le,1.0f);
    else{
        const float3 prior=RW_RT6_PrimaryEmissionMean[p].rgb;
        RW_RT6_PrimaryEmissionMean[p]=float4(prior+(le-prior)/float(index+1u),1.0f);
    }
}
#endif
void rwRt3bWriteMiss(){
    uint2 p=DispatchRaysIndex().xy;
    RW_RT3B_DiffuseRadianceHitT[p]=0.0f;
    RW_RT3B_SpecularRadianceHitT[p]=0.0f;
    RW_RT3B_NormalRoughness[p]=0.0f;
    #ifdef RW_RT3C2B
    RW_RT3B_ViewZ[p]=(rwRt3bQaView()==84u || rwRt3bQaView()==85u)?1.0e3f:1.0e6f;
    if(rwRt3bQaView()==86u)RW_RT3B_ViewZ[p]=1.0e3f; // Sky beyond corresponding NRD range
#else
    RW_RT3B_ViewZ[p]=0.0f; // Legacy RT3C2A QA convention
#endif
    RW_RT3B_MotionVectors[p]=0.0f; // alpha=0: invalid reprojection
#ifdef RW_RT3C2B
    RW_RT3C2B_DiffFactor[p]=0.0f;
    RW_RT3C2B_SpecFactor[p]=0.0f;
    RW_RT6_ReferenceNormal[p]=0.0f;
    RW_RT6_CanonicalShading[p]=0.0f;
    RW_RT6_CanonicalGeometry[p]=0.0f;
    RW_RT6_CanonicalInstance[p]=0xffffffffu; // explicit invalid sky identity
    if(rwRt6RayReconstruction())RW_RR_PrimaryMaterial[p]=0.0f;
    if(rwRt6RayReconstruction())RW_RR_PrimaryCoat[p]=float4(0.0f,0.18f,0.04f,0.0f);
    RW_RT6_CanonicalHitT[p]=0.0f;
    RW_RT6_SampleDiffuse[p]=0.0f;
    RW_RT6_SampleSpecular[p]=0.0f;
    RW_RT6_SampleGuide[p]=0.0f;
    rwRt6StorePrimaryEmission(p,0.0f);
    if(rwRt6ConfidenceLane()){
        RW_RT6_CurrentNeeSeed[p]=0xffffffffu;
        RW_RT6_ProgressiveDiffuseMean[p]=0.0f;
        RW_RT6_ProgressiveSpecularMean[p]=0.0f;
    }
    if(rwRt3bQaView()==13u || (rwRt3bQaView()>=18u && rwRt3bQaView()<=37u) ||
       (rwRt3bQaView()>=54u && rwRt3bQaView()<=85u) || rwRt3bQaView()==86u){
        RW_RT6_ProgressiveDiffuseMean[p]=0.0f;
        RW_RT6_ProgressiveSpecularMean[p]=0.0f;
    }
#endif
    if(rwRt3bQaView()>0u&&rwRt3bQaView()!=13u)Frame[p]=float4(0,0,0,1);
}
static const uint RW_RT2_MISS_FLAG=0x80000000u; // 16-byte payload ABI unchanged

// AliasEntry mirrors rw_rt2b::AliasEntry; each cell is one HDR mip0 texel.
struct RW_RT2B_AliasEntry {float threshold;uint alias;float probability;float solidAngle;};
StructuredBuffer<RW_RT2B_AliasEntry> RW_RT2B_EnvironmentAlias : register(t4);
static const uint RW_RT2B_ENV_WIDTH=256u,RW_RT2B_ENV_HEIGHT=128u;
static const uint RW_RT2B_ENV_COUNT=32768u;
float3 rwRt2bRotateZ(float3 d,float angle){
    float c=cos(angle),s=sin(angle);
    return float3(d.x*c-d.y*s,d.x*s+d.y*c,d.z);
}
float rwRt2bRotationRadians(){return BeautyLight1.w*(RW_PI/180.0f);}
float3 rwRt2bSampleEnvironment(float4 u,out float pdf){
    uint column=min(uint(u.x*float(RW_RT2B_ENV_COUNT)),RW_RT2B_ENV_COUNT-1u);
    RW_RT2B_AliasEntry selection=RW_RT2B_EnvironmentAlias[column];
    uint index=u.y<selection.threshold?column:selection.alias;
    RW_RT2B_AliasEntry entry=RW_RT2B_EnvironmentAlias[index];
    uint x=index%RW_RT2B_ENV_WIDTH,y=index/RW_RT2B_ENV_WIDTH;
    // Uniform solid angle WITHIN each equirectangular cell: sample cos(theta).
    float theta0=RW_PI*(float(y)/float(RW_RT2B_ENV_HEIGHT));
    float theta1=RW_PI*(float(y+1u)/float(RW_RT2B_ENV_HEIGHT));
    float z=lerp(cos(theta0),cos(theta1),u.w);
    float azimuth=2.0f*RW_PI*((float(x)+u.z)/float(RW_RT2B_ENV_WIDTH)-0.5f);
    float radius=sqrt(max(0.0f,1.0f-z*z));
    pdf=entry.probability/max(1.0e-12f,entry.solidAngle);
    return rwRt2bRotateZ(float3(radius*cos(azimuth),radius*sin(azimuth),z),rwRt2bRotationRadians());
}
float rwRt2bEnvironmentPdf(float3 direction){
    float3 d=normalize(rwRt2bRotateZ(direction,-rwRt2bRotationRadians()));
    float u=frac(atan2(d.y,d.x)/(2.0f*RW_PI)+0.5f);
    float v=acos(clamp(d.z,-1.0f,1.0f))/RW_PI;
    uint x=min(uint(u*float(RW_RT2B_ENV_WIDTH)),RW_RT2B_ENV_WIDTH-1u);
    uint y=min(uint(v*float(RW_RT2B_ENV_HEIGHT)),RW_RT2B_ENV_HEIGHT-1u);
    RW_RT2B_AliasEntry entry=RW_RT2B_EnvironmentAlias[y*RW_RT2B_ENV_WIDTH+x];
    return entry.probability/max(1.0e-12f,entry.solidAngle);
}
float rwRt2bCoatProbability(float amount){return rwOpaqueCoatProbability(amount);}

float rwRt2Random(uint s) {
    return (float(rwHash(s)&0x00ffffffu)+0.5f)*(1.0f/16777216.0f);
}
#include "../shared/rw_light_measure_core.hlsli"
float rwRt2PowerWeight(float a,float b) {
    return rwLightPowerWeight(a,b);
}
void rwRt2Basis(float3 n,out float3 t,out float3 b) {
    float3 a=abs(n.z)<0.9f?float3(0,0,1):float3(0,1,0);
    t=normalize(cross(a,n));b=cross(n,t);
}
float3 rwRt2CosineHemisphere(float3 n,float2 u){return rwOpaqueCosineDirection(n,u);}
float3 rwRt2UniformHemisphere(float3 n,float2 u) {
    float z=u.x,r=sqrt(max(0,1-z*z)),phi=(2.0f*RW_PI)*u.y;
    float3 t,b;rwRt2Basis(n,t,b);
    return normalize(t*(r*cos(phi))+b*(r*sin(phi))+n*z);
}
float rwRt2GGXD(float nh,float alpha) {
    float a2=alpha*alpha, d=nh*nh*(a2-1.0f)+1.0f;
    return a2/(RW_PI*d*d);
}
float rwRt2Lambda(float nd,float alpha) {
    float n=max(1.0e-5f,nd);
    float tan2=max(0,1.0f-n*n)/(n*n);
    return 0.5f*(sqrt(1.0f+alpha*alpha*tan2)-1.0f);
}
float rwRt2SpecProbability(float3 f0){return rwOpaqueSpecProbability(f0);}
float rwRtOpaqueD(float3 n,float3 h,float alpha,float anisotropy,float3 t){return anisotropy>0.0f?rwAnisoD(n,t,h,rwAnisoAxes(alpha,anisotropy)):rwRt2GGXD(max(0.0f,dot(n,h)),alpha);}
float rwRtOpaqueLambda(float3 n,float3 w,float alpha,float anisotropy,float3 t){return anisotropy>0.0f?rwAnisoLambda(n,t,w,rwAnisoAxes(alpha,anisotropy)):rwRt2Lambda(dot(n,w),alpha);}
float3 rwRtOpaqueSample(float3 n,float3 v,float alpha,float anisotropy,float3 t,float2 u){return rwOpaqueSpecularDirection(n,v,alpha,anisotropy,t,u);}
#ifdef RW_RT_FINAL_STABLE_SEED
#include "../shared/rw_ggx_ms_albedo_fit.hlsli"
bool rwRt6MsCandidate();
#include "../shared/rw_ggx_ms_surface_moments.hlsli"
// WB40: same azimuth as the actual anisotropic GGX NDF and VNDF.
float rwRtMsAzimuth(float3 n,float3 t,float3 w){
    const float3 q=rwAnisoLocal(n,t,w);const float a=q.x*q.x,b=q.y*q.y;
    return a+b>1.e-12f?clamp((a-b)/(a+b),-1.f,1.f):0.f;
}
// WB35: compensation on the actual physical FINAL Eval. Existing cosine
// proposal already has nonzero mass even for pure metal. It samples this
// broad lobe without changing branch selection, PDF, null events or MIS.
float3 rwRtMsSupplement(float3 n,float3 v,float3 l,float3 base,float metal,float roughness,float coat,RW_OpaqueBaseSpec bs){
    const float alpha=rwOpaqueAlpha(roughness);
    if(bs.fuzzWeight>0.f||!rwRt6MsCandidate()||!rwMsFitEligible(alpha,metal,coat,bs.anisotropy,rwBaseSpecNeutral(bs))||!all(base>=0.f)||!all(base<=1.f))return 0.f;
    const float nv=dot(n,v),nl=dot(n,l);
    if(nv<=1.e-5f||nl<=1.e-5f)return 0.f;
    const RW_MsFitRow row=rwMsFitRow(alpha);
    const float ev=rwMsFitAt(row,nv),el=rwMsFitAt(row,nl),ea=rwMsFitAverage(row);
    return float3(rwMsBrdf(ev,el,ea,rwMsFresnelAverage(base.r)),rwMsBrdf(ev,el,ea,rwMsFresnelAverage(base.g)),rwMsBrdf(ev,el,ea,rwMsFresnelAverage(base.b)));
}
// WB36: generalized ordinary FINAL surface. Same hit, GGX NDF, VNDF
// proposal and marginal PDF. Metal/dielectric are separate closures, never
// a nonlinear MS term evaluated at their interpolated F0. Covered coat is
// a reciprocal, energy-bounded two-leg interface approximation, not an
// internal-layer random walk. Existing WB35 pure-metal path stays exact.
bool rwRtGeneralizedSurface(float3 n,float3 v,float3 l,float3 base,float metal,float roughness,float coat,RW_OpaqueCoat cp,RW_OpaqueBaseSpec bs,out float pdf,out float3 diffuse,out float3 specular){
    pdf=0.f;diffuse=0.f;specular=0.f;
    const float alpha=rwOpaqueAlpha(roughness),ca=rwCoatAlpha(cp);
    if(!rwRt6MsCandidate()||!rwMsWidthEligible(alpha,bs.anisotropy)||!rwMsExtendedBaseEligible(max(.2f,alpha),metal,0.f,bs.weight,bs.dielectricF0,bs.diffuseRoughness,all(bs.color>=0.f)&&all(bs.color<=1.f))||!all(base>=0.f)||!all(base<=1.f)||(coat>0.f&&!rwMsWidthEligible(ca,cp.anisotropy))||!rwMsGeneralCoatEligible(coat,max(.2f,ca),0.f,cp.f0,cp.darkening)||!all(cp.color>=0.f)||!all(cp.color<=1.f))return false;
    if(bs.fuzzWeight==0.f&&rwMsFitEligible(alpha,metal,coat,bs.anisotropy,rwBaseSpecNeutral(bs)))return false; // retain independently qualified WB35 path
    const float nv=dot(n,v),nl=dot(n,l);const float3 sum=v+l;
    if(nv<=1.e-5f||nl<=1.e-5f||dot(sum,sum)<=1.e-12f)return true;
    const float3 h=normalize(sum);const float vh=dot(v,h);
    if(dot(n,h)<=0.f||vh<=0.f)return true;
    const RW_OpaqueMicrofacet bm=rwOpaqueMicrofacetAt(n,v,l,h,alpha,bs.anisotropy,bs.tangent);
    const RW_MsSurfaceMoments moments=rwMsSurfaceMoments(alpha,bs.anisotropy,nv,nl,rwRtMsAzimuth(n,bs.tangent,v),rwRtMsAzimuth(n,bs.tangent,l));
    const float ev=moments.v.e,el=moments.l.e,ea=moments.avg.e,qv=moments.v.q,ql=moments.l.q,qa=moments.avg.q;
    const float df=bs.dielectricF0;
    const float dv=rwMsDielectricR(df,ev,qv,ea),dl=rwMsDielectricR(df,el,ql,ea),da=rwMsDielectricR(df,ea,qa,ea);
    diffuse=(1.f-metal)*base*rwMsResidualDiffuse(dv,dl,da);
    if(bs.diffuseRoughness>0.f)diffuse*=rwBaseDiffuseFactor(n,v,l,bs)/rwMsRoughDiffuseNorm(bs.diffuseRoughness,da);
    const float ds=rwBaseDielectricFresnel(vh,bs)*bm.factor+(df>0.f?rwMsBrdf(ev,el,ea,rwMsFresnelAverage(df)):0.f);
    float3 ms=0.f;
    if(metal>0.f){
        const float3 fa=rwMsF82AverageRgb(base,bs.color,bs.weight);
        ms=rwBaseMetalFresnel(vh,base,bs)*bm.factor+float3(rwMsBrdf(ev,el,ea,fa.r),rwMsBrdf(ev,el,ea,fa.g),rwMsBrdf(ev,el,ea,fa.b));
    }
    specular=lerp(ds*bs.color,ms,metal);
    float coatPdf=0.f;
    if(coat>0.f){
        const RW_OpaqueMicrofacet cm=rwOpaqueMicrofacetAt(n,v,l,h,ca,cp.anisotropy,cp.tangent);
        const RW_MsSurfaceMoments cmom=rwMsSurfaceMoments(ca,cp.anisotropy,nv,nl,rwRtMsAzimuth(n,cp.tangent,v),rwRtMsAzimuth(n,cp.tangent,l));
        const float cev=cmom.v.e,cel=cmom.l.e,cea=cmom.avg.e;
        const float cv=rwMsDielectricR(cp.f0,cev,cmom.v.q,cea),cl=rwMsDielectricR(cp.f0,cel,cmom.l.q,cea);
        const float top=rwCoatFresnel(vh,cp)*cm.factor+(cp.f0>0.f?rwMsBrdf(cev,cel,cea,rwMsFresnelAverage(cp.f0)):0.f);
        const float3 trans=rwCoatTransmission(nv,nl,1.f,cp)*(1.f-cv)*(1.f-cl);
        const float3 atten=lerp(1.f,trans,coat);
        // WB43: sum repeated internal returns for an exactly Lambertian,
        // matched substrate. Use the same compensated coat directional
        // albedo average; colored round-trip transmission uses a conservative
        // angular lower bound. Partial coverage is mixed AFTER the series.
        if(df==0.f&&metal==0.f&&bs.diffuseRoughness==0.f&&cp.f0>0.f){
            const float ravg=rwMsDielectricR(cp.f0,cea,cmom.avg.q,cea);
            const float3 roundTrip=pow(cp.color,rcp(rwCoatRefractedCosine(0.f,cp.ior)));
            const float3 gain=float3(rwMsLayerReturnFactor(base.r,ravg,roundTrip.r),rwMsLayerReturnFactor(base.g,ravg,roundTrip.g),rwMsLayerReturnFactor(base.b,ravg,roundTrip.b));
            diffuse*=lerp(1.f,trans*gain,coat);
        }else diffuse*=atten;
        specular=specular*atten+coat*top;coatPdf=cm.pdf;
    }
    #ifndef RW_EXEC_ENABLE_GAS_CONTEXT
    rwFuzzApply(nv,nl,dot(n,h),bs,diffuse,specular);
    #endif
    pdf=rwOpaqueMixturePdf(nl/RW_ANISO_PI,bm.pdf,coatPdf,rwRt2SpecProbability(rwBaseF0(base,metal,bs)),rwRt2bCoatProbability(coat));
    return true;
}
#endif
// BRDF f (not f*cos) plus full mixture-direction PDF, consistent with VNDF.
float3 rwRt2BsdfSplit(float3 n,float3 v,float3 l,float3 base,float metallic,
                  float roughness,float coatAmount,RW_OpaqueCoat coatParams,RW_OpaqueBaseSpec baseSpec,out float pdf,
                  out float3 diffLobe,out float3 specLobe) {
#ifdef RW_RT_FINAL_STABLE_SEED
    if(rwRtGeneralizedSurface(n,v,l,base,metallic,roughness,coatAmount,coatParams,baseSpec,pdf,diffLobe,specLobe))return diffLobe+specLobe;
#endif
    if(baseSpec.canonical){
        const RW_OpaqueLobes r=rwOpaqueEvaluate(n,v,l,base,metallic,roughness,coatAmount,coatParams,baseSpec);
        pdf=rwOpaqueMixturePdf(r.pdfDiffuse,r.pdfBase,r.pdfCoat,rwRt2SpecProbability(rwBaseF0(base,metallic,baseSpec)),rwRt2bCoatProbability(coatAmount));
        diffLobe=r.diffuse;specLobe=r.specular;
#ifdef RW_RT_FINAL_STABLE_SEED
        specLobe+=rwRtMsSupplement(n,v,l,base,metallic,roughness,coatAmount,baseSpec);
#endif
        return diffLobe+specLobe;
    }
    pdf=0.0f;
    diffLobe=0.0f;specLobe=0.0f;
    float nv=dot(n,v),nl=dot(n,l);
    if(nv<=1.0e-5f||nl<=1.0e-5f)return 0.0f;
    float3 h=v+l;
    if(dot(h,h)<=1.0e-12f)return 0.0f;
    h=normalize(h);
    float nh=max(0,dot(n,h)),vh=max(0,dot(v,h));
    if(nh<=0||vh<=0)return 0.0f;
    float alpha=max(0.0016f,roughness*roughness);
    float D=rwRtOpaqueD(n,h,alpha,baseSpec.anisotropy,baseSpec.tangent);
    float lambdaV=rwRtOpaqueLambda(n,v,alpha,baseSpec.anisotropy,baseSpec.tangent),lambdaL=rwRtOpaqueLambda(n,l,alpha,baseSpec.anisotropy,baseSpec.tangent);
    float G2=1.0f/(1.0f+lambdaV+lambdaL);
    float G1v=1.0f/(1.0f+lambdaV);
    float3 f0=rwBaseF0(base,metallic,baseSpec);
    float3 F=rwBaseFresnel(vh,base,metallic,baseSpec);
    float3 spec=F*(D*G2/max(1.0e-7f,4.0f*nv*nl));
    float3 diff=(1.0f-metallic)*rwBaseDiffuseTransmission(vh,base,metallic,baseSpec)*base/RW_PI*rwBaseDiffuseFactor(n,v,l,baseSpec);
    // VNDF half-vector PDF times reflection Jacobian: D*G1(v)/(4*n.v).
    float pdfSpec=D*G1v/max(1.0e-7f,4.0f*nv);
    float pdfDiff=nl/RW_PI;
    float pSpec=rwRt2SpecProbability(f0);
    float coat=saturate(coatAmount),pCoat=rwRt2bCoatProbability(coat);
    // Existing coat lobe, with exact same-hit canonical roughness/IOR.
    const float coatAlpha=rwCoatAlpha(coatParams);
    float dCoat=rwRtOpaqueD(n,h,coatAlpha,coatParams.anisotropy,coatParams.tangent);
    float lambdaCV=rwRtOpaqueLambda(n,v,coatAlpha,coatParams.anisotropy,coatParams.tangent),lambdaCL=rwRtOpaqueLambda(n,l,coatAlpha,coatParams.anisotropy,coatParams.tangent);
    float gCoat=1.0f/(1.0f+lambdaCV+lambdaCL);
    float gCoatView=1.0f/(1.0f+lambdaCV);
    float fresnelH=rwCoatFresnel(vh,coatParams);
    // Reciprocal two-leg attenuation of the underlying base; top-lobe Fresnel is untinted.
    float3 attenuation=rwCoatBaseAttenuation(nv,nl,base,metallic,roughness,f0,baseSpec.dielectricF0,coat,coatParams);
    float coatSpec=coat*fresnelH*dCoat*gCoat/max(1.0e-7f,4.0f*nv*nl);
    float pdfCoat=dCoat*gCoatView/max(1.0e-7f,4.0f*nv);
    pdf=(1.0f-pCoat)*(pSpec*pdfSpec+(1.0f-pSpec)*pdfDiff)+pCoat*pdfCoat;
    diffLobe=attenuation*diff;
    specLobe=attenuation*spec+float3(coatSpec,coatSpec,coatSpec);
#ifdef RW_RT_FINAL_STABLE_SEED
    specLobe+=rwRtMsSupplement(n,v,l,base,metallic,roughness,coatAmount,baseSpec);
#endif
    return diffLobe+specLobe;
}
// SPECULAR_0A-1 TEST: density of the *actual* specular proposal (VNDF
// base plus optional clearcoat), not the full diffuse/specular mixture PDF.
// This same density is used for the specular radiance estimator and MIS.
float rwRt6SpecularProposalPdf(float3 n,float3 v,float3 l,
    float roughness,float coatAmount,RW_OpaqueCoat coatParams,RW_OpaqueBaseSpec baseSpec){
    if(baseSpec.canonical)return rwOpaqueDedicatedPdf(n,v,l,roughness,coatAmount,coatParams,baseSpec,rwRt2bCoatProbability(coatAmount));
    const float nv=dot(n,v),nl=dot(n,l);
    if(nv<=1.0e-5f || nl<=1.0e-5f)return 0.0f;
    const float3 h=v+l;
    if(dot(h,h)<=1.0e-12f)return 0.0f;
    const float3 wh=normalize(h);
    const float nh=max(0.0f,dot(n,wh));
    if(nh<=0.0f || dot(v,wh)<=0.0f)return 0.0f;
    const float alpha=max(0.0016f,roughness*roughness);
    const float coatAlpha=rwCoatAlpha(coatParams);
    const float basePdf=rwRtOpaqueD(n,wh,alpha,baseSpec.anisotropy,baseSpec.tangent)/
        max(1.0e-7f,4.0f*nv*(1.0f+rwRtOpaqueLambda(n,v,alpha,baseSpec.anisotropy,baseSpec.tangent)));
    const float coatPdf=rwRtOpaqueD(n,wh,coatAlpha,coatParams.anisotropy,coatParams.tangent)/
        max(1.0e-7f,4.0f*nv*(1.0f+rwRtOpaqueLambda(n,v,coatAlpha,coatParams.anisotropy,coatParams.tangent)));
    const float pCoat=rwRt2bCoatProbability(saturate(coatAmount));
    return (1.0f-pCoat)*basePdf+pCoat*coatPdf;
}
float3 rwRt2Bsdf(float3 n,float3 v,float3 l,float3 base,float metallic,
                  float roughness,float coatAmount,RW_OpaqueCoat coatParams,RW_OpaqueBaseSpec baseSpec,out float pdf){
    float3 d,s;
    return rwRt2BsdfSplit(n,v,l,base,metallic,roughness,coatAmount,coatParams,baseSpec,pdf,d,s);
}
float3 rwRt2Environment(float3 dir) {
    return max(0.0f,rwStudioSpec(rwRt2bRotateZ(dir,-rwRt2bRotationRadians()),0.0f))*max(0.0f,BeautyLight0.z);
}
// S14 A/B diagnostic only. QA=14..17 maps to the four display variants.
// Legacy (all existing views) keeps the world/primitive hash bit-for-bit.
bool rwRt6PixelSampleSeedProbe(){
    uint qa=rwRt3bQaView();return qa==16u||qa==17u;
}
// RT_MOTION_0F-4A: exact production world/primitive/depth/epoch seed,
// callable for a verified previous-world surface. Do not compare noisy
// current-frame radiance against previous random radiance as a "gradient".
uint rwRt2SeedAtFrame(float3 hit,uint primitive,uint depth,uint epoch) {
    return rwHash(asuint(hit.x)^rwHash(asuint(hit.y))^
        rwHash(asuint(hit.z))^rwHash(primitive*0x9e3779b9u)^
        rwHash(depth*0x85ebca6bu)^rwHash(epoch*0xc2b2ae35u));
}
#ifdef RW_RT_FINAL_STABLE_SEED
#include "rw_final_path_seed.hlsli"
#endif
uint rwRt2Seed(float3 hit,uint primitive,uint depth) {
#ifdef RW_RT_FINAL_STABLE_SEED
    // Both ordinary FINAL binaries use the same integer sample identity.
    // Legacy viewport and GAS retain their reviewed RNG bit-for-bit.
    const uint2 finalPixel=DispatchRaysIndex().xy;
    return rwFinalPathSeed(finalPixel.x,finalPixel.y,(uint)CameraOrigin.w,depth);
#endif
    if(rwRt6PixelSampleSeedProbe()){
        const uint2 pixel=DispatchRaysIndex().xy;
        const uint sample=(uint)CameraOrigin.w;
        return rwHash(pixel.x*1973u ^ rwHash(pixel.y*9277u) ^
            rwHash(sample*26699u) ^ rwHash(depth*0x85ebca6bu));
    }
    return rwRt2SeedAtFrame(hit,primitive,depth,(uint)CameraOrigin.w);
}

#include "rt6_studio_area.hlsli"
#ifdef RW_RT_FINAL_STABLE_SEED
// b3.z: previous-lighting TEST metadata is unused in ordinary FINAL. The
// reserved bit is admitted by native scope only, never by authored fields.
bool rwRt6MsCandidate(){return (RW_RT6_LightReserved.x&0x80000000u)!=0u && RW_RT6_LightReserved.z==0x20000000u;}
#endif
// This source is TEST-only until the actual paired re-trace and spatial
// gradient filter are implemented. "previous frame" means GPU-fenced epoch.
#ifdef RW_RT3C2B
bool rwRt6PreviousLightingSeed(float3 currentHit,uint instanceId,uint primitive,
                               out uint previousSeed) {
    previousSeed=0u;
    const uint encoded=RW_RT6_LightReserved.z;
    if((encoded&0xc0000000u)!=0xc0000000u || RW_RT3B_Control.z<=0.5f)
        return false;
    uint count=0u,stride=0u;
    RW_RT_PreviousInstances.GetDimensions(count,stride);
    if(count<2u || stride!=80u || instanceId>=count-1u)return false;
    const RW_RT_PreviousInstance previous=RW_RT_PreviousInstances[instanceId];
    if(previous.historyValid==0u)return false;
    const float3 objectLocal=mul((float3x4)WorldToObject3x4(),float4(currentHit,1.0f));
    const float3 oldWorld=mul(previous.previousModel,float4(objectLocal,1.0f)).xyz;
    if(!all(isfinite(oldWorld)))return false;
    previousSeed=rwRt2SeedAtFrame(oldWorld,primitive,0u,encoded&0x3fffffffu);
    return true;
}
#endif

// RC88-S15: source isolation is suppressive, never creates lights that the
// scene does not contain. For meaningful ENV/STUDIO comparison use HYBRID.
// QA=20 ENV ONLY, QA=21 STUDIO ONLY; QA=18/19 use identical full lighting.
bool rwRt6OriginEnv(){return rwRt3bQaView()!=21u && rwRt6HasEnvironment();}
bool rwRt6OriginStudio(){return rwRt3bQaView()!=20u && rwRt6HasStudio();}
// RT6-2B1: depth is now a real GPU quality parameter, transported in the
// previously reserved metadata b3 slot. 0 preserves historical callers.
#if defined(RW_RT_FINAL_LONG) || defined(RW_RT_FINAL_SHORT)
bool rwRt6FinalReference(){return true;}
#else
bool rwRt6FinalReference(){return (RW_RT6_LightReserved.x&0x80000000u)!=0u;}
#endif
bool rwRt6FinalAdaptive(){return rwRt6FinalReference() && (RW_RT6_LightReserved.x&0x40000000u)!=0u;}
uint rwRt6MaxDepth(){const uint d=RW_RT6_LightReserved.x&0x3fffffffu;if(rwRt6FinalReference() && d>0u)return min(d,12u);return d==0u?3u:min(d,5u);}
// FINAL-only independent Russian Roulette, no throughput ABI extension.
// The BSDF estimator (including existing MIS weight) is thinned and divided
// by its survival probability; direct NEE is never thinned.
#ifdef RW_RT_FINAL_SHORT
// WB39: the native Short route is admitted only at requested depth 1..5.
// This is the same estimator as Long in that interval, not a depth clamp.
float rwRt6FinalContinuation(uint depth){return 1.0f;}
#else
float rwRt6FinalContinuation(uint depth){return rwRt6FinalReference() && rwRt6MaxDepth()>5u && depth>=4u && depth<rwRt6MaxDepth()?0.8f:1.0f;}
#endif
float rwRt6SecondaryBias(float rayT){
    const uint qa=rwRt3bQaView();
    if(qa==15u||qa==17u){
        // Scene radius is the actual AABB sphere radius in millimetres, packed
        // into b3 metadata by the native backend ONLY for this A/B probe.
        const float radius=asfloat(RW_RT6_LightReserved.y);
        return clamp(radius*1.0e-4f,0.005f,1.0f);
    }
    // S20E-PATH-1 / QA132: scene-scale A/B bias (NOT a production replacement).
    // The actual scene AABB radius is supplied in b3 only for this QA.
    if(qa==81u){
        const float radius=asfloat(RW_RT6_LightReserved.y);
        if(isfinite(radius) && radius>0.0f)
            return clamp(radius*1.0e-5f,0.002f,0.05f); // world mm
    }
    return max(0.05f,rayT*1.0e-4f);
}
// S20E_8 / ROBUST RAY ORIGIN. This is a source candidate and must be
// checked on RTX for thin-wall leaks, close contacts and world-coordinate ULP.
// QA126 (internal 75) = old camera-dependent bias control;
// QA132 (internal 81) = previous scene-radius-only control.
// Product reconstruction modes share the same transport, regardless of denoiser.
bool rwRt6UseRobustOrigin(){
    const uint qa=rwRt3bQaView();
    return qa==0u || (qa>=54u && qa<=57u) || qa==74u || qa==82u || qa==83u || qa==84u || qa==85u || qa==86u;
}
float rwRt6WorldUlp(float x){
    // Absolute world coordinate, measured in project mm; neighbouring finite
    // IEEE754 float32 numbers bound positional quantization independently of camera.
    const float a=abs(x);
    if(!isfinite(a))return 0.0f;
    return max(1.0e-7f,asfloat(asuint(a)+1u)-a);
}
float rwRt6RobustEpsilon(float3 hit){
    const float radius=asfloat(RW_RT6_LightReserved.y);
    // Scene-radius term is bounded; ULP guard makes the delta representable at
    // large world coordinates, where a constant epsilon is not sufficient.
    const float scale=(isfinite(radius)&&radius>0.0f)?radius:1000.0f;
    const float sceneTerm=clamp(scale*1.0e-5f,0.002f,0.05f);
    const float ulpTerm=4.0f*max(rwRt6WorldUlp(hit.x),
        max(rwRt6WorldUlp(hit.y),rwRt6WorldUlp(hit.z)));
    return max(sceneTerm,ulpTerm);
}
float rwRt6RobustTMin(float epsilon){
    // TMin is a numerical self-intersection guard, NOT a second full origin
    // offset. Tight bounds preserve legitimate blockers in narrow gaps.
    return clamp(epsilon*0.125f,0.0001f,0.002f);
}
float3 rwRt6OffsetPoint(float3 hit,float3 n,float epsilon){
    // Geometric normal comes from the actual hit triangle when available.
    // Carry one extra representable step along dominant axes to avoid the
    // subtraction in the intersection solver returning the original float.
    const float3 shifted=hit+n*epsilon;
    const float3 guard=float3(rwRt6WorldUlp(hit.x),
        rwRt6WorldUlp(hit.y),rwRt6WorldUlp(hit.z));
    return shifted+sign(n)*guard*float3(abs(n.x)>0.125f,
        abs(n.y)>0.125f,abs(n.z)>0.125f);
}
float rwRt6RobustHdriVisibility(float3 p,float3 n,float3 l,float epsilon){
    if(dot(n,l)<=0.0f)return 0.0f;
    RayDesc ray;
    ray.Origin=rwRt6OffsetPoint(p,n,epsilon);
    ray.Direction=l;
    ray.TMin=rwRt6RobustTMin(epsilon);
    ray.TMax=1.0e9f;
    HitPayload blocked;blocked.color=-1.0f;blocked.rayDepth=2u;
#ifdef RW_RT3C2B
    if(rwRtOpticalEnabled()){
        blocked.rayDepth=RW_OPT_SHADOW;
        TraceRay(Scene,RAY_FLAG_ACCEPT_FIRST_HIT_AND_END_SEARCH |
            RAY_FLAG_SKIP_CLOSEST_HIT_SHADER | RAY_FLAG_FORCE_NON_OPAQUE,
            0xff,0,1,0,ray,blocked);
        return blocked.color.x>=0.0f?1.0f:0.0f;
    }
#endif
    TraceRay(Scene,RAY_FLAG_ACCEPT_FIRST_HIT_AND_END_SEARCH |
        RAY_FLAG_SKIP_CLOSEST_HIT_SHADER | RAY_FLAG_FORCE_OPAQUE,
        0xff,0,1,0,ray,blocked);
    return blocked.color.x>=0.0f?1.0f:0.0f;
}
// Depth-resolved contributions partition the SAME stochastic path estimator.
// Depth 0 is primary direct + primary miss; depth 1 includes first bounce;
// depth 2+ includes later bounces. Do not resample or change the PDF.
bool rwRt6KeepRadianceDepth(uint qa,uint depth){
    return (qa!=78u && qa!=79u && qa!=80u) ||
        (qa==78u && depth==0u) ||
        (qa==79u && depth==1u) ||
        (qa==80u && depth>=2u);
}
// Diagnostic path event counts: channels are raw normalized path frequencies,
// not light or display RGB. Surface front/back classification is BEFORE the
// viewer-facing normal flip; two-sided authoring is NOT inferred from this.
static const uint RW_RT6_PATH_FRONT_BACK_QA=76u;
static const uint RW_RT6_PATH_VISIBILITY_QA=77u;

#ifdef RW_RT3C2B
#include "rw_rt_optical_transport.hlsli"
#endif
[shader("raygeneration")]
void RW_RT_RayGen() {
    uint2 pixel=DispatchRaysIndex().xy;
    float2 dimensions=float2(DispatchRaysDimensions().xy);
    uint sampleIndex=(uint)CameraOrigin.w;
#ifdef RW_RT3C2B
    // FINAL aliases u19 as {actual sample count, convergence state}; no viewport reader.
    if(rwRt6FinalAdaptive() && sampleIndex>0u && RW_RT6_Coverage[pixel].y==-2.0f)return;
#endif
    uint seed=rwHash(pixel.x*1973u^pixel.y*9277u^sampleIndex*26699u);
    // S20D: same explicit accepted-frame jitter as the CPU/NRD contract.
    // Historical RELAX/000 keeps zero jitter for regression; this differs from
    // progressive REBLUR/RW Native and does not itself prove RELAX conformance.
    float2 jitter=float2(0.0f,0.0f);
#ifdef RW_RT3C2B
    jitter=RW_RT3B_CurrentJitter;
    // FINAL: fixed per-pixel Cranley-Patterson rotation of the existing Halton sequence.
    if(rwRt6FinalReference()){
        const uint key=rwHash(pixel.x*1973u ^ rwHash(pixel.y*9277u));
        jitter=frac(jitter+0.5f+float2(rwRt2Random(key^0x8ad1f3e5u),rwRt2Random(key^0x24c7a91bu)))-0.5f;
    }
#endif
    float2 p=(float2(pixel)+0.5f+jitter)/dimensions*2.0f-1.0f;
    p.y=-p.y;
    bool ortho=CameraForward.w>0.5f;
    RayDesc ray;
    ray.Origin=ortho?CameraOrigin.xyz+p.x*CameraRight.xyz+p.y*CameraUp.xyz:
                     CameraOrigin.xyz;
    ray.Direction=ortho?normalize(CameraForward.xyz):
        normalize(CameraForward.xyz+p.x*CameraRight.xyz+p.y*CameraUp.xyz);
    ray.TMin=0.01f;ray.TMax=1.0e9f;
    HitPayload payload;payload.color=0;payload.rayDepth=0;
#ifdef RW_RT3C2B
    if(rwRtOpticalEnabled()){
        // Physical HDR mean; no false demodulated guides for refracted paths.
        rwRtTraceOptical(ray,payload);
        float3 previous=sampleIndex>0u?LinearHDRAccum[pixel].xyz:0.0f;
        float3 mean=previous+(max(payload.color,0.0f)-previous)/float(sampleIndex+1u);
        // WB44: physical HDR-only FINAL. No opaque demodulated guides are
        // invented for optical paths. Use the same native FINAL sample receipt.
        if(rwRt6FinalReference()){
            const float3 luma=float3(0.2126f,0.7152f,0.0722f);
            const float priorM2=sampleIndex>0u?LinearHDRAccum[pixel].w:0.0f;
            const float m2=max(0.0f,priorM2+dot(max(payload.color,0.0f)-previous,luma)*dot(max(payload.color,0.0f)-mean,luma));
            LinearHDRAccum[pixel]=float4(mean,m2);
            if(rwRt6FinalAdaptive()){
                // WB45: spectral random walks require per-channel error bounds.
                // u10 is private RGB M2 in this HDR-only route, never an Albedo export.
                const float2 state=sampleIndex>0u?RW_RT6_Coverage[pixel]:float2(0,0);
                const uint count=uint(state.x)+1u;
                const float4 priorRGB=count>1u?RW_RT6_ProgressiveDiffuseMean[pixel]:0.0f;
                const float3 rgbM2=max(0.0f,priorRGB.xyz+(max(payload.color,0.0f)-previous)*(max(payload.color,0.0f)-mean));
                const uint id=RW_RT6_CanonicalInstance[pixel];
                const uint row=RW_RT6_CurrentNeeSeed[pixel];
                float streak=state.y;
                if(count==1u)RW_RT6_IdentityAnchor[pixel]=id;
                if(id==0xfffffffeu||id!=RW_RT6_IdentityAnchor[pixel]||(count>1u&&row!=uint(priorRGB.w)))streak=-1.0f;
                RW_RT6_ProgressiveDiffuseMean[pixel]=float4(rgbM2,count==1u?float(row):priorRGB.w);
                if(streak>=0.0f&&count>=128u&&(count%32u)==0u){
                    const float3 error=sqrt(rgbM2/(float(count)*float(count-1u)));
                    const bool eligible=all(isfinite(mean))&&all(isfinite(error))&&dot(mean,luma)>=0.01f&&all(error<=0.005f*max(mean,0.01f));
                    streak=eligible?streak+1.0f:0.0f;
                    if(streak>=4.0f)streak=-2.0f;
                }
                RW_RT6_Coverage[pixel]=float2(float(count),streak);
            }else RW_RT6_Coverage[pixel]=float2(float(sampleIndex+1u),0.0f);
            return;
        }
        LinearHDRAccum[pixel]=float4(mean,1.0f);
        if(CameraRight.w>0.5f)Frame[pixel]=float4(rwDisplayLinear(mean,BeautyLight0.y),1);
        return;
    }
#endif
    TraceRay(Scene,RAY_FLAG_FORCE_OPAQUE,0xff,0,1,0,ray,payload);
    float3 radiance=max(payload.color,0.0f);
#ifdef RW_RT3C2B
    // S127 FINAL-only physical mean, guide means and conservative convergence.
    if(rwRt6FinalReference()){
        const float2 state=sampleIndex>0u?RW_RT6_Coverage[pixel]:float2(0,0);
        const uint count=(uint)state.x+1u;
        const float4 prior=count>1u?LinearHDRAccum[pixel]:0.0f;
        const float3 previous=prior.rgb;
        const float3 mean=previous+(radiance-previous)/float(count);
        const float3 luma=float3(0.2126f,0.7152f,0.0722f);
        const float priorM2=prior.w;
        const float m2=max(0.0f,priorM2+dot(radiance-previous,luma)*dot(radiance-mean,luma));
        LinearHDRAccum[pixel]=float4(mean,m2);
        // Same AA sample and divisor as Beauty. Zero normal/albedo on miss.
        const float4 albedo=RW_RT6_SampleDiffuse[pixel];
        const float4 normal=RW_RT6_SampleGuide[pixel];
        const float4 oldA=count>1u?RW_RT6_ProgressiveDiffuseMean[pixel]:0.0f;
        const float4 oldN=count>1u?RW_RT6_ProgressiveSpecularMean[pixel]:0.0f;
        RW_RT6_ProgressiveDiffuseMean[pixel]=oldA+(albedo-oldA)/float(count);
        RW_RT6_ProgressiveSpecularMean[pixel]=oldN+(normal-oldN)/float(count);
        const uint id=RW_RT6_CanonicalInstance[pixel];
        float streak=state.y;
        if(count==1u)RW_RT6_IdentityAnchor[pixel]=id;
        else if(id!=RW_RT6_IdentityAnchor[pixel] || length(normal.xyz-oldN.xyz)>0.05f ||
                length(albedo.xyz-oldA.xyz)>0.05f)streak=-1.0f; // mixed surface: never stop early
        if(rwRt6FinalAdaptive() && streak>=0.0f && count>=128u && (count%32u)==0u){
            const float luminance=dot(mean,luma);
            const float error=sqrt(m2/(float(count)*float(count-1u)));
            const bool eligible=all(isfinite(mean)) && isfinite(error) && luminance>=0.01f &&
                error<=0.005f*luminance;
            streak=eligible?streak+1.0f:0.0f;
            if(streak>=4.0f)streak=-2.0f;
        }
        RW_RT6_Coverage[pixel]=float2(float(count),streak);
        return;
    }
    // One primary coverage sample per pixel per accepted DXR dispatch.
    // Do not average a vendor demodulated surface across silhouettes, instances
    // or sky. HDR accumulation below remains the correct mixture of radiance.
    const uint currentId=RW_RT6_CanonicalInstance[pixel];
    const uint index=(uint)CameraOrigin.w;
    const bool realtime=rwRt3bQaView()==86u;
    const bool previousValid=RW_RT3B_Control.z>0.5f && index>0u;
    // In real time the previous-ID atlas is read at the MOTION-REPROJECTED
    // pixel. It is not overwritten until a post-DispatchRays CopyResource.
    uint previousId=currentId;
    bool reprojectedIdentity=false;
    // S20F_35: user-accepted 0F-2 depth/ID gate is the MAIN behavior.
    // TEST uses EXACTLY the same geometry policy, with a neutral (1.0)
    // NVIDIA lighting-history confidence transport probe; no ID-as-confidence.
    // The previous 0F-1 behavior remains source-snapshotted in doc/rollback.
    float matchedIdentityWeight=0.0f;
    float matchedDepthWeight=0.0f;
    if(realtime && !rwRt6RayReconstruction() && previousValid && currentId!=0xffffffffu){
        const float4 motion=RW_RT3B_MotionVectors[pixel];
        if(motion.w>0.5f){
            const float2 previousPixel=float2(pixel)+0.5f+RW_RT3B_CurrentJitter+motion.xy;
            // RT_MOTION_0E: evaluate EXACTLY the four bilinear taps whose
            // samples NRD can combine at this subpixel reprojection position.
            // A single floor(previousPixel) rejects otherwise valid edge
            // histories during fractional motion. Never search beyond the
            // interpolation footprint or invent old object identity.
            const float2 sampleSpace=previousPixel-0.5f;
            const int2 basePixel=int2(floor(sampleSpace));
            const float2 fraction=frac(sampleSpace);
            const int2 extent=int2(RW_RT3B_Control.xy);
            [unroll]for(uint tap=0u;tap<4u;++tap){
                const int2 tapOffset=int2(int(tap&1u),int(tap>>1u));
                const int2 samplePixel=basePixel+tapOffset;
                const float wx=(tapOffset.x==0)?(1.0f-fraction.x):fraction.x;
                const float wy=(tapOffset.y==0)?(1.0f-fraction.y):fraction.y;
                if(wx*wy>0.0001f && all(samplePixel>=int2(0,0)) &&
                   all(samplePixel<extent)){
                    const uint candidateId=RW_RT6_IdentityAnchor[uint2(samplePixel)];
                    if(candidateId==currentId){
                        previousId=candidateId;
                        reprojectedIdentity=true;
                        matchedIdentityWeight+=wx*wy;
                        {
                            const float currentViewZ=RW_RT3B_ViewZ[pixel];
                            const float expectedPreviousZ=currentViewZ+motion.z;
                            const float storedPreviousZ=RW_RT6_PreviousViewZ.Load(int3(samplePixel,0));
                            // motion.z is the previous-minus-current VIEW depth
                            // in metres, both Perspective and Orthographic.
                            // No color comparison, cross-ID search or guessed history.
                            const float depthTolerance=max(0.025f,0.01f*expectedPreviousZ);
                            if(isfinite(storedPreviousZ)&&isfinite(expectedPreviousZ)&&
                               storedPreviousZ>0.0f&&expectedPreviousZ>0.0f&&
                               abs(storedPreviousZ-expectedPreviousZ)<=depthTolerance)
                                matchedDepthWeight+=wx*wy;
                        }
                    }
                }
            }
        }
    }else if(!realtime&&previousValid){
        previousId=RW_RT6_IdentityAnchor[pixel];
    }
    // User-accepted 0F-1 MAIN: majority of bilinear ID support.
    // Explicit source-level rollback: compile with -DRW_RT_MOTION_0E_ANY_TAP_ROLLBACK=1
    // to restore the earlier any-positive-tap policy WITHOUT altering TEST or NRD.
#if defined(RW_RT_MOTION_0E_ANY_TAP_ROLLBACK) && RW_RT_MOTION_0E_ANY_TAP_ROLLBACK
    const bool acceptedIdentity=reprojectedIdentity;
#else
    const bool acceptedIdentity=reprojectedIdentity && matchedIdentityWeight>=0.5f;
#endif
    // MAIN 0F-2: preserve the accepted bilinear instance-ID gate AND
    // previous-view-depth agreement. A rollback macro restores 0F-1 without
    // affecting the independently disabled NRD confidence in MAIN.
#if defined(RW_RT_MOTION_0F1_NO_DEPTH_ROLLBACK) && RW_RT_MOTION_0F1_NO_DEPTH_ROLLBACK
    reprojectedIdentity=acceptedIdentity;
#else
    reprojectedIdentity=acceptedIdentity && matchedDepthWeight>=0.5f;
#endif
    const uint anchor=realtime?currentId:(index>0u?previousId:currentId);
    const float2 before=(!realtime&&index>0u)?RW_RT6_Coverage[pixel]:float2(0.0f,0.0f);
    const float weight=realtime?1.0f:rcp(float(index+1u));
    const float hitSample=currentId==0xffffffffu?0.0f:1.0f;
    const float stableSample=realtime?(reprojectedIdentity&&currentId==previousId?1.0f:0.0f):
        (currentId==anchor?1.0f:0.0f);
    if(!realtime)RW_RT6_IdentityAnchor[pixel]=anchor;
    const float2 coverage=float2(before.x+(hitSample-before.x)*weight,
                                 before.y+(stableSample-before.y)*weight);
    // RT_TEMPORAL_0A: history correspondence and physical surface coverage
    // are DIFFERENT signals. Interactive has no cross-frame coverage mean.
    // A lost previous instance ID MUST NOT select unfiltered 1-SPP HDR in
    // the compositor. Only the genuine four-primary-ray mixed-surface path
    // below is allowed to override the second coverage component.
    RW_RT6_Coverage[pixel]=realtime?float2(hitSample,1.0f):coverage;
    // Preserve the old conservative motion invalidation independently of
    // the compositor's physical coverage selector. Zero MV is not NRD
    // confidence; proper disocclusion confidence remains a separate task.
    // RR consumes dense primary motion and its own depth/normal guides. Its
    // NRD previous-ViewZ SRV is deliberately not allocated/updated. Never
    // read that atlas or erase a valid geometric vector on its account.
    if(!rwRt6RayReconstruction() && ((realtime && stableSample<0.999999f) ||
       (!realtime && coverage.y<0.999999f))){
        RW_RT3B_MotionVectors[pixel]=0.0f;
    }
#endif
#ifdef RW_RT3C2B
    // RT_AA_0D: 1 center guide ray remains the only writer of NRD AOVs.
    // On real crease/occlusion/silhouette coverage, four FULL radiance paths
    // independently shade 2x2 subpixels. No post-RELAX color guessing.
    // QA86.5 is a private fractional feature bit: rwRt3bQaView() == 86.
    // AA-OFF runner leaves QA86.0, preserving the accepted 1-SPP path.
    if(rwRt3bQaView()==86u && frac(RW_RT3B_Control.w)>0.25f){
        static const float2 offsets[4]={
            float2(0.25f,0.25f),float2(0.75f,0.25f),
            float2(0.25f,0.75f),float2(0.75f,0.75f)};
        const RW_RT_AA_Visibility centerVis=rwRtAaVisibility(ray);
        RW_RT_AA_Visibility subVis[4];
        bool hardEdge=false;
        [unroll]for(uint k=0u;k<4u;++k){
            subVis[k]=rwRtAaVisibility(rwRtAaCameraRay(pixel,offsets[k],dimensions));
            hardEdge=hardEdge||!rwRtAaEqual(centerVis,subVis[k]);
        }
        if(hardEdge){
            // AA-3.4 TEST-only: 4x4 VISIBILITY samples yield geometric
            // coverage. A separate, lazily created bounded PSO reconstructs
            // linear HDR from denoised unambiguous surface colors. No extra
            // stochastic radiance-only paths; accepted 2x2 remains intact.
            const bool aa3CoverageTest=(frac(RW_RT3B_Control.w)>0.9f);
            if(aa3CoverageTest){
                float hitFraction=0.0f,sameFraction=0.0f;
                [loop]for(uint sub=0u;sub<16u;++sub){
                    const uint sx=sub&3u,sy=sub>>2u;
                    const float2 position=(float2(float(sx),float(sy))+0.5f)*0.25f;
                    const RW_RT_AA_Visibility visibility=rwRtAaVisibility(
                        rwRtAaCameraRay(pixel,position,dimensions));
                    hitFraction+=visibility.instanceId==0xffffffffu?0.0f:1.0f;
                    sameFraction+=rwRtAaEqual(centerVis,visibility)?1.0f:0.0f;
                }
                // No forced fractional coverage when all samples agree.
                // Color/AOV guide remains the one accepted center ray.
                RW_RT6_Coverage[pixel]=float2(hitFraction*(1.0f/16.0f),
                    sameFraction*(1.0f/16.0f));
            }else{
                // Accepted AA0D 2x2 branch: source-identical execution.
                float3 physical=0.0f;
                float hitFraction=0.0f,sameFraction=0.0f;
                [unroll]for(uint k=0u;k<4u;++k){
                    const RayDesc aaRay=rwRtAaCameraRay(pixel,offsets[k],dimensions);
                    HitPayload extra;extra.color=0.0f;
                    extra.rayDepth=RW_RT_AA_RADIANCE_ONLY;
                    TraceRay(Scene,RAY_FLAG_FORCE_OPAQUE,0xff,0,1,0,aaRay,extra);
                    physical+=max(extra.color,0.0f);
                    hitFraction+=subVis[k].instanceId==0xffffffffu?0.0f:1.0f;
                    sameFraction+=rwRtAaEqual(centerVis,subVis[k])?1.0f:0.0f;
                }
                radiance=physical*0.25f;
                // Compose reads PhysicalMeanHDR for mixed identity or mixed
                // crease islands. RELAX still handles smooth interiors unchanged.
                RW_RT6_Coverage[pixel]=float2(hitFraction*0.25f,
                    min(sameFraction*0.25f,0.75f));
            }
        }
    }
#endif
#ifdef RW_RT3C2B
    // S20C/F1: the primary miss is an environment sample, not an NRD surface.
    // Publish its UNTONEMAPPED linear value in the native mean resource so
    // 105/106/107 can compose/upscale sky at the CURRENT display exposure.
    // Miss AOV initialization ran during the primary TraceRay; this write wins.
    const uint skyQa=rwRt3bQaView();
    if((payload.rayDepth&RW_RT2_MISS_FLAG)!=0u &&
       (((skyQa>=54u&&skyQa<=82u) || skyQa==84u || skyQa==85u) || skyQa==86u)){
        RW_RT6_ProgressiveDiffuseMean[pixel]=float4(radiance,1.0f);
        RW_RT6_ProgressiveSpecularMean[pixel]=float4(0.0f,0.0f,0.0f,float(sampleIndex+1u));
        if(frac(RW_RT3B_Control.w)==0.375f ||
           frac(RW_RT3B_Control.w)==0.5f){
            RW_RT6_StudioDirectMean[pixel]=float4(0.0f,0.0f,0.0f,float(sampleIndex+1u));
            RW_RT6_OtherSpecularMean[pixel]=float4(0.0f,0.0f,0.0f,float(sampleIndex+1u));
        }
    }
#endif
    if(rwRt3bQaView()==86u){
        // Single 1-SPP/frame HDR, including sky/coverage fallback.
        // Stochastic index advances, but there is never progressive HDR blend.
        LinearHDRAccum[pixel]=float4(radiance,1.0f);
    }else if(CameraUp.w>0.5f){
        float3 previous=sampleIndex>0u?LinearHDRAccum[pixel].xyz:0.0f;
        float3 mean=previous+(radiance-previous)/float(sampleIndex+1u);
        LinearHDRAccum[pixel]=float4(mean,1);
        if(CameraRight.w>0.5f && (rwRt3bQaView()==0u||rwRt3bQaView()==13u))
            Frame[pixel]=float4(rwDisplayLinear(mean,BeautyLight0.y),1);
    }else if(rwRt3bQaView()==0u||rwRt3bQaView()==13u)
        Frame[pixel]=float4(rwDisplayLinear(radiance,BeautyLight0.y),1);
}

[shader("miss")]
void RW_RT_Miss(inout HitPayload payload) {
#ifdef RW_RT3C2B
    if(rwRtOpticalEnabled()){
        if((payload.rayDepth&RW_OPT_SHADOW)!=0u){payload.color=0.0f;return;}
        if((payload.rayDepth&RW_OPT_QUERY)!=0u){
            payload.rayDepth=(payload.rayDepth&~(RW_OPT_QUERY|RW_OPT_INSIDE))|RW_RT2_MISS_FLAG;
            payload.color=rwRt6OriginEnv()?rwRt2Environment(WorldRayDirection()):0.0f;return;
        }
    }
#endif
    // A probe miss has no first-secondary surface: RELAX convention is hitT=0.
    if((payload.rayDepth & RW_RT3C2_HITDIST_PROBE)!=0u){
        payload.color=0.0f;
        return;
    }
    if((payload.rayDepth & RW_RT6_MATCHED_SHADOW_PROBE)!=0u){
        payload.color=0.0f; // clear path, ratio undefined
        return;
    }
    if((payload.rayDepth & RW_RT6_BLOCKER_PROBE)!=0u){
        payload.color=float3(0.0f,0.0f,1.0f); // clear shadow probe
        return;
    }
    const uint qa=rwRt3bQaView();
    // QA117 is terminal NEE *only*, QA118 is a categorical blocker map:
    // unoccluded background radiance would contaminate these diagnostics.
    const bool aaOnly=(payload.rayDepth&RW_RT_AA_RADIANCE_ONLY)!=0u;
    const uint missDepth=payload.rayDepth & ~(RW_RT2_MISS_FLAG|RW_RT_AA_RADIANCE_ONLY);
    const bool pathEventMap=(qa==RW_RT6_PATH_FRONT_BACK_QA || qa==RW_RT6_PATH_VISIBILITY_QA);
    payload.color=(qa==66u||qa==67u||qa==68u||qa==69u||qa==73u||
        pathEventMap||!rwRt6KeepRadianceDepth(qa,missDepth))?0.0f:
        (rwRt6OriginEnv()?rwRt2Environment(WorldRayDirection()):0.0f);
    if(!aaOnly && missDepth==0u){
#ifdef RW_RT3C2B
        if(rwRt6FinalReference()){
            const uint2 pixel=DispatchRaysIndex().xy;
            RW_RT6_CanonicalInstance[pixel]=0xffffffffu;
            RW_RT6_SampleDiffuse[pixel]=0.0f;
            RW_RT6_SampleGuide[pixel]=0.0f;
        }else
#endif
        rwRt3bWriteMiss();
    }
    payload.rayDepth|=RW_RT2_MISS_FLAG;
}


// 0F-4B1: replay the previous pixel's ACTUAL recorded seed at the current
// primary surface. All RNG salts, MIS and finite-area terms mirror depth=0
// NEE of the physical estimator. This is a TEST-only extra shadow evaluation;
// the result does not alter the physical path radiance or the NRD input.
void rwRt6ReplayPreviousPrimaryNee(float3 hit,float3 n,float3 geomN,float3 v,
    float3 base,float metallic,float roughness,float coatAmount,RW_OpaqueCoat coatParams,RW_OpaqueBaseSpec baseSpec,float epsilon,
    uint previousSeed,bool geometryBsdfGate,out float3 replayDiffuse,out float3 replaySpecular){
    replayDiffuse=0.0f; replaySpecular=0.0f;
    if(rwRt6OriginEnv()){
        float pdfLight=0.0f;
        const float3 lightDir=rwRt2bSampleEnvironment(float4(
            rwRt2Random(previousSeed^0x51ed270bu),rwRt2Random(previousSeed^0xc1b2d9abu),
            rwRt2Random(previousSeed^0xf8312623u),rwRt2Random(previousSeed^0x478d5c79u)),pdfLight);
        float pdfBsdf=0.0f;float3 df,sf;
        rwRt2BsdfSplit(n,v,lightDir,base,metallic,roughness,coatAmount,coatParams,baseSpec,pdfBsdf,df,sf);
        const bool side=!geometryBsdfGate || dot(geomN,lightDir)>1.0e-5f;
        const float mis=(rwRt6MaxDepth()>0u && rwLightBsdfSupported(pdfBsdf,dot(n,lightDir),side))?rwRt2PowerWeight(pdfLight,pdfBsdf):1.0f;
        const float dedicatedPdf=rwRt6SpecularProposalPdf(n,v,lightDir,roughness,coatAmount,coatParams,baseSpec);
        const float misSpec=rwRt6SpecularTest()?
            ((rwRt6MaxDepth()>0u && rwLightBsdfSupported(dedicatedPdf,dot(n,lightDir),side))?rwRt2PowerWeight(pdfLight,dedicatedPdf):1.0f):mis;
        const float visibility=rwRt6UseRobustOrigin()?rwRt6RobustHdriVisibility(
            hit,geomN,lightDir,epsilon):rwShadowVisibility(hit,n,lightDir,epsilon);
        const float3 energy=rwRt2Environment(lightDir)*max(0.0f,dot(n,lightDir))*
            (1.0f/max(pdfLight,1.0e-12f))*visibility;
        replayDiffuse+=df*energy*mis;replaySpecular+=sf*energy*misSpec;
    }
    if(rwRt6OriginStudio()){
        float3 total,df,sf;
        rwRt6StudioNEE(hit,n,v,base,metallic,roughness,coatAmount,coatParams,baseSpec,epsilon,previousSeed,
            n,false,geomN,false,total,df,sf,false,false);
        replayDiffuse+=df;replaySpecular+=sf;
    }
}
// Explicitly not NRD confidence: this unfiltered current-pixel gradient cannot
// be supplied as gIn_Confidence, which RELAX samples at previous-frame UV.
uint rwRt6GradientCode(float gradient){
    // 0 = no valid pair. 1..65535 encodes [0,16] gradient; no NaN in atomics.
    return 1u+min(65534u,uint(round(clamp(gradient,0.0f,16.0f)*4095.875f)));
}
float rwRt6PairedLogLumaGradient(float3 previous,float3 retraced){
    if(!all(isfinite(previous))||!all(isfinite(retraced))||
       any(previous<0.0f)||any(retraced<0.0f))return 0.0f;
    const float3 lum=float3(0.2126f,0.7152f,0.0722f);
    return min(16.0f,abs(log(1.0f+dot(previous,lum))-
        log(1.0f+dot(retraced,lum))));
}

[shader("closesthit")]
void RW_RT_ClosestHit(inout HitPayload payload,
                      in BuiltInTriangleIntersectionAttributes attributes) {
#ifdef RW_RT3C2B
    if(rwRtOpticalEnabled()&&(payload.rayDepth&RW_OPT_QUERY)!=0u){
        RWBeautySurface p;uint row;
        if(!rwOpticalOwner(InstanceID(),GeometryIndex(),PrimitiveIndex(),p,row)){
            payload.color=float3(1,0,1);payload.rayDepth=0;return;
        }
        if(row!=0u&&p.normalStart==2u){
            const float3 gn=rwOpticalOutward(InstanceID(),PrimitiveIndex());
            const float3 sn=rwOpticalShadingOutward(InstanceID(),PrimitiveIndex(),attributes.barycentrics,gn);
            payload.color=float3(RayTCurrent(),float(rwOpticalPackNormal(gn)),float(row));
            payload.rayDepth=RW_OPT_EVENT|InstanceID();
            // Flat historical fixtures retain exactly the old payload and RNG.
            if(dot(gn,sn)<0.999999f){const uint shade=rwOpticalPackShade(sn);
                payload.color.z=float(rwOptEventMeta(row,shade));payload.rayDepth=rwOptEventDepth(InstanceID(),shade);}
            return;
        }
        if((payload.rayDepth&RW_OPT_INSIDE)!=0u){payload.color=float3(1,0,1);payload.rayDepth=0;return;}
        // Ordinary/coverage hit uses the original material evaluation/BRDF.
        // No misleading opaque guides for this optical physical-mean lane.
        payload.rayDepth=(payload.rayDepth&~RW_OPT_QUERY)|RW_RT_AA_RADIANCE_ONLY;
    }
#endif
    // Private probe rays terminate here. No BRDF, recursion or AOV writes.
    if((payload.rayDepth & RW_RT3C2_HITDIST_PROBE)!=0u){
        payload.color=float3(rwRt6RayReconstruction()?RayTCurrent():clamp(RayTCurrent(),0.0f,65504.0f),0.0f,0.0f);
        return;
    }
    if((payload.rayDepth & RW_RT6_MATCHED_SHADOW_PROBE)!=0u){
        const uint originInstance=asuint(payload.color.y);
        const float epsilon=max(payload.color.z,1.0e-6f);
        payload.color=float3(InstanceID()==originInstance?1.0f:2.0f,
            min(RayTCurrent()/epsilon,65504.0f),0.0f);
        return;
    }
    if((payload.rayDepth & RW_RT6_BLOCKER_PROBE)!=0u){
        const uint originInstance=asuint(payload.color.y);
        payload.color=InstanceID()==originInstance?
            float3(1.0f,0.0f,0.0f):float3(0.0f,1.0f,0.0f);
        return;
    }
    const bool aaOnly=(payload.rayDepth&RW_RT_AA_RADIANCE_ONLY)!=0u;
    uint depth=payload.rayDepth & ~(RW_RT2_MISS_FLAG|RW_RT_AA_RADIANCE_ONLY);
    RWBeautySurface surf=BeautySurfaces[InstanceID()];
    const uint geometryNormalStart=surf.normalStart;
    uint materialOwner=InstanceID();
#ifdef RW_RT3C2B
    if(!rwRtResolveRegional(surf,GeometryIndex(),PrimitiveIndex(),materialOwner)){
        // Impossible for a validated snapshot; conspicuous error, no material fallback.
        payload.color=float3(1.0f,0.0f,1.0f);payload.rayDepth=depth;return;
    }
#endif
    float3 bary=float3(1-attributes.barycentrics.x-attributes.barycentrics.y,
                       attributes.barycentrics.x,attributes.barycentrics.y);
#ifdef RW_EXEC_ENABLE_GAS_CONTEXT
    if(!rwHitCornerAddressValid(geometryNormalStart,PrimitiveIndex())||!rwHitBaryValid(bary.x,bary.y,bary.z)){
        payload.color=float3(1,0,1);payload.rayDepth=depth;return;
    }
#endif
    uint corner=geometryNormalStart+PrimitiveIndex()*3u;
    float3 localN=normalize(BeautyNormals[corner].xyz*bary.x+
        BeautyNormals[corner+1u].xyz*bary.y+BeautyNormals[corner+2u].xyz*bary.z);
    float3 n=normalize(mul(localN,(float3x3)WorldToObject3x4()));
    float3 v=normalize(-WorldRayDirection());
    if(dot(n,v)<0)n=-n;
    // Face normal encoded in the w-lanes of the triangle's three corner
    // records. Use inverse-transpose like the shading normal. Only QA40
    // substitutes it into NRD guide; lighting/BSDF remains exactly unchanged.
    const float3 localGeom=normalize(float3(BeautyNormals[corner].w,
        BeautyNormals[corner+1u].w,BeautyNormals[corner+2u].w));
    float3 geomN=normalize(mul(localGeom,(float3x3)WorldToObject3x4()));
    // Preserve the ORIGINAL triangle-facing sign separately from the
    // viewer-facing transport normal. Never silently reinterpret open sheets
    // as closed solids or drop their backface hits without an authored flag.
    const float originalFaceDotV=dot(geomN,v);
    const bool frontFaceHit=originalFaceDotV>=0.0f;
    if(originalFaceDotV<0.0f)geomN=-geomN; // preserve legacy flip semantics exactly
    float3 base=max(surf.baseMetallic.xyz,0.0f);
    float metallic=saturate(surf.baseMetallic.w);
    float roughness=clamp(surf.roughCoat.x,0.04f,1.0f);
    float coatAmount=saturate(surf.roughCoat.y);
    RW_OpaqueCoat coatParams=rwLegacyCoat();
    RW_OpaqueBaseSpec baseSpec=rwLegacyBaseSpec();
#ifdef RW_RT3C2B
    // S152: incoming color.xy carries cone only until this hit computes radiance.
    // Probe payloads returned above; all radiance/diagnostic returns overwrite color.
    const float2 materialCone=rwRtMaterialCone(depth,payload.color.xy);
    const RW_RT_MaterialFootprint materialFootprint=rwRtMaterialFootprint(materialOwner,depth,localGeom,corner,bary,materialCone);
#ifdef RW_EXEC_ENABLE_GAS_CONTEXT
    if(materialFootprint.gasHit.mesh==0xffffffffu||rwIndexedOwnerStatus(materialOwner)!=RW_INDEX_OWNER_ACTIVE){
        payload.color=float3(1,0,1);payload.rayDepth=depth;return;
    }
#endif
#ifdef RW_EXEC_ENABLE_GAS_CONTEXT
    float4 gasBaseWeight,gasBaseAniso,gasCoatAniso;
    const bool sampleCoat=rwRt6FinalReference()||rwRt3bQaView()==56u||RW_RT3B_Control.w==84.25f||rwRt6ConfidenceLane()||rwRt6RayReconstruction();
    if(!rwRtGasResolveMaterial(materialOwner,materialFootprint,sampleCoat,base,metallic,roughness,coatAmount,gasBaseWeight,baseSpec,coatParams,gasBaseAniso,gasCoatAniso)){
        payload.color=float3(1,0,1);payload.rayDepth=depth;return;
    }
    const float3 emissionBase=base;
    base=rwIndexedWeightedBase(base,gasBaseWeight);
#else
    rwRtMaterialEvaluate(materialOwner,materialFootprint,base,metallic,roughness);
    if(rwRt6FinalReference()||rwRt3bQaView()==56u||RW_RT3B_Control.w==84.25f||rwRt6ConfidenceLane()||rwRt6RayReconstruction())coatAmount=rwRtMaterialCoat(materialOwner,materialFootprint,coatAmount);
#endif
#endif
#if defined(RW_RT3C2B) && !defined(RW_EXEC_ENABLE_GAS_CONTEXT)
    coatParams=rwRtMaterialCoatParameters(materialOwner,materialFootprint,coatAmount);
    if(coatParams.f0<0.0f||coatAmount<0.0f){payload.color=float3(1,0,1);payload.rayDepth=depth;return;}
#endif
#ifndef RW_EXEC_ENABLE_GAS_CONTEXT
    const float3 emissionBase=base;
#ifdef RW_RT3C2B
    base=rwRtMaterialWeightedBase(materialOwner,materialFootprint,base);
    baseSpec=rwRtMaterialBaseSpec(materialOwner,materialFootprint);
    if(!baseSpec.valid||any(emissionBase<0.0f)||any(base<0.0f)||metallic<0.0f||roughness<0.0f){payload.color=float3(1,0,1);payload.rayDepth=depth;return;}
#endif
#endif
    bool mappedNormal=false;
#ifdef RW_RT3C2B
    // Explicit N may differ from geometric N even without a normal map.
    // Preserve the geometric/incident hemispheres and enable the existing
    // mapped-normal BSDF, NEE and shadow-origin geometry safeguards.
    if(materialFootprint.authoredSign!=0.0f&&dot(n,geomN)<=1.0e-5f)n=geomN;
    const float3 originalN=n;
#ifdef RW_EXEC_ENABLE_GAS_CONTEXT
    const float3 contextT=mul((float3x3)ObjectToWorld3x4(),materialFootprint.authoredSign!=0.0f?materialFootprint.shadingTangent:materialFootprint.tangent);
    bool worldBase;float3 explicitT=0.0f;
    if(!rwIndexedExplicitBaseNormal(materialOwner,worldBase)){payload.color=float3(1,0,1);payload.rayDepth=depth;return;}
    if(worldBase){
        float3 resolvedN,resolvedT;
        if(!rwIndexedIndependentBaseFrame(materialOwner,originalN,contextT,geomN,v,resolvedN,resolvedT)){payload.color=float3(1,0,1);payload.rayDepth=depth;return;}
        n=resolvedN;explicitT=resolvedT;
    }
    n=rwRtMappedNormal(materialOwner,n,geomN,v,(float3x3)ObjectToWorld3x4(),localN,materialFootprint,worldBase,originalN,explicitT);
    if(!rwHitDirectionValid(n)){payload.color=float3(1,0,1);payload.rayDepth=depth;return;}
    mappedNormal=worldBase||materialFootprint.authoredSign!=0.0f||any(n!=originalN);
    if(!rwAnisoValid(gasBaseAniso)){payload.color=float3(1,0,1);payload.rayDepth=depth;return;}
    if(worldBase)baseSpec.tangent=explicitT;
    else if(!rwIndexedDirectionalTangent(materialOwner,38u,n,contextT,baseSpec.tangent)){payload.color=float3(1,0,1);payload.rayDepth=depth;return;}
    baseSpec.anisotropy=gasBaseAniso.x;
#else
    n=rwRtMappedNormal(materialOwner,n,geomN,v,(float3x3)ObjectToWorld3x4(),localN,materialFootprint);
    if(!rwHitDirectionValid(n)){payload.color=float3(1,0,1);payload.rayDepth=depth;return;}
    mappedNormal=materialFootprint.authoredSign!=0.0f||any(n!=originalN);
    float4 anisoValue;
    const float3 contextT=mul((float3x3)ObjectToWorld3x4(),materialFootprint.authoredSign!=0.0f?materialFootprint.shadingTangent:materialFootprint.tangent);
    if(rwRtIndexedEvaluate(materialOwner,RW_INDEX_SPECULAR_ANISOTROPY,materialFootprint,anisoValue)){
        if(!rwAnisoValid(anisoValue)||!rwIndexedDirectionalTangent(materialOwner,38u,n,contextT,baseSpec.tangent)){payload.color=float3(1,0,1);payload.rayDepth=depth;return;}
        baseSpec.anisotropy=anisoValue.x;
    }
#endif
#ifdef RW_EXEC_ENABLE_GAS_CONTEXT
    if(coatAmount>0.0f){
        if(!rwIndexedIndependentCoatFrame(materialOwner,originalN,contextT,geomN,v,coatParams.frameNormal,coatParams.tangent)||
           !rwAnisoValid(gasCoatAniso)){payload.color=float3(1,0,1);payload.rayDepth=depth;return;}
        coatParams.anisotropy=gasCoatAniso.x;
        mappedNormal=mappedNormal||any(coatParams.frameNormal!=n);
    }
#else
    if(coatAmount>0.0f&&rwRtIndexedEvaluate(materialOwner,RW_INDEX_COAT_ANISOTROPY,materialFootprint,anisoValue)){
        if(!rwAnisoValid(anisoValue)||!rwIndexedDirectionalTangent(materialOwner,40u,n,contextT,coatParams.tangent)){payload.color=float3(1,0,1);payload.rayDepth=depth;return;}
        coatParams.anisotropy=anisoValue.x;
    }
#endif

#endif
    float3 f0=rwBaseF0(base,metallic,baseSpec);
    float3 hit=WorldRayOrigin()+RayTCurrent()*WorldRayDirection();
    // S19E: analytic Z-cylinder normal is used exclusively for NRD guide.
    // Detect only meshes tagged by strict CPU cylinder recognition; preserve
    // authored shading normal for all radiance/BRDF, viewZ and specHitT paths.
    const float cylinderRadius=asfloat(surf.padding.x);
    const bool cylinderTagged=surf.roughCoat.w==0.0f && isfinite(cylinderRadius) && cylinderRadius>1.0e-5f;
    const bool sideTriangle=abs(localGeom.z)<0.5f;
    float3 analyticGuide=n;
    bool analyticSide=false;
    if(depth==0u && cylinderTagged && sideTriangle){
        const float3 localHit=mul((float3x4)WorldToObject3x4(),float4(hit,1.0f));
        const float2 radiusVector=localHit.xy-float2(asfloat(surf.padding.y),asfloat(surf.padding.z));
        const float radiusSquared=dot(radiusVector,radiusVector);
        if(radiusSquared>1.0e-12f){
            const float3 localRadial=float3(radiusVector*rsqrt(radiusSquared),0.0f);
            analyticGuide=normalize(mul(localRadial,(float3x3)WorldToObject3x4()));
            if(dot(analyticGuide,v)<0.0f)analyticGuide=-analyticGuide;
            analyticSide=true;
        }
    }

    // S19F: diagnostic analytical cylinder depth.  We intersect the PRIMARY
    // ray against the corresponding ideal circular cylinder in object space.
    // Ray parameter is kept in world-ray units (local direction is NOT
    // normalized), so the corrected point is reconstructed from the world ray.
    // Do NOT modify the physical hit, BRDF, specHitT, MV or shadow rays.
    const uint depthQa=rwRt3bQaView();
    float analyticViewZ=0.0f;
    bool analyticDepthValid=false;
    if(analyticSide && (depthQa==45u || depthQa==46u || depthQa==47u)){
        const float3 localOrigin=mul((float3x4)WorldToObject3x4(),
            float4(WorldRayOrigin(),1.0f));
        const float3 localDirection=mul((float3x3)WorldToObject3x4(),WorldRayDirection());
        const float2 radialOrigin=localOrigin.xy-
            float2(asfloat(surf.padding.y),asfloat(surf.padding.z));
        const float a=dot(localDirection.xy,localDirection.xy);
        const float b=dot(radialOrigin,localDirection.xy);
        const float c=dot(radialOrigin,radialOrigin)-cylinderRadius*cylinderRadius;
        const float discriminant=b*b-a*c;
        if(a>1.0e-12f && discriminant>=0.0f && isfinite(discriminant)){
            const float root=sqrt(discriminant);
            const float nearT=(-b-root)/a;
            const float farT=(-b+root)/a;
            const float cylinderT=nearT>0.01f?nearT:farT;
            const float tolerance=max(0.01f,RayTCurrent()*1.0e-4f);
            // The circumscribed circle is in front of the inscribed polygon.
            // Require its surface to be near the actual polygonal side hit.
            if(cylinderT>0.01f && cylinderT<=RayTCurrent()+tolerance &&
               all(isfinite(float2(cylinderT,farT)))){
                const float3 localIdeal=localOrigin+cylinderT*localDirection;
                const float3 localPolygon=mul((float3x4)WorldToObject3x4(),
                    float4(hit,1.0f));
                // Reject extreme near-cap / grazing-ray extrapolation.
                if(abs(localIdeal.z-localPolygon.z)<=cylinderRadius*0.05f){
                    const float3 idealWorld=WorldRayOrigin()+
                        cylinderT*WorldRayDirection();
                    analyticViewZ=dot(idealWorld-CameraOrigin.xyz,
                        normalize(CameraForward.xyz));
                    analyticDepthValid=isfinite(analyticViewZ) && analyticViewZ>0.0f;
                }
            }
        }
    }
    float epsilon=rwRt6UseRobustOrigin()?rwRt6RobustEpsilon(hit):rwRt6SecondaryBias(RayTCurrent());
    // S20E: private/internal QA 59-62 isolate physical light transport.
    // 59 direct NEE; 60 secondary BSDF; 61 NEE no shadow; 62 geometric
    // normal ray origin (BSDF/shading normal remains unchanged).
    const uint diagnostic=rwRt3bQaView();
    // S20E-2E-A QA121/122/123 are explicit A/B only. A rejected direction
    // contributes ZERO with its ORIGINAL proposal density; no biased accept/
    // resample loop or unaccounted PDF renormalization. FINAL/000 unchanged.
    const bool geometryBsdfGate=mappedNormal||(diagnostic==70u || diagnostic==72u)
#ifdef RW_RT3C2B
        ||rwRtOpticalEnabled()
#endif
        ;
    const bool geometryNeeGate=mappedNormal||(diagnostic==71u || diagnostic==72u)
#ifdef RW_RT3C2B
        ||rwRtOpticalEnabled()
#endif
        ;
    // QA124 measures invalid direction frequency on the FIRST SECONDARY HIT.
    const bool hemisphereEventMap=(diagnostic==73u);
    // QA63: disable NEE visibility ONLY after the primary bounce;
    // QA64: use geometric origin on all depths. Neither is a production fix.
    const bool noVisibility=(diagnostic==61u)||(diagnostic==63u&&depth>0u);
    const bool geometricBias=(diagnostic==62u&&depth==0u)||(diagnostic==64u);
    const float3 shadowOriginNormal=(mappedNormal||geometricBias)?geomN:n;
    uint seed=rwRt2Seed(hit,PrimitiveIndex(),depth);
#ifdef RW_RT3C2B
    // AA-3 iteration 1 ONLY: de-correlate the physical mixed-edge signal
    // from the increasing Interactive frame epoch. No history, no blur,
    // no change to the centre ray or any accepted Adaptive/DLAA mode.
    // Flag is carried by the existing radiance-only payload through bounces.
    if(aaOnly && rwRt3bQaView()==86u && frac(RW_RT3B_Control.w)>0.9f)
        seed=rwRt2SeedAtFrame(hit,PrimitiveIndex(),depth,0u);
#endif
    // S20E-PATH-1: recursive path-event telemetry using the SAME BSDF
    // proposal salts and shadow samples as the physical estimator. These two
    // QA modes return unweighted event counts via existing 16-byte payload;
    // no new AOV, no per-pixel atomic counters, no production path changes.
    if(diagnostic==RW_RT6_PATH_FRONT_BACK_QA ||
       diagnostic==RW_RT6_PATH_VISIBILITY_QA){
        const float invSlots=rcp(float(rwRt6MaxDepth()+1u));
        float3 counts=0.0f;
        if(diagnostic==RW_RT6_PATH_FRONT_BACK_QA){
            counts=float3(frontFaceHit?0.0f:invSlots,
                          frontFaceHit?invSlots:0.0f,
                          depth>=2u?invSlots:0.0f);
        }else{
            float validStudio=0.0f,validHdri=0.0f;
            if(rwRt6OriginStudio()){
                float3 l;float distanceToLight=0.0f;
                if(rwRt6SampleActualStudioNeeTarget(hit,n,seed,l,distanceToLight) &&
                   distanceToLight>3.0f*epsilon){
                    validStudio=1.0f;
                    counts.r=(1.0f-rwRt6SegmentVisibility(hit,n,l,epsilon,distanceToLight))*invSlots;
                }
            }
            if(rwRt6OriginEnv()){
                float pdfLight=0.0f;
                const float3 l=rwRt2bSampleEnvironment(float4(
                    rwRt2Random(seed^0x51ed270bu),rwRt2Random(seed^0xc1b2d9abu),
                    rwRt2Random(seed^0xf8312623u),rwRt2Random(seed^0x478d5c79u)),pdfLight);
                if(pdfLight>0.0f && dot(n,l)>0.0f){
                    validHdri=1.0f;
                    counts.g=(1.0f-rwShadowVisibility(hit,n,l,epsilon))*invSlots;
                }
            }
            counts.b=(validStudio+validHdri)*invSlots*0.5f;
        }
        if(depth<rwRt6MaxDepth()){
            const float specProbability=rwRt2SpecProbability(f0);
            const float coatProbability=rwRt2bCoatProbability(coatAmount);
            const float choice=rwRt2Random(seed^0x7b7d159cu);
            const int lobe=rwOpaqueSelectLobe(choice,specProbability,coatProbability,false);
            const float2 u=float2(rwRt2Random(seed^0x3193e55cu),
                                  rwRt2Random(seed^0x6a09e667u));
            const float3 l=lobe==2?rwOpaqueCoatDirection(n,v,coatParams,u):
                (lobe==1?rwRtOpaqueSample(n,v,rwOpaqueAlpha(roughness),baseSpec.anisotropy,baseSpec.tangent,u):
                      rwRt2CosineHemisphere(n,u));
            float pdf=0.0f;float3 diffF,specF;
            rwRt2BsdfSplit(n,v,l,base,metallic,roughness,coatAmount,coatParams,baseSpec,pdf,diffF,specF);
            if(dot(n,l)>1.0e-5f && pdf>1.0e-9f){
                RayDesc nextRay;
                nextRay.Origin=hit+n*epsilon; nextRay.Direction=l;
                nextRay.TMin=epsilon*0.5f;nextRay.TMax=1.0e9f;
                HitPayload child;child.color=0.0f;child.rayDepth=depth+1u;
#ifdef RW_RT3C2B
                child.color=float3(materialCone,0.0f);
#endif
                #ifdef RW_RT3C2B
            if(rwRtOpticalEnabled())rwRtTraceOptical(nextRay,child);else
#endif
            TraceRay(Scene,RAY_FLAG_FORCE_OPAQUE,0xff,0,1,0,nextRay,child);
                counts+=child.color; // miss returns zero event counts
            }
        }
        if(depth==0u){
#ifdef RW_RT3C2B
            RW_RT6_CanonicalInstance[DispatchRaysIndex().xy]=InstanceID();
#endif
        }
        payload.color=saturate(counts); // normalized per accepted sample
        return;
    }
    if(hemisphereEventMap && depth==1u){
        // RNG and sampling choice match the ordinary BSDF proposal at this hit.
        // R=proposed BSDF lies above shading hemisphere but below geom face;
        // G=sampled NEE points below geom face while valid for shading normal;
        // B=1 means this sample reached an actual first-secondary surface.
        const float3 f0Map=rwBaseF0(base,metallic,baseSpec);
        const float coatP=rwRt2bCoatProbability(coatAmount);
        const float specP=rwRt2SpecProbability(f0Map);
        const float choice=rwRt2Random(seed^0x7b7d159cu);
        const int lobe=rwOpaqueSelectLobe(choice,specP,coatP,false);
        const float2 u=float2(rwRt2Random(seed^0x3193e55cu),
                              rwRt2Random(seed^0x6a09e667u));
        const float3 l=lobe==2?rwOpaqueCoatDirection(n,v,coatParams,u):
            (lobe==1?rwRtOpaqueSample(n,v,rwOpaqueAlpha(roughness),baseSpec.anisotropy,baseSpec.tangent,u):
                  rwRt2CosineHemisphere(n,u));
        float pdf=0.0f;float3 d,s;
        rwRt2BsdfSplit(n,v,l,base,metallic,roughness,coatAmount,coatParams,baseSpec,pdf,d,s);
        const bool badBsdf=pdf>1.0e-9f && dot(n,l)>1.0e-5f &&
            dot(geomN,l)<=1.0e-5f;
        bool badNee=false;
        if(rwRt6OriginStudio() && rwRt6HasStudio()){
            float3 lightDir;float distanceToLight;
            if(rwRt6SampleActualStudioNeeTarget(hit,n,seed,lightDir,distanceToLight))
                badNee=dot(geomN,lightDir)<=1.0e-5f;
        }
        if(rwRt6OriginEnv()){
            float lightPdf=0.0f;
            const float3 lightDir=rwRt2bSampleEnvironment(float4(
                rwRt2Random(seed^0x51ed270bu),rwRt2Random(seed^0xc1b2d9abu),
                rwRt2Random(seed^0xf8312623u),rwRt2Random(seed^0x478d5c79u)),lightPdf);
            if(lightPdf>0.0f && dot(n,lightDir)>1.0e-5f &&
               dot(geomN,lightDir)<=1.0e-5f)badNee=true;
        }
        payload.color=float3(badBsdf?1.0f:0.0f,badNee?1.0f:0.0f,1.0f);
        return;
    }
    // QA118: cast one separate shadow probe from the first SECONDARY surface.
    // Studio: sample a deterministic card center (not a radiometric estimator).
    // HDRI-only: use the exact environment alias sampler. The classifications
    // deliberately do not alter the production binary NEE visibility code.
    if(diagnostic==67u && depth==1u){
        float3 dir=0.0f;
        float maxT=0.0f;
        const uint cardCount=min(RW_RT6_LightCount,RW_RT6_MAX_LIGHTS);
        if(rwRt6OriginStudio() && cardCount>0u){
            const uint card=min(uint(rwRt2Random(seed^0x109a0e7du)*float(cardCount)),cardCount-1u);
            const float3 toward=RW_RT6_Lights[card].centerHalfWidth.xyz-hit;
            const float distance=length(toward);
            if(distance>3.0f*epsilon){dir=toward/distance;maxT=distance-2.0f*epsilon;}
        }else if(rwRt6OriginEnv()){
            float pdfLight=0.0f;
            dir=rwRt2bSampleEnvironment(float4(
                rwRt2Random(seed^0x51ed270bu),rwRt2Random(seed^0xc1b2d9abu),
                rwRt2Random(seed^0xf8312623u),rwRt2Random(seed^0x478d5c79u)),pdfLight);
            maxT=1.0e9f;
        }
        payload.color=(maxT>0.0f && dot(n,dir)>0.0f)?
            rwRt6FirstBlockerClass(hit,geomN,dir,epsilon,maxT,InstanceID()):0.0f;
        return;
    }
    // S20E-2C QA119/120: unlike QA118, probe the ACTUAL selected NEE ray
    // (Studio sampled rectangle point or HDRI alias direction) at depth=1.
    // The classification is not BSDF-weighted and the first-blocker distance is
    // normalized by the same epsilon used by binary shadow visibility.
    if((diagnostic==68u || diagnostic==69u) && depth==1u){
        // The historical FINAL estimator does not evaluate NEE at terminal
        // depth. A matched QA must not invent a source there either.
        if(depth>=rwRt6MaxDepth()){payload.color=0.0f;return;}
        float3 shadowDir=0.0f;
        float shadowTMax=0.0f;
        bool eligible=false;
        if(diagnostic==68u && rwRt6OriginStudio()){
            float distanceToLight=0.0f;
            eligible=rwRt6SampleActualStudioNeeTarget(hit,n,seed,shadowDir,distanceToLight);
            if(eligible && distanceToLight>3.0f*epsilon)
                shadowTMax=distanceToLight-2.0f*epsilon;
            else eligible=false;
        }else if(diagnostic==69u && rwRt6OriginEnv()){
            float pdfLight=0.0f;
            shadowDir=rwRt2bSampleEnvironment(float4(
                rwRt2Random(seed^0x51ed270bu),rwRt2Random(seed^0xc1b2d9abu),
                rwRt2Random(seed^0xf8312623u),rwRt2Random(seed^0x478d5c79u)),pdfLight);
            eligible=pdfLight>0.0f && dot(n,shadowDir)>0.0f;
            shadowTMax=1.0e9f;
        }
        const float3 probe=eligible?rwRt6MatchedShadowBlocker(
            hit,n,shadowDir,epsilon,shadowTMax,InstanceID()):float3(-1.0f,0.0f,0.0f);
        payload.color=rwRt6MatchedBlockerColor(probe);
        return;
    }
    const bool terminalNee=(diagnostic==65u || diagnostic==66u);
    // Physics-corrected transport is confined to NEW diagnostic QA126,
    // depth decomposition QA129–131 and scale-aware bias QA132. FINAL/000,
    // QA107/125 and historical diagnostics preserve legacy terminal behavior.
    const bool pathCorrected=(rwRt6FinalReference() || diagnostic==75u ||
        (diagnostic>=78u && diagnostic<=81u));
    const bool terminalOnly=(diagnostic==66u);
    const bool blockerMap=(diagnostic==67u);
    const bool matchedMap=(diagnostic==68u || diagnostic==69u);
    const bool categoricalMap=matchedMap || hemisphereEventMap;
    float3 matchedColor=0.0f;
    // QA117 excludes nonterminal NEE; QA118 excludes all ordinary NEE.
    const bool sampleNee=!blockerMap && !categoricalMap && (!terminalOnly || depth==rwRt6MaxDepth());
    float3 direct=0.0f,diffuse=0.0f,specular=0.0f;
    float3 studioSpecularNee=0.0f; // only the primary Studio NEE contribution
    float3 studioDirectFinal=0.0f; // QA161: after any analytic replacement
    // The RT3C2B DXR state object actually reserves FIVE TraceRay levels:
    // primary + three secondary hits + one terminal shadow ray. QA116/117
    // use this capacity while all historical QA retain original light routing.
    if(sampleNee && rwRt6OriginEnv() &&
       (!rwRt6OriginStudio() || depth<rwRt6MaxDepth() || terminalNee || pathCorrected)){
        // GPU alias table samples HDR luminance * exact lat-long cell dOmega.
        // Direction and p_light are solid-angle densities on the full sphere.
        float pdfLight=0.0f;
        float3 lightDir=rwRt2bSampleEnvironment(float4(
            rwRt2Random(seed^0x51ed270bu),rwRt2Random(seed^0xc1b2d9abu),
            rwRt2Random(seed^0xf8312623u),rwRt2Random(seed^0x478d5c79u)),pdfLight);
        float pdfBsdf=0.0f;
        float3 diffF,specF;
        float3 f=rwRt2BsdfSplit(n,v,lightDir,base,metallic,roughness,coatAmount,coatParams,baseSpec,pdfBsdf,diffF,specF);
        const bool bsdfCompetitor=depth<rwRt6MaxDepth() && rwLightBsdfSupported(pdfBsdf,dot(n,lightDir),!geometryBsdfGate || dot(geomN,lightDir)>1.0e-5f);
        float mis=bsdfCompetitor?rwRt2PowerWeight(pdfLight,pdfBsdf):1.0f;
        const bool geometryNeeValid=!geometryNeeGate || dot(geomN,lightDir)>1.0e-5f;
        float visibility=!geometryNeeValid?0.0f:
            (noVisibility?1.0f:(rwRt6UseRobustOrigin()?
                rwRt6RobustHdriVisibility(hit,geomN,lightDir,epsilon):
                rwShadowVisibility(hit,shadowOriginNormal,lightDir,epsilon)));
        float3 energy=rwRt2Environment(lightDir)*max(0,dot(n,lightDir))*
            (mis/max(pdfLight,1.0e-12f))*visibility;
        direct=f*energy;
        if(depth==0u){
            diffuse+=diffF*energy;
            if(rwRt6SpecularTest()){
                const float dedicatedPdf=rwRt6SpecularProposalPdf(n,v,lightDir,roughness,coatAmount,coatParams,baseSpec);
                const float specMis=(depth<rwRt6MaxDepth() && rwLightBsdfSupported(dedicatedPdf,dot(n,lightDir),!geometryBsdfGate || dot(geomN,lightDir)>1.0e-5f))?rwRt2PowerWeight(pdfLight,dedicatedPdf):1.0f;
                const float3 adjustedSpec=specF*rwRt2Environment(lightDir)*
                    max(0.0f,dot(n,lightDir))*(specMis/max(pdfLight,1.0e-12f))*visibility;
                direct+=adjustedSpec-specF*energy;
                specular+=adjustedSpec;
            }else specular+=specF*energy;
        }
    }
    // QA116/117 allow Studio NEE on the last hit; not an extra BSDF bounce.
    // At max depth MIS=1 is valid: no further BSDF sampling can hit the emitter.
    if(sampleNee && rwRt6OriginStudio() &&
       (depth<rwRt6MaxDepth() || terminalNee || pathCorrected)){
        float3 cardTotal,cardDiffuse,cardSpecular;
        rwRt6StudioNEE(hit,n,v,base,metallic,roughness,coatAmount,coatParams,baseSpec,epsilon,seed,
            shadowOriginNormal,noVisibility,geomN,geometryNeeGate,
            cardTotal,cardDiffuse,cardSpecular,rwRt6FinalReference() && depth<rwRt6MaxDepth(),geometryBsdfGate);
        direct+=cardTotal;
        if(depth==0u){
            diffuse+=cardDiffuse;specular+=cardSpecular;
            studioSpecularNee=cardSpecular;
            studioDirectFinal=cardSpecular;
        }
    }
    // Exact primary NEE split captured before BSDF indirect contribution.
    // Do not change recursion or material/shadow semantics in the control 107.
    // Depth-resolved radiance QA129–131: partition only the NEE contribution
    // at this hit. All BSDF proposals, PDFs and child rays are unchanged.
    if(!rwRt6KeepRadianceDepth(diagnostic,depth)){
        direct=0.0f;diffuse=0.0f;specular=0.0f;
    }
    // 4B2 matched-seed history retains the ORIGINAL stochastic Studio NEE.
    // Do not compare the new deterministic mirror estimate against an old
    // random NEE sample: this would invent a lighting-gradient and shimmer.
    const float3 neeDirect=direct,neeDiffuse=diffuse,neeSpecular=specular;

    // S20F44: accepted analytic mirror-rectangle reflection is MAIN+TEST. Preserve
    // stochastic diffuse/HDRI/secondary paths and avoid double-counting the
    // same Studio direct specular by replacing rather than adding its term.
    // Fades out at roughness 0.16: a deliberate polished-metal approximation.
    float rrMirrorHitT=0.0f;
    if(depth==0u && !rwRt6FinalReference() && rwRt6PolishedStudioTest() &&
       rwRt6OriginStudio() && metallic>=0.90f && coatAmount<=0.001f &&
       roughness<0.16f && baseSpec.anisotropy==0.0f && RW_RT6_LightCount<=16u){
        const float mirrorMix=saturate((0.16f-roughness)/0.10f);
        float mirrorHitT=0.0f;
        const float3 mirrorSpecular=rwRt6StudioPolishedMirror(hit,n,geomN,v,
            rwBaseFresnel(saturate(dot(n,v)),base,metallic,baseSpec),epsilon,noVisibility,mirrorHitT);
        // Single RR distance represents the dominant analytic mirror lobe when visible.
        if(rwRt6RayReconstruction() && mirrorMix>=0.5f)rrMirrorHitT=mirrorHitT;
        const float3 replacement=lerp(studioSpecularNee,mirrorSpecular,mirrorMix);
        direct+=replacement-studioSpecularNee;
        specular+=replacement-studioSpecularNee;
        studioDirectFinal=replacement;
    }
    // The first-secondary guide must follow the actual sampled BSDF ray,
    // never an unrelated, independently sampled direction per lobe.
    float pathHitT=0.0f;
    float dedicatedSpecHitT=0.0f;
    const bool specularProposalTest=rwRt6SpecularTest() && depth==0u && !aaOnly;
    if(depth<rwRt6MaxDepth()){
        float specProbability=rwRt2SpecProbability(f0);
        float coatProbability=rwRt2bCoatProbability(coatAmount);
        float choice=rwRt2Random(seed^0x7b7d159cu);
        const int lobe=rwOpaqueSelectLobe(choice,specProbability,coatProbability,false);
        float2 u=float2(rwRt2Random(seed^0x3193e55cu),
                        rwRt2Random(seed^0x6a09e667u));
        float3 l=lobe==2?rwOpaqueCoatDirection(n,v,coatParams,u):
                 (lobe==1?rwRtOpaqueSample(n,v,rwOpaqueAlpha(roughness),baseSpec.anisotropy,baseSpec.tangent,u):
                       rwRt2CosineHemisphere(n,u));
        float pdf=0.0f;
        float3 diffF,specF;
        float3 f=rwRt2BsdfSplit(n,v,l,base,metallic,roughness,coatAmount,coatParams,baseSpec,pdf,diffF,specF);
        float nl=max(0.0f,dot(n,l));
        const bool geometryBsdfValid=!geometryBsdfGate || dot(geomN,l)>1.0e-5f;
        const float survival=rwRt6FinalContinuation(depth);
        const bool survives=survival>=1.0f || rwRt2Random(seed^0xd82b7349u)<survival;
        if(rwLightBsdfSupported(pdf,nl,geometryBsdfValid)&&survives){
            RayDesc nextRay;
            nextRay.Origin=rwRt6UseRobustOrigin()?rwRt6OffsetPoint(hit,geomN,epsilon):
                hit+shadowOriginNormal*epsilon;
            nextRay.Direction=l;
            nextRay.TMin=rwRt6UseRobustOrigin()?rwRt6RobustTMin(epsilon):epsilon*0.5f;
            nextRay.TMax=1.0e9f;
            // One identical-origin/direction probe is required by the existing
            // 16-byte color+depth HitPayload ABI. Its hitT is geometrically
            // paired with the actual radiance path (and is zero on a miss).
            // S20F61/PFC-1: the producer and the downstream guide consumer
            // must cover the same internal QA modes. Progressive QA000,
            // QA152 and VNDF candidates route via 84/85; without this branch
            // they silently pass zero hitT even on a valid secondary hit.
            // Keep the probe paired to the actually executed BSDF nextRay.
#if !defined(RW_RT_FINAL_LONG) && !defined(RW_RT_FINAL_SHORT)
            if(depth==0u && !aaOnly &&
               (diagnostic==0u || (diagnostic>=54u && diagnostic<=82u) ||
                diagnostic==84u || diagnostic==85u || diagnostic==86u))
                pathHitT=rwRt3c2PairedSecondaryHitT(nextRay);
#endif // FINAL exports primary guides only; paired NRD hitT is not consumed.
            HitPayload indirect;indirect.color=0.0f;
            indirect.rayDepth=depth+1u|(aaOnly?RW_RT_AA_RADIANCE_ONLY:0u);
#ifdef RW_RT3C2B
            indirect.color=float3(materialCone,0.0f);
#endif
            #ifdef RW_RT3C2B
            if(rwRtOpticalEnabled())rwRtTraceOptical(nextRay,indirect);else
#endif
            TraceRay(Scene,RAY_FLAG_FORCE_OPAQUE,0xff,0,1,0,nextRay,indirect);
            if(categoricalMap && depth==0u)matchedColor=max(0.0f,indirect.color);
            float3 incoming=max(0.0f,indirect.color);
            if(blockerMap && (indirect.rayDepth&RW_RT2_MISS_FLAG)!=0u)
                incoming=0.0f; // no diagnostic marker on an escaped BSDF ray
            if(!blockerMap && !categoricalMap && rwRt6OriginEnv() &&
               (indirect.rayDepth&RW_RT2_MISS_FLAG)!=0u){
                float pLight=rwRt2bEnvironmentPdf(l);
                incoming*=rwRt2PowerWeight(pdf,pLight);
            }
            // S130: the virtual-card term has its own per-emitter MIS weight.
            // Do not apply the HDRI escape MIS weight to this independent term.
            if(rwRt6FinalReference() && rwRt6OriginStudio())
                incoming+=rwRt6FinalStudioBsdf(hit,l,rwRt6UseRobustOrigin()?geomN:shadowOriginNormal,epsilon,pdf,noVisibility);
            float3 energy=incoming*(nl/pdf);
            if(survival<1.0f)energy/=survival; // expected continuation contribution unchanged
            direct+=energy*f;
            if(depth==0u){
                diffuse+=energy*diffF;
                if(specularProposalTest){
                    // The mixed ray is NOT a specular-proposal sample in TEST.
                    // Remove only its specular indirect contribution; replace
                    // it with radiance and hitT sampled by ONE identical VNDF ray.
                    direct-=energy*specF;
                }else specular+=energy*specF;
            }
        }
    }
    if(specularProposalTest && depth<rwRt6MaxDepth()){
        // Dedicated specular-lobe path. The actual physical sampled ray is
        // used for BOTH specular indirect radiance and its first hitT.
        // Diffuse is still estimated by the original mixed proposal.
        const float pCoat=rwRt2bCoatProbability(saturate(coatAmount));
        const int specLobe=rwOpaqueSelectLobe(rwRt2Random(seed^0x5e2d58a1u),0.0f,pCoat,true);
        const float3 specDirection=specLobe==2?
            rwOpaqueCoatDirection(n,v,coatParams,float2(
                rwRt2Random(seed^0x6b4a39cdu),rwRt2Random(seed^0x927b2345u))):
            rwRtOpaqueSample(n,v,rwOpaqueAlpha(roughness),baseSpec.anisotropy,baseSpec.tangent,float2(
                rwRt2Random(seed^0x6b4a39cdu),rwRt2Random(seed^0x927b2345u)));
        const float pdfSpec=rwRt6SpecularProposalPdf(n,v,specDirection,
            roughness,coatAmount,coatParams,baseSpec);
        const float nlSpec=max(0.0f,dot(n,specDirection));
        const bool validSide=!geometryBsdfGate || dot(geomN,specDirection)>1.0e-5f;
        if(rwLightBsdfSupported(pdfSpec,nlSpec,validSide)){
            float fullPdf=0.0f;float3 df,sf;
            rwRt2BsdfSplit(n,v,specDirection,base,metallic,roughness,coatAmount,coatParams,baseSpec,
                fullPdf,df,sf);
            RayDesc specRay;
            specRay.Origin=rwRt6UseRobustOrigin()?rwRt6OffsetPoint(hit,geomN,epsilon):
                hit+shadowOriginNormal*epsilon;
            specRay.Direction=specDirection;
            specRay.TMin=rwRt6UseRobustOrigin()?rwRt6RobustTMin(epsilon):epsilon*0.5f;
            specRay.TMax=1.0e9f;
            dedicatedSpecHitT=rwRt3c2PairedSecondaryHitT(specRay);
            HitPayload reflected;reflected.color=0.0f;reflected.rayDepth=depth+1u;
#ifdef RW_RT3C2B
            reflected.color=float3(materialCone,0.0f);
#endif
            #ifdef RW_RT3C2B
            if(rwRtOpticalEnabled())rwRtTraceOptical(specRay,reflected);else
#endif
            TraceRay(Scene,RAY_FLAG_FORCE_OPAQUE,0xff,0,1,0,specRay,reflected);
            float3 incomingSpec=max(0.0f,reflected.color);
            if(rwRt6OriginEnv() && (reflected.rayDepth&RW_RT2_MISS_FLAG)!=0u)
                incomingSpec*=rwRt2PowerWeight(pdfSpec,
                    rwRt2bEnvironmentPdf(specDirection));
            const float3 specBounce=sf*incomingSpec*(nlSpec/pdfSpec);
            specular+=specBounce;
            direct+=specBounce;
        }
    }
    // S131: two-sided mesh emission, sampled by actual path hits; no NEE competitor yet.
    float3 emissionColor=surf.roughCoat.w>0.5f?asfloat(surf.padding):emissionBase;
#ifdef RW_RT3C2B
#ifdef RW_EXEC_ENABLE_GAS_CONTEXT
    if(surf.roughCoat.z!=0.0f){payload.color=float3(1,0,1);payload.rayDepth=depth;return;}
#else
    if(surf.roughCoat.z>0.0f){emissionColor=rwRtMaterialEmission(materialOwner,materialFootprint,emissionColor);if(any(emissionColor<0.0f)){payload.color=float3(1,0,1);payload.rayDepth=depth;return;}}
#endif
#endif
    if(rwRt6FinalReference())direct+=emissionColor*surf.roughCoat.z;
    // S175: RR consumes physical HDR, not the demodulated NRD signals.
    else if(rwRt6RayReconstruction() && surf.roughCoat.z>0.0f)
        direct+=emissionColor*surf.roughCoat.z;
#ifdef RW_RT3C2B
    // S176: primary emission is never demodulated; secondary hits still return Le.
    else if(rwRt6PrimaryEmissionLane()){
        const float3 emitted=emissionColor*surf.roughCoat.z;
        direct+=emitted;
        if(depth==0u && !aaOnly)rwRt6StorePrimaryEmission(DispatchRaysIndex().xy,emitted);
    }
#endif
    if(depth==0u && !aaOnly){
#ifdef RW_RT3C2B
        if(rwRt6FinalReference()){
            const uint2 pixel=DispatchRaysIndex().xy;
            RW_RT6_CanonicalInstance[pixel]=InstanceID();
            RW_RT6_SampleDiffuse[pixel]=float4(saturate(base),1.0f);
            RW_RT6_SampleGuide[pixel]=float4(n,1.0f);
            payload.color=max(0.0f,direct);
            payload.rayDepth=depth;
            return; // no vendor AOV writes into aliased FINAL means
        }
#endif
        // No BSDF multiplication or remodulation of categorical probe colors.
        if(categoricalMap){direct=matchedColor;diffuse=matchedColor;specular=0.0f;}
        // Diagnostic direct/indirect decompositions are additive BEFORE
        // remodulation, accumulation and display; no tonemapped subtraction.
        if(diagnostic==59u){
            direct=neeDirect;diffuse=neeDiffuse;specular=neeSpecular;
        }else if(diagnostic==60u){
            direct-=neeDirect;diffuse-=neeDiffuse;specular-=neeSpecular;
        }
        const uint2 pixel=DispatchRaysIndex().xy;
        bool motionValid=false;
        float motionDepthDeltaMetres=0.0f;
        float2 mv=0.0f;
        if(rwRt3bQaView()==86u)
            mv=rwRt6InteractiveObjectMotion(hit,InstanceID(),motionValid,
                motionDepthDeltaMetres);
        else
            mv=rwRt3bMotionPixels(hit,motionValid);
        const float viewZ=dot(hit-CameraOrigin.xyz,normalize(CameraForward.xyz));
        // S20E_9: QA000 RELAX and QA105/106/107 consume hit distance paired
        // with their actual BSDF path. Older archived diagnostics still use
        // independent reference probes for reproducibility.
        const uint rt6QaHit=rwRt3bQaView();
        float diffHitT=0.0f;
        float specHitT=0.0f;
        if(rt6QaHit==0u || (rt6QaHit>=54u && rt6QaHit<=82u) || rt6QaHit==84u || rt6QaHit==85u){
            // The same path sample contributes to both BRDF-split radiances.
            // For direct-only or a miss, the secondary hit is undefined (0).
            diffHitT=pathHitT;
            specHitT=rwRt6ProgressiveVndfStudioCandidate()?dedicatedSpecHitT:pathHitT;
        }else if(rt6QaHit==86u){
            diffHitT=pathHitT;
            specHitT=specularProposalTest?dedicatedSpecHitT:pathHitT;
        }else{
            // S20E_12/internal83: independent cosine / VNDF guide directions,
            // one per NRD lobe. The physical mixed BSDF path and RGB estimator
            // are unchanged. This isolates lobe-guide mismatch, but these
            // probes are NOT a physically paired radiance/hitT transport ABI.
            float2 diffRandom=float2(rwRt2Random(seed^0x1284e309u),
                                     rwRt2Random(seed^0xf128af32u));
            float2 specRandom=float2(rwRt2Random(seed^0xae21f671u),
                                     rwRt2Random(seed^0x30ab2291u));
            float3 diffDir=rwRt2CosineHemisphere(n,diffRandom);
            float3 specDir=rwRtOpaqueSample(n,v,rwOpaqueAlpha(roughness),baseSpec.anisotropy,baseSpec.tangent,specRandom);
            diffHitT=rwRt3c2FirstSecondaryHitT(hit,n,diffDir,epsilon);
            specHitT=rwRt3bQaView()==9u?0.0f:
                rwRt3c2FirstSecondaryHitT(hit,n,specDir,epsilon);
        }
#ifdef RW_RT3C2B
        // Physical per-hit values, not packed by NVIDIA; only primary rays write.
        RW_RT6_CanonicalShading[pixel]=float4(n,roughness);
        if(rwRt6RayReconstruction()){
            if(rwBaseSpecNeutral(baseSpec)&&baseSpec.anisotropy==0.0f&&coatParams.anisotropy==0.0f&&rwCoatLayerNeutral(coatAmount,coatParams)){
                RW_RR_PrimaryMaterial[pixel]=float4(base,metallic);
                RW_RR_PrimaryCoat[pixel]=float4(coatAmount,rwCoatRoughness(coatParams),coatParams.f0,0.0f);
            }else{
                float3 guideDiffuse,guideSpec;float guideRough;
                rwRrCanonicalBaseGuides(base,metallic,dot(n,v),roughness,baseSpec,coatAmount,coatParams,guideDiffuse,guideSpec,guideRough);
                RW_RR_PrimaryMaterial[pixel]=float4(guideDiffuse,guideRough);
                RW_RR_PrimaryCoat[pixel]=float4(guideSpec,1.0f);
            }
        }
        RW_RT6_CanonicalGeometry[pixel]=float4(geomN,max(0.0f,viewZ));
        RW_RT6_CanonicalInstance[pixel]=InstanceID();
        RW_RT6_CanonicalHitT[pixel]=float2(diffHitT,rrMirrorHitT>0.0f?rrMirrorHitT:specHitT);
        // The legacy NRD half-float lanes are not RR inputs. Keep their old representable range.
        if(rwRt6RayReconstruction()){diffHitT=min(diffHitT,65504.0f);specHitT=min(specHitT,65504.0f);}
#endif
        // S16 modes 37 and 40: deterministic hitT control, before NRD packing.
        const uint rt6Qa=rwRt3bQaView();
        if(rt6Qa==23u||rt6Qa==26u)specHitT=0.0f;
        // The same NRD_MaterialFactors must be reused at the future back-end
        // AFTER RELAX; these are incoming radiances, NOT exposure-scaled color.
        // RT6-1A: area-light NEE contributes to the same split signals.
        // S168: RAW and admitted RELAX routes use the same candidate layered factors.
        float3 diffFactor,specFactor;
        if((rwRt3bQaView()==56u || RW_RT3B_Control.w==84.25f || rwRt6ConfidenceLane()) && coatAmount>0.0f)
            rwRtLayeredMaterialFactors(n,v,base,metallic,baseSpec,roughness,coatAmount,coatParams,diffFactor,specFactor);
        else rwRtBaseMaterialFactors(n,v,base,metallic,baseSpec,roughness,diffFactor,specFactor);
        #ifdef RW_RT3C2B
        RW_RT3C2B_DiffFactor[pixel]=float4(max(diffFactor,0.02f),1.0f);
        RW_RT3C2B_SpecFactor[pixel]=float4(max(specFactor,0.02f),1.0f);
#endif
        float3 demodDiffuse=categoricalMap?max(0.0f,diffuse):
            max(0.0f,diffuse)/max(diffFactor,0.02f);
        // QA=12 (S10 diagnostic 24): isolate the material demodulation chain.
        // RELAX normally expects demodulated radiance; this mode is NOT a fix.
        float3 demodSpecular=rwRt3bQaView()==12u?max(0.0f,specular):
            max(0.0f,specular)/max(specFactor,0.02f);
        // QA161 forensic and QA163 PFC-3 share their two PRIVATE FP32 means.
        // Partition the same PRIMARY-HIT estimator before NRD/demodulated
        // vendor packing. No secondary Studio light is mislabelled Direct.
        if(rwRt3bQaView()==84u && (frac(RW_RT3B_Control.w)==0.375f ||
           frac(RW_RT3B_Control.w)==0.5f)){
            const uint qa161Index=(uint)CameraOrigin.w;
            const float qa161Weight=rcp(float(qa161Index+1u));
            const float3 studioSample=studioDirectFinal/max(specFactor,0.02f);
            const float3 otherSample=(specular-studioDirectFinal)/max(specFactor,0.02f);
            const float3 oldStudio=qa161Index>0u?RW_RT6_StudioDirectMean[pixel].rgb:0.0f;
            const float3 oldOther=qa161Index>0u?RW_RT6_OtherSpecularMean[pixel].rgb:0.0f;
            RW_RT6_StudioDirectMean[pixel]=float4(
                oldStudio+(studioSample-oldStudio)*qa161Weight,float(qa161Index+1u));
            RW_RT6_OtherSpecularMean[pixel]=float4(
                oldOther+(otherSample-oldOther)*qa161Weight,float(qa161Index+1u));
        }
        // S16 synthetic reference: spatially constant demodulated radiance.
        // The real normal/roughness/viewZ/motion guides remain unchanged.
        if(rt6Qa==26u)demodSpecular=float3(0.5f,0.5f,0.5f);
        // S17 synthetic signals are generated in normalized screen coordinates.
        // Keep real normal/roughness/ViewZ/MV guides and the same RELAX bridge.
        if(rt6Qa==27u||rt6Qa==28u){
            const float2 screen=(float2(DispatchRaysIndex().xy)+0.5f)/
                float2(DispatchRaysDimensions().xy);
            if(rt6Qa==27u){
                // Broad, smooth two-dimensional gradient with no discontinuities.
                const float g=0.12f+0.72f*(0.75f*screen.x+0.25f*screen.y);
                demodSpecular=float3(g,g*0.85f,g*0.7f);
            }else{
                // Analytic smooth vertical reflection lobe (Gaussian in X).
                const float x=(screen.x-0.5f)/0.21f;
                const float lobe=exp(-0.5f*x*x);
                const float lobeRadiance=0.08f+0.8f*lobe;
                demodSpecular=float3(lobeRadiance,lobeRadiance,lobeRadiance);
            }
            specHitT=0.0f;
        }
        // S16 coupled-channel isolation: keep combined RELAX dispatch but
        // remove diffuse radiance from its input in diagnostic QA 25.
        if(rt6Qa==25u)demodDiffuse=0.0f;
#ifdef RW_RT3C2B
        // RC88-S11 diagnostic A/B (25..27): progressive means of demodulated
        // diffuse/specular BEFORE packing for NRD. Only primary hits write these
        // UAVs: each dispatch owns precisely one primary sample per pixel.
        // sampleIndex=0 ignores stale resource contents after scene/camera/QA reset.
        // S16: hitT mean is carried only in specular FP32 alpha for QA 24.
        // Normal, roughness, ViewZ and motion are NOT averaged.
        if(rwRt3bQaView()==13u || (rwRt3bQaView()>=18u && rwRt3bQaView()<=37u) || (rt6Qa>=54u && rt6Qa<=85u)){
            const uint index=(uint)CameraOrigin.w;
            const float weight=rcp(float(index+1u));
            // S19 / QA 37: RELAX must still receive independent per-dispatch samples.
            // Accumulate separate FP32 means only for the eventual hybrid compositor.
            const float3 sampleDiffuse=demodDiffuse;
            const float3 sampleSpecular=demodSpecular;
            const float4 oldDiffuseMean=index>0u?RW_RT6_ProgressiveDiffuseMean[pixel]:0.0f;
            const float3 oldDiffuse=oldDiffuseMean.xyz;
            const float4 oldSpecularMean=index>0u?RW_RT6_ProgressiveSpecularMean[pixel]:0.0f;
            const float3 oldSpecular=oldSpecularMean.xyz;
            const float stableHitT=oldSpecularMean.w+(specHitT-oldSpecularMean.w)*weight;
            // QA139/internal QA82 only: sample-count-normalized hitT means
            // are stored in the ALPHA channels of the existing FP32 means.
            // Zero means no secondary hit in that dispatch; it is INCLUDED in
            // this deliberately nonphysical, diagnostic arithmetic mean.
            const float meanDiffuseHitT=oldDiffuseMean.w+(diffHitT-oldDiffuseMean.w)*weight;
            // S18 QA 34 / view 48: after 128 completed primary samples
            // freeze BOTH demodulated radiances and hitT. Other guides remain
            // live; test requires a stationary camera and quality target >128.
            // sampleIndex 128 is the first frozen NRD dispatch.
            if(rt6Qa==34u && index>=128u){
                demodDiffuse=oldDiffuse;
                demodSpecular=oldSpecular;
                specHitT=oldSpecularMean.w;
            }else{
                demodDiffuse=oldDiffuse+(demodDiffuse-oldDiffuse)*weight;
                demodSpecular=oldSpecular+(demodSpecular-oldSpecular)*weight;
                RW_RT6_ProgressiveDiffuseMean[pixel]=float4(demodDiffuse,
                    rt6Qa==82u?meanDiffuseHitT:1.0f);
                // QA139/internal82: paired hitT arithmetic means; all other
                // recent QA retain their original alpha sample count.
                RW_RT6_ProgressiveSpecularMean[pixel]=float4(demodSpecular,
                    rt6Qa==82u?stableHitT:
                    ((rt6Qa==37u||(rt6Qa>=54u&&rt6Qa<=85u))?float(index+1u):stableHitT));
            }
            if(rt6Qa==37u||(rt6Qa>=54u && rt6Qa<=85u)){
                demodDiffuse=sampleDiffuse;
                demodSpecular=sampleSpecular;
            }
            if(rt6Qa==24u)specHitT=stableHitT; // only S16 view 38
        }
#endif
        // S20D canonical per-dispatch signal. No vendor packing or normalization
        // takes place in raygen/closest-hit. A D3D12 compute adapter owns it.
#ifdef RW_RT3C2B
        if(rt6Qa==86u){
            // TEST 0F-4B1: capture physical direct NEE and paired replay proof
            // in the existing diagnostic means, never replacing NRD's u16/u17.
            // RGB = *current* demodulated direct NEE for next GPU-fenced epoch;
            // A = candidate current-pixel matched gradient, NOT NRD confidence.
            if((RW_RT6_LightReserved.z&0x80000000u)!=0u){
                const float3 nowD=max(0.0f,neeDiffuse)/max(diffFactor,0.02f);
                const float3 nowS=max(0.0f,neeSpecular)/max(specFactor,0.02f);
                float gradientD=-1.0f,gradientS=-1.0f;
                uint reconstructedSeed=0u;
                const bool epochValid=rwRt6PreviousLightingSeed(
                    hit,InstanceID(),PrimitiveIndex(),reconstructedSeed);
                if(epochValid && motionValid &&
                   all(isfinite(mv)) && RW_RT3B_Control.z>0.5f){
                    // Use the SAME jitter and the SAME physical 2x2 footprint
                    // as the accepted 0F-2 reprojection. Select only a
                    // geometrically valid tap with the strongest bilinear weight.
                    // No arbitrary nearest-pixel lookup outside that footprint.
                    const float2 previousPixel=float2(pixel)+0.5f+
                        RW_RT3B_CurrentJitter+mv;
                    const float2 sampleSpace=previousPixel-0.5f;
                    const int2 basePixel=int2(floor(sampleSpace));
                    const float2 fraction=frac(sampleSpace);
                    const int2 extent=int2(DispatchRaysDimensions().xy);
                    const float expectedZ=max(0.0f,viewZ)*0.001f+motionDepthDeltaMetres;
                    float strongestTap=0.0f;
                    int2 selectedTap=int2(-1,-1);
                    [unroll]for(uint tap=0u;tap<4u;++tap){
                        const int2 offset=int2(int(tap&1u),int(tap>>1u));
                        const int2 candidate=basePixel+offset;
                        const float weight=(offset.x==0?1.0f-fraction.x:fraction.x)*
                            (offset.y==0?1.0f-fraction.y:fraction.y);
                        if(weight<=0.0001f || weight<=strongestTap ||
                           !all(candidate>=int2(0,0)) || !all(candidate<extent) ||
                           RW_RT6_IdentityAnchor[candidate]!=InstanceID())continue;
                        const float previousZ=RW_RT6_PreviousViewZ.Load(int3(candidate,0));
                        if(!isfinite(previousZ)||!isfinite(expectedZ)||
                           previousZ<=0.0f||expectedZ<=0.0f||
                           abs(previousZ-expectedZ)>max(0.025f,0.01f*expectedZ))continue;
                        strongestTap=weight;
                        selectedTap=candidate;
                    }
                    if(all(selectedTap>=int2(0,0))){
                        const uint previousSeed=RW_RT6_PreviousNeeSeed.Load(int3(selectedTap,0));
                        if(previousSeed!=0xffffffffu){
                            float3 pairedD,pairedS;
                            rwRt6ReplayPreviousPrimaryNee(hit,n,geomN,v,base,
                                metallic,roughness,coatAmount,coatParams,baseSpec,epsilon,previousSeed,geometryBsdfGate,
                                pairedD,pairedS);
                            const float3 replayD=max(0.0f,pairedD)/max(diffFactor,0.02f);
                            const float3 replayS=max(0.0f,pairedS)/max(specFactor,0.02f);
                            gradientD=rwRt6PairedLogLumaGradient(
                                RW_RT6_PreviousDirectDiffuse.Load(int3(selectedTap,0)).rgb,replayD);
                            gradientS=rwRt6PairedLogLumaGradient(
                                RW_RT6_PreviousDirectSpecular.Load(int3(selectedTap,0)).rgb,replayS);
                            // Valid matched seed AND same previous surface/depth.
                            // The selectedTap is in PREVIOUS space. Do not use
                            // current pixel here; RELAX samples prevUVSMB.
                            uint unused;
                            InterlockedMax(RW_RT6_PreviousGradientDiffuse[selectedTap],
                                rwRt6GradientCode(gradientD),unused);
                            InterlockedMax(RW_RT6_PreviousGradientSpecular[selectedTap],
                                rwRt6GradientCode(gradientS),unused);
                        }
                    }
                }
                RW_RT6_ProgressiveDiffuseMean[pixel]=float4(nowD,gradientD);
                RW_RT6_ProgressiveSpecularMean[pixel]=float4(nowS,gradientS);
                RW_RT6_CurrentNeeSeed[pixel]=seed;
            }else{
                RW_RT6_ProgressiveDiffuseMean[pixel]=float4(demodDiffuse,1.0f);
                RW_RT6_ProgressiveSpecularMean[pixel]=float4(demodSpecular,1.0f);
            }
        }
        RW_RT6_SampleDiffuse[pixel]=float4(demodDiffuse,diffHitT);
        // PFC-3 / QA163: RELAX is given ONLY the OTHER per-dispatch
        // specular estimator, paired with the accepted dedicated-VNDF hitT.
        // Keep demodSpecular, physical FP32 mean, and original total untouched.
        // Subtraction is performed in the integrator BEFORE NRD, not after
        // denoising. Studio AOV was already accumulated above in the same epoch.
        const bool pfc3OtherInput=rt6Qa==84u && frac(RW_RT3B_Control.w)==0.5f;
        const float3 nrdSpecular=pfc3OtherInput?
            max((specular-studioDirectFinal)/max(specFactor,0.02f),0.0f):demodSpecular;
        RW_RT6_SampleSpecular[pixel]=float4(nrdSpecular,specHitT);
#endif
        // S10 diagnostic-only guide A/B: retain GGX shading normal and roughness.
        // Change only NRD guide in QA=11 (diagnostic #23).
        float guideRoughness=rwRt3bQaView()==11u?0.5f:rwAnisoGuideRoughness(roughness,baseSpec.anisotropy);
        // S167: a deterministic single-lobe approximation for the NRD guide only.
        // Canonical physical roughness, paired hitT and BSDF/PDF remain unchanged.
        if((RW_RT3B_Control.w==84.25f || rwRt6ConfidenceLane()) && coatAmount>0.0f)
            guideRoughness=rwRtLayeredGuideRoughness(n,v,base,metallic,baseSpec,roughness,coatAmount,coatParams);
        const float3 nrdGuide=(rt6Qa==40u)?geomN:
            (((rt6Qa==42u || (rt6Qa>=45u && rt6Qa<=47u)) && analyticSide)?analyticGuide:n);
        // Vendor-specific normal packing (including legacy S19L diagnostic
        // face bits) occurs ONLY in the external GPU adapter compute shader.
#ifdef RW_RT3C2B
        RW_RT6_SampleGuide[pixel]=float4(nrdGuide,guideRoughness);
#endif
#ifdef RW_RT3C2B
        // S19G QA75..79: independent unmodified primary-hit ViewZ in the
        // ALPHA of the already existing FP32 ReferenceNormal AOV. This is
        // diagnostic-only: reference normal.xyz remain unchanged except QA78.
        // The same 32-bit scalar is stored in the NRD-bound R32_FLOAT AOV.
        const float rawPolygonViewZ=max(0.0f,viewZ);
        RW_RT6_ReferenceNormal[pixel]=float4(n,roughness);
        if(rt6Qa>=48u && rt6Qa<=52u)
            RW_RT6_ReferenceNormal[pixel]=float4(n,rawPolygonViewZ);
        // QA78 / internal QA51: save the previous-clip homogeneous ray
        // coefficients to existing FP32 debug buffers. No history access:
        // prevClip = clipAtRayOrigin + ViewZ * clipPerUnitViewZ.
        // Compositor reconstructs this using the STORED R32_FLOAT ViewZ.
        if(rt6Qa==51u){
            const float3 rayDir=WorldRayDirection();
            const float along=dot(rayDir,normalize(CameraForward.xyz));
            const float4 clipBase=mul(RW_RT3B_PreviousWorldToClip,
                float4(WorldRayOrigin(),1.0f));
            const float4 clipStep=mul(RW_RT3B_PreviousWorldToClip,
                float4(rayDir/max(along,1.0e-7f),0.0f));
            RW_RT6_ReferenceNormal[pixel]=float4(clipBase.xy,clipBase.w,rawPolygonViewZ);
            RW_RT6_ProgressiveSpecularMean[pixel]=float4(clipStep.xy,clipStep.w,1.0f);
        }
#endif
        // S19F / 72..74: only the NRD input ViewZ changes for valid cylinder
        // sides. 69 remains the exact polygonal-depth analytical-normal control.
        const float physicalViewZ=(rt6Qa>=45u && rt6Qa<=47u && analyticDepthValid)?
            analyticViewZ:max(0.0f,viewZ);
        // QA148: only NRD IN_VIEWZ changes units; canonical physical guides
        // and camera/world geometry remain in project millimetres.
        RW_RT3B_ViewZ[pixel]=physicalViewZ*((rt6Qa==84u || rt6Qa==85u)?0.001f:1.0f);
        if(rt6Qa==86u)RW_RT3B_ViewZ[pixel]=physicalViewZ*0.001f;
        // QA=10 is a diagnostic specular run with all motion guides removed.
        // This leaves light transport and original material inputs unchanged.
        if(rwRt3bQaView()==10u){mv=0.0f;motionValid=false;}
        // XY remains prev-current PIXELS. Z is (prevViewZ-currentViewZ)
        // in METRES for Interactive only. Alpha is private validity, not an NRD guide.
        RW_RT3B_MotionVectors[pixel]=float4(mv,
            motionValid?motionDepthDeltaMetres:0.0f,motionValid?1.0f:0.0f);
        // C0 GPU / view52 QA38: matrix-versus-ray agreement (STATIC camera).
        // Reproject the primary hit through the same previous WorldToClip that
        // NRD motion uses. At stationary camera the previous matrix MUST be
        // equal to the current camera matrix. This probes host projection
        // conventions independently of the raygen camera-basis formula.
        // Camera motion makes this a true nonzero MV: do NOT interpret as error.
        if(rt6Qa==38u){
            const float4 clip=mul(RW_RT3B_PreviousWorldToClip,float4(hit,1.0f));
            const bool clipValid=all(isfinite(clip)) && clip.w>1.0e-6f;
            const float2 oldNdc=clipValid?(clip.xy/clip.w):float2(0.0f,0.0f);
            const float2 projected=(oldNdc*float2(0.5f,-0.5f)+0.5f)*
                float2(DispatchRaysDimensions().xy);
            const float2 expected=float2(pixel)+0.5f;
            const float errorPx=length(projected-expected);
            // R >= 0.1px, G >= 0.01px, B = invalid projection/history.
            Frame[pixel]=float4(saturate(errorPx*10.0f),
                saturate(errorPx*100.0f),
                (!clipValid||!motionValid)?1.0f:0.0f,1.0f);
        }
        // C0 GPU probe, view 53/QA39: actual stored MV magnitude.
        // R=|MV|/0.1px, G=|MV|/1px, B=invalid history indicator.
        // Stationary camera + static geometry should be near black if valid.
        if(rt6Qa==39u){
            const float m=length(mv);
            Frame[pixel]=float4(saturate(m*10.0f),saturate(m),
                motionValid?0.0f:1.0f,1.0f);
        }
        // C1 view58: shading-vs-face angular difference; NRD unchanged.
        if(rt6Qa==41u){
            const float deg=acos(clamp(dot(n,geomN),-1.0f,1.0f))*57.2957795f;
            Frame[pixel]=float4(saturate(deg/30.0f),saturate(deg/5.0f),
                saturate(deg),1.0f);
        }
        // S19E view70: angle between analytical NRD guide and interpolated
        // shading normal on detected cylinder sides (RGB: 1, 5, 15 degrees).
        if(rt6Qa==43u){
            const float degrees=analyticSide?
                acos(clamp(dot(analyticGuide,n),-1.0f,1.0f))*57.2957795f:0.0f;
            Frame[pixel]=float4(saturate(degrees),saturate(degrees/5.0f),
                saturate(degrees/15.0f),1.0f);
        }
        // S19E view71: eligibility mask. White = analytic side, dark red =
        // detected cylinder cap, black = non-cylinder mesh. It detects a
        // missing CPU tag instead of silently misreading view69 as a negative.
        if(rt6Qa==44u){
            Frame[pixel]=float4(analyticSide?1.0f:(cylinderTagged?0.2f:0.0f),
                analyticSide?1.0f:0.0f,analyticSide?1.0f:0.0f,1.0f);
        }
        // S19F view73: analytical vs polygonal depth, relative to polygon Z.
        // R = 1% relative difference, G = 0.1%, B = invalid analytical hit.
        if(rt6Qa==46u){
            const float delta=analyticDepthValid?
                abs(analyticViewZ-viewZ)/max(viewZ,1.0e-4f):0.0f;
            Frame[pixel]=float4(saturate(delta*100.0f),
                saturate(delta*1000.0f),analyticSide&&!analyticDepthValid?1.0f:0.0f,1.0f);
        }
        // S19F view74: WHITE=analytical ViewZ is actually written to NRD;
        // DARK RED=recognized side but analytical depth invalid; BLACK=other.
        if(rt6Qa==47u){
            Frame[pixel]=float4(analyticDepthValid?1.0f:(analyticSide?0.3f:0.0f),
                analyticDepthValid?1.0f:0.0f,analyticDepthValid?1.0f:0.0f,1.0f);
        }
        // Debug preview does NOT read the AOV UAV (no read-after-write hazard).
        // It writes Frame directly from the same values in the primary hit.
        uint qa=rwRt3bQaView();
        if(qa==1u)Frame[pixel]=float4(rwDisplayLinear(demodDiffuse,BeautyLight0.y),1);
        if(qa==2u)Frame[pixel]=float4(rwDisplayLinear(demodSpecular,BeautyLight0.y),1);
        if(qa==8u)Frame[pixel]=float4(rwDisplayLinear(specular,BeautyLight0.y),1);
        if(qa==3u)Frame[pixel]=float4(n*0.5f+0.5f,1);
        if(qa==4u)Frame[pixel]=float4(float3(saturate(viewZ/15.0f),saturate(viewZ/15.0f),saturate(viewZ/15.0f)),1);
        if(qa==6u){float d=saturate(diffHitT/12.0f);Frame[pixel]=float4(d,d,d,1);}
        if(qa==7u){float d=saturate(specHitT/12.0f);Frame[pixel]=float4(d,d,d,1);}
        if(qa==5u)Frame[pixel]=float4(saturate(abs(mv)/16.0f),motionValid?0.2f:0.0f,1);
    }
    payload.color=max(0.0f,direct);
    payload.rayDepth=depth|(aaOnly?RW_RT_AA_RADIANCE_ONLY:0u);
    // Only miss shaders set the RW_RT2_MISS_FLAG high bit.
}

#ifdef RW_EXEC_ENABLE_GAS_CONTEXT
// S236 WB22: engineering-only isolated DXR exports. Never part of the ordinary
// or full GAS transport SBT. Same admitted geometry, root, descriptors and queue.
[shader("raygeneration")]
void RW_GAS_ProbeRayGen(){
    const uint2 pixel=DispatchRaysIndex().xy;
    float2 p=(float2(pixel)+0.5f)/float2(DispatchRaysDimensions().xy)*2.0f-1.0f;
    p.y=-p.y;
    const bool ortho=CameraForward.w>0.5f;
    RayDesc ray;
    ray.Origin=ortho?CameraOrigin.xyz+p.x*CameraRight.xyz+p.y*CameraUp.xyz:CameraOrigin.xyz;
    ray.Direction=ortho?normalize(CameraForward.xyz):normalize(CameraForward.xyz+p.x*CameraRight.xyz+p.y*CameraUp.xyz);
    ray.TMin=0.01f;ray.TMax=1.0e9f;
    HitPayload payload;payload.color=0.0f;payload.rayDepth=0u;
    TraceRay(Scene,RAY_FLAG_FORCE_OPAQUE,0xff,0,1,0,ray,payload);
    LinearHDRAccum[pixel]=float4(payload.color,1.0f);
    Frame[pixel]=float4(rwDisplayLinear(payload.color,BeautyLight0.y),1.0f);
    // Existing RAW107 compose selects the physical mean for unstable coverage.
    // These are synthetic diagnostics, not physical radiance or guide receipts.
    RW_RT6_Coverage[pixel]=float2(0,0);
    RW_RT6_CanonicalInstance[pixel]=0xffffffffu;
    RW_RT3B_ViewZ[pixel]=1000000.0f;
}
[shader("miss")]
void RW_GAS_ProbeMiss(inout HitPayload payload){payload.color=0.0f;}
[shader("closesthit")]
void RW_GAS_ProbeTraversal(inout HitPayload payload,in BuiltInTriangleIntersectionAttributes attributes){
    // Real intersection and instance identity; no GAS or material SRV read.
    payload.color=(InstanceID()&1u)!=0u?float3(0.1f,0.65f,0.2f):float3(0.8f,0.15f,0.1f);
}
[shader("closesthit")]
void RW_GAS_ProbeBank(inout HitPayload payload,in BuiltInTriangleIntersectionAttributes attributes){
    RWBeautySurface surface=BeautySurfaces[InstanceID()];uint owner=InstanceID();
    const float3 bary=float3(1-attributes.barycentrics.x-attributes.barycentrics.y,attributes.barycentrics);
    payload.color=float3(1,0,1);
    if(!rwRtResolveRegional(surface,GeometryIndex(),PrimitiveIndex(),owner)||owner>1u)return;
    const RWGasHit hit=rwGasDxrHit(RW_RT_Gas,InstanceID(),GeometryIndex(),PrimitiveIndex(),owner,bary.x,bary.y,bary.z);
    if(hit.mesh==0xffffffffu)return;
    // The existing QA fixture has selector 0, owner 0 POINT, owner 1 CORNER.
    const RWGasSample gasValue=rwGasSample(RW_RT_Gas,hit.instance,hit.mesh,hit.originalPrimitive,owner,0u,owner,0u,bary.x,bary.y,bary.z);
    if(gasValue.status==RW_GAS_ACTIVE)payload.color=float3(gasValue.x,gasValue.y,gasValue.z);
}
[shader("closesthit")]
void RW_GAS_ProbeVm(inout HitPayload payload,in BuiltInTriangleIntersectionAttributes attributes){
    RWBeautySurface surface=BeautySurfaces[InstanceID()];uint owner=InstanceID();
    const uint geometryNormalStart=surface.normalStart;
    const float3 bary=float3(1-attributes.barycentrics.x-attributes.barycentrics.y,attributes.barycentrics);
    payload.color=float3(1,0,1);
    if(!rwRtResolveRegional(surface,GeometryIndex(),PrimitiveIndex(),owner)||!rwHitCornerAddressValid(geometryNormalStart,PrimitiveIndex())||!rwHitBaryValid(bary.x,bary.y,bary.z))return;
    const uint corner=geometryNormalStart+3u*PrimitiveIndex();
    const float3 geom=normalize(float3(BeautyNormals[corner].w,BeautyNormals[corner+1u].w,BeautyNormals[corner+2u].w));
    const RW_RT_MaterialFootprint f=rwRtMaterialFootprint(owner,0u,geom,corner,bary,rwRtMaterialCone(0u,float2(0,0)));
    float4 value;
    if(f.gasHit.mesh!=0xffffffffu&&rwIndexedOwnerStatus(owner)==RW_INDEX_OWNER_ACTIVE&&rwRtIndexedEvaluate(owner,1u,f,value)&&value.w==0.0f&&all(isfinite(value)))payload.color=value.rgb;
}
[shader("closesthit")]
void RW_GAS_ProbeBatch(inout HitPayload payload,in BuiltInTriangleIntersectionAttributes attributes){
    RWBeautySurface surface=BeautySurfaces[InstanceID()];uint owner=InstanceID();
    const uint geometryNormalStart=surface.normalStart;
    const float3 bary=float3(1-attributes.barycentrics.x-attributes.barycentrics.y,attributes.barycentrics);
    payload.color=float3(1,0,1);
    if(!rwRtResolveRegional(surface,GeometryIndex(),PrimitiveIndex(),owner)||!rwHitCornerAddressValid(geometryNormalStart,PrimitiveIndex())||!rwHitBaryValid(bary.x,bary.y,bary.z))return;
    const uint corner=geometryNormalStart+3u*PrimitiveIndex();
    const float3 geom=normalize(float3(BeautyNormals[corner].w,BeautyNormals[corner+1u].w,BeautyNormals[corner+2u].w));
    const RW_RT_MaterialFootprint f=rwRtMaterialFootprint(owner,0u,geom,corner,bary,rwRtMaterialCone(0u,float2(0,0)));
    if(f.gasHit.mesh==0xffffffffu||rwIndexedOwnerStatus(owner)!=RW_INDEX_OWNER_ACTIVE)return;
    float3 base=0.0f;float metal=0.0f,rough=1.0f,coatWeight=0.0f;
    float4 baseWeight,baseAniso,coatAniso;RW_OpaqueBaseSpec bs;RW_OpaqueCoat coat;
    if(!rwRtGasResolveMaterial(owner,f,true,base,metal,rough,coatWeight,baseWeight,bs,coat,baseAniso,coatAniso)||
       !rwAnisoValid(baseAniso)||!rwAnisoValid(coatAniso)||coatWeight<=0.0f)return;
    // Diagnostic witness only: make all resolved channels observable without
    // invoking BRDF or recursive transport. Active Coat is required here.
    const float factor=0.5f+0.5f*saturate((metal+rough+bs.weight+bs.dielectricF0+bs.diffuseRoughness+
        dot(bs.color,float3(0.333333f,0.333333f,0.333333f))+baseAniso.x+coatWeight+coat.f0+coat.roughness+
        dot(coat.color,float3(0.333333f,0.333333f,0.333333f))+coat.darkening+coatAniso.x)/13.0f);
    payload.color=rwIndexedWeightedBase(base,baseWeight)*factor;
}
// Numeric QA only: FP32 hit witnesses, never selected for production transport.
[shader("raygeneration")]
void RW_GAS_NumericRayGen(){
    const uint2 pixel=DispatchRaysIndex().xy;
    float2 p=(float2(pixel)+0.5f)/float2(DispatchRaysDimensions().xy)*2.0f-1.0f;p.y=-p.y;
    const bool ortho=CameraForward.w>0.5f;
    RayDesc ray;ray.Origin=ortho?CameraOrigin.xyz+p.x*CameraRight.xyz+p.y*CameraUp.xyz:CameraOrigin.xyz;
    ray.Direction=ortho?normalize(CameraForward.xyz):normalize(CameraForward.xyz+p.x*CameraRight.xyz+p.y*CameraUp.xyz);
    ray.TMin=0.01f;ray.TMax=1.0e9f;
    HitPayload payload;payload.color=0.0f;payload.rayDepth=0u;
    TraceRay(Scene,RAY_FLAG_FORCE_OPAQUE,0xff,0,1,0,ray,payload);
    LinearHDRAccum[pixel]=float4(payload.color,asfloat(payload.rayDepth));
    Frame[pixel]=float4(saturate(payload.color),1.0f);
    RW_RT6_Coverage[pixel]=float2(0,0);RW_RT6_CanonicalInstance[pixel]=0xffffffffu;RW_RT3B_ViewZ[pixel]=1000000.0f;
}
void rwGasNumericHit(inout HitPayload payload,in BuiltInTriangleIntersectionAttributes attributes,uint channel){
    payload.color=float3(-99,-99,-99);payload.rayDepth=asuint(-99.0f);
    RWBeautySurface surface=BeautySurfaces[InstanceID()];uint owner=InstanceID();
    const uint start=surface.normalStart;
    const float3 bary=float3(1-attributes.barycentrics.x-attributes.barycentrics.y,attributes.barycentrics);
    if(!rwRtResolveRegional(surface,GeometryIndex(),PrimitiveIndex(),owner)||!rwHitCornerAddressValid(start,PrimitiveIndex())||!rwHitBaryValid(bary.x,bary.y,bary.z))return;
    const uint corner=start+3u*PrimitiveIndex();
    const float3 localGeom=normalize(float3(BeautyNormals[corner].w,BeautyNormals[corner+1u].w,BeautyNormals[corner+2u].w));
    const RW_RT_MaterialFootprint f=rwRtMaterialFootprint(owner,0u,localGeom,corner,bary,rwRtMaterialCone(0u,float2(0,0)));
    if(f.gasHit.mesh==0xffffffffu||rwIndexedOwnerStatus(owner)!=RW_INDEX_OWNER_ACTIVE)return;
    if(channel==0u){payload.color=float3(float(owner+1u),f.uvMetric);payload.rayDepth=asuint(float(InstanceID()+1u));return;}
    if(channel==1u){float4 value;if(!rwRtIndexedEvaluate(owner,1u,f,value)||value.w!=0.0f||!all(isfinite(value)))return;payload.color=value.rgb;payload.rayDepth=asuint(float(InstanceID()+1u));return;}
    const float3 localN=normalize(BeautyNormals[corner].xyz*bary.x+BeautyNormals[corner+1u].xyz*bary.y+BeautyNormals[corner+2u].xyz*bary.z);
    float3 n=normalize(mul(localN,(float3x3)WorldToObject3x4()));
    float3 geomN=normalize(mul(localGeom,(float3x3)WorldToObject3x4()));
    const float3 v=normalize(-WorldRayDirection());if(dot(n,v)<0)n=-n;if(dot(geomN,v)<0)geomN=-geomN;
    if(f.authoredSign==0.0f)return;if(dot(n,geomN)<=1.0e-5f)n=geomN;
    if(channel>=5u){
        float3 resolvedN,resolvedT;
        const float3 contextT=mul((float3x3)ObjectToWorld3x4(),f.shadingTangent);
        bool ok=false;
        if(channel==5u||channel==7u)ok=rwIndexedIndependentBaseFrame(owner,n,contextT,geomN,v,resolvedN,resolvedT);
        else if(channel==6u||channel==8u)ok=rwIndexedIndependentCoatFrame(owner,n,contextT,geomN,v,resolvedN,resolvedT);
        if(!ok)return;
        payload.color=channel<7u?resolvedN:resolvedT;payload.rayDepth=asuint(float(owner+1u));return;
    }
    RW_MaterialContextFrame frame;
    if(!rwMaterialWorldFrame(n,mul((float3x3)ObjectToWorld3x4(),f.shadingTangent),mul((float3x3)ObjectToWorld3x4(),f.authoredSign*cross(localN,f.shadingTangent)),frame))return;
    payload.color=channel==2u?frame.normal:channel==3u?frame.tangent:frame.bitangent;
    payload.rayDepth=asuint(dot(cross(frame.normal,frame.tangent),frame.bitangent)<0.0f?-1.0f:1.0f);
}
[shader("closesthit")]
void RW_GAS_NumericOwnerUv(inout HitPayload payload,in BuiltInTriangleIntersectionAttributes attributes){rwGasNumericHit(payload,attributes,0u);}
[shader("closesthit")]
void RW_GAS_NumericAttribute(inout HitPayload payload,in BuiltInTriangleIntersectionAttributes attributes){rwGasNumericHit(payload,attributes,1u);}
[shader("closesthit")]
void RW_GAS_NumericNormal(inout HitPayload payload,in BuiltInTriangleIntersectionAttributes attributes){rwGasNumericHit(payload,attributes,2u);}
[shader("closesthit")]
void RW_GAS_NumericTangent(inout HitPayload payload,in BuiltInTriangleIntersectionAttributes attributes){rwGasNumericHit(payload,attributes,3u);}
[shader("closesthit")]
void RW_GAS_NumericBitangent(inout HitPayload payload,in BuiltInTriangleIntersectionAttributes attributes){rwGasNumericHit(payload,attributes,4u);}
// WB28 engineering-only two actual sequential TraceRay calls. First CHS
// returns geometric normal and hit distance, not a fabricated second hit.
// This diagnostic is not the production BSDF or the raster Reflection pass.
static const uint RW_GAS_SECONDARY_FIRST=0x7f800001u;
[shader("raygeneration")]
void RW_GAS_SecondaryRayGen(){
    const uint2 pixel=DispatchRaysIndex().xy;
    float2 p=(float2(pixel)+0.5f)/float2(DispatchRaysDimensions().xy)*2.0f-1.0f;p.y=-p.y;
    RayDesc ray;ray.Origin=CameraOrigin.xyz+p.x*CameraRight.xyz+p.y*CameraUp.xyz;
    ray.Direction=normalize(CameraForward.xyz);ray.TMin=0.01f;ray.TMax=1.0e9f;
    HitPayload first;first.color=0.0f;first.rayDepth=RW_GAS_SECONDARY_FIRST;
    TraceRay(Scene,RAY_FLAG_FORCE_OPAQUE,0xff,0,1,0,ray,first);
    HitPayload result;result.color=0.0f;result.rayDepth=0u;
    if(first.rayDepth!=RW_GAS_SECONDARY_FIRST){
        const float distance=asfloat(first.rayDepth);
        if(CameraForward.w<=0.5f||!isfinite(distance)||distance<=0.0f||!rwHitDirectionValid(first.color)){
            result.color=-99.0f;result.rayDepth=asuint(-99.0f);
        }else{
            const float3 hitPoint=ray.Origin+distance*ray.Direction;
            ray.Direction=normalize(reflect(ray.Direction,first.color));
            ray.Origin=hitPoint+0.002f*ray.Direction;ray.TMin=0.002f;
            TraceRay(Scene,RAY_FLAG_FORCE_OPAQUE,0xff,0,1,0,ray,result);
        }
    }
    LinearHDRAccum[pixel]=float4(result.color,asfloat(result.rayDepth));
    Frame[pixel]=float4(saturate(result.color),1.0f);
    RW_RT6_Coverage[pixel]=float2(0,0);RW_RT6_CanonicalInstance[pixel]=0xffffffffu;RW_RT3B_ViewZ[pixel]=1000000.0f;
}
void rwGasSecondaryHit(inout HitPayload payload,in BuiltInTriangleIntersectionAttributes attributes,uint channel){
    if(payload.rayDepth!=RW_GAS_SECONDARY_FIRST){
        if(InstanceID()==1u){rwGasNumericHit(payload,attributes,channel);return;}
        payload.color=-99.0f;payload.rayDepth=asuint(-99.0f);return;
    }
    payload.color=-99.0f;payload.rayDepth=asuint(-99.0f);
    if(InstanceID()!=0u)return;
    RWBeautySurface surface=BeautySurfaces[InstanceID()];uint owner=InstanceID();
    const uint start=surface.normalStart;
    const float3 bary=float3(1-attributes.barycentrics.x-attributes.barycentrics.y,attributes.barycentrics);
    if(!rwRtResolveRegional(surface,GeometryIndex(),PrimitiveIndex(),owner)||!rwHitCornerAddressValid(start,PrimitiveIndex())||!rwHitBaryValid(bary.x,bary.y,bary.z))return;
    const RWGasHit hit=rwGasDxrHit(RW_RT_Gas,InstanceID(),GeometryIndex(),PrimitiveIndex(),owner,bary.x,bary.y,bary.z);
    if(hit.mesh==0xffffffffu||rwIndexedOwnerStatus(owner)!=RW_INDEX_OWNER_ACTIVE)return;
    const uint corner=start+3u*PrimitiveIndex();
    const float3 localGeom=float3(BeautyNormals[corner].w,BeautyNormals[corner+1u].w,BeautyNormals[corner+2u].w);
    const float3 geom=mul(localGeom,(float3x3)WorldToObject3x4());
    if(!rwHitDirectionValid(geom))return;
    payload.color=normalize(geom);payload.rayDepth=asuint(RayTCurrent());
}
[shader("closesthit")]
void RW_GAS_SecondaryOwnerUv(inout HitPayload payload,in BuiltInTriangleIntersectionAttributes attributes){rwGasSecondaryHit(payload,attributes,0u);}
[shader("closesthit")]
void RW_GAS_SecondaryAttribute(inout HitPayload payload,in BuiltInTriangleIntersectionAttributes attributes){rwGasSecondaryHit(payload,attributes,1u);}
[shader("closesthit")]
void RW_GAS_SecondaryNormal(inout HitPayload payload,in BuiltInTriangleIntersectionAttributes attributes){rwGasSecondaryHit(payload,attributes,2u);}
[shader("closesthit")]
void RW_GAS_SecondaryTangent(inout HitPayload payload,in BuiltInTriangleIntersectionAttributes attributes){rwGasSecondaryHit(payload,attributes,3u);}
[shader("closesthit")]
void RW_GAS_SecondaryBitangent(inout HitPayload payload,in BuiltInTriangleIntersectionAttributes attributes){rwGasSecondaryHit(payload,attributes,4u);}
[shader("closesthit")]
void RW_GAS_SecondaryBaseNormal(inout HitPayload payload,in BuiltInTriangleIntersectionAttributes attributes){rwGasSecondaryHit(payload,attributes,5u);}
[shader("closesthit")]
void RW_GAS_SecondaryCoatNormal(inout HitPayload payload,in BuiltInTriangleIntersectionAttributes attributes){rwGasSecondaryHit(payload,attributes,6u);}
[shader("closesthit")]
void RW_GAS_SecondaryBaseTangent(inout HitPayload payload,in BuiltInTriangleIntersectionAttributes attributes){rwGasSecondaryHit(payload,attributes,7u);}
[shader("closesthit")]
void RW_GAS_SecondaryCoatTangent(inout HitPayload payload,in BuiltInTriangleIntersectionAttributes attributes){rwGasSecondaryHit(payload,attributes,8u);}

#endif
