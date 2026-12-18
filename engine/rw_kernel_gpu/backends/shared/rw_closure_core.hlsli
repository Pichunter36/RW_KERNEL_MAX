#ifndef RW_CLOSURE_CORE_INCLUDED
#define RW_CLOSURE_CORE_INCLUDED
// S203: internal closure measures, not authored property algebra. All weights
// are admitted unit values. A delta mass is never a solid-angle PDF.
#include "rw_dielectric_core.hlsli"
#ifdef __cplusplus
#define RW_CLOSURE_INLINE inline
#define RW_CLOSURE_UINT std::uint32_t
#else
#define RW_CLOSURE_INLINE
#define RW_CLOSURE_UINT uint
#endif
// S212: one selected surface event, conditional on the upstream branch.
// Distinct units: solid-angle density and discrete directional mass.
// This is NOT a marginal whole-closure PDF and is never fed to global MIS.
struct RW_ClosureEventMeasure {float solidAnglePdf;float deltaMass;};
RW_CLOSURE_INLINE RW_ClosureEventMeasure rwClosureEventMeasure(bool delta,float eventMass,float conditionalPdf){
    RW_ClosureEventMeasure r;r.solidAnglePdf=0.0f;r.deltaMass=0.0f;
    if(!(eventMass>0.0f&&eventMass<=1.0f))return r;
    r.solidAnglePdf=delta?0.0f:eventMass*conditionalPdf;
    r.deltaMass=delta?eventMass:0.0f;return r;
}
RW_CLOSURE_INLINE bool rwClosureEventValid(RW_ClosureEventMeasure r){
#ifdef __cplusplus
    return std::isfinite(r.solidAnglePdf)&&std::isfinite(r.deltaMass)&&
#else
    return isfinite(r.solidAnglePdf)&&isfinite(r.deltaMass)&&
#endif
        ((r.solidAnglePdf>0.0f&&r.deltaMass==0.0f)||(r.solidAnglePdf==0.0f&&r.deltaMass>0.0f&&r.deltaMass<=1.0f));
}
// Compose upstream sampled branch mass without changing the measure kind.
// A selected-branch joint density is not the marginal mixture PDF.
RW_CLOSURE_INLINE RW_ClosureEventMeasure rwClosureJointMeasure(RW_ClosureEventMeasure r,float branchMass){
    if(!(branchMass>0.0f&&branchMass<=1.0f))return rwClosureEventMeasure(true,0.0f,0.0f);
    r.solidAnglePdf*=branchMass;r.deltaMass*=branchMass;return r;
}
// Exact LIFO boundary identity is independent of selected bulk medium.
RW_CLOSURE_INLINE bool rwClosureBoundaryMatches(RW_CLOSURE_UINT instance,RW_CLOSURE_UINT row,RW_CLOSURE_UINT topInstance,RW_CLOSURE_UINT topRow){return instance==topInstance&&row==topRow;}
// Convex combination on one common measure. Exact endpoints require only
// the selected value; never interpolate IORs or material descriptors here.
RW_CLOSURE_INLINE float rwClosureMixScalar(float a,float b,float w){
    if(w==0.0f)return a;
    if(w==1.0f)return b;
    return (1.0f-w)*a+w*b;
}
struct RW_ClosureSubstrateMass {float metal;float transmission;float subsurface;float diffuse;};
RW_CLOSURE_INLINE RW_ClosureSubstrateMass rwClosureSubstrateMasses(float m,float t,float s){
    RW_ClosureSubstrateMass r;
    const float dielectric=1.0f-m,remaining=dielectric*(1.0f-t);
    r.metal=m;r.transmission=dielectric*t;r.subsurface=remaining*s;r.diffuse=remaining*(1.0f-s);
    return r;
}
// Branch IDs: 0 metal, 1 transmission, 2 subsurface, 3 diffuse.
// Independent conditional variates preserve the existing RAW107 sequence.
// Joint proposal is the product along the traversed decision tree, not the
// physical branch weight, and its correction is applied only at the hit.
struct RW_ClosureSubstratePick {RW_CLOSURE_UINT branch;float mass;float correction;};
RW_CLOSURE_INLINE RW_ClosureSubstratePick rwClosurePickSubstrate(float m,float t,float s,RW_CLOSURE_UINT metalBits,RW_CLOSURE_UINT transmissionBits,RW_CLOSURE_UINT subsurfaceBits){
    RW_ClosureSubstratePick r;
    const RW_DielProposal a=rwDielPick(m,metalBits);
    r.mass=a.mass;r.correction=a.correction;r.branch=0u;
    if(a.picked)return r;
    const RW_DielProposal b=rwDielPick(t,transmissionBits);
    r.mass*=b.mass;r.correction*=b.correction;r.branch=1u;
    if(b.picked)return r;
    const RW_DielProposal c=rwDielPick(s,subsurfaceBits);
    r.mass*=c.mass;r.correction*=c.correction;r.branch=c.picked?2u:3u;
    return r;
}
// Smooth lossless interface hemispherical transmission under a cosine measure.
// The denser-to-rarer integral follows reciprocity, avoiding integration
// across the critical angle. Retains the existing 16-node quadrature.
RW_CLOSURE_INLINE float rwClosureDiffuseAverageT(float ei,float et){
    if(ei==et)return 1.0f;
    const float nodes[8]={0.0052995325f,0.0277124885f,0.0671843988f,0.1222977958f,0.1910618778f,0.2709916112f,0.3591982246f,0.4524937451f};
    const float weights[8]={0.0135762297f,0.0311267620f,0.0475792558f,0.0623144856f,0.0747979944f,0.0845782597f,0.0913017075f,0.0947253052f};
    const float a=ei<et?ei:et,b=ei<et?et:ei;
    float sum=0.0f;
#ifndef __cplusplus
    [unroll]
#endif
    for(RW_CLOSURE_UINT j=0u;j<8u;++j){
        const float c=nodes[j],d=1.0f-c;
        const float tc=1.0f-rwDielInterface(c,a,b).reflectance,td=1.0f-rwDielInterface(d,a,b).reflectance;
        sum+=2.0f*weights[j]*(c*tc+d*td);
    }
    const float eta=et/ei;
    return sum*(eta<1.0f?eta*eta:1.0f);
}
// Exact geometric series for the admitted smooth lossless coat over a
// Lambertian substrate. Denominator is (1-rho)+rho*T, not 1-rho*(1-T).
// This avoids cancellation at high albedo/low escape. Zero escape is a
// trapped/no-return limit, not a division by an artificial epsilon.
RW_CLOSURE_INLINE float rwClosureLayerEscape(float rho,float escape){
    if(rho<=0.0f||escape<=0.0f)return 0.0f;
    if(rho>=1.0f)return 1.0f;
    return rho*escape/((1.0f-rho)+rho*escape);
}
#undef RW_CLOSURE_INLINE
#undef RW_CLOSURE_UINT
#endif
