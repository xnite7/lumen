# the doll, taken apart for the cinema: every piece at rest, what bone it hangs from, how snug and how loose each point is
from m3 import *
import json,struct,time
from mathutils.bvhtree import BVHTree
from mathutils import Vector
T0=time.time()
def quads(p):
    F=[]
    for f in p.F: F+= [f] if len(f)==3 else [(f[0],f[1],f[2]),(f[0],f[2],f[3])]
    return np.array(F,'i4')
def rest(seed=3):
    global pose; keep=pose; import m3; m3.pose=lambda L,ps:L
    import inspect
    m3.under=lambda P,z0=.585: tuck(P,z0)
    L,M=m3.you3(seed); L+=lids(); return L,M
def tuck(P,z0,much=.075,low=.455):
    """trousers go up under the shirt, pulled in so they never show through it"""
    for p in P:
        V=p.V=p.V.copy(); k=np.clip((V[:,2]-low)/(.525-low),0,1); k=k*k*(3-2*k); V[:,0]*=1-much*k; V[:,1]*=1-much*1.13*k; p.F=[f for f in p.F if min(V[i][2] for i in f)<z0]
    return [p for p in P if p.F]
def lids():
    """a felt lid for each button, big enough to cover it. the engine only shows as much as is shut"""
    o=[]
    for th,ph,r,sag in((-.445,-.115,.0390,.05),(.455,-.150,.0360,.42)):
        base=headpt(np.array(th),np.array(ph)); n0=facenormal(th,ph)+np.array([0,-.15,0]); n0/=np.linalg.norm(n0); dn=np.array([0,0,-1.])-n0*np.dot([0,0,-1.],n0); dn/=np.linalg.norm(dn); an=sag*.62; n=n0*math.cos(an)+dn*math.sin(an); c=base+n0*(.002+r*math.sin(an)*.92+sag*.004)+dn*sag*r*.42
        X=np.cross([0,0,1.],n); X/=np.linalg.norm(X); Y=np.cross(n,X); R_=r*1.13; H=.0150*r/.03; V=[c+n*(H-.0005)];UV=[[0,0]]; N,M=36,9; F=[]
        for i in range(1,M+1):
            for j in range(N): q=i/M; a=j/N*TAU; V.append(c+(X*math.cos(a)+Y*math.sin(a))*R_*q+n*(H*max(0,1-q*q)**.42-.0005)); UV.append([math.cos(a)*q,math.sin(a)*q])
        k=lambda i,j:1+(i-1)*N+j%N; F=[(0,k(1,j),k(1,j+1)) for j in range(N)]+[(k(i,j),k(i+1,j),k(i+1,j+1),k(i,j+1)) for i in range(1,M) for j in range(N)]; o.append(Piece(V,F,UV,'lid','head'))
    return o
def worn_(L,only): return worn(L,only)
def worn(L,only=None):
    """cloth is one skin: its pull is spread smoothly along it, and whatever is sewn to it goes with it"""
    from scipy.sparse import coo_matrix,diags
    out={}
    for main,sewn,n in(('shirt',('trim','thread2','button3'),26),('trousers',('patch',),8)):
        if only and main!=only: continue
        P=[p for p in L if p.cloth==main]; V=np.concatenate([p.V for p in P]); F=[]; k=0
        for p in P: F.append(quads(p)+k); k+=len(p.V)
        F=np.concatenate(F); _,u,inv=np.unique(np.round(V,4),axis=0,return_index=True,return_inverse=True); inv=inv.ravel(); U=V[u]; F=inv[F]; E=np.concatenate([F[:,[0,1]],F[:,[1,2]],F[:,[2,0]]]); E=np.concatenate([E,E[:,::-1]]); A=coo_matrix((np.ones(len(E)),(E[:,0],E[:,1])),(len(U),)*2).tocsr(); A.data[:]=1; A=diags(1/np.maximum(np.asarray(A.sum(1)).ravel(),1))@A
        if main=='shirt': W=weights(U,'x')
        else:
            W=np.zeros((len(U),len(BONES))); a=np.concatenate([weights(p.V,'leg'+(p.part[-1] if p.part[-1] in 'LR' else 'L')) if p.part!='torso' else weights(p.V,'torso') for p in P]); c=np.zeros(len(U)); np.add.at(W,inv,a); np.add.at(c,inv,1); W/=c[:,None]
        for _ in range(n): W=W*.4+(A@W)*.6
        z=U[:,2]; arm=W[:,BI['armL']]+W[:,BI['armR']]+W[:,BI['foreL']]+W[:,BI['foreR']]
        lo=np.clip((.62-z)/.22,0,1)**1.4*(1-arm)*.8+arm*np.clip((np.abs(U[:,0])-.22)/.10,0,1)*.45 if main=='shirt' else np.clip((.38-z)/.30,0,1)*.40
        for _ in range(8): lo=lo*.5+(A@lo)*.5
        T=cKDTree(U)
        for p in L:
            if p.cloth==main or p.cloth in sewn or (main=='trousers' and p.cloth=='thread2' and p.part[:3]=='leg'):
                if p.cloth=='thread2' and main=='shirt' and p.part[:3]=='leg': continue
                d,i=T.query(p.V,4 if p.cloth!=main else 1)
                if p.cloth==main: out[id(p)]=(W[i],lo[i])
                else:
                    # a thread is held where it's sewn: all of it goes the way its top does
                    if p.cloth=='thread2': i=np.broadcast_to(i[np.argmin(d[:,0])],i.shape); d=np.broadcast_to(d[np.argmin(d[:,0])],d.shape)
                    w=1/(d+1e-4); w/=w.sum(1)[:,None]; out[id(p)]=((W[i]*w[...,None]).sum(1),(lo[i]*w).sum(1))
    return out
def flat(L):
    V=np.concatenate([p.V for p in L]); k=0; F=[]
    for p in L: F.append(quads(p)+k); k+=len(p.V)
    return V,np.concatenate(F)
def tree(L): V,F=flat(L); return BVHTree.FromPolygons(V.tolist(),F.tolist())
def hide(L):
    """skin that's under cloth isn't kept"""
    CL=[p for p in L if p.cloth in('shirt','trousers','shoe','sole')]; B=tree(CL); n=0
    for p in L:
        if p.cloth!='skin' or p.part[:4]=='head' or p.part[:4]=='hand': continue
        N=vnorm(p.V,quads(p)); cov=np.array([B.ray_cast(Vector(v-nn*.004),Vector(nn),.085)[0] is not None for v,nn in zip(p.V,N)])
        F0=len(p.F); p.V=p.V-N*(cov*.009)[:,None]
        # one ring of slack
        near=cov.copy()
        for f in p.F:
            if not all(cov[i] for i in f): near[list(f)]=False
        p.F=[f for f in p.F if not all(near[i] for i in f)]; n+=F0-len(p.F)
    print('hidden faces',n)
def shut(L):
    """the tips of the hands are sewn closed"""
    from collections import Counter
    n=0
    for p in L:
        if p.cloth!='skin' or p.part[:4]!='hand': continue
        F=quads(p); _,u,inv=np.unique(np.round(p.V,5),axis=0,return_index=True,return_inverse=True); inv=inv.ravel(); G=inv[F]; c=Counter(tuple(sorted(e)) for f in G for e in((f[0],f[1]),(f[1],f[2]),(f[2],f[0])) if e[0]!=e[1]); E=[e for e,k in c.items() if k==1]
        if not E: continue
        ids=sorted({i for e in E for i in e}); w=[u[i] for i in ids]; m=p.V.mean(0)
        # each little ring gets a middle
        left=set(ids); nb={i:[] for i in ids}; [(nb[a].append(b),nb[b].append(a)) for a,b in E]
        while left:
            a=left.pop(); ring=[a]; q=nb[a][0]
            while q in left: ring.append(q); left.discard(q); q=next((x for x in nb[q] if x in left),-1)
            if len(ring)<3: continue
            c_=p.V[u[ring]].mean(0); out=c_-m; k=len(p.V); p.V=np.r_[p.V,[c_+out/np.linalg.norm(out)*.002]]; p.UV=np.r_[p.UV,[p.UV[u[ring]].mean(0)]]; R=[int(u[i]) for i in ring]
            nn=np.cross(p.V[R[1]]-c_,p.V[R[0]]-c_)@out; p.F=list(p.F)+[((k,R[(i+1)%len(R)],R[i]) if nn>0 else (k,R[i],R[(i+1)%len(R)])) for i in range(len(R))]; n+=1
    print('tips closed',n)
def tidy(p):
    F=quads(p); u=np.unique(F); m=np.full(len(p.V),-1); m[u]=np.arange(len(u)); return u,m[F]
def ao2(full,mine): return ao(full,mine=mine)
def ao(L,dist=.16,n=48,mine=None):
    """how much of the sky each point sees"""
    B=tree(L); g=np.random.default_rng(1); i=np.arange(n)+.5; r=np.sqrt(i/n); th=np.pi*(1+5**.5)*i; H=np.stack([r*np.cos(th),r*np.sin(th),np.sqrt(1-r*r)],1); out=[]
    for p in(mine or L):
        N=vnorm(p.V,quads(p)); X=np.cross(N,np.where(abs(N[:,2:3])<.8,[[0,0,1.]],[[1.,0,0]])); X/=np.linalg.norm(X,axis=1)[:,None]+1e-9; Y=np.cross(N,X); u=np.unique(quads(p)); A=np.ones(len(p.V)); 
        for j in u:
            o=Vector(p.V[j]+N[j]*.0025); s=0.
            for h in H:
                hit=B.ray_cast(o,Vector(X[j]*h[0]+Y[j]*h[1]+N[j]*h[2]),dist)
                if hit[0] is None: s+=1
                else: s+=(hit[3]/dist)**1.5
            A[j]=s/n
        out.append(A)
    return out
def looseness(p):
    """0 sewn down, 1 hanging free; and which spring moves it (0 body, 1 head)"""
    z=p.V[:,2]; x=np.abs(p.V[:,0])
    if p.cloth in('shirt',): return np.where(p.part=='torso',np.clip((.66-z)/.25,0,1)**1.3,np.clip((x-.20)/.12,0,1)*.7),0
    if p.cloth in('thread2',): return np.full(len(z),.9) if p.part=='torso' else np.full(len(z),.6),0
    if p.cloth in('trousers','patch') or p.cloth in('thread','sew') and p.part[:3]=='leg': return np.clip((.40-z)/.30,0,1)*.45*(z>.03),0
    if p.cloth=='yarn':   # each strand is held at its top end
        t=p.UV[:,1]/max(p.UV[:,1].max(),1e-6); return t**1.6*np.clip((HC[2]+.09-z)/.14,.05,1),1
    return np.zeros(len(z)),(1 if p.part=='head' else 0)
def go(out='../extra/'):
    L,M=rest(); L=[p for p in L if p.F]; shut(L); hide(L); print('pieces',len(L),round(time.time()-T0)); 
    A=ao(L); print('snug',round(time.time()-T0),flush=True)
    A=[np.maximum(a,.55) if p.cloth in('trousers','shoe') else a for p,a in zip(L,A)]; WR_=worn(L); by={}
    for p,a in zip(L,A): by.setdefault(p.cloth,[]).append((p,a))
    blob=b''; man=[]
    for c,PL in by.items():
        q=dict(V=[],N=[],U=[],B=[],W=[],L=[],F=[]); k=0
        for p,a in PL:
            u,F=tidy(p); N=vnorm(p.V,quads(p)); W=WR_[id(p)][0] if id(p) in WR_ else weights(p.V,p.part); o=np.argsort(-W,1)[:,:4]; w=np.take_along_axis(W,o,1); w/=w.sum(1)[:,None]; lo,sp=looseness(p); lo=WR_[id(p)][1] if id(p) in WR_ else lo; fab=M[c].get('fab') if isinstance(M[c],dict) else None
            mo=np.zeros(len(p.V))
            if c=='mouth': mo=np.clip(np.abs(p.V[:,0]-.006)/.040,0,1)
            q['V'].append(p.V[u]); q['N'].append(N[u]); q['U'].append(p.UV[u]); q['B'].append(o[u]); q['W'].append(w[u]); q['L'].append(np.stack([a[u],np.broadcast_to(lo,len(p.V))[u],np.full(len(u),sp),mo[u]],1)); q['F'].append(F+k); k+=len(u)
        V,N,U,Bn,W,Lo,F=[np.concatenate(q[x]) for x in('V','N','U','B','W','L','F')]
        yup=lambda a:np.stack([a[:,0],a[:,2],-a[:,1]],1); V,N=yup(V),yup(N); W8=np.round(W*255).astype(int); W8[:,0]+=255-W8.sum(1)
        m=dict(cloth=c,nv=len(V),ni=F.size,at=len(blob)); 
        for a in(V.astype('f4'),np.c_[np.round(N*127),np.zeros(len(N))].astype('i1'),U.astype('f4'),Bn.astype('u1'),W8.astype('u1'),np.round(Lo*255).astype('u1'),F.astype('u4')): blob+=a.tobytes()
        man.append(m); print(c,len(V),F.size//3)
    open(out+'doll_mesh','wb').write(blob); json.dump(dict(parts=man,bones=[[n,p,[o[0],o[2],-o[1]]] for n,p,o in BONES],head=[HC[0],HC[2],-HC[1]],headr=[HW,HH,HD]),open(out+'doll_info','w')); print('bytes',len(blob),'verts',sum(m['nv'] for m in man),'tris',sum(m['ni'] for m in man)//3)
def cloths(out='../extra/'):
    from PIL import Image
    for f in('knit','ply','cotton','denim','felt','cord','rib'):
        a=Image.open(f'tex/{f}_a.png').split()[0]; n=Image.open(f'tex/{f}_n.png').convert('RGB'); s=1024 if f in('knit','ply') else 512
        if s!=1024: a=a.resize((s,s),Image.LANCZOS); n=n.resize((s,s),Image.LANCZOS)
        r,g,_=n.split(); Image.merge('RGB',(r,g,a)).save(out+'cloth_'+f,'JPEG',quality=91,subsampling=0); print(f,os.path.getsize(out+'cloth_'+f))
def light(out='../extra/'):
    d=np.load('../light/probes.npz'); C,D,G=d['C'],d['D'],d['G']; X,Y,Z=d['X'],d['Y'],d['Z']; x,y,z=D[:,0],D[:,2],-D[:,1]   # y up
    B=np.stack([np.ones_like(x),x,y,z,x*y,y*z,3*y*y-1,x*z,x*x-z*z],1); K=np.linalg.lstsq(B,C.transpose(1,0,2).reshape(len(D),-1),rcond=None)[0].reshape(9,len(G),3).transpose(1,0,2)
    # spots inside a wall or a counter borrow from their neighbours
    m=C.mean((1,2)).reshape(len(Z),len(Y),len(X)); K=K.reshape(len(Z),len(Y),len(X),27); bad=m<.045; 
    for _ in range(6):
        s=np.zeros_like(K); c=np.zeros(m.shape)
        for ax,sh in((1,1),(1,-1),(2,1),(2,-1)): g=np.roll(~bad,sh,ax); s+=np.roll(K,sh,ax)*g[...,None]; c+=g
        f=bad&(c>0); K[f]=s[f]/c[f][:,None]; bad=bad&~f
    open(out+'doll_light','wb').write(struct.pack('<3I6f',len(X),len(Y),len(Z),X[0],X[1]-X[0],Y[0],Y[1]-Y[0],0,0)+np.array(Z,'f4').tobytes()+K.astype('f4').tobytes()); print('light',K.shape)
if __name__=='__main__':
    import extras; extras.WOOL[:]=[1.9,6]
    w=sys.argv[1:] or ['go','cloths','light']; [globals()[k]() for k in w]
