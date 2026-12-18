// RW_KERNEL_GPU / RC54 Beauty-only edge reconstruction pass.
// Applies AFTER HDR DXR/SSR composition + tone mapping but BEFORE CAD overlays.
// Not DLAA, not DLSS: deliberately no temporal history, motion vectors or jitter.
// The primary anti-halo correction is exact MSAA foreground coverage in PSPost.
Texture2D<float4> BeautyComposited : register(t0);
Texture2D<float> BeautyResolvedDepth : register(t1);
cbuffer PostConfig : register(b0) {
    float4 viewport;
    float4 quality;
    row_major float4x4 inverseViewProjection;
    row_major float4x4 viewProjection;
    float4 lightingA,lightingB,lightingC;
};
struct PostVertex {float4 position:SV_POSITION;};
int2 rwClampPixel(int2 p){return clamp(p,int2(0,0),int2(int(viewport.x)-1,int(viewport.y)-1));}
float3 rwColor(int2 p){return BeautyComposited.Load(int3(rwClampPixel(p),0)).rgb;}
float rwLuma(float3 c){return dot(c,float3(0.2126,0.7152,0.0722));}
float4 PSBeautyEdgeAA(PostVertex input):SV_TARGET0 {
    int2 p=int2(input.position.xy);
    const float3 c=rwColor(p);
    const float3 l=rwColor(p+int2(-1,0)),r=rwColor(p+int2(1,0));
    const float3 u=rwColor(p+int2(0,-1)),d=rwColor(p+int2(0,1));
    const float y=rwLuma(c);
    float gx=max(abs(y-rwLuma(l)),abs(y-rwLuma(r)));
    float gy=max(abs(y-rwLuma(u)),abs(y-rwLuma(d)));
    float contrast=max(gx,gy);
    // Do not soften low-contrast PBR textures or smooth shading.
    if(contrast<0.065)return float4(c,1.0);
    // Distinguish jagged depth silhouettes from fine secondary-reflection edges.
    // Depth is read-only and overlays are added strictly after this pass.
    float z=BeautyResolvedDepth.Load(int3(rwClampPixel(p),0));
    int2 a=gx>=gy?int2(1,0):int2(0,1);
    float zl=BeautyResolvedDepth.Load(int3(rwClampPixel(p-a),0));
    float zr=BeautyResolvedDepth.Load(int3(rwClampPixel(p+a),0));
    float depthEdge=(abs(z-zl)>0.001||abs(z-zr)>0.001)?1.0:0.0;
    float edgeStrength=saturate((contrast-0.065)*5.0)*(depthEdge>0.5?0.38:0.28);
    float3 neighbor=(rwColor(p-a)+rwColor(p+a))*0.5;
    // Bounded two-sided reconstruction: never create a color outside local range.
    float3 result=lerp(c,neighbor,edgeStrength);
    float3 minimumColor=min(c,min(rwColor(p-a),rwColor(p+a)));
    float3 maximumColor=max(c,max(rwColor(p-a),rwColor(p+a)));
    return float4(clamp(result,minimumColor,maximumColor),1.0);
}
