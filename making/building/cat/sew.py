# anything sewn for the cinema: how it's written out
import json,numpy as np
import bpy; from mathutils.bvhtree import BVHTree; from mathutils import Vector
def write(L,BONES,name,slot,CEN=np.zeros(3),reach=.09,rays=40):
    BI={b[0]:i for i,b in enumerate(BONES)}
    # ── what the engine wants
    def tris(p):
        o=[]
        for f in p.F: o+=[f] if len(f)==3 else [(f[0],f[1],f[2]),(f[0],f[2],f[3])]
        F=np.array(o,'i4'); a=p.V[F]; ar=np.linalg.norm(np.cross(a[:,1]-a[:,0],a[:,2]-a[:,0]),axis=1); return F[ar>1e-12]
    def norm(p,F):
        V=p.V; _,inv=np.unique(np.round(V,6),axis=0,return_inverse=True); inv=inv.ravel(); fn=np.cross(V[F[:,1]]-V[F[:,0]],V[F[:,2]]-V[F[:,0]]); N=np.zeros((inv.max()+1,3)); [np.add.at(N,inv[F[:,k]],fn) for k in range(3)]; N=N[inv]; return N/(np.linalg.norm(N,axis=1)[:,None]+1e-12)
    for p in L:
        F=tris(p); N=norm(p,F); c=p.V.mean(0)
        if p.part not in('stripe','eye','keep') and ((p.V-c)*N).sum(1).mean()<0: F=F[:,::-1]; N=-N
        if p.part=='stripe' and (N[:,2].mean())<0: F=F[:,::-1]; N=-N
        if p.part=='eye' and (N@(c-CEN)).mean()<0: F=F[:,::-1]; N=-N
        p.T,p.N=F,N
    k=0; AV=[]; AF=[]
    for p in L:
        if p.W(p.V).get('lids') is not None: continue
        AV.append(p.V); AF.append(p.T+k); k+=len(p.V)
    B=BVHTree.FromPolygons(np.concatenate(AV).tolist(),np.concatenate(AF).tolist()); n_=rays; i=np.arange(n_)+.5; r=np.sqrt(i/n_); t=np.pi*(1+5**.5)*i; HEMI=np.stack([r*np.cos(t),r*np.sin(t),np.sqrt(1-r*r)],1)
    def ao(p):
        N=p.N; X=np.cross(N,np.where(abs(N[:,2:3])<.8,[[0,0,1.]],[[1.,0,0]])); X/=np.linalg.norm(X,axis=1)[:,None]+1e-9; Y=np.cross(N,X); A=np.ones(len(p.V))
        for j in range(len(p.V)):
            o=Vector(p.V[j]+N[j]*.004); s=0.
            for h in HEMI: q=B.ray_cast(o,Vector(X[j]*h[0]+Y[j]*h[1]+N[j]*h[2]),reach); s+=1 if q[0] is None else (q[3]/reach)**1.5
            A[j]=s/n_
        return A
    mesh=b''; parts=[]; by={}
    for p in L: by.setdefault(p.cloth,[]).append(p)
    for cl,ps in by.items():
        V,N,U,J,Wt,LC,I=[],[],[],[],[],[],[]; k=0
        for p in ps:
            w=p.W(p.V); M=np.zeros((len(p.V),16)); [M.__setitem__((slice(None),BI[b]),M[:,BI[b]]+v) for b,v in w.items()]; o=np.argsort(-M,1)[:,:4]; q=np.take_along_axis(M,o,1); q/=q.sum(1)[:,None]; q8=np.round(q*255).astype('i4'); q8[:,0]+=255-q8.sum(1)
            a=np.ones(len(p.V)) if p.cloth in('bead','eye','bulb') or 'lids' in w else ao(p)
            V.append(p.V);N.append(p.N);U.append(p.UV);J.append(o.astype('u1'));Wt.append(q8.astype('u1'));LC.append(np.stack([np.round(a*255),a*0,a*0,a*0],1).astype('u1'));I.append(p.T+k);k+=len(p.V)
        V,N,U,J,Wt,LC,I=map(np.concatenate,(V,N,U,J,Wt,LC,I)); G=lambda q:np.stack([q[:,0],q[:,2],-q[:,1]],1)
        n8=np.c_[np.round(np.clip(G(N),-1,1)*127),np.zeros(len(N))].astype('i1')
        parts.append(dict(at=len(mesh),nv=len(V),ni=int(I.size),cloth=slot+'.'+cl,slot=slot,opt=slot)); mesh+=G(V).astype('<f4').tobytes()+n8.tobytes()+U.astype('<f4').tobytes()+J.tobytes()+Wt.tobytes()+LC.tobytes()+I.astype('<u4').tobytes()
        print(cl,len(V),I.size//3)
    info=dict(parts=parts,bones=[[b,p,[o[0],o[2],-o[1]]] for b,p,o in BONES])
    open('/home/claude/cine4/extra/'+name+'_mesh','wb').write(mesh); open('/home/claude/cine4/extra/'+name+'_info','w').write(json.dumps(info,separators=(',',':'))); print('bytes',len(mesh))
