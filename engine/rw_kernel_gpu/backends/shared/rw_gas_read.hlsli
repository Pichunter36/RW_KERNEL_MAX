#ifndef RW_GAS_READ_HLSLI
#define RW_GAS_READ_HLSLI
// Private GAS bank /1. The actual hit resolver supplies the MAS owner and
// original triangle, never a descriptor-relative primitive or arbitrary owner.
// This header is shared with the portable exact layout/bounds oracle.
#ifdef __cplusplus
#include <cstdint>
#include <cstring>
#include <cmath>
using uint=std::uint32_t;
inline float rwGasFloat(uint u){float f;std::memcpy(&f,&u,4);return f;}
inline bool rwGasFinite(float f){return std::isfinite(f);}
#else
float rwGasFloat(uint u){return asfloat(u);}
bool rwGasFinite(float f){return isfinite(f);}
#endif
static const uint RW_GAS_ABSENT=0u;
static const uint RW_GAS_ACTIVE=1u;
static const uint RW_GAS_INVALID=2u;
struct RWGasSample {float x,y,z,w;uint status;};
#ifdef __cplusplus
template<class Bank> inline RWGasSample rwGasSample(const Bank& bank,
#else
RWGasSample rwGasSample(ByteAddressBuffer bank,
#endif
 uint instance,uint mesh,uint originalPrimitive,uint owner,uint ordinal,uint domain,uint semantic,float b0,float b1,float b2){
 RWGasSample outv;outv.x=0;outv.y=0;outv.z=0;outv.w=0;outv.status=RW_GAS_INVALID;
 uint bytes=0;bank.GetDimensions(bytes);
 if(bytes==0){outv.status=RW_GAS_ABSENT;return outv;}
 if(bytes<32||bytes%4!=0||bytes>16u*1024u*1024u)return outv;
 uint abi=bank.Load(0),ni=bank.Load(4),nm=bank.Load(8),nb=bank.Load(12),nx=bank.Load(16),nv=bank.Load(20);
 if(abi!=0x47415301u||ni==0||ni>20000u||nm==0||nm>20000u||nb==0||nb>65536u||nx>2097152u||nv>262144u||bank.Load(24)!=0||bank.Load(28)!=0)return outv;
 uint meshBase=8+4*ni,bindBase=meshBase+4*nm,indexBase=bindBase+8*nb,valueBase=indexBase+nx;
 if(valueBase+nv!=bytes/4||instance>=ni||mesh>=nm||owner>=20000u||domain>1||semantic>1)return outv;
 float sum=b0+b1+b2;
 if(!rwGasFinite(b0)||!rwGasFinite(b1)||!rwGasFinite(b2)||b0<0||b1<0||b2<0||b0>1||b1>1||b2>1||sum<0.999998f||sum>1.000002f)return outv;
 uint ip=8+4*instance,im=bank.Load(4*ip),nt=bank.Load(4*(ip+1)),first=bank.Load(4*(ip+2)),count=bank.Load(4*(ip+3));
 if(im!=mesh||nt==0||nt>0x55555555u||originalPrimitive>=nt||first>nb||count>nb-first)return outv;
 uint mp=meshBase+4*mesh,ix=bank.Load(4*mp),nix=bank.Load(4*(mp+1)),np=bank.Load(4*(mp+2));
 if(np==0||ix>nx||nix>nx-ix||(nix!=0&&nix!=3*nt)||bank.Load(4*(mp+3))!=0)return outv;
 // Sorted pair binary search, bounded by the exact instance row.
 uint lo=first,hi=first+count;
 while(lo<hi){uint mid=lo+(hi-lo)/2;uint p=bindBase+8*mid;uint o=bank.Load(4*p),d=bank.Load(4*(p+1));if(o<owner||(o==owner&&d<ordinal))lo=mid+1;else hi=mid;}
 if(lo>=first+count){outv.status=RW_GAS_ABSENT;return outv;}
 uint bp=bindBase+8*lo;
 if(bank.Load(4*bp)!=owner||bank.Load(4*(bp+1))!=ordinal){outv.status=RW_GAS_ABSENT;return outv;}
 if(bank.Load(4*(bp+2))!=domain||bank.Load(4*(bp+3))!=semantic||bank.Load(4*(bp+6))!=0||bank.Load(4*(bp+7))!=0)return outv;
 uint v=bank.Load(4*(bp+4)),n=bank.Load(4*(bp+5)),arity=semantic==0?4u:1u;
 if(n!=(domain==0?np:3*nt)||v>nv||n>(nv-v)/arity)return outv;
 uint a=3*originalPrimitive,c=a+1,d=a+2;
 if(domain==0){if(nix!=3*nt)return outv;a=bank.Load(4*(indexBase+ix+a));c=bank.Load(4*(indexBase+ix+c));d=bank.Load(4*(indexBase+ix+d));}
 if(a>=n||c>=n||d>=n)return outv;
 float result[4];result[0]=0;result[1]=0;result[2]=0;result[3]=0;
 for(uint k=0;k<arity;k++){
  float x=rwGasFloat(bank.Load(4*(valueBase+v+a*arity+k))),y=rwGasFloat(bank.Load(4*(valueBase+v+c*arity+k))),z=rwGasFloat(bank.Load(4*(valueBase+v+d*arity+k)));
  if(!rwGasFinite(x)||!rwGasFinite(y)||!rwGasFinite(z)||x<0||y<0||z<0||((semantic==1||k==3)&&(x>1||y>1||z>1)))return outv;
  float q=x*(b0/sum)+y*(b1/sum)+z*(b2/sum);if(!rwGasFinite(q))return outv;result[k]=q;
 }
 outv.x=result[0];outv.y=result[1];outv.z=result[2];outv.w=result[3];outv.status=RW_GAS_ACTIVE;return outv;
}
// Opcode 13 uses the ordinary 64-byte VM record. meta[5] is the
// owner-local selector ordinal, meta[6] = domain | (projection << 1).
// RGB=0, R/G/B/A=1..4, Mask=5. Unused operands and lanes must be empty.
struct RWGasHit {uint instance,mesh,originalPrimitive,owner;float b0,b1,b2;};
// The admitted DXR path uses one BLAS geometry per source mesh, with the
// original triangle order. InstanceID is the regional instance ordinal.
// This helper does not resolve MAS; the existing hit resolver supplies owner.
// The span is the exact admitted indexed draw range, not a guessed offset.
#ifdef __cplusplus
template<class Bank> inline RWGasHit rwGasRasterHit(const Bank& bank,
#else
RWGasHit rwGasRasterHit(ByteAddressBuffer bank,
#endif
 uint instance,uint mesh,uint first,uint count,uint primitive,uint owner,float b0,float b1,float b2){
 RWGasHit hit;hit.instance=instance;hit.mesh=0xffffffffu;hit.originalPrimitive=0xffffffffu;hit.owner=owner;hit.b0=b0;hit.b1=b1;hit.b2=b2;
 uint bytes=0;bank.GetDimensions(bytes);
 if(bytes<32u||bytes%4u||bytes>16u*1024u*1024u||bank.Load(0)!=0x47415301u)return hit;
 uint ni=bank.Load(4),nm=bank.Load(8);
 if(!ni||ni>20000u||!nm||nm>20000u||instance>=ni||mesh>=nm||8u+4u*ni+4u*nm>bytes/4u)return hit;
 uint row=8u+4u*instance,nt=bank.Load(4u*(row+1u));
 if(bank.Load(4u*row)!=mesh||!count||first>nt||count>nt-first||primitive>=count)return hit;
 hit.mesh=mesh;hit.originalPrimitive=first+primitive;return hit;
}
#ifdef __cplusplus
template<class Bank> inline RWGasHit rwGasDxrHit(const Bank& bank,
#else
RWGasHit rwGasDxrHit(ByteAddressBuffer bank,
#endif
 uint instance,uint geometry,uint primitive,uint owner,float b0,float b1,float b2){
 RWGasHit hit;hit.instance=instance;hit.mesh=0xffffffffu;hit.originalPrimitive=primitive;hit.owner=owner;hit.b0=b0;hit.b1=b1;hit.b2=b2;
 uint bytes=0;bank.GetDimensions(bytes);
 if(geometry!=0u||bytes<32u||bytes%4u||bytes>16u*1024u*1024u)return hit;
 if(bank.Load(0)!=0x47415301u)return hit;
 uint ni=bank.Load(4),nm=bank.Load(8);
 if(!ni||ni>20000u||!nm||nm>20000u||instance>=ni||8u+4u*ni+4u*nm>bytes/4u)return hit;
 uint row=8u+4u*instance,mesh=bank.Load(4u*row),count=bank.Load(4u*(row+1u));
 if(mesh<nm&&primitive<count)hit.mesh=mesh;
 return hit; // rwGasSample independently checks the complete bank and hit.
}
#ifdef __cplusplus
inline bool rwGasInstructionValid(uint op,uint kind,uint a,uint b,uint c,uint ordinal,uint packed,uint spare,bool zeroData){
#else
bool rwGasInstructionValid(uint op,uint kind,uint a,uint b,uint c,uint ordinal,uint packed,uint spare,bool zeroData){
#endif
 uint projection=packed>>1;
 return op==13u&&a==0xffffffffu&&b==0xffffffffu&&c==0xffffffffu&&ordinal<65536u&&projection<=5u&&spare==0u&&zeroData&&kind==(projection==0u?3u:(projection==5u?2u:1u));
}
#ifdef __cplusplus
template<class Bank> inline RWGasSample rwGasInstructionSample(const Bank& bank,RWGasHit hit,uint op,uint kind,uint a,uint b,uint c,uint ordinal,uint packed,uint spare,bool zeroData){
#else
RWGasSample rwGasInstructionSample(ByteAddressBuffer bank,RWGasHit hit,uint op,uint kind,uint a,uint b,uint c,uint ordinal,uint packed,uint spare,bool zeroData){
#endif
 RWGasSample outv;outv.x=0;outv.y=0;outv.z=0;outv.w=0;outv.status=RW_GAS_INVALID;
 if(!rwGasInstructionValid(op,kind,a,b,c,ordinal,packed,spare,zeroData))return outv;
 uint projection=packed>>1,semantic=projection==5u?1u:0u;
 RWGasSample q=rwGasSample(bank,hit.instance,hit.mesh,hit.originalPrimitive,hit.owner,ordinal,packed&1u,semantic,hit.b0,hit.b1,hit.b2);
 // An instruction is an expected binding: ABSENT is an active error, never
 // fallback or zero. Only normalized projected lanes enter the existing VM.
 if(q.status!=RW_GAS_ACTIVE)return outv;
 if(projection==0u){outv.x=q.x;outv.y=q.y;outv.z=q.z;}
 else {outv.x=projection==2u?q.y:(projection==3u?q.z:(projection==4u?q.w:q.x));}
 if(outv.x<0||outv.x>1||outv.y<0||outv.y>1||outv.z<0||outv.z>1)return outv;
 outv.status=RW_GAS_ACTIVE;return outv;
}
#endif
