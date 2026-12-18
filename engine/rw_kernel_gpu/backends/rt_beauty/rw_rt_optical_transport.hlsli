// S117 optical RAW107 lane. No new renderer, ray payload or root SRV.
// Header owner metadata refers to a private 48-byte t1 row; ordinary V2 has no optical rows.
#include "../shared/rw_dielectric_core.hlsli"
#include "../shared/rw_advanced_optics_core.hlsli"
#include "../shared/rw_closure_core.hlsli"
#include "../shared/rw_optical_event_wire.hlsli"
#ifdef RW_EXEC_ENABLE_GAS_CONTEXT
bool rwRtOpticalEnabled(){return false;}
#else
bool rwRtOpticalEnabled(){return RW_RT3B_Control.w==56.125f;}
#endif
bool rwOpticalOwner(uint instance,uint geometry,uint primitive,out RWBeautySurface profile,out uint row){
    RWBeautySurface surface=BeautySurfaces[instance];row=0u;profile=(RWBeautySurface)0;
    if(surface.roughCoat.w!=-1.0f)return true;
    uint owner=instance;
    if(!rwRtResolveRegional(surface,geometry,primitive,owner))return false;
    row=surface.normalStart;
    if(row!=0u){
        profile=BeautySurfaces[row];
        RW_IndexedSource source;
        if(rwIndexedResolve(owner,35u,source)){
            if(source.kind!=1u||source.tag!=1u)return false;
            if(!rwIndexedOrdinaryValue(35u,source.kind,source.uniformValue,false))return false;
            profile.roughCoat.y=source.uniformValue.x;
        }
    }
    return true;
}
// Hash is keyed by the actual ray and primitive rather than candidate order.
// Coverage and interface choice use independent salts; repeated rays remain paired.
uint rwOpticalSeed(float3 o,float3 d,uint instance,uint primitive,uint salt){
    uint2 pix=DispatchRaysIndex().xy;
    uint s=rwHash(pix.x^rwHash(pix.y)^rwHash((uint)CameraOrigin.w)^salt);
    s=rwHash(s^asuint(o.x)^rwHash(asuint(o.y))^rwHash(asuint(o.z)));
    s=rwHash(s^asuint(d.x)^rwHash(asuint(d.y))^rwHash(asuint(d.z)));
    return rwHash(s^rwHash(instance)^rwHash(primitive));
}
float rwOpticalRandom(uint seed){return float(rwHash(seed)&0x007fffffu)*(1.0f/8388608.0f);}
float rwOpticalFresnel(float c,float ei,float et,out float ct){
    const RW_DielInterface r=rwDielInterface(saturate(c),ei,et);
    ct=r.cosineT;return r.reflectance;
}
// E_T = integral_hemisphere (1-F) cos(theta)/pi. For incidence from
// the denser medium, reciprocity maps the escape cone to [0,1] with eta^2.
// Integrate from low to high IOR to avoid the critical-angle singularity.
float rwOpticalDiffuseAverageT(float ei,float et){
    return rwClosureDiffuseAverageT(ei,et);
}
// All interior probabilities have nonzero integer proposal mass on both
// branches, even sub-ULP authored weights. Correct the discrete proposal.
bool rwOpticalMixPick(float target,uint seed,inout float correction,inout float branchMass){
    const RW_DielProposal p=rwDielPick(target,rwHash(seed));
    correction*=p.correction;branchMass*=p.mass;return p.picked;
}
float3 rwOpticalOutward(uint instance,uint primitive){
    uint corner=BeautySurfaces[instance].normalStart+primitive*3u;
    float3 local=float3(BeautyNormals[corner].w,BeautyNormals[corner+1u].w,BeautyNormals[corner+2u].w);
    return normalize(mul(local,(float3x3)WorldToObject3x4()));
}
[shader("anyhit")]
void RW_RT_AnyHit(inout HitPayload payload,in BuiltInTriangleIntersectionAttributes attributes){
    if(!rwRtOpticalEnabled())return;
    RWBeautySurface p;uint row;
    if(!rwOpticalOwner(InstanceID(),GeometryIndex(),PrimitiveIndex(),p,row)||row==0u)return;
    const bool shadow=(payload.rayDepth&RW_OPT_SHADOW)!=0u;
    uint key=rwOpticalSeed(WorldRayOrigin(),WorldRayDirection(),InstanceID(),PrimitiveIndex(),shadow?0x78a14639u:0x5c217abeu);
    // Include geometry ordinal: primitive IDs are local to BLAS geometry.
    key=rwHash(key^rwHash(GeometryIndex()));
    // Half-open integer variate: zero opacity never hits, one always hits.
    if(!rwDielCoverage(p.roughCoat.y,rwHash(key))){IgnoreHit();return;}
    // Straight NEE can cross lossless thin sheets, but not a refracting solid.
    // Solid caustics are sampled by BSDF continuation, not a fake straight tint.
    if(shadow&&p.normalStart==2u&&p.roughCoat.w==1.0f){
        float ct;float f=rwOpticalFresnel(abs(dot(rwOpticalOutward(InstanceID(),PrimitiveIndex()),WorldRayDirection())),1.0f,p.baseMetallic.w,ct);
        float sheetT=rwDielSheetT(f);
        if(rwDielCoverage(sheetT,rwHash(key^0x912ae10bu))){IgnoreHit();return;}
    }
}
// Octahedral normal uses 2 x 12 bits, exactly represented as an integer FP32 value in color.y.
float2 rwOpticalSign(float2 v){return float2(v.x<0?-1.0f:1.0f,v.y<0?-1.0f:1.0f);}
uint rwOpticalPackNormal(float3 n){
    n/=abs(n.x)+abs(n.y)+abs(n.z);
    float2 q=n.z<0?(1.0f-abs(n.yx))*rwOpticalSign(n.xy):n.xy;
    uint2 v=(uint2)round(saturate(q*0.5f+0.5f)*4095.0f);
    return v.x|(v.y<<12u);
}
// Interpolated authored/auto-smoothed normals are distinct from the face normal.
float3 rwOpticalShadingOutward(uint instance,uint primitive,float2 uv,float3 geom){
    uint corner=BeautySurfaces[instance].normalStart+primitive*3u;
    float3 bary=float3(1.f-uv.x-uv.y,uv.x,uv.y);
    float3 local=BeautyNormals[corner].xyz*bary.x+BeautyNormals[corner+1u].xyz*bary.y+BeautyNormals[corner+2u].xyz*bary.z;
    float3 world=mul(local,(float3x3)WorldToObject3x4());
    if(!all(isfinite(world))||dot(world,world)<1.e-12f)return geom;
    world=normalize(world);return dot(world,geom)<0.f?-world:world;
}
float3 rwOpticalUnpackNormal(uint k){
    float2 q=float2(k&4095u,k>>12u)*(2.0f/4095.0f)-1.0f;
    float3 n=float3(q,1.0f-abs(q.x)-abs(q.y));
    if(n.z<0)n.xy=(1.0f-abs(n.yx))*rwOpticalSign(n.xy);
    return normalize(n);
}
// Isotropic GGX visible microfacet normal (same distribution as existing opaque VNDF).
float3 rwOpticalVndf(float3 n,float3 v,float alpha,float2 u){
    float3 t,b;rwRt2Basis(n,t,b);
    return rwAnisoVisibleNormal(n,t,v,float2(alpha,alpha),u);
}
// Same octahedral map, 10 bits per axis for the optional shading normal.
uint rwOpticalPackShade(float3 n){uint q=rwOpticalPackNormal(n);return ((q&4095u)>>2u)|((q>>14u)<<10u);}
float3 rwOpticalUnpackShade(uint k){
    float2 q=float2(k&1023u,k>>10u)*(2.f/1023.f)-1.f;
    float3 n=float3(q,1.f-abs(q.x)-abs(q.y));if(n.z<0.f)n.xy=(1.f-abs(n.yx))*rwOpticalSign(n.xy);return normalize(n);
}
// Advanced sidecar is private t1 data. Channel chosen once per optical path;
// a channel is never changed at a nested interface or a volume event.
RWBeautySurface rwOpticalAdvanced(RWBeautySurface p){
    RWBeautySurface a=(RWBeautySurface)0;
    if(p.padding.x!=0u)a=BeautySurfaces[p.padding.x];return a;
}
float rwOpticalIor(RWBeautySurface p,uint channel){
    if(channel<3u&&p.padding.x!=0u)return BeautySurfaces[p.padding.x].baseMetallic[channel];
    return p.baseMetallic.w;
}
float rwOpticalWavelength(uint channel){return channel==0u?0.6563f:(channel==1u?0.5876f:0.4861f);}
// Smooth lossless film and homogeneous HG random walk share the tested
// scalar core; no new material carrier or spectral reconstruction.
float rwOpticalFilm(float cosI,float ei,float et,float ef,float thickness,float wavelength){
    return rwAdvFilm(cosI,ei,et,ef,thickness,wavelength);
}
float3 rwOpticalHG(float3 d,float g,float2 u){
    float c=rwAdvHGCos(g,u.x);
    float3 t,b;rwRt2Basis(d,t,b);float phi=2.0f*RW_PI*u.y;
    return normalize(c*d+sqrt(max(0.0f,(1.0f-c)*(1.0f+c)))*(cos(phi)*t+sin(phi)*b));
}
float3 rwOpticalVolumeAttenuation(float3 sigmaA,float path){
    return float3(rwAdvVolumeAttenuation(sigmaA.x,path),rwAdvVolumeAttenuation(sigmaA.y,path),rwAdvVolumeAttenuation(sigmaA.z,path));
}
struct RWOpticalScatter{float3 direction;float weight;RW_ClosureEventMeasure measure;float eventMass;float eventCorrection;bool transmit;bool valid;};
RWOpticalScatter rwOpticalScatter(float3 n,float3 incoming,float ei,float et,float roughness,bool thin,uint seed,RWBeautySurface advanced,uint channel){
    RWOpticalScatter s=(RWOpticalScatter)0;float3 v=-incoming;
    float nv=dot(n,v);if(nv<=0.0f)return s;
    float alpha=roughness*roughness;
    float3 h=roughness==0.0f?n:rwOpticalVndf(n,v,alpha,float2(rwOpticalRandom(seed^0xa10f35d1u),rwOpticalRandom(seed^0x62a1cc19u)));
    float vh=dot(v,h);if(vh<=0.0f)return s;
    float ct;float f=rwOpticalFresnel(vh,ei,et,ct);
    if((advanced.normalStart&2u)!=0u){
        float coated=rwOpticalFilm(vh,ei,et,advanced.roughCoat.y,advanced.roughCoat.x,rwOpticalWavelength(channel));
        f=lerp(f,coated,advanced.baseMetallic.w);
    }
    if(thin)f=rwDielSheetR(f);
    // Equal IOR is a null interface even if roughness is authored.
    bool delta=roughness==0.0f||ei==et;
    const RW_DielProposal proposal=rwDielPick(f,rwHash(seed^0x12d6f43au));
    s.transmit=!proposal.picked;s.eventCorrection=proposal.correction;
    if(s.transmit){s.direction=(thin||ei==et)?incoming:normalize((ei/et)*(incoming+vh*h)-ct*h);}
    else s.direction=normalize(reflect(incoming,h));
    float nl=dot(n,s.direction);
    if((s.transmit&&nl>=0.0f)||(!s.transmit&&nl<=0.0f)||!all(isfinite(s.direction)))return s;
    s.eventMass=proposal.mass;
    float etaScale=s.transmit&&!thin?rwDielRadianceEta(ei,et):1.0f;
    if(delta){s.measure=rwClosureEventMeasure(true,s.eventMass,0.0f);s.weight=etaScale*proposal.correction;s.valid=rwClosureEventValid(s.measure)&&isfinite(s.weight)&&s.weight>=0.0f;return s;}
    // Direction density includes visible-normal density, Fresnel discrete event
    // and reflection/refraction Jacobian (Walter transmission half-vector).
    float nh=dot(n,h);
    float3 hs=h-n*nh,vs=v-n*nv,ls=s.direction-n*nl;
    float D=rwOpaqueStableD(nh,dot(hs,hs),alpha);
    float lv=rwOpaqueStableLambda(nv,dot(vs,vs),alpha),ll=rwOpaqueStableLambda(abs(nl),dot(ls,ls),alpha);
    float pm=rwClosureVisibleNormalPdf(nv,vh,D,lv);
    float conditionalPdf=s.transmit?pm*rwDielTransmissionJac(ei,et,vh,ct):rwClosureReflectionPdf(nv,D,lv);
    s.measure=rwClosureEventMeasure(false,s.eventMass,conditionalPdf);
    // f*|cos(theta_l)|/pdf for Smith height-correlated GGX, radiance convention.
    // This algebraic ratio avoids singular f and pdf products at smooth limits.
    s.weight=rwClosureSmithSampleWeight(lv,ll)*etaScale*proposal.correction;
    s.valid=rwClosureEventValid(s.measure)&&isfinite(s.weight)&&s.weight>=0.0f;
    return s;
}
// OpenPBR 1.1.2 F82-tint, pure conductor. Clamp the analytic fit to physical bounds.
// Fujii directional-albedo deficit; stable at grazing because (1-S^3)/c
// is rewritten using c^2=1-S^2. EON multiscatter compensation follows
// OpenPBR/MaterialX. This returns pi*BRDF for a cosine proposal.
float rwOpticalEonDeficit(float c){
    c=saturate(c);float sn=sqrt(max(0.0f,1.0f-c*c));
    float G=sn*(acos(c)-sn*c)+(2.0f/3.0f)*(sn*c*(1.0f+sn+sn*sn)/(1.0f+sn)-sn);
    return max(0.0f,0.5f-2.0f/(3.0f*RW_PI)-G/RW_PI);
}
float3 rwOpticalEon(float3 color,float rough,float nv,float nl,float vl){
    if(rough==0.0f)return color;
    const float c1=0.5f-2.0f/(3.0f*RW_PI),c2=2.0f/3.0f-28.0f/(15.0f*RW_PI);
    float A=rcp(1.0f+c1*rough),deficit=A*rough*(c1-c2),avg=1.0f-deficit;
    float st=vl-nv*nl;if(st>0.0f)st/=max(1.0e-8f,max(nv,nl));
    float3 single=color*A*(1.0f+rough*st);
    float3 multiple=color*color*avg/(1.0f-color*deficit);
    return single+multiple*(A*rough*rwOpticalEonDeficit(nv)*rwOpticalEonDeficit(nl)/(c1-c2));
}
// White-edge-tint conductor is the Schlick special case of OpenPBR F82.
// Isotropic GGX single scattering; no multiple-scattering compensation yet.
RWOpticalScatter rwOpticalConductor(float3 n,float3 incoming,float rough,uint seed,out float fresnelCos){
    RWOpticalScatter s=(RWOpticalScatter)0;fresnelCos=0.0f;
    float3 v=-incoming;float nv=dot(n,v);if(nv<=0.0f)return s;
    float alpha=rough*rough;
    float3 h=rough==0.0f?n:rwOpticalVndf(n,v,alpha,float2(rwOpticalRandom(seed^0xa10f35d1u),rwOpticalRandom(seed^0x62a1cc19u)));
    float vh=dot(v,h);if(vh<=0.0f)return s;
    s.direction=normalize(reflect(incoming,h));float nl=dot(n,s.direction);
    if(nl<=0.0f||!all(isfinite(s.direction)))return s;
    fresnelCos=saturate(vh);s.transmit=false;
    s.eventMass=1.0f;
    if(rough==0.0f){s.measure=rwClosureEventMeasure(true,1.0f,0.0f);s.weight=1.0f;s.valid=true;return s;}
    float nh=dot(n,h);float3 hs=cross(n,h),vs=cross(n,v),ls=cross(n,s.direction);
    float lv=rwOpaqueStableLambda(nv,dot(vs,vs),alpha),ll=rwOpaqueStableLambda(nl,dot(ls,ls),alpha);
    s.measure=rwClosureEventMeasure(false,1.0f,rwClosureReflectionPdf(nv,rwOpaqueStableD(nh,dot(hs,hs),alpha),lv));
    s.weight=rwClosureSmithSampleWeight(lv,ll);
    s.valid=rwClosureEventValid(s.measure)&&isfinite(s.weight);return s;
}
// One optical event TraceRay returns before recursion. A stack is local to this
// path continuation, so 8 nested media do not consume the DXR recursion budget.
// Opaque hits are shaded by the original CHS. Interior opaque geometry is not
// admitted to this candidate (would require passing medium state to its NEE).
void rwRtTraceOptical(RayDesc ray,inout HitPayload payload){
    uint boundary[8],boundaryRow[8],medium[8],count=0u;float3 weight=1.0f;uint channel=3u;uint eventLimit=32u;uint volumeEvents=0u;
    uint originalDepth=payload.rayDepth;float3 incomingColor=payload.color;uint finalSurfaceBounces=0u;
    bool redirected=false;float skipped=0.0f;
    [loop] for(uint event=0u;event<eventLimit;++event){
        HitPayload q;q.color=incomingColor;q.rayDepth=(originalDepth+(rwRt6FinalReference()?finalSurfaceBounces:0u))|RW_OPT_QUERY|(count>0u?RW_OPT_INSIDE:0u);
        TraceRay(Scene,RAY_FLAG_FORCE_NON_OPAQUE,0xff,0,1,0,ray,q);
        // WB45: only the primary FINAL optical walk writes a real first-hit ID.
        // 0xffffffff is sky; 0xfffffffe is an unexpected non-event hit.
        if(event==0u&&originalDepth==0u&&rwRt6FinalAdaptive()){
            RW_RT6_CanonicalInstance[DispatchRaysIndex().xy]=(q.rayDepth&RW_OPT_EVENT)!=0u?(q.rayDepth&0xffffu):((q.rayDepth&RW_RT2_MISS_FLAG)!=0u?0xffffffffu:0xfffffffeu);
            RW_RT6_CurrentNeeSeed[DispatchRaysIndex().xy]=(q.rayDepth&RW_OPT_EVENT)!=0u?rwOptEventRow(uint(q.color.z)):0u;
        }
        if((q.rayDepth&RW_OPT_EVENT)==0u){
            // Miss inside a solid, or opaque hit in medium: invalid scene/path,
            // visible magenta rather than pretending the medium is air.
            if(count!=0u){payload.color=float3(1,0,1);payload.rayDepth=originalDepth;return;}
            payload.color=q.color*weight;payload.rayDepth=redirected?(q.rayDepth&~RW_RT2_MISS_FLAG):q.rayDepth;return;
        }
        uint instance=q.rayDepth&0xffffu,row=rwOptEventRow(uint(q.color.z));
        RWBeautySurface p=BeautySurfaces[row];
        float3 outward=rwOpticalUnpackNormal((uint)q.color.y);
        float3 shading=rwOptEventHasShade(q.rayDepth)?rwOpticalUnpackShade(rwOptEventShade(uint(q.color.z),q.rayDepth)):outward;
        float3 hit=ray.Origin+q.color.x*ray.Direction;
        // Boundary identity and chosen bulk medium are distinct. Select the
        // substrate once on entry; never resample it on exit or internal reflection.
        bool entering=dot(ray.Direction,outward)<0.0f,thin=p.roughCoat.w==1.0f;
        bool hasBulk=!thin&&p.padding.z==0u;
        uint activeRow=row;bool diffuse=false,metal=false;float3 baseColor=0.0f;float mixCorrection=1.0f,branchMass=1.0f;
        RWBeautySurface extras=(RWBeautySurface)0;extras.baseMetallic=1.0f;extras.roughCoat.z=1.0f;extras.roughCoat.w=1.0f;
        if(hasBulk&&!entering){
            if(count==0u){payload.color=float3(1,0,1);payload.rayDepth=originalDepth;return;}
            if(!rwClosureBoundaryMatches(instance,row,boundary[count-1u],boundaryRow[count-1u])){payload.color=float3(1,0,1);payload.rayDepth=originalDepth;return;}
            activeRow=medium[count-1u];p=BeautySurfaces[activeRow];
        }else if(p.padding.y!=0u){
            RWBeautySurface mixRow=BeautySurfaces[p.padding.y];
            float t=mixRow.roughCoat.x,ss=mixRow.roughCoat.y;
            // M, (1-M)*T, (1-M)*(1-T)*S, remaining diffuse.
            uint mixSeed=rwOpticalSeed(ray.Origin,ray.Direction,instance,row,0x6a34df11u^rwHash(event)^rwHash(originalDepth));
            baseColor=mixRow.baseMetallic.xyz;
            if(mixRow.padding.y!=0u)extras=BeautySurfaces[mixRow.padding.y];
            const RW_ClosureSubstratePick substrate=rwClosurePickSubstrate(mixRow.baseMetallic.w,t,ss,
                rwHash(mixSeed^0xe1aa750bu),rwHash(mixSeed),rwHash(mixSeed^0x9fe7312du));
            mixCorrection=substrate.correction;branchMass=substrate.mass;
            metal=substrate.branch==0u;diffuse=substrate.branch==3u;
            if(substrate.branch==2u){activeRow=mixRow.padding.x;p=BeautySurfaces[activeRow];}
        }
        RWBeautySurface advanced=rwOpticalAdvanced(p);
        if((advanced.normalStart&4u)!=0u)eventLimit=128u;
        // Sample an RGB band only when an active advanced effect is reached.
        // 2^23 is not divisible by three: use the exact discrete bin masses.
        if(channel==3u&&advanced.normalStart!=0u){
            uint k=rwHash(rwOpticalSeed(ray.Origin,ray.Direction,instance,row,0x4d39af21u^rwHash(event)^rwHash(originalDepth)))&0x007fffffu;
            channel=k<2796203u?0u:(k<5592406u?1u:2u);
            float inverseMass=8388608.0f/(channel==2u?2796202.0f:2796203.0f);
            weight*=float3(channel==0u?inverseMass:0.0f,channel==1u?inverseMass:0.0f,channel==2u?inverseMass:0.0f);
        }
        if(count>0u){RWBeautySurface current=BeautySurfaces[medium[count-1u]];
            RWBeautySurface mediumAdvanced=rwOpticalAdvanced(current);
            if((mediumAdvanced.normalStart&4u)!=0u){
                // Sample exponential scattering free-flight, with continuous
                // absorption. No additional event-probability multiplier.
                float3 sigmaS=asfloat(mediumAdvanced.padding);
                float3 sigmaA=current.baseMetallic.xyz;
                float rate=sigmaS[channel];
                uint volumeSeed=rwOpticalSeed(ray.Origin,ray.Direction,instance,row,0xd4e61f9bu^rwHash(event)^rwHash(originalDepth));
                float survival=(float(0x007fffffu-(rwHash(volumeSeed)&0x007fffffu))+0.5f)*(1.0f/8388608.0f);
                float freeFlight=rwAdvFreeFlight(rate,survival);
                if(freeFlight<q.color.x){
                    weight*=rwOpticalVolumeAttenuation(sigmaA,freeFlight+skipped);
                    if(!all(isfinite(weight))){payload.color=float3(1,0,1);payload.rayDepth=originalDepth;return;}
                    // Unbiased roulette on surviving volume paths; finite
                    // 128-event ceiling remains an explicit truncation.
                    ++volumeEvents;
                    if(volumeEvents>12u){
                        float survive=clamp(max(weight.x,max(weight.y,weight.z)),0.05f,0.95f);
                        const RW_DielProposal roulette=rwDielPick(survive,rwHash(volumeSeed^0xb64cd817u));
                        if(!roulette.picked){payload.color=0.0f;payload.rayDepth=originalDepth;return;}
                        weight/=roulette.mass;
                    }
                    ray.Origin+=ray.Direction*freeFlight;
                    ray.Direction=rwOpticalHG(ray.Direction,mediumAdvanced.roughCoat.z,float2(rwOpticalRandom(volumeSeed^0x8db493afu),rwOpticalRandom(volumeSeed^0xaf34e895u)));
                    ray.TMin=0.0f;ray.TMax=1.0e9f;skipped=0.0f;redirected=true;continue;
                }
                weight*=rwOpticalVolumeAttenuation(sigmaA,max(0.0f,q.color.x+skipped));
            }else if(current.roughCoat.z>0.0f){
                // Absorb in the incident medium using actual traversed distance.
                const float pathMm=max(0.0f,q.color.x+skipped),depthMm=current.roughCoat.z;
                weight*=float3(rwDielAbsorption(current.baseMetallic.x,depthMm,pathMm),
                    rwDielAbsorption(current.baseMetallic.y,depthMm,pathMm),rwDielAbsorption(current.baseMetallic.z,depthMm,pathMm));
            }
            // Admitted white zero-depth interface: no extinction, no tint.
        }
        float3 geomN=entering?outward:-outward;
        float3 n=entering?shading:-shading;
        if(dot(n,-ray.Direction)<=1.e-5f||dot(n,geomN)<=0.f)n=geomN;
        float ei=count>0u?rwOpticalIor(BeautySurfaces[medium[count-1u]],channel):1.0f;
        float et=rwOpticalIor(p,channel);
        if(hasBulk){
            if(entering){[loop] for(uint j=0u;j<count;++j)if(boundary[j]==instance){payload.color=float3(1,0,1);payload.rayDepth=originalDepth;return;}}
            else { // Already validated the exact exit boundary before resolving activeRow.
                et=count>1u?rwOpticalIor(BeautySurfaces[medium[count-2u]],channel):1.0f;}
        }
        uint seed=rwOpticalSeed(ray.Origin,ray.Direction,instance,row,0x71b0d621u^rwHash(event)^rwHash(originalDepth));
        RWOpticalScatter s;float metalCos=0.0f;
        // Clear coat coverage is an independent physical layer choice. For the
        // admitted index-matched Lambertian base, solve its internal diffuse
        // reflection series analytically, without inventing a bulk boundary.
        bool coated=false;
        if(diffuse&&extras.baseMetallic.w==0.0f){
            coated=rwOpticalMixPick(extras.roughCoat.y,seed^0xc182654bu,mixCorrection,branchMass);
            et=coated?extras.roughCoat.z:ei;
        }
        // Finite-width SSS mixture: the non-volume branch uses the existing
        // reciprocal opaque surface evaluator, not a rough BTDF relabeled as diffuse.
        // Matched IOR remains the EON cosine branch with an exact null interface.
        const bool roughDiffuse=diffuse&&p.roughCoat.x>0.f&&ei!=et;
        float3 roughWeight=0.f;
        if(roughDiffuse){
            if(ei!=1.f){payload.color=float3(1,0,1);payload.rayDepth=originalDepth;return;}
            RW_OpaqueBaseSpec bs=rwLegacyBaseSpec();bs.canonical=true;
            const float eta=(et-1.f)/(et+1.f);bs.dielectricF0=eta*eta;bs.diffuseRoughness=extras.roughCoat.x;
            const float3 v=-ray.Direction;const float prob=rwOpaqueSpecProbability(rwBaseF0(baseColor,0.f,bs));
            const float2 u=float2(rwOpticalRandom(seed^0x2a713f65u),rwOpticalRandom(seed^0x81b3d029u));
            s=(RWOpticalScatter)0;
            s.direction=rwOpticalRandom(seed^0x12d6f43au)<prob?rwOpaqueSpecularDirection(n,v,rwOpaqueAlpha(p.roughCoat.x),0.f,0.f,u):rwOpaqueCosineDirection(n,u);
            const RW_OpaqueLobes f=rwOpaqueEvaluate(n,v,s.direction,baseColor,0.f,p.roughCoat.x,0.f,rwLegacyCoat(),bs);
            const float pdf=rwOpaqueMixturePdf(f.pdfDiffuse,f.pdfBase,0.f,prob,0.f);
            s.measure=rwClosureEventMeasure(false,1.f,pdf);s.eventMass=1.f;s.eventCorrection=1.f;
            s.valid=rwClosureEventValid(s.measure)&&dot(geomN,s.direction)>1.e-5f;
            if(s.valid)roughWeight=(f.diffuse+f.specular)*(max(0.f,dot(n,s.direction))/pdf);
        }else if(metal)s=rwOpticalConductor(n,ray.Direction,p.roughCoat.x,seed,metalCos);
        else s=rwOpticalScatter(n,ray.Direction,ei,et,(diffuse&&ei==et)?0.f:p.roughCoat.x,thin,seed,advanced,channel);
        // Rejected microfacet directions contribute zero with the original proposal.
        if(!s.valid){payload.color=0.0f;payload.rayDepth=originalDepth;return;}
        // The mixture correction applies at the boundary, not to an earlier
        // random-walk collision that happened before this candidate hit.
        weight*=mixCorrection;
        if(roughDiffuse){weight*=roughWeight;}
        else if(metal){weight*=rwClosureConductorF82(metalCos,baseColor,extras.baseMetallic.xyz,extras.baseMetallic.w)*s.weight;}
        else if(diffuse&&s.transmit){
            // Reciprocal normalized smooth glossy diffuse (OpenPBR Lambert
            // limit): f=(1-Fi)*(1-Fo)*color/(pi*E_T). Cosine proposal
            // conditioned on the Fresnel transmission branch, returns to
            // incident medium; no radiance eta factor in this closure.
            float2 u=float2(rwOpticalRandom(seed^0x2a713f65u),rwOpticalRandom(seed^0x81b3d029u));
            s.direction=rwOpaqueCosineDirection(n,u);
            float ct;float fo=rwOpticalFresnel(saturate(dot(n,s.direction)),ei,et,ct);
            float averageT=rwOpticalDiffuseAverageT(ei,et);
            float3 diffuseWeight=baseColor;
            if(extras.roughCoat.x>0.0f){float bw=extras.roughCoat.w;diffuseWeight=bw>0.0f?bw*rwOpticalEon(saturate(baseColor/bw),extras.roughCoat.x,saturate(dot(n,-ray.Direction)),saturate(dot(n,s.direction)),dot(-ray.Direction,s.direction)):0.0f;}
            if(coated){float escapeT=rwOpticalDiffuseAverageT(et,ei);
                diffuseWeight=float3(rwClosureLayerEscape(baseColor.x,escapeT),rwClosureLayerEscape(baseColor.y,escapeT),rwClosureLayerEscape(baseColor.z,escapeT));}
            weight*=s.eventCorrection*diffuseWeight*((1.0f-fo)/max(averageT,1.0e-8f));
            // The admitted diffuse interface is smooth: replace the transmitted
            // delta with the conditional cosine density, not delta * PDF.
            s.measure=rwClosureEventMeasure(false,s.eventMass,saturate(dot(n,s.direction))/RW_PI);
            if(!rwClosureEventValid(s.measure)){payload.color=0.0f;payload.rayDepth=originalDepth;return;}
            s.transmit=false;
        }else weight*=s.weight;
        // The geometric hemisphere controls medium ownership. Invalid shading-normal
        // events are null, never resampled or allowed to cross the wrong boundary.
        if((s.transmit&&dot(geomN,s.direction)>=0.f)||(!s.transmit&&dot(geomN,s.direction)<=0.f)){payload.color=0.f;payload.rayDepth=originalDepth;return;}
        // Selected surface event joint measure. Coverage was decided by AnyHit;
        // volume free-flight is separate. This is not a marginal BSDF MIS PDF.
        const RW_ClosureEventMeasure joint=rwClosureJointMeasure(s.measure,branchMass);
        if(!rwClosureEventValid(joint)||!all(isfinite(weight))){payload.color=float3(1,0,1);payload.rayDepth=originalDepth;return;}
        // FINAL depth counts reflected surface continuations. Matched shell
        // crossings and spatial free-flight are not recursive surface bounces.
        if(rwRt6FinalReference()&&!s.transmit){
            ++finalSurfaceBounces;
            if((originalDepth&~RW_RT_AA_RADIANCE_ONLY)+finalSurfaceBounces>rwRt6MaxDepth()){payload.color=0.0f;payload.rayDepth=originalDepth;return;}
        }
        if(hasBulk){if(s.transmit){if(entering){if(count>=8u){payload.color=float3(1,0,1);payload.rayDepth=originalDepth;return;}boundary[count]=instance;boundaryRow[count]=row;medium[count]=activeRow;++count;}else --count;}redirected=true;}
        else if(!s.transmit)redirected=true;
        ray.Direction=s.direction;
        float eps=rwRt6RobustEpsilon(hit);
        ray.Origin=rwRt6OffsetPoint(hit,s.transmit?-geomN:geomN,eps);
        skipped=max(0.0f,dot(ray.Origin-hit,ray.Direction));
        ray.TMin=rwRt6RobustTMin(eps);ray.TMax=1.0e9f;
    }
    // Explicit finite optical-event budget, not an unaccounted fallback.
    payload.color=0.0f;payload.rayDepth=originalDepth;
}
