// RW_KERNEL_GPU S20D: independently built native compositor.
// This file and the path tracer require NO NRD/NRI headers, DLLs or bridge.
// Private compositor bindings match the S20D shared D3D12 root signature.
RWTexture2D<float4> OutColor : register(u0);
Texture2D<float4> DiffFactor : register(t2);
Texture2D<float4> SpecFactor : register(t3);
Texture2D<float4> SpecMean : register(t10);
Texture2D<float4> DiffMean : register(t12);
Texture2D<float4> Shading : register(t13);
Texture2D<float4> Geometry : register(t14);
Texture2D<uint> Instance : register(t15);
Texture2D<float2> Coverage : register(t17);
Texture2D<uint> IdentityAnchor : register(t18);
Texture2D<float4> PhysicalMeanHDR : register(t19);
Texture2D<float4> PrimaryEmissionMean : register(t24);
cbuffer FrameData : register(b0) {
    uint Width;uint Height;float Exposure;uint DebugView;
    uint SourceWidth;uint SourceHeight;float PlaneDepthThreshold;uint Reserved;
    column_major float4x4 ClipToView;
    column_major float4x4 WorldToView;
};
float3 tone(float3 rgb){
    float3 x=max(rgb,0.0f)*max(Exposure,0.001f);
    x=saturate((x*(2.51f*x+0.03f))/(x*(2.43f*x+0.59f)+0.14f));
    float3 lo=x*12.92f;
    float3 hi=1.055f*pow(max(x,0.0f),1.0f/2.4f)-0.055f;
    return saturate(lerp(lo,hi,step(0.0031308f,x)));
}
bool mixed(int2 p){
    const float2 cov=Coverage.Load(int3(p,0));
    return ((cov.x>0.000001f && cov.x<0.999999f)||cov.y<0.999999f);
}
float3 signal(int2 p,bool spec){
    return max(spec?SpecMean.Load(int3(p,0)).rgb:DiffMean.Load(int3(p,0)).rgb,0.0f);
}
float3 factor(int2 p,bool spec){
    return spec?SpecFactor.Load(int3(p,0)).rgb:DiffFactor.Load(int3(p,0)).rgb;
}
float3 bilateral(int2 p,bool spec){
    const float3 center=signal(p,spec);
    const uint id=Instance.Load(int3(p,0));
    const float4 g=Geometry.Load(int3(p,0));
    const float4 s=Shading.Load(int3(p,0));
    if(mixed(p)||id==0xffffffffu||g.w<=0.0f||g.w>=500000.0f)return center;
    const float3 n=normalize(s.xyz);
    const float3 fn=normalize(g.xyz);
    const float3 f=factor(p,spec);
    const float centerLum=dot(center,float3(0.2126f,0.7152f,0.0722f));
    float3 sum=0.0f;float weightSum=0.0f;
    const int2 ext=int2(SourceWidth,SourceHeight);
    [unroll]for(int y=-2;y<=2;++y){
        [unroll]for(int x=-2;x<=2;++x){
            const int2 q=p+int2(x,y);
            if(any(q<0)||any(q>=ext)||mixed(q))continue;
            if(Instance.Load(int3(q,0))!=id || IdentityAnchor.Load(int3(q,0))!=IdentityAnchor.Load(int3(p,0)))continue;
            const int2 m=p+int2(x/2,y/2);
            if(Instance.Load(int3(m,0))!=id)continue;
            const float4 gq=Geometry.Load(int3(q,0));
            if(!isfinite(gq.w)||gq.w<=0.0f||abs(gq.w-g.w)>max(0.5f,g.w*0.005f))continue;
            if(dot(fn,normalize(gq.xyz))<0.65f)continue;
            const float4 sq=Shading.Load(int3(q,0));
            const float dn=saturate(dot(n,normalize(sq.xyz)));
            if(dn<0.85f||abs(sq.w-s.w)>0.08f)continue;
            const float3 fq=factor(q,spec);
            if(length(f-fq)>0.12f*max(length(f),0.1f))continue;
            const float3 v=signal(q,spec);
            const float lum=dot(v,float3(0.2126f,0.7152f,0.0722f));
            const float w=exp(-0.3f*float(x*x+y*y))*pow(dn,24.0f)*
                exp(-abs(gq.w-g.w)/max(0.5f,g.w*0.003f))*
                exp(-abs(log(1.0f+lum)-log(1.0f+centerLum))*1.2f);
            sum+=v*w;weightSum+=w;
        }
    }
    return weightSum>1e-6f?sum/weightSum:center;
}
float3 linearColor(int2 p){
    // Independent physical path tracer mean: NO demod/remod or spatial filter.
    if(DebugView==125u || (DebugView>=126u && DebugView<=132u))
        return max(PhysicalMeanHDR.Load(int3(p,0)).rgb,0.0f);
    if(DebugView==119u || DebugView==120u || DebugView==124u){
        if(Instance.Load(int3(p,0))==0xffffffffu)
            return saturate(PhysicalMeanHDR.Load(int3(p,0)).rgb);
        return saturate(signal(p,false));
    }
    if(mixed(p))return max(PhysicalMeanHDR.Load(int3(p,0)).rgb,0.0f);
    if(Instance.Load(int3(p,0))==0xffffffffu)return max(PhysicalMeanHDR.Load(int3(p,0)).rgb,0.0f);
    const bool filter=DebugView==106u;
    const float3 d=(filter?bilateral(p,false):signal(p,false))*factor(p,false);
    const float3 s=(filter?bilateral(p,true):signal(p,true))*factor(p,true);
    const float3 le=(Reserved&16u)!=0u?PrimaryEmissionMean.Load(int3(p,0)).rgb:0.0f;
    return max(d+s,0.0f)+le;
}
float3 displayColor(float3 linear){
    return (DebugView==119u || DebugView==120u || DebugView==124u ||
            DebugView==127u || DebugView==128u)?saturate(linear):tone(linear);
}
#include "rw_mat166_raw_compare.hlsli"
float4 rwMat166Atlas(uint2 pixel){
    const uint2 quadrant=rwMat166Quadrant(pixel,uint2(Width,Height));
    const int2 q=rwMat166Source(pixel,uint2(Width,Height),uint2(SourceWidth,SourceHeight),quadrant);
    const float3 physical=max(PhysicalMeanHDR.Load(int3(q,0)).rgb,0.0f);
    const float3 reconstructed=linearColor(q);
    if(!all(isfinite(physical))||!all(isfinite(reconstructed)))return float4(1,0,1,1);
    if(quadrant.y==0u)return float4(tone(quadrant.x==0u?physical:reconstructed),1.0f);
    if(quadrant.x==0u)return float4(rwMat166Error(physical,reconstructed),1.0f);
    return float4(rwMat166Mask(Coverage.Load(int3(q,0)),Instance.Load(int3(q,0)),false),1.0f);
}

[numthreads(8,8,1)]
void main(uint3 id:SV_DispatchThreadID){
    const uint2 p=id.xy;
    if(p.x>=Width||p.y>=Height)return;
    if(DebugView==107u && (Reserved&8u)!=0u){OutColor[p]=rwMat166Atlas(p);return;}
    // No silent rendering of an unsupported mode if mistakenly routed here.
    if(DebugView!=106u && DebugView!=107u && (DebugView<110u||DebugView>132u)){OutColor[p]=float4(1,0,1,1);return;}
    if(SourceWidth==Width && SourceHeight==Height){OutColor[p]=float4(displayColor(linearColor(int2(p))),1);return;}
    const float2 pos=(float2(p)+0.5f)*float2(SourceWidth,SourceHeight)/float2(Width,Height)-0.5f;
    const int2 lo=int2(floor(pos));const float2 t=saturate(pos-float2(lo));
    const int2 hi=int2(SourceWidth,SourceHeight)-1;
    const int2 center=clamp(int2(floor(pos+0.5f)),int2(0,0),hi);
    const uint idCenter=Instance.Load(int3(center,0));
    const float z=Geometry.Load(int3(center,0)).w;
    const float3 n=Shading.Load(int3(center,0)).xyz;
    const int2 taps[4]={clamp(lo,0,hi),clamp(lo+int2(1,0),0,hi),
        clamp(lo+int2(0,1),0,hi),clamp(lo+int2(1,1),0,hi)};
    const float w[4]={(1-t.x)*(1-t.y),t.x*(1-t.y),(1-t.x)*t.y,t.x*t.y};
    float3 rgb=0;float total=0;
    [unroll]for(uint i=0;i<4;++i){
        const int2 q=taps[i];
        if(Instance.Load(int3(q,0))!=idCenter)continue;
        if(idCenter!=0xffffffffu){
            const float zz=Geometry.Load(int3(q,0)).w;
            if(abs(z-zz)>max(0.5f,z*0.005f)||dot(n,Shading.Load(int3(q,0)).xyz)<0.65f)continue;
        }
        rgb+=linearColor(q)*w[i];total+=w[i];
    }
    OutColor[p]=float4(displayColor(total>1e-6f?rgb/total:linearColor(center)),1);
}
