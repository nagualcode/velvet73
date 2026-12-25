"""Pickup flux by boundary elements. The iron pole and the steel tine are high-permeability
bodies: magnetostatics outside them is the electrostatics of conductors. Flux through the
coil = induced 'charge' on the pole held at unit magnetic potential, with a floating rod."""
import numpy as np, sys, pickle
from multiprocessing import Pool
def pole_panels(kind,a=1.0,R=3.7,h=3.2,body=9.0,nr=16,nt=40):
    P=[];S=[]
    # top surface on polar grid, z=0 at the plateau, body toward -z ; vibration axis = x
    slope=h/(R-a)
    re=np.linspace(0,R,nr+1)**1.0
    for i in range(nr):
        r0,r1=re[i],re[i+1]; rm=(2/3)*(r1**3-r0**3)/(r1**2-r0**2); k=max(6,int(round(nt*rm/R)))
        for j in range(k):
            t=2*np.pi*(j+.5*(i%2))/k; x,y=rm*np.cos(t),rm*np.sin(t); A=np.pi*(r1**2-r0**2)/k
            u=abs(x) if kind=='wedge' else rm if kind=='cone' else 0
            z=-slope*max(u-a,0) if kind!='flat' else 0
            A*=np.sqrt(1+slope**2) if (u>a and kind!='flat') else 1
            P.append((x,y,z)); S.append(A)
    # cylindrical wall
    nz=8; ze=np.linspace(0,1,nz+1)**1.5; k=28
    for j in range(k):
        t=2*np.pi*(j+.5)/k; x,y=R*np.cos(t),R*np.sin(t)
        u=abs(x) if kind=='wedge' else R
        zt=-slope*max(u-a,0) if kind!='flat' else 0
        for i in range(nz):
            z0,z1=zt+(-body-zt)*ze[i],zt+(-body-zt)*ze[i+1]
            P.append((x,y,.5*(z0+z1))); S.append(2*np.pi*R/k*abs(z1-z0))
    return np.array(P),np.array(S)
def rod_panels(rad=0.75,L=40.0,nz=16,k=12):
    P=[];S=[]
    for r0,r1,kk in ((0,rad*.4,1),(rad*.4,rad*.75,6),(rad*.75,rad,10)):
        rm=0 if kk==1 else (2/3)*(r1**3-r0**3)/(r1**2-r0**2)
        for j in range(kk): t=2*np.pi*j/kk; P.append((rm*np.cos(t),rm*np.sin(t),0)); S.append(np.pi*(r1**2-r0**2)/kk)
    ze=L*(np.expm1(np.linspace(0,1,nz+1)*3.5)/np.expm1(3.5))
    for i in range(nz):
        for j in range(k):
            t=2*np.pi*(j+.5)/k; P.append((rad*np.cos(t),rad*np.sin(t),.5*(ze[i]+ze[i+1]))); S.append(2*np.pi*rad/k*(ze[i+1]-ze[i]))
    return np.array(P),np.array(S)
def mat(P,S,Q=None):
    if Q is None:
        d=np.sqrt(((P[:,None]-P[None])**2).sum(2)); np.fill_diagonal(d,1); M=1/d; np.fill_diagonal(M,3.5255/np.sqrt(S)); return M
    d=np.sqrt(((P[:,None]-Q[None])**2).sum(2)); return 1/d
class Flux:
    def __init__(s,kind='wedge',a=1.0,R=3.7,h=3.2,rad=0.75,L=40.,ground=False):
        s.Pp,s.Sp=pole_panels(kind,a,R,h); s.Pr,s.Sr=rod_panels(rad,L); s.ground=ground
        s.Mpp=mat(s.Pp,s.Sp); s.iMpp=np.linalg.inv(s.Mpp); s.q0=s.iMpp.sum(1); s.Q0=s.q0.sum(); s.Mrr=mat(s.Pr,s.Sr)
    def phi(s,x,g,yh=0.0,tilt=0.0):
        Pr=s.Pr.copy()
        if tilt: 
            ct,st=np.cos(tilt),np.sin(tilt); X=Pr[:,0]*ct-Pr[:,2]*st; Z=Pr[:,0]*st+Pr[:,2]*ct; Pr[:,0]=X;Pr[:,2]=Z
        Pr=Pr+np.array([x,yh,g]); C=mat(s.Pp,s.Sp,Pr)          # pole x rod
        # eliminate pole: qp=iMpp(1-C qr); rod: C^T qp + Mrr qr = Vr
        K=s.Mrr-C.T@s.iMpp@C; b=-(C.T@s.q0)
        if s.ground: qr=np.linalg.solve(K,b)
        else:
            sol=np.linalg.solve(K,np.stack([b,np.ones(len(b))],1)); Vr=-sol[:,0].sum()/sol[:,1].sum(); qr=sol[:,0]+Vr*sol[:,1]
        return -(s.q0@C@qr)            # change of pole charge
if __name__=='__main__':
    import time
    xs=np.linspace(0,8,41)
    for kind in ('wedge','cone'):
        for L in (10,40):
            F=Flux(kind,L=L); t=time.time()
            for g in (0.6,1.0,1.6,2.4):
                p=np.array([F.phi(x,g) for x in xs]); 
                print(kind,L,g,'peak %.3f'%p[0],np.round(p[::4]/p[0],3))
            print(len(F.Pp),len(F.Pr),'%.1fs'%(time.time()-t))
