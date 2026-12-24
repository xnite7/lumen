# clothes: cut from the body's own shape, sewn in one piece, then hung on it with real cloth physics
import bpy,bmesh,numpy as np,math
from scipy.spatial import cKDTree
from scipy.ndimage import gaussian_filter
from skimage.measure import marching_cubes
from doll import *
import os
HANG=None
RES=float(os.environ.get('RES','.0085'))
def field(paths,G,k=.02):
    """how far each point is from the nearest stuffed tube, joints blended by k"""
    D=None
    for P,e in paths:
        Q,t=curve(P,70); C=Q[:,:3]; T=np.gradient(C,axis=0); T/=np.linalg.norm(T,axis=1)[:,None]; X=np.cross(T,[0,-1.,0]); X/=np.linalg.norm(X,axis=1)[:,None]; Y=np.cross(X,T); _,i=cKDTree(C).query(G); v=G-C[i]; a=(v*X[i]).sum(1); b=(v*Y[i]).sum(1); c=(v*T[i]).sum(1); end=((i==0)&(c<0))|((i==len(C)-1)&(c>0)); rx,ry=Q[i,3],Q[i,4]
        rho=((np.abs(a)/rx)**e+(np.abs(b)/ry)**e)**(1/e); d=(rho-1)*np.minimum(rx,ry); d=np.where(end,np.sqrt(np.maximum(d,0)**2+c**2)+np.minimum(d,0)*(np.abs(c)<.02),d)
        if D is None: D=d
        else: h=np.clip(.5+.5*(D-d)/k,0,1); D=D*(1-h)+d*h-k*h*(1-h)
    return D
def grow(paths,off): return [([[a,b,c,d+(off(a,b,c) if callable(off) else off),e+(off(a,b,c) if callable(off) else off)] for a,b,c,d,e in P],n) for P,n in paths]
def cut(paths,planes,lo,hi,res=RES,k=.03):
    n=[int((h-l)/res)+1 for l,h in zip(lo,hi)]; ax=[np.linspace(l,l+res*(m-1),m) for l,m in zip(lo,n)]; G=np.stack(np.meshgrid(*ax,indexing='ij'),-1).reshape(-1,3); D=field(paths,G,k).reshape(n); D=gaussian_filter(D,.8); V,F,*_=marching_cubes(D,0,spacing=(res,)*3); V=V+np.array(lo); vol=(V[F[:,0]]*np.cross(V[F[:,1]],V[F[:,2]])).sum(); F=F if vol>0 else F[:,::-1]; me=bpy.data.meshes.new('g'); me.from_pydata(V.tolist(),[],F.tolist()); bm=bmesh.new(); bm.from_mesh(me); bmesh.ops.remove_doubles(bm,verts=bm.verts,dist=res*.18)
    for co,no,only in planes:
        ge=[g for g in list(bm.verts)+list(bm.edges)+list(bm.faces) if only is None or all(only(v.co) for v in ([g] if isinstance(g,bmesh.types.BMVert) else g.verts))]; r=bmesh.ops.bisect_plane(bm,geom=ge,plane_co=co,plane_no=no,clear_outer=False); fs=[f for f in bm.faces if (f.calc_center_median()-__import__('mathutils').Vector(co)).dot(__import__('mathutils').Vector(no))>1e-5 and (only is None or only(f.calc_center_median()))]; bmesh.ops.delete(bm,geom=fs,context='FACES')
    # keep the one big piece
    seen=set(); best=[]
    for v in bm.verts:
        if v in seen: continue
        st=[v]; seen.add(v); c=[]
        while st:
            u=st.pop(); c.append(u)
            for e in u.link_edges:
                w=e.other_vert(u)
                if w not in seen: seen.add(w); st.append(w)
        if len(c)>len(best): best=c
    keep=set(best); bmesh.ops.delete(bm,geom=[v for v in bm.verts if v not in keep],context='VERTS'); bmesh.ops.triangulate(bm,faces=bm.faces); bm.to_mesh(me); bm.free(); return me
def loops(me):
    """the open edges, each as a ring of point numbers"""
    from collections import Counter,defaultdict
    c=Counter(tuple(sorted(e)) for p in me.polygons for e in p.edge_keys); nb=defaultdict(list)
    for (a,b),n in c.items():
        if n==1: nb[a].append(b); nb[b].append(a)
    o=[]; left=set(nb)
    while left:
        a=left.pop(); r=[a]; p=None
        while True:
            q=[x for x in nb[r[-1]] if x!=p and x in left]
            if not q: break
            p=r[-1]; r.append(q[0]); left.discard(q[0])
        if len(r)>8: o.append(r)
    return o
def drape(me,body_pieces,frames=45,pin=None,stiff=8,bend=.25,shrink=0.0,mass=.25,q=6,wind=None):
    """hang it on the body"""
    S=bpy.context.scene; o=bpy.data.objects.new('g',me); bpy.context.collection.objects.link(o); V=[];F=[];k=0
    for p in body_pieces: V.append(p.V); F+=[tuple(i+k for i in f) for f in p.F]; k+=len(p.V)
    bm=bpy.data.meshes.new('b'); bm.from_pydata(np.concatenate(V).tolist(),[],F); b=bpy.data.objects.new('b',bm); bpy.context.collection.objects.link(b); c=b.modifiers.new('c','COLLISION'); b.collision.thickness_outer=.004; b.collision.cloth_friction=18
    m=o.modifiers.new('c','CLOTH'); s=m.settings; s.quality=q; s.mass=mass; s.tension_stiffness=s.compression_stiffness=stiff; s.shear_stiffness=stiff*.5; s.bending_stiffness=bend; s.tension_damping=s.compression_damping=12; s.air_damping=2.5; s.shrink_min=shrink; m.collision_settings.collision_quality=3; m.collision_settings.distance_min=.004; m.collision_settings.use_self_collision=True; m.collision_settings.self_distance_min=.004
    if pin is not None:
        g=o.vertex_groups.new(name='pin'); 
        for i,w in pin: g.add([i],w,'REPLACE')
        s.vertex_group_mass='pin'
    m.point_cache.frame_end=frames+1; S.frame_start=1; S.frame_end=frames
    for f in range(1,frames+1): S.frame_set(f)
    dg=bpy.context.evaluated_depsgraph_get(); e=o.evaluated_get(dg); m2=e.to_mesh(); W=np.empty(len(m2.vertices)*3); m2.vertices.foreach_get('co',W); W=W.reshape(-1,3).copy(); e.to_mesh_clear(); bpy.data.objects.remove(o); bpy.data.objects.remove(b); S.frame_set(1); return W
def crest(a): return (1-np.abs(np.sin(a))**.65)      # cloth folds are sharp on top and round below
def folds(R,N,kind,seed=0,amt=1.0):
    """how cloth hangs, worked out: drag lines from the armpits, waves at the hem, rings where it piles up"""
    g=np.random.default_rng(seed); th=np.arctan2(R[:,0],-R[:,1]); z=R[:,2]; f=np.zeros(len(R)); sm=lambda a,b,v:np.clip((v-a)/(b-a),0,1)**2*(3-2*np.clip((v-a)/(b-a),0,1))
    if kind=='top':
        for s in(-1,1):
            for fr in(-1,1): p=np.array([s*.150,fr*.05,1.125]); d=R-p; L=np.linalg.norm(d,axis=1); an=np.arctan2(d[:,2],d[:,0]*-s); side=sm(-.02,.05,R[:,1]*fr); f+=.0085*crest(an*4.2+g.uniform(0,3)+L*3)*np.exp(-L/.17)*sm(.015,.07,L)*side*sm(-.25,.02,-d[:,0]*s+.0)
        low=sm(1.02,.72,z); f+=.010*low*(.55*np.sin(th*3+g.uniform(0,6)+z*5)+.45*np.sin(th*5+g.uniform(0,6)-z*7)+.35*crest(th*4+g.uniform(0,6)+z*3)); f+=.0040*low*np.sin(z*46+np.sin(th*2+1)*2.2+g.uniform(0,6))*sm(.0,.5,np.sin(th*1.5+g.uniform(0,6)))
        arm=sm(.175,.215,np.abs(R[:,0])); el=np.exp(-((z-.93)/.075)**2); f+=arm*(.0075*el*crest((z-.93)*34+np.sin(th*2)*.8)+.0045*np.sin(z*30+R[:,1]*25+g.uniform(0,6)))
    else:
        s=np.sign(R[:,0]); a=np.arctan2(R[:,1],(R[:,0]-s*.098)); low=sm(.30,.13,z); f+=.0085*low*crest(z*52+np.sin(a+g.uniform(0,6))*1.5+s); kn=np.exp(-((z-.46)/.07)**2); f+=.006*kn*crest((z-.46)*40+np.cos(a)*1.2)*sm(-.4,.9,R[:,1]*18); hp=np.exp(-((z-.74)/.06)**2); d=np.abs(R[:,0]); f+=.0065*hp*crest(np.arctan2(z-.70,d+.01)*5)*sm(.02,-.03,R[:,1]); f+=.004*np.sin(z*17+a*2+g.uniform(0,6))*sm(.86,.70,z)
    return R+N*(f*amt)[:,None]
def settle(me,kind,seed,amt=1.0,soft=1):
    R=np.empty(len(me.vertices)*3); me.vertices.foreach_get('co',R); R=R.reshape(-1,3); F=np.array([p.vertices[:] for p in me.polygons]); E=np.unique(np.sort(np.concatenate([F[:,[0,1]],F[:,[1,2]],F[:,[2,0]]]),1),axis=0); cnt=np.bincount(E.ravel(),minlength=len(R))[:,None]
    def relax(W,n):
        for _ in range(n): S=np.zeros_like(W); np.add.at(S,E[:,0],W[E[:,1]]); np.add.at(S,E[:,1],W[E[:,0]]); W=W*.5+S/cnt*.5
        return W
    N=relax(vnorm(R,F),4); N/=np.linalg.norm(N,axis=1)[:,None]; return relax(folds(R,N,kind,seed,amt),soft)
def region(R):
    """which part of the pattern a point of the garment belongs to, and where on that cloth it is, in metres"""
    out=np.zeros(len(R),int); UV=np.stack([np.arctan2(R[:,0],-R[:,1])*.150,R[:,2]],1)
    return out,UV
def limbuv(R,P,r):
    Q,t=curve(P,90); C=Q[:,:3]; T=np.gradient(C,axis=0); T/=np.linalg.norm(T,axis=1)[:,None]; X=np.cross(T,[0,-1.,0]); X/=np.linalg.norm(X,axis=1)[:,None]; Y=np.cross(X,T); _,i=cKDTree(C).query(R); v=R-C[i]; return np.stack([np.arctan2((v*X[i]).sum(1),(v*Y[i]).sum(1))*r,t[i]],1),t[i]
def pieces(me,W,cloth,limbs,cutat,r):
    """one garment into sewn panels: the body panel and one for each limb, each with its own cloth direction"""
    R=np.empty(len(me.vertices)*3); me.vertices.foreach_get('co',R); R=R.reshape(-1,3); F=np.array([p.vertices[:] for p in me.polygons]); cen=R[F].mean(1); reg=np.zeros(len(F),int); U0=np.stack([np.arctan2(R[:,0],-R[:,1])*.125,R[:,2]],1); us=[U0]
    for k,(P,test) in enumerate(limbs): u,t=limbuv(R,P,r); us.append(u); reg[test(cen)]=k+1
    out=[]
    for k in range(len(limbs)+1):
        f=F[reg==k]
        if not len(f): continue
        per=us[k][:,0].copy(); wr=TAU*(.125 if k==0 else r); u=us[k][f]; d=u[...,0].max(1)-u[...,0].min(1)>wr/2; u[d,...,0]=np.where(u[d,...,0]<0,u[d,...,0]+wr,u[d,...,0]); ids=f.ravel(); key=np.concatenate([ids[:,None],np.round(u.reshape(-1,2)*1e4)],1); _,a,inv=np.unique(key,axis=0,return_index=True,return_inverse=True); inv=inv.ravel(); out.append(Piece(W[ids[a]],[tuple(t) for t in inv.reshape(-1,3)],u.reshape(-1,2)[a],cloth,('torso','L','R')[k])); out[-1].src=ids[a]
    return out
def smoothring(P,it=3):
    for _ in range(it): P=(np.roll(P,1,0)+2*P+np.roll(P,-1,0))/4
    return P
def edging(P,out,w,t,cloth,part,down,n=9,rows=None):
    """a ribbed band sewn round an opening. P the ring, w how wide, t how thick, down which way it goes"""
    P=smoothring(np.asarray(P,float),4); L=np.r_[0,np.cumsum(np.linalg.norm(np.diff(np.r_[P,P[:1]],axis=0),axis=1))]; m=max(28,int(L[-1]/.010)); s=np.linspace(0,L[-1],m+1); Pc=np.r_[P,P[:1]]; P=np.stack([np.interp(s,L,Pc[:,k]) for k in range(3)],1); c=P[:-1].mean(0); T=np.roll(P[:-1],-1,0)-np.roll(P[:-1],1,0); T=np.r_[T,T[:1]]; T/=np.linalg.norm(T,axis=1)[:,None]; d=np.broadcast_to(np.asarray(down,float),P.shape).copy(); d-=T*(d*T).sum(1)[:,None]; d/=np.linalg.norm(d,axis=1)[:,None]; N=np.cross(T,d); sg=np.sign(((P-c)*N).sum(1).mean()); N*=sg
    prof=[(-.10*w,-.3*t),(-.12*w,.5*t),(0,.9*t),(.15*w,1.05*t),(.5*w,1.1*t),(.85*w,1.0*t),(.97*w,.6*t),(1.0*w,0),(.95*w,-.6*t),(.3*w,-.8*t)]; V=[];UV=[];v=0;last=None
    for a,b in prof: q=P+d*a+N*(b+out); v+=0 if last is None else np.linalg.norm(q-last,axis=1).mean(); last=q; V.append(q); UV.append(np.stack([s,np.full(m+1,v)],1))
    k=lambda i,j:i*(m+1)+j; F=[(k(i,j),k(i,j+1),k(i+1,j+1),k(i+1,j)) for i in range(len(prof)-1) for j in range(m)]
    P0=Piece(np.array(V).reshape(-1,3),F,np.zeros((len(V)*(m+1),2)),cloth,part); q=P0.V[P0.F[len(F)//2+m//2][0]]; f=P0.F[4*m+3]; a,b,c_=P0.V[f[0]],P0.V[f[1]],P0.V[f[2]]; 
    if np.dot(np.cross(b-a,c_-a),a-c)<0: F=[f[::-1] for f in F]
    return Piece(np.array(V).reshape(-1,3),F,np.array(UV).reshape(-1,2),cloth,part)
def topstitch(P,inward,N,off,cloth='thread2',step=.013,ln=.0085,r=.0011,part='torso'):
    import extras; stitches=extras.stitches
    P=smoothring(np.asarray(P,float),4)+inward*off+N*.0022; return stitches(np.r_[P,P[:1]],np.r_[N,N[:1]],step,ln,r,cross=False,cloth=cloth,part=part)
def vnorm(W,F):
    F=np.asarray(F); n=np.cross(W[F[:,1]]-W[F[:,0]],W[F[:,2]]-W[F[:,0]]); o=np.zeros_like(W); [np.add.at(o,F[:,k],n) for k in range(3)]; return o/(np.linalg.norm(o,axis=1)[:,None]+1e-12)
def tee(loose=.030,to=.60,cloth='shirt',trim='trim',long=False,hemz=.425,seed=0,amt=1.0,frames=40,ribhem=False,neckw=0,bend=.25):
    paths=[(TORSO,2.25),(ARM(-1),2),(ARM(1),2)]
    off=lambda a,b,c:loose*np.clip((.900-c)/.05,.30,1)+(.007*np.clip((.72-c)/.25,0,1) if abs(a)<.05 else 0)+(.010*np.clip((abs(a)-.17)/.06,0,1) if not long else -(loose-.011)*np.clip((abs(a)-.24)/.19,0,1)**.8); G=grow(paths,off)
    # openings
    def slv(s):
        Q,t=curve(ARM(s),200); i=np.argmin(np.abs(t/t[-1]-(.90 if long else to*.72))); d=Q[min(i+1,199),:3]-Q[i-1,:3]; return Q[i,:3],d/np.linalg.norm(d)
    pl=[((0,0,hemz),(0,0,-1),lambda p:abs(p[0])<.26 and p[2]<.60),((0,.010,.903-neckw),(0,-.22,.975),lambda p:abs(p[0])<.13)]; sl=[slv(s) for s in(-1,1)]
    for s,(c,d) in zip((-1,1),sl): pl.append((tuple(c),tuple(d),(lambda s:lambda p:p[0]*s>.200 and (p[0]*s-AS[0])*-ADIR[2]+(p[2]-AS[2])*ADIR[0]>-.115)(s)))
    me=cut(G,pl,(-.54,-.26,.34),(.54,.28,1.02),k=.012); L=loops(me); R=np.array([v.co[:] for v in me.vertices]); neck=max(L,key=lambda r:R[r][:,2].mean()); pin=[(i,1.0) for i in neck]
    if long: 
        for r in L:
            if abs(R[r][:,0].mean())>.12: pin+=[(i,.6) for i in r]
    W=HANG(me,'top',neck,L,long) if HANG else settle(me,'top',seed,amt); F=[tuple(p.vertices) for p in me.polygons]; N=vnorm(W,F)
    arm=lambda s:(lambda c:(field([(ARM(s),2)],c)<field([(TORSO,2.25)],c)-.004)&(c[:,0]*s>.14))
    P=pieces(me,W,cloth,[(ARM(-1),arm(-1)),(ARM(1),arm(1))],None,.066)
    for r in L:
        c=R[r].mean(0); ring=W[r]; 
        if c[2]>.84 and abs(c[0])<.08: P.append(edging(ring,.000,.022,.0042,trim,'torso',(0,-.10,.99)))
        elif abs(c[0])<.1: P.append(edging(ring,0,.042 if ribhem else .010,.0045 if ribhem else .0028,trim if ribhem else cloth,'torso',(0,0,-1))); P+= [] if ribhem else topstitch(ring,np.array([0,0,1.]),N[r],.014)
        else: s=np.sign(c[0]); d=slv(s)[1]; P.append(edging(ring,0,.040 if long else .010,.0045 if long else .0028,trim if long else cloth,'arm'+'LR'[int(s>0)],d)); P+=[] if long else topstitch(ring,-d,N[r],.012,part='arm'+'LR'[int(s>0)])
    return P
def buttons(n=5,z0=.80,z1=1.16,cloth='brass',y=-.125,x=0.,r=.0095):
    from extras import lathe
    o=[]
    for z in np.linspace(z0,z1,n):
        Q,_=curve([[a,b,c,d+.020,e+.020] for a,b,c,d,e in TORSO],120); i=np.argmin(abs(Q[:,2]-z)); ex=2.25; yy=Q[i,1]-Q[i,4]*(max(0,1-(abs(x)/Q[i,3])**ex))**(1/ex); o.append(lathe([x,yy-.001,z],[0,-1,.05],[(r*.9,-.002),(r,.002),(r*.8,.005),(r*.4,.0065),(1e-5,.007)],22,cloth,'torso')[0])
    return o
def pants(loose=.010,cloth='trousers',cuff=True,seed=0,amt=1.0,flare=0,frames=34,anklez=.105,bend=.6):
    hip=[[0,.004,.430,.097,.078],[0,.004,.50,.104,.083],[0,.002,.56,.106,.084],[0,.002,.60,.106,.084],[0,.002,.64,.106,.084]]; paths=[(hip,2.25),(LEG(-1),2),(LEG(1),2)]; off=lambda a,b,c:loose*(.45+.55*np.clip((.56-c)/.08,0,1))+flare*np.clip((.30-c)/.2,0,1); G=grow(paths,off); G=[(P if k==0 else P+[[P[-1][0],P[-1][1],.02,P[-1][3],P[-1][4]]],e) for k,(P,e) in enumerate(G)]
    me=cut(G,[((0,0,.592),(0,0,1),None),((0,0,anklez),(0,0,-1),None)],(-.28,-.24,.0),(.28,.24,.68),k=.012); L=loops(me); R=np.array([v.co[:] for v in me.vertices]); w=max(L,key=lambda r:R[r][:,2].mean()); W=HANG(me,'legs',w,L,False) if HANG else settle(me,'legs',seed,amt); N=vnorm(W,[tuple(p.vertices) for p in me.polygons])
    P=pieces(me,W,cloth,[(LEG(-1),lambda c:(c[:,0]<0)&(c[:,2]<.47)),(LEG(1),lambda c:(c[:,0]>=0)&(c[:,2]<.47))],None,.085)
    for r in L:
        c=R[r].mean(0)
        if c[2]<.25: P.append(edging(W[r],.004,.046 if cuff else .014,.0045 if cuff else .003,cloth,'leg'+'LR'[int(c[0]>0)],(0,0,1)))
        else: P.append(edging(W[r],0,.030,.004,cloth,'torso',(0,0,1)))
    return P
