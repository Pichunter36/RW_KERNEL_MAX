#!/usr/bin/env python3
"""Offline WB40 moment-fit reproduction (NumPy/SciPy, not a build dependency).
Writes intermediate .npy/.npz data only to the requested directory. Does not
modify renderer sources. Compare regenerated coefficients with the shipped
HLSLI (numerical library versions can change least-squares last bits).
"""
import argparse
from pathlib import Path
import numpy as np
import re

def sobol_smooth(work):
    import numpy as np
    from scipy.stats import qmc
    u,w=qmc.Sobol(2,scramble=True,seed=8).random_base2(15).T
    r=np.sqrt(u); p1=r*np.cos(2*np.pi*w); dy=r*np.sin(2*np.pi*w); edge=np.sqrt(1-p1*p1)
    def moments(a,mu):
        vx=np.sqrt(1-mu*mu); h=np.hypot(a*vx,mu); X=a*vx/h; Z=mu/h
        b=.5*(1+Z); p2=(1-b)*edge+b*dy; z=np.sqrt(b*(1-u)+b*(1-b)*(edge-dy)**2)
        hx=a*(-Z*p2+z*X); hy=a*p1; hz=np.maximum(0,p2*X+z*Z); norm=np.sqrt(hx*hx+hy*hy+hz*hz); hx/=norm;hz/=norm
        vh=vx*hx+mu*hz; lz=2*vh*hz-mu; safe=np.maximum(lz,1e-5)
        lv=.5*(np.hypot(1,a*vx/max(mu,1e-5))-1);ll=.5*(np.sqrt(1+a*a*np.maximum(0,1-lz*lz)/(safe*safe))-1)
        weight=np.where(lz>1e-5,(1+lv)/(1+lv+ll),0.)
        return weight.mean(),(weight*np.clip(1-vh,0,1)**5).mean()
    A=np.geomspace(.0016,.2,25);rows=[]
    for a in A:
       mu=np.unique(np.r_[np.linspace(1e-5,1,41),np.geomspace(1e-5,1,55),a*np.geomspace(.015,15,37)])
       mu=mu[(mu>0)&(mu<=1)]
       for m in mu: rows.append((a,m,*moments(a,m)))
    np.save(work/'wb40rows.npy',rows)


def tail_smooth(work):
    import numpy as np
    from scipy.special import roots_legendre
    # deterministic FP64 VNDF integral. u=1-exp(-t), t in [0,32]. Resolve rare tail for alpha=.0016.
    x,w=roots_legendre(144);t=(x+1)*16; u=-np.expm1(-t);weight=w*16*np.exp(-t); phi=(np.arange(256)+.5)*2*np.pi/256;u=u[:,None];r=np.sqrt(u); p1=r*np.cos(phi);dy=r*np.sin(phi);edge=np.sqrt(np.maximum(0,1-p1*p1));weight=weight[:,None]/256

    def moments(a,mu):
        vx=np.sqrt(1-mu*mu); h=np.hypot(a*vx,mu); X=a*vx/h; Z=mu/h
        b=.5*(1+Z); p2=(1-b)*edge+b*dy; z=np.sqrt(b*np.exp(-t[:,None])+b*(1-b)*(edge-dy)**2)
        hx=a*(-Z*p2+z*X); hy=a*p1; hz=np.maximum(0,p2*X+z*Z); norm=np.sqrt(hx*hx+hy*hy+hz*hz); hx/=norm;hz/=norm
        vh=vx*hx+mu*hz; lz=2*vh*hz-mu; safe=np.maximum(lz,1e-5)
        lv=.5*(np.hypot(1,a*vx/max(mu,1e-5))-1);ll=.5*(np.sqrt(1+a*a*np.maximum(0,1-lz*lz)/(safe*safe))-1)
        f=np.where(lz>1e-5,(1+lv)/(1+lv+ll),0.)
        return np.sum(weight*f),np.sum(weight*f*np.clip(1-vh,0,1)**5)
    A=np.geomspace(.0016,.2,25);rows=[]
    for a in A:
       mu=np.unique(np.r_[np.linspace(1e-5,1,41),np.geomspace(1e-5,1,55),a*np.geomspace(.015,15,37)])
       mu=mu[(mu>0)&(mu<=1)]
       for m in mu: rows.append((a,m,*moments(a,m)))
    np.save(work/'wb40precise.npy',rows)


def smooth_fit(work):
    import numpy as np
    from numpy.polynomial.chebyshev import chebvander2d,chebval2d,chebfit,chebval
    from scipy.special import roots_legendre
    r=np.load(work/'wb40rows.npy');p=np.load(work/'wb40precise.npy'); a,m,e,q=r.T
    # tail-focused reference is needed at low alpha, normal incidence; Sobol for near grazing to avoid quadrature support discontinuity bias.
    # use deterministic quadrature only when loss < .003, otherwise Sobol for more uniform grazing sampling.
    f=np.clip((.006-(1-e))/.003,0,1);e=e*(1-f)+p[:,2]*f
    # use Sobol q (stable, smooth); at small mu exact support limit 1e-5.
    x=2*np.log(a/.0016)/np.log(125)-1;b=a**.75;y=2*m*(1+b)/(m+b)-1;t=m/(m+a);scale=t*(1-t)**2
    train=np.isin(a,np.unique(a)[::2]); degree=[7,11];V=chebvander2d(x,y,degree).reshape(len(r),-1)
    # scale loss target and emphasize relative tail precision but not singular near grazing.
    z=(1-e)/scale;wt=np.sqrt(scale)
    c=np.linalg.lstsq(V[train]*wt[train,None],z[train]*wt[train],rcond=None)[0].reshape(8,12)
    cq=np.linalg.lstsq(V[train],(q-e*(1-m)**5)[train],rcond=None)[0].reshape(8,12)
    def pred(a,m):
     x=2*np.log(a/.0016)/np.log(125)-1;b=a**.75;y=2*m*(1+b)/(m+b)-1;t=m/(m+a);s=t*(1-t)**2
     E=1-np.clip(s*chebval2d(x,y,c),0,1);Q=np.clip(E*(1-m)**5+chebval2d(x,y,cq),0,E);return E,Q
    E,Q=pred(a,m);print('heldout error',max(abs(E[~train]-e[~train])),max(abs(Q[~train]-q[~train])))
    # analytical avg not simple for transformed basis; fit the actual *integrated* model at dense independent alpha nodes.
    xg,wg=roots_legendre(512);mg=(xg+1)/2;wg=wg*mg
    xs=np.linspace(-1,1,257); aa=.0016*125**((xs+1)/2); moments=np.array([(np.dot(wg,1-pred(np.full_like(mg,k),mg)[0]),np.dot(wg,pred(np.full_like(mg,k),mg)[1])) for k in aa]);
    ce=chebfit(xs,np.log(moments[:,0]),9);caq=chebfit(xs,moments[:,1],9)
    print('avg loss relative',max(abs(np.exp(chebval(xs,ce))/moments[:,0]-1)),'q error',max(abs(chebval(xs,caq)-moments[:,1])), 'min avg loss', min(moments[:,0]))
    print('boundary E Q max',np.max(abs(pred(np.full_like(mg,.2),mg)[0]-p[p[:,0]==.2,2].mean())))
    np.savez(work/'wb40model.npz',c=c,cq=cq,ce=ce,caq=caq)


def sobol_aniso(work):
    import numpy as np
    from scipy.stats import qmc
    from numpy.polynomial.chebyshev import chebvander
    u,w=qmc.Sobol(2,scramble=True,seed=19).random_base2(14).T;r=np.sqrt(u); p1=r*np.cos(2*np.pi*w);dy=r*np.sin(2*np.pi*w);edge=np.sqrt(1-p1*p1)
    def moments(a,s,mu,phi):
        ax=a*np.sqrt(2/(1+(1-s)**2));ay=ax*(1-s); vx=np.sqrt(1-mu*mu)*np.cos(phi);vy=np.sqrt(1-mu*mu)*np.sin(phi)
        V=np.array([ax*vx,ay*vy,mu]);V/=np.linalg.norm(V);T1=np.array([-V[1],V[0],0.]);ll=np.linalg.norm(T1);T1=T1/ll if ll>1e-8 else np.array([1.,0,0]);T2=np.cross(V,T1)
        b=.5*(1+V[2]);p2=(1-b)*edge+b*dy;z=np.sqrt(b*(1-u)+b*(1-b)*(edge-dy)**2)
        hx=ax*(p1*T1[0]+p2*T2[0]+z*V[0]);hy=ay*(p1*T1[1]+p2*T2[1]+z*V[1]);hz=np.maximum(0,p1*T1[2]+p2*T2[2]+z*V[2]);norm=np.sqrt(hx*hx+hy*hy+hz*hz);hx/=norm;hy/=norm;hz/=norm
        vh=vx*hx+vy*hy+mu*hz;lx=2*vh*hx-vx;ly=2*vh*hy-vy;lz=2*vh*hz-mu; safe=np.maximum(lz,1e-5)
        lv=.5*(np.sqrt(1+((ax*vx)**2+(ay*vy)**2)/mu**2)-1);ll=.5*(np.sqrt(1+((ax*lx)**2+(ay*ly)**2)/safe**2)-1)
        f=np.where(lz>1e-5,(1+lv)/(1+lv+ll),0.)
        return f.mean(),(f*np.clip(1-vh,0,1)**5).mean()
    rows=[]
    for a in np.linspace(.2,1,13):
     for mu in np.unique(np.r_[np.linspace(0,1,25)**2, .000244140625]):
      mu=max(mu,.000244140625)
      E,Q=moments(a,0,mu,0)
      for s in np.linspace(.05,.6,12):
       for phi in np.linspace(0,np.pi/2,5):
        e,q=moments(a,s,mu,phi);rows.append((a,s,mu,phi,e,q,E,Q))
    np.save(work/'wb40aniso.npy',rows)


def aniso_fit(work):
    import numpy as np
    from numpy.polynomial.chebyshev import chebvander
    from scipy.interpolate import RegularGridInterpolator
    r=np.load(work/'wb40aniso.npy'); a,s,m,p,e,q,ei,qi=r.T
    AA=np.unique(a);SS=np.r_[0,np.unique(s)];MM=np.unique(m);PP=np.unique(p)
    for dm,dp in [(7,3),(9,4),(11,4)]:
     C=np.zeros((len(AA),len(SS),dm+1,dp+1,2));y=2*np.sqrt(m)-1;w=np.cos(2*p);Y=chebvander(y,dm);W=chebvander(w,dp);W[:,1:]*=(1-m)[:,None];V=np.einsum('ni,nj->nij',Y,W).reshape(len(r),-1);target=np.stack([e-ei,q-qi],axis=1)
     for i,ai in enumerate(AA):
      for j,si in enumerate(SS[1:],1):
       ix=(a==ai)&(s==si);C[i,j]=np.linalg.lstsq(V[ix],target[ix],rcond=None)[0].reshape(dm+1,dp+1,2)
     for astep,sstep in [(1,2),(2,2),(1,1)]:
      ia=np.unique(np.r_[np.arange(0,len(AA),astep),len(AA)-1]).astype(int); iss=np.unique(np.r_[np.arange(0,len(SS),sstep),len(SS)-1]).astype(int)
      c=C[np.ix_(ia,iss)];I=RegularGridInterpolator((AA[ia],SS[iss]),c);pred=np.einsum('nk,nkd->nd',V,I(np.stack([a,s],axis=1)).reshape(len(r),-1,2));err=pred-target
      print(dm,dp,astep,sstep,c.shape,np.max(abs(err),axis=0),np.sqrt(np.mean(err**2,axis=0)))
      if (dm,dp,astep,sstep)==(9,4,1,2):np.savez(work/'wb40ancoef.npz',coeff=c,a=AA[ia],s=SS[iss])


def compare(work, source):
    z=np.load(work/'wb40model.npz'); ac=np.load(work/'wb40ancoef.npz')['coeff']
    s=source.read_text()
    def pairs(name):
        data=s.split(name+'[',1)[1].split('};',1)[0].split('{',1)[1]
        return np.array([float(x) for x in re.findall(r'([-+0-9.eE]+)f',data)]).reshape(-1,2)
    expected=np.stack([z['c'].T,z['cq'].T],axis=-1).reshape(-1,2)
    average=np.stack([z['ce'],z['caq']],axis=-1)
    q=np.rint(ac*262144).astype(np.int64)
    assert np.max(abs(q))<32768
    packed=((q[...,0]+32768)|((q[...,1]+32768)<<16)).reshape(-1)
    actual=np.array([int(x,16) for x in re.findall(r'0x([0-9a-fA-F]+)u',s.split('RW_MsmAnisoPacked[',1)[1].split('};',1)[0])])
    print('smooth coefficient max delta',np.max(abs(pairs('RW_MsmSmooth')-expected)))
    print('average coefficient max delta',np.max(abs(pairs('RW_MsmSmoothAverage')-average)))
    print('packed coefficient mismatches',np.count_nonzero(actual!=packed),'/',len(packed))

if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument('work',type=Path,help='directory for numerical data (outside source tree)')
    p.add_argument('--compare-only',action='store_true',help='use existing generated NPZ data')
    a=p.parse_args();a.work.mkdir(parents=True,exist_ok=True)
    if not a.compare_only:
        for f in (sobol_smooth,tail_smooth,smooth_fit,sobol_aniso,aniso_fit): f(a.work)
    compare(a.work,Path(__file__).resolve().parents[1]/'engine/rw_kernel_gpu/backends/shared/rw_ggx_ms_surface_moments.hlsli')
