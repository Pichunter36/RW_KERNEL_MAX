// RW_KERNEL_GPU / RT_MOTION_0F-4B2: TEST-only previous-space confidence.
// Input gradients are written by the matched-seed raygen at selectedTap (prevUV).
// No camera/MV reprojection here: RELAX itself fetches at prevUVSMB.
// No matched pair -> confidence 1 (neutral); disocclusion remains owned by NRD.
// This is an experimental LIGHTING history signal, not an instance-ID proxy.
Texture2D<uint> GradientDiffuse : register(t0);
Texture2D<uint> GradientSpecular : register(t1);
Texture2D<uint> PreviousId : register(t2);
Texture2D<float> PreviousViewZ : register(t3);
Texture2D<float4> PreviousGeometry : register(t4);
RWTexture2D<float> ConfidenceDiffuse : register(u0);
RWTexture2D<float> ConfidenceSpecular : register(u1);
cbuffer Parameters : register(b0){
    uint2 Extent;
    float DiffuseGain;
    float SpecularGain;
};
float decoded(uint code){return float(code-1u)/4095.875f;}
bool validDepth(float z){return isfinite(z)&&z>0.0f;}
float smoothGradient(int2 p,bool diffuse){
    const uint centerId=PreviousId.Load(int3(p,0));
    const float centerZ=PreviousViewZ.Load(int3(p,0));
    const float3 centerN=PreviousGeometry.Load(int3(p,0)).xyz;
    if(centerId==0xffffffffu||!validDepth(centerZ)||
       !all(isfinite(centerN))||dot(centerN,centerN)<0.5f)
        return -1.0f;
    float sum=0.0f,total=0.0f;
    [unroll]for(int dy=-1;dy<=1;++dy){
        [unroll]for(int dx=-1;dx<=1;++dx){
            const int2 q=p+int2(dx,dy);
            if(any(q<int2(0,0))||any(q>=int2(Extent)))continue;
            if(PreviousId.Load(int3(q,0))!=centerId)continue;
            const float z=PreviousViewZ.Load(int3(q,0));
            if(!validDepth(z)||abs(z-centerZ)>max(0.025f,0.02f*centerZ))continue;
            const float3 n=PreviousGeometry.Load(int3(q,0)).xyz;
            if(!all(isfinite(n))||dot(centerN,n)<0.9f)continue;
            const uint code=diffuse?GradientDiffuse.Load(int3(q,0)):
                GradientSpecular.Load(int3(q,0));
            if(code==0u)continue; // absent pair, NOT zero-gradient evidence
            const float weight=(dx==0&&dy==0)?1.0f:((dx==0||dy==0)?0.5f:0.25f);
            sum+=weight*decoded(code);total+=weight;
        }
    }
    return total>0.0f?sum/total:-1.0f;
}
[numthreads(8,8,1)]
void main(uint3 tid:SV_DispatchThreadID){
    if(any(tid.xy>=Extent))return;
    const int2 pixel=int2(tid.xy);
    const float d=smoothGradient(pixel,true);
    const float s=smoothGradient(pixel,false);
    // RELAX: 1 = keep history, 0 = fully discard. Conservative bounded
    // mapping until calibrated on hardware. Separate per-lobe controls.
    ConfidenceDiffuse[pixel]=(d<0.0f)?1.0f:
        clamp(exp2(-max(0.0f,DiffuseGain)*d),0.15f,1.0f);
    ConfidenceSpecular[pixel]=(s<0.0f)?1.0f:
        clamp(exp2(-max(0.0f,SpecularGain)*s),0.15f,1.0f);
}
