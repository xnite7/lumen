# worn in: nothing straight, nothing even, wool that has been hugged a lot
import pickle,os,hashlib
from garment import *; import extras as _E; _E.WORN=True; from extras import *; import extras as X_, doll as D_
def field3(P,w,seed,k=9):
    """a slow, smooth push in some direction at every place"""
    g=np.random.default_rng(seed); o=np.zeros_like(P)
    for _ in range(k): d=g.normal(size=3); d/=np.linalg.norm(d); a=g.normal(size=3); o+=np.sin((P@d)*TAU/(w*g.uniform(.7,1.5))+g.uniform(0,TAU))[:,None]*a
    return o/math.sqrt(k*1.5)
def wonk(P,seed,big=.0075,small=.0028):
    """the whole doll is a bit lopsided: everything on it leans the same way"""
    V=np.asarray(P,float); g=np.random.default_rng(seed+77); o=V+field3(V,.42,seed)*big+field3(V,.13,seed+1)*small; h=np.clip((V[:,2]-1.22)/.12,0,1); h=h*h*(3-2*h); a,b=g.choice([-1,1])*g.uniform(.05,.10),g.uniform(-.03,.05); c=np.array([0,0,1.26]); q=o-c; r=q.copy(); r[:,0]=q[:,0]*math.cos(a)-q[:,2]*math.sin(a); r[:,2]=q[:,0]*math.sin(a)+q[:,2]*math.cos(a); y,z=r[:,1].copy(),r[:,2].copy(); r[:,1]=y*math.cos(b)-z*math.sin(b); r[:,2]=y*math.sin(b)+z*math.cos(b); o=o*(1-h[:,None])+(c+r)*h[:,None]; s=np.clip((V[:,2]-.95)/.2,0,1); o[:,2]+=V[:,0]*g.choice([-1,1])*.045*s*(1-h); return o
def lumps(p,seed,amp=.0032):
    """stuffing pushed in by hand"""
    F=np.array([f[:3] for f in p.F]); n=vnorm(p.V,F); f=field3(p.V,.075,seed)[:,0]+.6*field3(p.V,.036,seed+5)[:,1]; p.V=p.V+n*(f*amp)[:,None]; p.UV=p.UV+field3(p.V,.11,seed+9)[:,:2]*.0042; return p
_st=X_.stitches
def rough(P,N,step=.016,ln=.011,r=.0016,cross=True,cloth='thread',part='head'):
    g=np.random.default_rng(int(abs(np.sum(np.asarray(P)[0]))*1e5)%99991); P=np.asarray(P,float); N=np.asarray(N,float); L=np.r_[0,np.cumsum(np.linalg.norm(np.diff(P,axis=0),axis=1))]; o=[]; d=step/2
    while d<L[-1]:
        if g.random()>.07:
            p=np.array([np.interp(d,L,P[:,k]) for k in range(3)]); q=np.array([np.interp(d+.001,L,P[:,k]) for k in range(3)]); n=np.array([np.interp(d,L,N[:,k]) for k in range(3)]); n/=np.linalg.norm(n); t=q-p; t/=np.linalg.norm(t)+1e-9; b=np.cross(n,t); an=g.normal(.35 if cross else math.pi/2,.30 if cross else .13); a=b*math.cos(an)+t*math.sin(an); l=ln*g.uniform(.65,1.5); p=p+b*g.normal(0,.0016); o.append(tubeline([p-a*l/2-n*r,p-a*l*.34+n*r*.9,p+n*r*g.uniform(1.3,2.6)+t*g.normal(0,.0008),p+a*l*.34+n*r*.9,p+a*l/2-n*r],r*g.uniform(.85,1.2),6,cloth,part,False))
        d+=step*g.uniform(.6,1.5)
    return o
X_.stitches=rough
def dangle(p,seed,ln=.06,r=.0011,cloth='thread',part='torso',out=(0,-1,0)):
    """a loose end that never got cut off"""
    g=np.random.default_rng(seed); t=np.linspace(0,1,16); o=np.array(out,float); s=np.cross(o,[0,0,1.]); w=np.cumsum(g.normal(0,.0028,(16,1)),0); q=np.asarray(p,float)+o*(.006*np.sin(t*2.6))[:,None]+s*w+np.array([0,0,-1.])*(t*ln)[:,None]; q[-4:]+=s*np.array([[0],[.002],[.006],[.012]])*g.choice([-1,1]); return tubeline(q,r,6,cloth,part,False)
def meyes(seed,r=(.030,.0255),h=(4,2),shut=(.40,.30),x=.44,ph=.03,cl=('button','button2')):
    g=np.random.default_rng(seed); o=[]
    for s,k in((-1,0),(1,1)): a,b=s*x+g.normal(0,.018),ph+g.normal(0,.022)-k*.02; o+=button(a,b,r[k],h[k],cl[k],tilt=g.uniform(0,1.5),sag=(.10,.62)[k]); o+=lid(a,b,r[k],shut[k],tilt=-s*g.uniform(.02,.20)) if shut[k] else []; c=headpt(np.array(a),np.array(b)); n=facenormal(a,b); o.append(dangle(c+n*.007+np.array([s*r[k]*.2,0,-r[k]*.2]),seed+k,.030 if k else .018,.0009,'sew','head',n))
    return o
def mbrows(seed,kind=0,col='brow'):
    g=np.random.default_rng(seed); o=[]; t=np.linspace(-1,1,11)
    for s in(-1,1): dy,k=g.normal(0,.03),kind+g.normal(0,.7); [o.append(tubeline(onhead(np.stack([s*(.40+t*.14+g.normal(0,.01)),.40+dy+j*.016-.030*t**2-k*.05*t+g.normal(0,.003,11)],1),.003+.002*j),.0042,7,col,'head')) for j in range(2)]
    return o
def mmouth(seed,kind='smirk'):
    g=np.random.default_rng(seed); t=np.linspace(-1,1,33); w={'smile':.36,'flat':.23,'smirk':.30}[kind]; y={'smile':-.44+.115*t**2,'flat':-.40+.012*np.sin(t*5),'smirk':-.42+.05*t+.07*np.clip(t,0,1)**2}[kind]; n=np.cumsum(g.normal(0,.004,33)); n-=np.linspace(n[0],n[-1],33); P=onhead(np.stack([t*w,y+n],1),.0014+.0016*np.abs(np.sin(t*np.pi*3.7+1))); o=[tubeline(P,.0033,8,'mouth','head')]; o.append(dangle(P[-1],seed+3,.022,.0012,'mouth','head')); return o
def patch(c,n,up,w=.062,h=.056,seed=0,cloth='patch',part='legL',V=None,Nn=None):
    """a square of something else, sewn over a hole. V: the cloth it goes on"""
    g=np.random.default_rng(seed); n=np.array(n,float); n/=np.linalg.norm(n); x=np.cross(up,n); x/=np.linalg.norm(x); y=np.cross(n,x); T=cKDTree(V); k=12; W=[];UV=[]; co=g.normal(0,.10,(2,2,2)); a0=g.normal(0,.12)
    for i in range(k+1):
        for j in range(k+1): u,v=j/k,i/k; d=(co[0,0]*(1-u)*(1-v)+co[0,1]*u*(1-v)+co[1,0]*(1-u)*v+co[1,1]*u*v); a,b=(u-.5+d[0])*w,(v-.5+d[1])*h; a,b=a*math.cos(a0)-b*math.sin(a0),a*math.sin(a0)+b*math.cos(a0); p=np.array(c)+x*a+y*b; dd,ii=T.query(p+n*.03,8); q=V[ii]; m=Nn[ii].mean(0); hh=((q-p)@n); W.append(p+n*(np.average(hh,weights=1/(np.linalg.norm((q-p)-np.outer(hh,n),axis=1)+.002))+.0035)); UV.append([a,b])
    W=np.array(W); G=W.reshape(k+1,k+1,3); 
    for _ in range(2): G[1:-1,1:-1]=(G[1:-1,1:-1]*2+G[:-2,1:-1]+G[2:,1:-1]+G[1:-1,:-2]+G[1:-1,2:])/6
    W=G.reshape(-1,3); F=[(i*(k+1)+j,i*(k+1)+j+1,(i+1)*(k+1)+j+1,(i+1)*(k+1)+j) for i in range(k) for j in range(k)]; ed=[G[0,j] for j in range(k)]+[G[i,k] for i in range(k)]+[G[k,k-j] for j in range(k)]+[G[k-i,0] for i in range(k+1)]; N=np.broadcast_to(n,(len(ed),3)); return[Piece(W,F,UV,cloth,part),tubeline(np.array(ed)-n*.001,.0016,6,cloth,part,False)]+rough(np.array(ed),N,.0115,.013,.0014,True,'thread2',part)
def solid(L):
    V=[];F=[];k=0
    for p in L: V.append(p.V); F+=[tuple(i+k for i in f) for f in p.F]; k+=len(p.V)
    return Piece(np.concatenate(V),F,np.zeros((k,2)),'','')
def cached(key,f):
    p=f'cache/{hashlib.md5(key.encode()).hexdigest()[:12]}.pkl'; os.makedirs('cache',exist_ok=True)
    if os.path.exists(p): return pickle.load(open(p,'rb'))
    r=f(); pickle.dump(r,open(p,'wb')); return r
def hang(me,on,frames,pin,bend=2.2,stiff=15,mass=.30,rough_=.0):
    """let gravity do it"""
    import garment as G_; R=np.empty(len(me.vertices)*3); me.vertices.foreach_get('co',R); R=R.reshape(-1,3); F=np.array([p.vertices[:] for p in me.polygons]); E=np.unique(np.sort(np.concatenate([F[:,[0,1]],F[:,[1,2]],F[:,[2,0]]]),1),axis=0); cnt=np.bincount(E.ravel(),minlength=len(R))[:,None]
    def relax(W,n,k=.5):
        for _ in range(n): S=np.zeros_like(W); np.add.at(S,E[:,0],W[E[:,1]]); np.add.at(S,E[:,1],W[E[:,0]]); W=W*(1-k)+S/cnt*k
        return W
    R0=relax(R,3); me.vertices.foreach_set('co',(R0+field3(R0,.10,5)*.0015).ravel()); W=drape(me,on,frames,pin,stiff=stiff,bend=bend,mass=mass,q=7); me.vertices.foreach_set('co',R.ravel()); return relax(W,2,.45),R

def sack(p,wide=1.10,leg=1.16):
    """from a person's measurements to a stuffed sack's: short legs, a pear of a body, no neck"""
    V=p.V.copy(); z=V[:,2]; pt=p.part
    if pt=='head': V[:,2]+=1.075-HC[2]; p.V=V; return p
    zz=np.interp(z,[-1,0,.115,.76,.90,1.10,1.24,2],[-1,0,.115,.465,.60,.78,.905,1.66]); lg=np.clip((.80-z)/.10,0,1)*np.clip((z-.10)/.05,0,1); s_=np.sign(V[:,0]); cx=s_*.096; arm=pt.startswith('arm') or pt.startswith('hand')
    if pt[:3] in('leg',) or pt=='torso':
        k=1+(leg-1)*lg; X=cx+(V[:,0]-cx)*k; belly=1+(wide-1+.10*np.exp(-((z-.86)/.13)**2))*np.clip((1.16-z)/.2,0,1)*np.clip((z-.70)/.08,0,1); V[:,0]=np.where(lg>0,X*(1+.06*lg),V[:,0])*np.where(z>.70,belly,1); V[:,1]=np.where(lg>0,V[:,1]*k,V[:,1])*np.where(z>.70,belly*1.06,1)
        if pt!='torso': p.UV[:,1]*=.60
        else: p.UV[:,1]*=.92
    elif pt[:4]=='foot': V[:,0]=s_*.112+(V[:,0]-s_*.106)*1.06; V[:,1]*=1.02
    if pt[:4]=='foot': zz=np.interp(z,[0,.10,.2],[0,.10,.17])
    if arm:   # arms keep their length, they just start lower
        zz=z-(1.150-.835)+ (0 if pt.startswith('hand') else 0); V[:,0]=s_*.16+(V[:,0]-s_*.16)*1.0; V[:,1]*=1.04
    V[:,2]=zz; p.V=V; return p
