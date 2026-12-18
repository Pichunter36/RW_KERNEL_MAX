// RW08 I4 / GPU-native semantic line overlay. One camera, physical viewport.
// World lines and screen-anchored gizmo segments share the same pass.
cbuffer OverlayConstants : register(b0) {
 row_major float4x4 viewProjection;
 float4 startWorldWidth;  // xyz; width physical pixels
 float4 endWorldFlags;    // xyz; flags as numeric float
 float4 strokeColor;
 float4 screenOffsets;    // ax,ay,bx,by in physical pixels
 float4 viewportStyle;   // physical width,height, dash period, unused
};
struct StrokeOut {
 float4 position : SV_Position;
 float distanceFromCenterPx : TEXCOORD0;
 float alongLinePx : TEXCOORD1;
 float halfWidthPx : TEXCOORD2;
 float4 color : COLOR0;
 nointerpolation uint flags : TEXCOORD3;
};
StrokeOut VSStroke(uint id:SV_VertexID) {
 const uint corner[6]={0,1,2,2,1,3};
 uint v=corner[id];
 uint flags=(uint)round(endWorldFlags.w);
 float4 ca=mul(viewProjection,float4(startWorldWidth.xyz,1));
 float4 cb=(flags & 8u)?ca:mul(viewProjection,float4(endWorldFlags.xyz,1));
 StrokeOut o;
 o.color=strokeColor;o.flags=flags;
 if(ca.w<=1e-6||cb.w<=1e-6){
   o.position=float4(0,0,-1,1);o.distanceFromCenterPx=0;
   o.alongLinePx=0;o.halfWidthPx=0;return o;
 }
 float2 size=viewportStyle.xy;
 float2 a=((ca.xy/ca.w)*float2(.5,-.5)+.5)*size;
 float2 b=((cb.xy/cb.w)*float2(.5,-.5)+.5)*size;
 if(flags & 8u){a+=screenOffsets.xy;b+=screenOffsets.zw;}
 float2 ab=b-a;
 float lengthPx=max(length(ab),.0001);
 float2 normal=float2(-ab.y,ab.x)/lengthPx;
 float side=(v & 1u)?1.0:-1.0;
 float t=v>=2u?1.0:0.0;
 float halfWidth=max(startWorldWidth.w*.5,.25);
 float2 pixel=lerp(a,b,t)+normal*side*(halfWidth+.75);
 float2 ndc=(pixel/size*2.0-1.0)*float2(1,-1);
 float4 clip=t>0.5?cb:ca;
 o.position=float4(ndc*clip.w,clip.z,clip.w);
 o.distanceFromCenterPx=side*(halfWidth+.75);
 o.alongLinePx=t*lengthPx;o.halfWidthPx=halfWidth;
 return o;
}
float4 PSStroke(StrokeOut input):SV_TARGET0 {
 float coverage=saturate(input.halfWidthPx+.5-abs(input.distanceFromCenterPx));
 if(input.flags & 4u){
  if(fmod(input.alongLinePx,12.0)>7.5)discard;
 }
 if(coverage<.01)discard;
 return float4(input.color.rgb,input.color.a*coverage);
}
