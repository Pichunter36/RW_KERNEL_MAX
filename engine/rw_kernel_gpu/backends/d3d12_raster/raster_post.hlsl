// VS3 quality revision: native D3D12 AO in reconstructed world space.
// Geometry coverage AA is now hardware MSAA 4x in raster_d3d12.cpp; this
// shader does NOT blur already-rasterized silhouettes. No false contact pass.
// CAD strokes, grid, and gizmos are rendered afterwards in 1x exact pixels.
Texture2D<float4> FrameColor : register(t0);
Texture2D<float> FrameDepth : register(t1);
Texture2D<uint> DebugUint : register(t10); // RR diagnostic-only typed ID / validity
// Beauty writes exact geometric normals during its primary raster pass.
// Reuse t7 for AO receivers: reconstructing a normal from neighboring depth
// can accidentally combine two DIFFERENT objects along their silhouette.
// This descriptor already exists for DXR reflection receivers; no extra target.
Texture2D<float2> ReflectionReceiverNormals : register(t7);
// RC54: exact foreground sample count; the min-depth resolve alone does not
// represent fractional coverage. These slots exist only in Beauty+MSAA.
Texture2DMS<float> BeautyDepthMS : register(t8);
#ifndef RW_POST_DXR
Texture2DMS<float> FrameDepthMS : register(t2);
#endif
cbuffer PostConfig : register(b0) {
    float4 viewport; // width, height, flags, AO strength
    float4 quality;  // x=AO radius, y=SSR blend, z=ray distance, w=ray steps
    row_major float4x4 inverseViewProjection; // D3D [0,1] Z, RH +Z world
    row_major float4x4 viewProjection; // world to D3D clip, same camera epoch
    float4 reflectedLightingA; // ambient, environment, key, fill
    float4 reflectedLightingB; // rim, exposure, lighting policy, HDRI yaw
    float4 reflectedLightingC; // camera world XYZ, diagnostic view (0 = normal)
};
struct PostVertex {float4 position:SV_POSITION;};
PostVertex VSPost(uint vertex:SV_VertexID) {
    PostVertex o;
    float2 p=vertex==0?float2(-1.0,-1.0):vertex==1?float2(-1.0,3.0):float2(3.0,-1.0);
    o.position=float4(p,0.0,1.0);
    return o;
}
int2 clampPixel(int2 pixel){return clamp(pixel,int2(0,0),int2(int(viewport.x)-1,int(viewport.y)-1));}
float3 sceneColor(int2 pixel){return FrameColor.Load(int3(clampPixel(pixel),0)).rgb;}
float3 rwDisplay(float3 linearRadiance){
    float3 x=max(linearRadiance,0.0);
    float3 aces=saturate((x*(2.51*x+0.03))/(x*(2.43*x+0.59)+0.14));
    return saturate(lerp(12.92*aces,1.055*pow(aces,1.0/2.4)-0.055,
        step(0.0031308,aces)));
}
float3 rwPostOutput(float3 value,uint modeFlags,float depth){
    if((modeFlags&16u)==0u)return saturate(value);
    // DLAA HDR (bit 32) already contains background and reconstructed
    // subpixel object/background edges. NEVER replace that output based on
    // the unsmoothed 1x depth mask. Spatial AA/ordinary Beauty are unchanged.
    if(depth>=.99999&&(modeFlags&32u)==0u)return float3(.085,.105,.13);
    return rwDisplay(value);
}

float sceneDepth(int2 pixel){return FrameDepth.Load(int3(clampPixel(pixel),0));}
float rwBeautyCoverage(int2 pixel,out uint frontSample){
    frontSample=0u;
    if((uint(viewport.z+0.5)&17u)!=17u)return 1.0;
    float closest=1.0;
    uint covered=0u;
    [unroll]for(uint i=0u;i<4u;++i){
        float d=BeautyDepthMS.Load(clampPixel(pixel),i);
        if(d<0.99999){
            ++covered;
            if(d<closest){closest=d;frontSample=i;}
        }
    }
    return float(covered)*0.25;
}
float3 unproject(int2 pixel,float z){
    float2 uv=(float2(clampPixel(pixel))+.5)/viewport.xy;
    float4 h=mul(inverseViewProjection,float4(uv.x*2.0-1.0,1.0-uv.y*2.0,z,1.0));
    return h.xyz / (abs(h.w)>1.0e-7 ? h.w : (h.w<0 ? -1.0e-7 : 1.0e-7));
}
// Exact oct decoding mirrors the primary Beauty normal target. Keep the AO
// decoder local: the RayQuery reflection include is not compiled for raster.
float3 rwAoDecodeNormal(float2 encoded){
    float3 n=float3(encoded,1.0-abs(encoded.x)-abs(encoded.y));
    if(n.z<0.0)n.xy=(1.0-abs(n.yx))*float2(n.x<0.0?-1.0:1.0,n.y<0.0?-1.0:1.0);
    return normalize(n);
}
// Reconstruct the AO *geometric* receiver plane, not the interpolated PBR
// shading normal. A faceted cylinder may have a smooth vertex normal tilted
// away from the plane of each triangle: using that normal as the AO horizon
// makes its own adjacent facets look like vertical occluders (HF3 striping).
// Only use depth neighbours that belong to the receiver's local surface:
// distance rejects occlusion/contact depth jumps; the existing normal buffer
// rejects a hard corner or a crossing object. A cylinder's gentle change of
// vertex normals is allowed. No extra texture, pass, or mask is created.
bool rwAoPatchOffset(int2 pixel,int2 offset,float3 center,
                     float3 shadingNormal,float pixelScale,out float3 displacement){
    displacement=float3(0.0,0.0,0.0);
    int2 sample=clampPixel(pixel+offset);
    if(all(sample==pixel))return false;
    float sd=sceneDepth(sample);
    if(sd>=.99999)return false;
    float3 delta=unproject(sample,sd)-center;
    float distanceToSample=length(delta);
    if(distanceToSample<1.0e-6||distanceToSample>pixelScale*2.5)return false;
    float3 adjacentNormal=rwAoDecodeNormal(
        ReflectionReceiverNormals.Load(int3(sample,0)));
    // Reject a true hard edge/contact, but not adjacent cylinder polygons.
    if(dot(shadingNormal,adjacentNormal)<.70)return false;
    displacement=delta;
    return true;
}
float rwAoGeometricReceiver(int2 pixel,float3 center,float3 shadingNormal,
                            float pixelScale,out float3 receiverNormal,
                            out float receiverPixelScale){
    // DXC: defined out values for all early-return paths, including unsupported contacts.
    receiverNormal=shadingNormal;
    receiverPixelScale=max(.0001,pixelScale);
    const int2 px=int2(1,0),py=int2(0,1);
    float3 dxL,dxR,dyU,dyD;
    bool left=rwAoPatchOffset(pixel,-px,center,shadingNormal,pixelScale,dxL);
    bool right=rwAoPatchOffset(pixel,px,center,shadingNormal,pixelScale,dxR);
    bool up=rwAoPatchOffset(pixel,-py,center,shadingNormal,pixelScale,dyU);
    bool down=rwAoPatchOffset(pixel,py,center,shadingNormal,pixelScale,dyD);
    // A genuine receiver needs two independent, continuous tangent axes.
    // Never form a plane using one neighbour from a different object.
    if(!(left||right)||!(up||down))return 0.0;
    float3 vx=left&&right?(dxR-dxL)*.5:(right?dxR:-dxL);
    float3 vy=up&&down?(dyD-dyU)*.5:(down?dyD:-dyU);
    float3 plane=cross(vx,vy);
    float magnitude=dot(plane,plane);
    if(magnitude<1.0e-12)return 0.0;
    receiverNormal=plane*rsqrt(magnitude);
    if(dot(receiverNormal,shadingNormal)<0.0)receiverNormal=-receiverNormal;
    receiverPixelScale=max(.0001,(length(vx)+length(vy))*.5);
    uint support=uint(left)+uint(right)+uint(up)+uint(down);
    // Keep the HF3 isolated-contact rejection, but count continuous 3D
    // neighbours rather than interpreting a change of polygon normal as an
    // AO seam. Three/four neighbours have full weight; two fade softly.
    return saturate((float(support)-1.0)*.5);
}
float rwOcclusion(int2 pixel,float depth,float radiusPx){
    // The jittered 1x depth and the normal must refer to the SAME receiver.
    // Shading normals are only a patch-continuity reference; AO reconstructs
    // its tangent plane from depth neighbors of that same geometric patch.
    float3 center=unproject(pixel,depth);
    const int2 px=int2(1,0),py=int2(0,1);
    float3 n;
    float pixelScale;
    float receiverConfidence=1.0;
    if((uint(viewport.z+0.5)&16u)!=0u){
        const float3 shadingNormal=rwAoDecodeNormal(
            ReflectionReceiverNormals.Load(int3(clampPixel(pixel),0)));
        // Only the local geometric tangent is suitable for AO horizon tests.
        // The Beauty normal remains untouched for PBR, reflections, and DLAA.
        float sameDepthPixelScale=max(.0001,
            (length(unproject(pixel+px,depth)-center)+
             length(unproject(pixel+py,depth)-center))*.5);
        receiverConfidence=rwAoGeometricReceiver(pixel,center,shadingNormal,
            sameDepthPixelScale,n,pixelScale);
        if(receiverConfidence<=0.0)return 0.0;
    }else{
        // Existing technical opaque mode has no Beauty normal target.
        // Keep its derivative fallback without sampling an unbound t7.
        float dzL=sceneDepth(pixel-px),dzR=sceneDepth(pixel+px);
        float dzU=sceneDepth(pixel-py),dzD=sceneDepth(pixel+py);
        if(dzL>=.99999&&dzR>=.99999)return 0.0;
        if(dzU>=.99999&&dzD>=.99999)return 0.0;
        float3 vx=(dzR<.99999&&(dzL>=.99999||abs(depth-dzR)<=abs(depth-dzL)))?
            unproject(pixel+px,dzR)-center:center-unproject(pixel-px,dzL);
        float3 vy=(dzD<.99999&&(dzU>=.99999||abs(depth-dzD)<=abs(depth-dzU)))?
            unproject(pixel+py,dzD)-center:center-unproject(pixel-py,dzU);
        n=cross(vx,vy);
        float n2=dot(n,n);
        if(n2<1.0e-12)return 0.0;
        n*=rsqrt(n2);
        pixelScale=max(.0001,(length(vx)+length(vy))*.5);
    }
    // Consistently face the ray origin in orthographic AND perspective.
    float3 towardView=unproject(pixel,0.0)-center;
    if(dot(n,towardView)<0.0)n=-n;
    float maxRadius=pixelScale*max(2.0,radiusPx);
    const float2 dirs[8]={float2(1,0),float2(-1,0),float2(0,1),float2(0,-1),
        float2(.707,.707),float2(-.707,.707),float2(.707,-.707),float2(-.707,-.707)};
    float occlusion=0.0;
    [loop]for(int ring=0;ring<3;++ring){
        float ringRadius=radiusPx*(ring==0?.28:(ring==1?.57:1.0));
        [unroll]for(int i=0;i<8;++i){
            int2 samplePixel=clampPixel(pixel+int2(round(dirs[i]*ringRadius)));
            float sd=sceneDepth(samplePixel);
            if(sd>=.99999)continue;
            float3 delta=unproject(samplePixel,sd)-center;
            float r=length(delta);
            if(r<1.0e-5)continue;
            // Only surfaces protruding above the receiver can occlude it.
            // Smooth planar walls and their own grazing slopes do not count.
            float height=dot(n,delta)-pixelScale*.22;
            if(height<=0)continue;
            float directional=saturate(height/max(r*.22,pixelScale*.35));
            float falloff=1.0-smoothstep(.12*maxRadius,1.5*maxRadius,r);
            const float w=ring==0?1.25:(ring==1?1.0:.85);
            occlusion+=directional*falloff*w;
        }
    }
    // Dividing by the full 24-sample budget makes sparse contact shadows
    // vanish. Normalize to an 8-sample hemisphere while clamping result.
    return saturate(occlusion/8.0)*receiverConfidence;
}
// Screen-space one-bounce scene reflections. Source RGB is read from the
// *unprocessed* main color; no recursive reflections or frame history.
// A miss intentionally retains the existing Studio/HDRI specular response.
float3 rwSceneReflection(int2 pixel,float depth,float mask,float3 original){
    if(mask<.035)return original;
    float3 center=unproject(pixel,depth);
    float dzL=sceneDepth(pixel+int2(-1,0)),dzR=sceneDepth(pixel+int2(1,0));
    float dzU=sceneDepth(pixel+int2(0,-1)),dzD=sceneDepth(pixel+int2(0,1));
    if((dzL>=.99999&&dzR>=.99999)||(dzU>=.99999&&dzD>=.99999))return original;
    float3 dx=(dzR<.99999&&(dzL>=.99999||abs(depth-dzR)<abs(depth-dzL)))?
        unproject(pixel+int2(1,0),dzR)-center:center-unproject(pixel+int2(-1,0),dzL);
    float3 dy=(dzD<.99999&&(dzU>=.99999||abs(depth-dzD)<abs(depth-dzU)))?
        unproject(pixel+int2(0,1),dzD)-center:center-unproject(pixel+int2(0,-1),dzU);
    float3 n=cross(dx,dy);float n2=dot(n,n);
    if(n2<1.e-12)return original;
    n*=rsqrt(n2);
    float3 nearWorld=unproject(pixel,0.0001);
    float3 towardCamera=normalize(nearWorld-center);
    if(dot(n,towardCamera)<0.0)n=-n;
    float3 reflected=normalize(reflect(-towardCamera,n));
    // Screen-space limitation: rear-facing and offscreen reflected objects
    // cannot be reconstructed from a single depth/color snapshot.
    if(dot(reflected,n)<.001)return original;
    float pixelScale=max(.0001,(length(dx)+length(dy))*.5);
    float maxDistance=quality.z;
    uint steps=uint(quality.w+.5);
    float start=max(pixelScale*2.5,maxDistance/float(steps)*.25);
    float3 origin=center+n*pixelScale*1.5;
    [loop]for(uint i=1;i<=steps;++i){
        float traveled=start+(maxDistance-start)*float(i)/float(steps);
        float3 rayPosition=origin+reflected*traveled;
        float4 clip=mul(viewProjection,float4(rayPosition,1));
        if(clip.w<=1.e-6)break;
        float3 projected=clip.xyz/clip.w;
        float2 uv=float2(projected.x*.5+.5,.5-projected.y*.5);
        if(any(uv<=.002)||any(uv>=.998)||projected.z<=.0||projected.z>=1.)break;
        int2 samplePixel=clampPixel(int2(uv*viewport.xy));
        if(all(abs(samplePixel-pixel)<=int2(2,2)))continue;
        float hitDepth=sceneDepth(samplePixel);
        if(hitDepth>=.99999)continue;
        float3 hitWorld=unproject(samplePixel,hitDepth);
        // The ray is behind the visible sample and close to its surface.
        float hitThickness=max(pixelScale*4.0,(maxDistance/float(steps))*1.7);
        if(projected.z>=hitDepth&&length(rayPosition-hitWorld)<=hitThickness){
            float edge=saturate(min(min(uv.x,1.-uv.x),min(uv.y,1.-uv.y))*12.0);
            float fade=1.0-saturate(traveled/maxDistance);
            float weight=saturate(mask*quality.y*edge*fade);
            return lerp(original,sceneColor(samplePixel),weight);
        }
    }
    return original;
}
// RC80: one shared scene-radiance calculation. The DLAA prepass stores this
// *linear HDR* value before NVIDIA; the ordinary SDR post uses the same math.
float3 rwComposeRasterRadiance(int2 pixel,float depth,float coverage){
    float3 color=sceneColor(pixel);
    if((uint(viewport.z+0.5)&17u)==17u&&coverage>0.0)color/=coverage;
    if(depth<.99999&&(uint(viewport.z+.5)&2u)!=0u){
        float ao=rwOcclusion(pixel,depth,quality.x)*saturate(viewport.w);
        color*=1.0-.82*saturate(ao);
    }
    if(depth<.99999&&(uint(viewport.z+.5)&8u)!=0u)
        color=rwSceneReflection(pixel,depth,
            FrameColor.Load(int3(clampPixel(pixel),0)).a/max(coverage,0.0001),color);
    return color;
}
// GPU buffer visualization only. Map each display pixel to one exact source
// texel (nearest); never filter the guides or feed debug colors back to RR.
float3 rwDebugBuffer(float2 displayPixel,uint view){
    uint w,h;
    if(view>=9u){
        DebugUint.GetDimensions(w,h);
        const int2 p=min(int2(w-1,h-1),int2(displayPixel/viewport.xy*float2(w,h)));
        const uint id=DebugUint.Load(int3(p,0));
        if(view==9u){
            if(id==0xffffffffu)return 0.0;
            uint hash=(id+1u)*2654435761u;hash^=hash>>16u;
            return 0.2+0.8*float3(hash&255u,(hash>>8u)&255u,(hash>>16u)&255u)/255.0;
        }
        // VALIDITY: rejection reason outranks normal flags. Sky remains blue;
        // green = valid primary+motion, cyan = valid primary with spec hit.
        if(id&16u)return float3(1,0,1); // material index out of bounds
        if(id&32u)return float3(1,0,0); // nonfinite noisy HDR
        if(id&64u)return float3(1,0.5,0); // invalid shading normal
        if(id&128u)return float3(1,1,0); // invalid depth
        if(id&512u)return float3(1,0.2,0.6); // invalid material
        if(id&4u)return float3(0.1,0.25,1);
        if(id&256u)return float3(0.7,0.3,0.1); // missing motion despite history
        if(id&1u)return (id&2u)?float3(0.1,0.8,(id&8u)?0.8:0.1):float3(0.45,0.45,0.45);
        return float3(0,0,0);
    }
    FrameColor.GetDimensions(w,h);
    const int2 p=min(int2(w-1,h-1),int2(displayPixel/viewport.xy*float2(w,h)));
    const float4 v=FrameColor.Load(int3(p,0));
    if(!all(isfinite(v)))return float3(1.0,0.0,1.0);
    if(view==1u)return rwDisplay(v.rgb);
    if(view==2u||view==8u)return saturate(log2(1.0+max(v.r,0.0))/16.609655);
    if(view==3u)return dot(v.xyz,v.xyz)>0.01?saturate(v.xyz*0.5+0.5):float3(0,0,0);
    if(view==4u)return saturate(v.a);
    if(view==5u||view==6u)return saturate(v.rgb);
    if(view==7u)return saturate(float3(0.5+v.xy*0.125,length(v.xy)*0.125));
    return float3(1.0,0.0,1.0);
}
float4 PSPost(PostVertex input):SV_TARGET0 {
    const uint debugView=uint(reflectedLightingC.w+0.5);
    if(debugView>0u)return float4(rwDebugBuffer(input.position.xy,debugView),1.0);
    int2 pixel=int2(input.position.xy);
    // Successful DLAA output is already the whole scene. Tone-map directly:
    // do NOT sample depth, compute MSAA coverage or evaluate a silhouette mask.
    if((uint(viewport.z+0.5)&32u)!=0u)
        return float4(rwDisplay(sceneColor(pixel)),1.0);
    float depth=sceneDepth(pixel);
    uint frontSample=0u;
    float coverage=rwBeautyCoverage(pixel,frontSample);
    float3 color=rwComposeRasterRadiance(pixel,depth,coverage);
    float3 outputColor=rwPostOutput(color,uint(viewport.z+.5),depth);
    if((uint(viewport.z+0.5)&17u)==17u)
        outputColor=lerp(float3(.085,.105,.13),outputColor,coverage);
    return float4(outputColor,1.0);
}
// NVIDIA input: NO tone mapping, NO post-DLAA depth/background mask.
// Keep material alpha: it is the reflection mask, not a silhouette cutout.
float4 PSComposeHDR(PostVertex input):SV_TARGET0 {
    int2 pixel=int2(input.position.xy);
    float depth=sceneDepth(pixel);
    // DLAA is native 1x. No MSAA coverage texture, sample loop or mask.
    const float alpha=FrameColor.Load(int3(clampPixel(pixel),0)).a;
    return float4(rwComposeRasterRadiance(pixel,depth,1.0),alpha);
}
// RC51: inline GPU reflections in the existing viewport post, NO second output.
// The original PSPost remains Shader Model 6.0 and is used for SSR fallback.
#ifdef RW_POST_DXR
RaytracingAccelerationStructure ReflectionScene : register(t2);
StructuredBuffer<float4> ReflectionMaterials : register(t3); // three float4 records / instance
StructuredBuffer<float3> ReflectionCornerNormals : register(t4); // local shading normals (authored or autosmooth), 3 corners / RT triangle
StructuredBuffer<uint> ReflectionNormalOffsets : register(t5); // per instance FIRST CORNER offset
ByteAddressBuffer ReflectionStudioRadiance : register(t6); // same RWIB as primary PBR
Texture2DMS<float2> ReflectionReceiverNormalsMS : register(t9); // precise nearest covered sample
#include "raster_reflection_pbr.hlsli"
#include "rw_beauty_reflection_maps.hlsli"
#ifdef RW_EXEC_ENABLE_GAS_CONTEXT
// Exact same 48-byte regional surface projection and resolver as RAW107.
struct RWBeautySurface {float4 baseMetallic;float4 roughCoat;uint normalStart;uint3 padding;};
StructuredBuffer<RWBeautySurface> ReflectionRegionalSurfaces : register(t135);
Texture2D<float4> ReflectionLobeFrames : register(t137);
Texture2D<float2> ReflectionLobeWeights : register(t138);
#define BeautySurfaces ReflectionRegionalSurfaces
#include "../rt_beauty/rw_rt_regional_surfaces.hlsli"
#undef BeautySurfaces
#endif
// RC53: deterministic spatial antialiasing of secondary DXR silhouettes.
// A single RayQuery per pixel cannot represent fractional hit coverage; primary
// MSAA does not change it. The 1..4 actual query count is clamped on the CPU
// by a fixed 1080p*4 budget before reaching quality.w. No frame history.
float3 rwUnprojectSubpixel(float2 pixelCoordinate,float z){
    float2 uv=(pixelCoordinate+0.5)/viewport.xy;
    float4 world=mul(inverseViewProjection,float4(uv.x*2.0-1.0,1.0-uv.y*2.0,z,1.0));
    return world.xyz/(abs(world.w)>1.0e-7?world.w:(world.w<0.0?-1.0e-7:1.0e-7));
}
// Estimate a planar receiver differential without tracing fictitious adjacent
// surface hits. Actual RayQuery origin and direction remain unchanged.
float3 rwReflectionFootprintOffset(float2 rayPixel,float2 offset,float depth,float3 receiver,float3 n,float3 direction,float hitT){
    float3 shift=rwUnprojectSubpixel(rayPixel+offset,depth)-rwUnprojectSubpixel(rayPixel,depth);
    float3 towardEye=rwUnprojectSubpixel(rayPixel+offset,0.0001)-(receiver+shift);
    float len2=dot(towardEye,towardEye);
    if(!isfinite(len2)||len2<1.0e-12f)return shift;
    return shift+hitT*(reflect(-towardEye*rsqrt(len2),n)-direction);
}
float2 rwReflectionSubpixel(uint count,uint sampleIndex){
    if(count==1u)return float2(0.0,0.0);
    if(count==2u)return sampleIndex==0u?float2(-0.25,-0.25):float2(0.25,0.25);
    if(count==3u){
        if(sampleIndex==0u)return float2(0.0,0.0);
        return sampleIndex==1u?float2(-0.3333,0.3333):float2(0.3333,-0.3333);
    }
    if(sampleIndex==0u)return float2(-0.25,-0.25);
    if(sampleIndex==1u)return float2(0.25,-0.25);
    if(sampleIndex==2u)return float2(-0.25,0.25);
    return float2(0.25,0.25);
}
// RC54-HF1: the receiver has ONE validated world-space surface point.
// The former code reconstructed a different ray origin for every subpixel
// from the SAME depth/normal, including subpixels outside the triangle at
// metallic silhouettes. Never synthesize surface ownership by offsetting XY.
#ifdef RW_EXEC_ENABLE_GAS_CONTEXT
#include "rw_gas_reflection_aov.h"
// The production RayQuery and its evaluated material write this bounded
// opt-in witness. No extra ray, material evaluation, or tone mapping.
RWByteAddressBuffer RW_ReflectionHitAov : register(u0);
uint rwReflectionAovAddress(int2 pixel,uint lobe){
    return ((uint(pixel.y)*uint(viewport.x)+uint(pixel.x))*RW_GAS_REFLECTION_AOV_LOBES+lobe)*RW_GAS_REFLECTION_AOV_STRIDE;
}
bool rwReflectionAovEnabled(){return (uint(viewport.z+.5f)&RW_GAS_REFLECTION_AOV_FLAG)!=0u;}
#endif
float3 rwDxrReflectionSample(int2 pixel,float receiverDepth,float3 receiverWorld,float3 n,
#ifdef RW_EXEC_ENABLE_GAS_CONTEXT
                             float3 original,float2 receiverOffset,float2 subpixel,float3 geometryNormal,bool independentLobe,uint lobe,uint sampleIndex){
#else
                             float3 original,float2 receiverOffset,float2 subpixel){
#endif
    // Supersampling perturbs the outgoing view direction, not the geometric
    // receiver position. The latter is anchored to an actually covered sample.
    float2 rayPixel=float2(pixel)+receiverOffset+subpixel;
    float3 towardEye=rwUnprojectSubpixel(rayPixel,0.0001)-receiverWorld;
    float viewLenSq=dot(towardEye,towardEye);
    if(viewLenSq<1.0e-12)return original;
    float3 view=towardEye*rsqrt(viewLenSq);
#ifdef RW_EXEC_ENABLE_GAS_CONTEXT
    if(independentLobe&&dot(n,view)<=0.0f)return original;
#endif
    if(dot(n,view)<0.0)n=-n;
    float3 direction=reflect(-view,n);
    float directionLenSq=dot(direction,direction);
    if(directionLenSq<1.0e-12)return original;
    direction*=rsqrt(directionLenSq);
    if(dot(direction,n)<.001)return original;
    // Bias is determined at the SAME receiver position for every ray.
    float3 adjacent=rwUnprojectSubpixel(float2(pixel)+receiverOffset+float2(1.0,0.0),receiverDepth);
    float bias=max(.002,length(adjacent-receiverWorld)*1.25);
    RayDesc ray;
#ifdef RW_EXEC_ENABLE_GAS_CONTEXT
    if(independentLobe&&(dot(view,geometryNormal)<=0.0f||dot(direction,geometryNormal)<=0.001f))return original;
    ray.Origin=receiverWorld+(independentLobe?geometryNormal:n)*bias;
#else
    ray.Origin=receiverWorld+n*bias;
#endif
    ray.Direction=direction;
    ray.TMin=max(.002,bias*.4);
    ray.TMax=max(ray.TMin+.001,quality.z);
#ifdef RW_EXEC_ENABLE_GAS_CONTEXT
    const bool writeAov=rwReflectionAovEnabled()&&sampleIndex==0u;
    const uint aovAddress=rwReflectionAovAddress(pixel,lobe);
    if(writeAov){
        RW_ReflectionHitAov.Store4(aovAddress,uint4(0u,0u,0u,3u));
        RW_ReflectionHitAov.Store4(aovAddress+144u,asuint(float4(ray.Origin,ray.TMin)));
        RW_ReflectionHitAov.Store4(aovAddress+160u,asuint(float4(ray.Direction,ray.TMax)));
    }
#endif
    RayQuery<RAY_FLAG_FORCE_OPAQUE> query;
    query.TraceRayInline(ReflectionScene,RAY_FLAG_FORCE_OPAQUE,0xff,ray);
    while(query.Proceed()){}
    if(query.CommittedStatus()!=COMMITTED_TRIANGLE_HIT)return original;
    uint instanceId=query.CommittedInstanceID();
#ifdef RW_EXEC_ENABLE_GAS_CONTEXT
    if(writeAov)RW_ReflectionHitAov.Store4(aovAddress,uint4(instanceId+1u,query.CommittedPrimitiveIndex()+1u,0u,2u));
    float2 evaluatedUv=0.0f;
#endif
    uint materialCount,materialStride,offsetCount,offsetStride,normalCount,normalStride;
    ReflectionMaterials.GetDimensions(materialCount,materialStride);ReflectionNormalOffsets.GetDimensions(offsetCount,offsetStride);ReflectionCornerNormals.GetDimensions(normalCount,normalStride);
    if(instanceId>=offsetCount||offsetStride!=4u||materialStride!=16u||normalStride!=12u||!rwHitCornerAddressValid(0u,instanceId)||!rwHitCornerSpanValid(materialCount,instanceId*3u))return float3(1,0,1);
    const uint start=ReflectionNormalOffsets[instanceId];
    if(!rwHitCornerAddressValid(start,query.CommittedPrimitiveIndex()))return float3(1,0,1);
    float4 albedoMetal=ReflectionMaterials[instanceId*3u];
    float4 material=ReflectionMaterials[instanceId*3u+1u];
    uint cornerBase=start+query.CommittedPrimitiveIndex()*3u;
    if(!rwHitCornerSpanValid(normalCount,cornerBase))return float3(1,0,1);
    float2 bary=query.CommittedTriangleBarycentrics();
    float3 weights=float3(1.0-bary.x-bary.y,bary.x,bary.y);
    if(!rwHitBaryValid(weights.x,weights.y,weights.z)||!all(isfinite(ReflectionCornerNormals[cornerBase]))||!all(isfinite(ReflectionCornerNormals[cornerBase+1u]))||!all(isfinite(ReflectionCornerNormals[cornerBase+2u])))return float3(1,0,1);
    float3 localNormalRaw=
        ReflectionCornerNormals[cornerBase+0u]*weights.x+
        ReflectionCornerNormals[cornerBase+1u]*weights.y+
        ReflectionCornerNormals[cornerBase+2u]*weights.z;
    float localLengthSq=dot(localNormalRaw,localNormalRaw);
    if(!isfinite(localLengthSq)||localLengthSq<1.0e-12)return float3(1,0,1);
    float3 localNormal=localNormalRaw*rsqrt(localLengthSq);
    float3x4 worldToObject=query.CommittedWorldToObject3x4();
    if(!rwHitMatrixFinite((float3x3)worldToObject))return float3(1,0,1);
    float3 hitNormalRaw=mul(localNormal,(float3x3)worldToObject);
    float normalLengthSq=dot(hitNormalRaw,hitNormalRaw);
    if(!isfinite(normalLengthSq)||normalLengthSq<1.0e-12)return float3(1,0,1);
    float3 hitNormal=hitNormalRaw*rsqrt(normalLengthSq);
    float3 hitPoint=ray.Origin+ray.Direction*query.CommittedRayT();
    if(!all(isfinite(hitPoint))||!rwHitDirectionValid(ray.Direction))return float3(1,0,1);
    float3 hitView=-ray.Direction;
    if(dot(hitNormal,hitView)<0.0)hitNormal=-hitNormal;
    float4 emission=ReflectionMaterials[instanceId*3u+2u];
#ifdef RW_EXEC_ENABLE_GAS_CONTEXT
    uint regionalCount,regionalStride;
    ReflectionRegionalSurfaces.GetDimensions(regionalCount,regionalStride);
    if(regionalStride!=48u||instanceId>=regionalCount)return float3(1,0,1);
    RWBeautySurface regional=ReflectionRegionalSurfaces[instanceId];
    uint owner=instanceId;
    if(regional.roughCoat.w!=-1.0f||regional.baseMetallic.x!=float(regionalCount)||regional.normalStart!=start||
       !rwRtResolveRegional(regional,query.CommittedGeometryIndex(),query.CommittedPrimitiveIndex(),owner))return float3(1,0,1);
    RWGasHit gasHit=rwGasDxrHit(RW_ReflectionGas,instanceId,query.CommittedGeometryIndex(),query.CommittedPrimitiveIndex(),owner,weights.x,weights.y,weights.z);
    if(gasHit.mesh==0xffffffffu||rwIndexedOwnerStatus(owner)!=RW_INDEX_OWNER_ACTIVE)return float3(1,0,1);
    albedoMetal=regional.baseMetallic;material=float4(regional.roughCoat.xy,1.0f,0.0f);emission=0.0f;
#else
    uint owner=instanceId;
#endif
    // S153: material.z is a CPU-authored map-presence flag, not an input value.
    // No map/corner reads for the legacy constant path.
    RW_OpaqueCoat coatParams=rwLegacyCoat();
    RW_OpaqueBaseSpec baseSpec=rwLegacyBaseSpec();
    const uint indexedOwnerState=rwIndexedOwnerStatus(owner);
    // CPU map-presence is not a license to ignore a live canonical owner.
    if(indexedOwnerState==RW_INDEX_OWNER_INVALID||(indexedOwnerState==RW_INDEX_OWNER_ACTIVE&&material.z<=0.5f))return float3(1,0,1);
    [branch]if(material.z>0.5f){
        float3 dx=rwReflectionFootprintOffset(rayPixel,float2(1,0),receiverDepth,receiverWorld,n,ray.Direction,query.CommittedRayT());
        float3 dy=rwReflectionFootprintOffset(rayPixel,float2(0,1),receiverDepth,receiverWorld,n,ray.Direction,query.CommittedRayT());
        rwReflectionEvaluate(owner,cornerBase,weights,(float3x3)worldToObject,
            (float3x3)query.CommittedObjectToWorld3x4(),ray.Direction,dx,dy,hitView,
            localNormal,hitNormal,albedoMetal,material,emission,coatParams,baseSpec RW_REFLECTION_GAS_ARG
#ifdef RW_EXEC_ENABLE_GAS_CONTEXT
            ,evaluatedUv
#endif
            );
    }
    if(!baseSpec.valid||coatParams.f0<0.0f)return float3(1,0,1);
    float3 hitRadiance=rwHitPbr(hitNormal,hitView,hitPoint,albedoMetal,material,coatParams,baseSpec);
    if(emission.w!=0.0)hitRadiance+=(emission.w<0.0?saturate(albedoMetal.rgb):emission.rgb)*abs(emission.w)*reflectedLightingB.y;
    // Invalid hit geometry must not poison the FP16 HDR frame; preserve
    // existing environment/studio radiance instead of fabricating white.
    if(!all(isfinite(hitRadiance)))return original;
#ifdef RW_EXEC_ENABLE_GAS_CONTEXT
    if(writeAov){
        RW_ReflectionHitAov.Store4(aovAddress+16u,asuint(float4(weights,query.CommittedRayT())));
        RW_ReflectionHitAov.Store4(aovAddress+32u,asuint(float4(evaluatedUv,albedoMetal.a,material.x)));
        RW_ReflectionHitAov.Store4(aovAddress+48u,asuint(float4(albedoMetal.rgb,material.y)));
        RW_ReflectionHitAov.Store4(aovAddress+64u,asuint(float4(hitNormal,0.0f)));
        RW_ReflectionHitAov.Store4(aovAddress+80u,asuint(float4(baseSpec.tangent,baseSpec.anisotropy)));
        RW_ReflectionHitAov.Store4(aovAddress+96u,asuint(float4(coatParams.frameNormal,coatParams.f0)));
        RW_ReflectionHitAov.Store4(aovAddress+112u,asuint(float4(coatParams.tangent,coatParams.anisotropy)));
        RW_ReflectionHitAov.Store4(aovAddress+128u,asuint(float4(hitPoint,1.0f)));
        RW_ReflectionHitAov.Store4(aovAddress,uint4(instanceId+1u,query.CommittedPrimitiveIndex()+1u,owner+1u,1u));
    }
#endif
    float distFade=1.0-.2*saturate(query.CommittedRayT()/max(.001,quality.z));
    return lerp(original,hitRadiance,distFade);
}
float3 rwDxrSceneReflection(int2 pixel,float depth,float mask,float3 original,uint frontSample){
#ifdef RW_EXEC_ENABLE_GAS_CONTEXT
    const float2 lobeWeights=ReflectionLobeWeights.Load(int3(clampPixel(pixel),0));
    if(!all(isfinite(lobeWeights)))return float3(1,0,1);
    const bool independentLobes=lobeWeights.x>=0.0f;
    if(independentLobes){if(any(lobeWeights>1.0f)||lobeWeights.y<0.0f)return float3(1,0,1);if(lobeWeights.x+lobeWeights.y<.035f)return original;}
    else
#endif
    if(mask<.035)return original;
    float2 encoded=ReflectionReceiverNormals.Load(int3(clampPixel(pixel),0));
    float2 receiverOffset=float2(0.0,0.0);
    [branch]if((uint(viewport.z+0.5)&17u)==17u){
        // MSAA depth and normal belong to the same covered sample, NOT to
        // an invented center-of-pixel surface. Hardware reports its position.
        encoded=ReflectionReceiverNormalsMS.Load(clampPixel(pixel),frontSample);
        receiverOffset=BeautyDepthMS.GetSamplePosition(int(frontSample));
    }
    float3 receiverWorld=rwUnprojectSubpixel(float2(pixel)+receiverOffset,depth);
    float3 n=rwOctDecode(encoded);
    const uint sampleCount=clamp(uint(quality.w+0.5),1u,4u);
    float3 reflectedSum=0.0;
#ifdef RW_EXEC_ENABLE_GAS_CONTEXT
    // One static RayQuery/material callsite even with two independent lobes.
    const float4 frames=ReflectionLobeFrames.Load(int3(clampPixel(pixel),0));
    const float3 geometryNormal=rwOctDecode(frames.zw);
    const float3 coatNormal=rwOctDecode(frames.xy);
    const float2 weights=independentLobes?lobeWeights/max(1.0f,lobeWeights.x+lobeWeights.y):float2(saturate(mask),0.0f);
    float3 delta=0.0f;
    [loop]for(uint lobe=0u;lobe<(independentLobes?2u:1u);++lobe){
        const float weight=weights[lobe];if(weight<=0.0f)continue;
        reflectedSum=0.0f;
        [loop]for(uint sampleIndex=0u;sampleIndex<sampleCount;++sampleIndex){
            reflectedSum+=rwDxrReflectionSample(pixel,depth,receiverWorld,lobe==0u?n:coatNormal,original,
                receiverOffset,rwReflectionSubpixel(sampleCount,sampleIndex),geometryNormal,independentLobes,lobe,sampleIndex);
        }
        if(independentLobes)delta+=weight*(reflectedSum/float(sampleCount)-original);
    }
    if(independentLobes)return original+saturate(quality.y)*delta;
#else
    [loop]for(uint sampleIndex=0u;sampleIndex<sampleCount;++sampleIndex){
        reflectedSum+=rwDxrReflectionSample(pixel,depth,receiverWorld,n,original,
            receiverOffset,rwReflectionSubpixel(sampleCount,sampleIndex));
    }
#endif
    // The sample origin stays fixed. Subpixel rays improve reflection contour
    // coverage without tracing from imaginary positions behind silhouettes.
    return lerp(original,reflectedSum/float(sampleCount),saturate(mask*quality.y));
}
float3 rwComposeDxrRadiance(int2 pixel,float depth,float coverage,uint frontSample){
    float3 result=sceneColor(pixel);
    if((uint(viewport.z+0.5)&17u)==17u&&coverage>0.0)result/=coverage;
    if(depth<.99999&&(uint(viewport.z+.5)&2u)!=0u){
        float ao=rwOcclusion(pixel,depth,quality.x)*saturate(viewport.w);
        result*=1.0-.82*saturate(ao);
    }
    if(depth<.99999&&(uint(viewport.z+.5)&8u)!=0u)
        result=rwDxrSceneReflection(pixel,depth,
            FrameColor.Load(int3(clampPixel(pixel),0)).a/max(coverage,0.0001),
            result,frontSample);
    return result;
}
float4 PSPostDXR(PostVertex input):SV_TARGET0{
    int2 pixel=int2(input.position.xy);
#ifdef RW_EXEC_ENABLE_GAS_CONTEXT
    if(rwReflectionAovEnabled()){
        [unroll]for(uint lobe=0u;lobe<RW_GAS_REFLECTION_AOV_LOBES;++lobe){
            const uint address=rwReflectionAovAddress(pixel,lobe);
            [unroll]for(uint offset=0u;offset<RW_GAS_REFLECTION_AOV_STRIDE;offset+=16u)
                RW_ReflectionHitAov.Store4(address+offset,uint4(0u,0u,0u,0u));
        }
    }
#endif
    float depth=sceneDepth(pixel);
    uint frontSample=0u;
    float coverage=rwBeautyCoverage(pixel,frontSample);
    float3 result=rwComposeDxrRadiance(pixel,depth,coverage,frontSample);
    float3 outputColor=rwPostOutput(result,uint(viewport.z+.5),depth);
    if((uint(viewport.z+0.5)&17u)==17u)
        outputColor=lerp(float3(.085,.105,.13),outputColor,coverage);
    return float4(outputColor,1.0);
}
float4 PSComposeHDRDXR(PostVertex input):SV_TARGET0 {
    int2 pixel=int2(input.position.xy);
    float depth=sceneDepth(pixel);
    // Native 1x DLAA: covered sample #0, no MSAA coverage resolve.
    const float alpha=FrameColor.Load(int3(clampPixel(pixel),0)).a;
    return float4(rwComposeDxrRadiance(pixel,depth,1.0,0u),alpha);
}
#endif
// D3D12 depth resolve via pixel shader, not the color ResolveSubresource API.
// Closest depth preserves occlusion for 1x geometry grid and native gizmos.
#ifndef RW_POST_DXR
float PSResolveDepth(PostVertex input):SV_Depth {
    int2 p=int2(input.position.xy);
    float result=1.0;
    [unroll]for(int sample=0;sample<4;++sample)
        result=min(result,FrameDepthMS.Load(p,sample));
    return result;
}

#endif // !RW_POST_DXR: multisample depth-only shader
