// I3 native procedural working-plane grid; D3D12 depth-tested, no WebGL.
// All public matrices column-major; uploaded roots are transposed to row-major.
cbuffer GridConstants : register(b0) {
  row_major float4x4 invViewProjection;
  row_major float4x4 viewProjection;
  float4 gridMetrics; // width, height, step, major_every
  float4 gridStyle;   // alpha, line_width_px, plane_z, 0
};
struct GridVertex { float4 position : SV_Position; };
GridVertex VSGrid(uint id : SV_VertexID) {
  float2 pos = float2(id == 2 ? 3 : -1, id == 1 ? 3 : -1);
  GridVertex o; o.position = float4(pos, 0, 1); return o;
}
struct GridFragment {float4 color:SV_TARGET0; float depth:SV_Depth;};
float distancePx(float coord, float step, float footprint) {
  float c = abs(frac(coord / step + 0.5) - 0.5) * step;
  return c / max(footprint, 1e-7);
}
GridFragment PSGrid(GridVertex input) {
  float2 uv = input.position.xy / gridMetrics.xy;
  float2 ndc = float2(2.0*uv.x-1.0,1.0-2.0*uv.y);
  float4 nearH = mul(invViewProjection,float4(ndc,0,1));
  float4 farH = mul(invViewProjection,float4(ndc,1,1));
  if(abs(nearH.w)<1e-7 || abs(farH.w)<1e-7) discard;
  float3 nearP=nearH.xyz/nearH.w, farP=farH.xyz/farH.w;
  float dz=farP.z-nearP.z;
  if(abs(dz)<1e-7) discard;
  float t=(gridStyle.z-nearP.z)/dz;
  if(t<0 || t>1)discard;
  float3 hit=lerp(nearP,farP,t);
  float4 clip=mul(viewProjection,float4(hit,1));
  if(clip.w<=1e-6)discard;
  float depth=clip.z/clip.w;
  if(depth<0||depth>1)discard;
  float2 footprint=max(fwidth(hit.xy),float2(1e-5,1e-5));
  float step=max(gridMetrics.z,1e-5);
  float major=step*max(gridMetrics.w,1.0);
  float minorDist=min(distancePx(hit.x,step,footprint.x),distancePx(hit.y,step,footprint.y));
  float majorDist=min(distancePx(hit.x,major,footprint.x),distancePx(hit.y,major,footprint.y));
  float axisX=abs(hit.y)/footprint.y;
  float axisY=abs(hit.x)/footprint.x;
  // Analytic coverage of a thin line, in physical pixels; no dither texture.
  // A 0.55px line remains crisp without the former >2px bright stripe.
  float halfWidth=clamp(gridStyle.y*0.5,0.15,0.8);
  float minorMask=saturate(halfWidth+0.5-minorDist);
  float majorMask=saturate(halfWidth+0.58-majorDist);
  float axisMask=saturate(halfWidth+0.75-min(axisX,axisY));
  // A projected minor cell smaller than a few physical pixels aliases and
  // creates heavy perspective moire. Suppress it smoothly before the horizon.
  float pixelFootprint=max(footprint.x,footprint.y);
  float minorPx=step/pixelFootprint;
  float majorPx=major/pixelFootprint;
  // Never rasterize a periodic signal after its projected cell approaches
  // Nyquist. At grazing incidence fwidth(hit.xy) becomes enormous and the
  // earlier thresholds (3..11 px) caused dotted/hatched moire in the distance.
  float minorFade=smoothstep(16.0,32.0,minorPx);
  float majorFade=smoothstep(14.0,28.0,majorPx);
  float incidence=abs(normalize(farP-nearP).z);
  float grazingFade=smoothstep(0.035,0.14,incidence);
  float visibility=max(minorMask*0.13*minorFade,max(majorMask*0.37*majorFade,axisMask*0.72));
  visibility*=grazingFade;
  if(visibility<0.002)discard;
  float3 c= axisX<axisY ? float3(0.76,0.30,0.24) : float3(0.28,0.65,0.86);
  c=lerp(float3(0.47,0.53,0.59),c,axisMask);
  GridFragment o; o.color=float4(c,saturate(visibility*gridStyle.x));o.depth=depth;
  return o;
}
