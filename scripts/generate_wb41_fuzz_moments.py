import numpy as np
from scipy.special import roots_legendre,gammaln
from pathlib import Path
x,w=roots_legendre(144);l=(x+1)*.5;w=w*.5
phi=(np.arange(256)+.5)*2*np.pi/256;cs=np.cos(phi);sl=np.sqrt(1-l*l)
def albedo(v,r):
 h2=(l[:,None]+v)**2/(2*np.maximum(1+v*l[:,None]+np.sqrt(1-v*v)*sl[:,None]*cs,1e-20));s=np.maximum(0,1-h2)
 return (2+1/r)/4*np.sum(w*l*np.mean(s**(.5/r),axis=1)/(l+v-l*v))
def grazing(r):
 k=1/r;return (k+2)/(2*np.sqrt(np.pi))*np.exp(gammaln((k+3)/2)-gammaln((k+4)/2))
A=25; M=49
R=np.geomspace(.005,1,A);V=np.linspace(0,1,M)**2
rows=[]
for r in R:
 g=grazing(r);scale=min(1.,1/(g*1.005));rows.append([albedo(v,r)*scale for v in V]+[scale]);
a=np.array(rows);q=np.rint(np.clip(a,0,1)*65535).astype(np.uint32).ravel();packed=q[::2]|(q[1::2]<<16)
for i in range(0,len(packed),10):print('    '+','.join(f'0x{v:08x}u' for v in packed[i:i+10])+',')
