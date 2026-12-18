// RW_KERNEL_GPU S20D: GPU-only NRD adapter. One stage AFTER path tracing.
// Vendor SDK is confined to this adapter and the independently loaded bridge.
// The path tracer emits no RELAX/REBLUR/normal-encoding vendor packets.
#include "NRD.hlsli"
#include "rw_rt_s19l_dual_normal.hlsli"
RWTexture2D<float4> PackedDiffuse : register(u0);
RWTexture2D<float4> PackedSpecular : register(u1);
RWTexture2D<float4> PackedNormal : register(u2);
Texture2D<float4> SampleDiffuse : register(t0); // FP32 radiance + unnormalized hitT (mm)
Texture2D<float4> SampleSpecular : register(t1);
Texture2D<float4> SampleGuide : register(t2);   // world-space normal and roughness
Texture2D<float4> Geometry : register(t3);      // faceN and linear viewZ (mm)
Texture2D<float4> Shading : register(t4);
Texture2D<uint> Instance : register(t5);
Texture2D<float4> DiffuseMean : register(t6); // QA105/108 progressive means
Texture2D<float4> SpecularMean : register(t7);
cbuffer AdapterFrame : register(b0) {
    uint Width; uint Height; uint Mode; uint DiagnosticQa; // 0 RELAX, 1 REBLUR
};
[numthreads(8,8,1)]
void main(uint3 tid:SV_DispatchThreadID){
    const uint2 p=tid.xy;
    if(p.x>=Width||p.y>=Height)return;
    if(Instance.Load(int3(p,0))==0xffffffffu){
        PackedDiffuse[p]=0.0f;PackedSpecular[p]=0.0f;PackedNormal[p]=0.0f;
        return;
    }
    float4 d=SampleDiffuse.Load(int3(p,0));
    float4 s=SampleSpecular.Load(int3(p,0));
    // S20F71 REBLUR: QA105 uses CURRENT radiance with CURRENT paired
    // hitT. Feeding an accumulating mean with current hitT makes temporal
    // NRD history statistically incoherent. QA108 retains the old mean-input
    // reference internally; archived QA133 is another current-sample control.
    if(DiagnosticQa==0u || DiagnosticQa==157u || DiagnosticQa==108u ||
       ((DiagnosticQa>=134u && DiagnosticQa<=145u) || DiagnosticQa==147u || (DiagnosticQa>=148u && DiagnosticQa<=152u))){
        d.xyz=DiffuseMean.Load(int3(p,0)).xyz;
        s.xyz=SpecularMean.Load(int3(p,0)).xyz;
    }
    if(DiagnosticQa==162u){ // QA0-identical accumulated RGB, current paired hitT
        d.xyz=DiffuseMean.Load(int3(p,0)).xyz;
        s.xyz=SpecularMean.Load(int3(p,0)).xyz;
    }
    // QA158/159 deliberately SKIP the FP32 means above: current diffuse/specular
    // RGB and alpha hitT come from the same dispatch, paired with the
    // QA157 VNDF raygen. 0P3 A/B: NRD owns temporal reconstruction.
    // QA146 intentionally uses the CURRENT per-dispatch sample to give NRD
    // sole temporal ownership. It is an A/B versus double-history QA141,
    // with identical spatial and history-length settings (cap 8).
    // QA139 only: alpha of each progressive mean holds the exact epoch's
    // arithmetic mean of per-dispatch paired hit distances (including zeros).
    // Do not average hitT for QA134/137/138, and do not change REBLUR.
    if(DiagnosticQa==139u){
        d.w=DiffuseMean.Load(int3(p,0)).w;
        s.w=SpecularMean.Load(int3(p,0)).w;
    }
    const float4 guide=SampleGuide.Load(int3(p,0));
    const float4 geometry=Geometry.Load(int3(p,0));
    const float roughness=saturate(guide.w);
    if(Mode==1u){
        // S169: QA105 (QA84.25 raygen) and QA165..170 REBLUR (QA86)
        // publish metric ViewZ; convert canonical mm geometry and paired hitT.
        // Archived QA108/109/133 retain their historical mm packet.
        const bool metricReblur=(DiagnosticQa==105u || (DiagnosticQa>=165u && DiagnosticQa<=168u) || (DiagnosticQa==170u || DiagnosticQa==172u || DiagnosticQa==174u));
        const float unit=metricReblur?0.001f:1.0f;
        const float3 params=float3(metricReblur?3.0f:3000.0f,0.1f,20.0f);
        const float dh=REBLUR_FrontEnd_GetNormHitDist(max(d.w,0.0f)*unit,
            max(geometry.w,0.0f)*unit,params,roughness);
        const float sh=REBLUR_FrontEnd_GetNormHitDist(max(s.w,0.0f)*unit,
            max(geometry.w,0.0f)*unit,params,roughness);
        PackedDiffuse[p]=REBLUR_FrontEnd_PackRadianceAndNormHitDist(d.xyz,dh,true);
        PackedSpecular[p]=REBLUR_FrontEnd_PackRadianceAndNormHitDist(s.xyz,sh,true);
    }else{
        // S20E14: coherently present spatial RELAX inputs in metres, not mm.
        // No change to RGB/sampling, NRD history or render-world geometry.
        const float hitScale=(DiagnosticQa==0u || DiagnosticQa==148u || DiagnosticQa==152u || DiagnosticQa==157u || DiagnosticQa==158u || DiagnosticQa==159u || DiagnosticQa==160u || DiagnosticQa==161u || DiagnosticQa==163u)?0.001f:1.0f;
        if(DiagnosticQa==162u){
            PackedDiffuse[p]=RELAX_FrontEnd_PackRadianceAndHitDist(d.xyz,d.w*0.001f,true);
            PackedSpecular[p]=RELAX_FrontEnd_PackRadianceAndHitDist(s.xyz,s.w*0.001f,true);
        }else if(DiagnosticQa==153u || DiagnosticQa==156u){
            // Private 1-SPP/frame pack: current sample and metric distance.
            PackedDiffuse[p]=RELAX_FrontEnd_PackRadianceAndHitDist(d.xyz,d.w*0.001f,true);
            PackedSpecular[p]=RELAX_FrontEnd_PackRadianceAndHitDist(s.xyz,s.w*0.001f,true);
        }else{
            PackedDiffuse[p]=RELAX_FrontEnd_PackRadianceAndHitDist(d.xyz,d.w*hitScale,true);
            PackedSpecular[p]=RELAX_FrontEnd_PackRadianceAndHitDist(s.xyz,s.w*hitScale,true);
        }
    }
    float4 n=NRD_FrontEnd_PackNormalAndRoughness(guide.xyz,roughness,0.0f);
    // Historical QA97..104 face-plane diagnostics, not a production encoding.
    if(DiagnosticQa>=97u && DiagnosticQa<=104u)
        n=rwS19LPackDualNormal(n,geometry.xyz);
    PackedNormal[p]=n;
}
