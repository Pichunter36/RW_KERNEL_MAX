import numpy as np
from scipy.special import gammaln
from numpy.polynomial.chebyshev import chebvander2d,chebval2d,chebfit,chebval,cheb2poly
from pathlib import Path
# physical normalized values from existing generator (same exact quadrature)
exec((Path(__file__).resolve().parent/'generate_wb41_fuzz_moments.py').read_text().split('A=25;')[0])
A=25; M=49
R=np.geomspace(.005,1,A);V=np.linspace(0,1,M)**2
G=np.array([grazing(r) for r in R]);rows=np.array([[albedo(v,r)/g for v in V] for r,g in zip(R,G)])
x,y=np.meshgrid(np.linspace(-1,1,A),np.linspace(-1,1,M),indexing='ij')
d=(5,7);B=chebvander2d(x,y,d).reshape(x.size,-1);C=np.linalg.lstsq(B,rows.ravel(),rcond=None)[0].reshape(d[0]+1,d[1]+1)
# power basis via fixed Horner expressions, no dynamic constant-array indexing
P=np.stack([cheb2poly(C[:,i]) for i in range(C.shape[1])],axis=1);P=np.stack([cheb2poly(P[i,:]) for i in range(P.shape[0])]);gc=cheb2poly(chebfit(x[:,0],np.log(G),6))
def h(coef,var):
 def f(v):return f'{float(v):.10e}f'
 result=f(coef[-1]);
 for c in coef[-2::-1]:result=f'({result}*{var}+{f(c)})'
 return result
print('fit training max',np.max(abs(chebval2d(x,y,C)-rows)))
p=Path(__file__).resolve().parents[1]/'engine/rw_kernel_gpu/backends/shared/rw_fuzz_core.hlsli';s=p.read_text();head=s[:s.index('RW_FZ_INLINE float rwFuzzClamp')];end=s[s.index('RW_FZ_INLINE float rwFuzzClamp'):];end=end[:end.index('// WB42:')]+'''// WB42: bounded polynomial, no dynamically indexed constant array.
RW_FZ_INLINE float rwFuzzMix(float a,float b,float t){return a+(b-a)*t;}
RW_FZ_INLINE float rwFuzzX(float r){return 24.f*rwFuzzClamp(RW_FZ_LOG(rwFuzzRough(r)/.005f)/5.29831736655f);}
''';
# use scalar exp under native and HLSL

end+='RW_FZ_INLINE float rwFuzzGrazing(float x){return RW_FZ_EXP('+h(gc,'x')+');}\n'
end+='''RW_FZ_INLINE float rwFuzzNodeScale(float x){return rwFuzzClamp(1.f/(1.005f*rwFuzzGrazing(x)));}
RW_FZ_INLINE float rwFuzzScaleX(float x){const RW_FzUint a=RW_FzUint(x)<24u?RW_FzUint(x):23u;return rwFuzzMix(rwFuzzNodeScale(float(a)/12.f-1.f),rwFuzzNodeScale(float(a+1u)/12.f-1.f),x-float(a));}
RW_FZ_INLINE float rwFuzzScale(float r){return rwFuzzScaleX(rwFuzzX(r));}
RW_FZ_INLINE float rwFuzzShape(float x,float y){
'''
for j in range(P.shape[1]):end+=f'    const float c{j}='+h(P[:,j],'x')+';\n'
res=f'c{P.shape[1]-1}'
for j in reversed(range(P.shape[1]-1)):res=f'({res}*y+c{j})'
end+='    return rwFuzzClamp('+res+');\n}\n'
end+='''RW_FZ_INLINE float rwFuzzDirectionalX(float x,float scale,float nv){const float z=x/12.f-1.f;return rwFuzzClamp(scale*rwFuzzGrazing(z)*rwFuzzShape(z,2.f*RW_FZ_SQRT(rwFuzzClamp(nv))-1.f));}
RW_FZ_INLINE float rwFuzzDirectional(float r,float nv){const float x=rwFuzzX(r);return rwFuzzDirectionalX(x,rwFuzzScaleX(x),nv);}
RW_FZ_INLINE float rwFuzzUpper(float r,float nv){return rwFuzzClamp(rwFuzzDirectional(r,nv)+.009f);}
RW_FZ_INLINE float rwFuzzBrdfScaled(float r,float scale,float nv,float nl,float nh){if(nv<=0.f||nl<=0.f||nh<=0.f)return 0.f;r=rwFuzzRough(r);nh=rwFuzzClamp(nh);return scale*(2.f+1.f/r)*RW_FZ_POW(rwFuzzClamp(1.f-nh*nh),.5f/r)/(25.1327412287f*(nv+nl-nv*nl));}
RW_FZ_INLINE float rwFuzzBrdf(float r,float nv,float nl,float nh){return rwFuzzBrdfScaled(r,rwFuzzScale(r),nv,nl,nh);}
RW_FZ_INLINE float rwFuzzTransmissionX(float x,float scale,float w,float nv,float nl){return (1.f-w*rwFuzzClamp(rwFuzzDirectionalX(x,scale,nv)+.009f))*(1.f-w*rwFuzzClamp(rwFuzzDirectionalX(x,scale,nl)+.009f));}
RW_FZ_INLINE float rwFuzzTransmission(float r,float w,float nv,float nl){const float x=rwFuzzX(r);return rwFuzzTransmissionX(x,rwFuzzScaleX(x),w,nv,nl);}
#undef RW_FZ_INLINE
#undef RW_FZ_LOG
#undef RW_FZ_EXP
#undef RW_FZ_SQRT
#undef RW_FZ_POW
#ifndef __cplusplus
#undef RW_FzUint
#endif
#endif
'''
import sys
if "--write" in sys.argv:p.write_text(head+end)
else:print(head+end)
# reproducible generation script same exact implementation (path relative project root)
