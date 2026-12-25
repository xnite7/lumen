# the things you can eat, made once: in the shop's cases, and in your hand. One printed sheet for all of them (art/snack.jpg)
SA='/home/claude/cine4/art/'
mat('snack',(SA+'snack.jpg',None,None),1,rough=.45)
SWC=dict(chip=(0,0),cheese=(1,0),pepper=(2,0),bun=(3,0),bunin=(4,0),dog=(5,0),mustard=(6,0),choc=(7,0),stick=(0,1),blue=(1,1),red=(2,1),lid=(3,1),straw=(4,1),white=(5,1),cream=(6,1),nut=(7,1))
def cellv(n,u,v): x,y=SWC[n]; return ((x+.08+.84*(u%1))/8,1-(y+.08+.84*(v%1))/8)
class Snk:
    """gathers one snack's surface: every corner knows its place on the sheet, and which bit of it (part) it is"""
    def __init__(s): s.v=[];s.f=[];s.u=[];s.p=[]
    def add(s,vs,fs,uv,part=0.):
        b=len(s.v); s.v+=[tuple(v) for v in vs]; s.p+=[part]*len(vs)
        for f,q in zip(fs,uv): s.f.append([b+i for i in f]); s.u.append(q)
    def rev(s,prof,uvf,n=28,part=0.,at=(0,0,0),M=None):
        vs=[]; 
        for r,z in prof:
            for i in range(n): a=2*math.pi*i/n; p=Vector((r*math.cos(a),r*math.sin(a),z)); p=(M@p if M else p)+Vector(at); vs.append(p)
        fs=[];uv=[]
        for k in range(len(prof)-1):
            for i in range(n): j=(i+1)%n; fs.append((k*n+i,k*n+j,(k+1)*n+j,(k+1)*n+i)); uv.append([uvf(i/n,k/(len(prof)-1),prof[k]),uvf((i+1)/n,k/(len(prof)-1),prof[k]),uvf((i+1)/n,(k+1)/(len(prof)-1),prof[k+1]),uvf(i/n,(k+1)/(len(prof)-1),prof[k+1])])
        s.add(vs,fs,uv,part)
    def grid(s,fn,nu,nv,c,part=0.,flip=False):
        vs=[fn(i/nu,j/nv) for j in range(nv+1) for i in range(nu+1)]; fs=[];uv=[]
        for j in range(nv):
            for i in range(nu):
                q=[j*(nu+1)+i,j*(nu+1)+i+1,(j+1)*(nu+1)+i+1,(j+1)*(nu+1)+i]; t=[(i/nu,j/nv),((i+1)/nu,j/nv),((i+1)/nu,(j+1)/nv),(i/nu,(j+1)/nv)]
                if flip: q=q[::-1]; t=t[::-1]
                fs.append(q); uv.append([c(*w) if callable(c) else cellv(c,w[0]*.98,w[1]*.98) for w in t])
        s.add(vs,fs,uv,part)
    def tube(s,pts,r,c,n=10,part=0.,cap=True):
        P=[Vector(p) for p in pts]; vs=[]
        for k,p in enumerate(P):
            t=(P[min(k+1,len(P)-1)]-P[max(k-1,0)]).normalized(); a=t.cross(Vector((0,0,1)) if abs(t.z)<.9 else Vector((1,0,0))).normalized(); b=t.cross(a); rr=r(k/(len(P)-1)) if callable(r) else r
            for i in range(n): w=2*math.pi*i/n; vs.append(p+(a*math.cos(w)+b*math.sin(w))*rr)
        fs=[];uv=[]
        for k in range(len(P)-1):
            for i in range(n): j=(i+1)%n; fs.append((k*n+i,(k+1)*n+i,(k+1)*n+j,k*n+j)); uv.append([cellv(c,i/n*.98,k/len(P)),cellv(c,i/n*.98,(k+1)/len(P)),cellv(c,(i+1)/n*.98,(k+1)/len(P)),cellv(c,(i+1)/n*.98,k/len(P))])
        if cap:
            for e in(0,len(P)-1): c0=len(vs); vs.append(P[e]); 
            for e,c0 in((0,len(vs)-2),(len(P)-1,len(vs)-1)):
                for i in range(n): j=(i+1)%n; fs.append((c0,e*n+i,e*n+j) if e==0 else (c0,e*n+j,e*n+i)); uv.append([cellv(c,.5,.5)]*3)
        s.add(vs,fs,uv,part)
    def obj(s,name,grp='prop',M=None,mt='snack'):
        bm=bmesh.new(); vs=[bm.verts.new(M@Vector(v) if M else v) for v in s.v]; u=bm.loops.layers.uv.verify()
        for f,q in zip(s.f,s.u):
            try: g=bm.faces.new([vs[i] for i in f])
            except ValueError: continue
            for lp,t in zip(g.loops,q): lp[u].uv=t
        bm.normal_update(); o=obj(name,bm,mt,grp); m=o.modifiers.new('e','EDGE_SPLIT'); m.split_angle=math.radians(38); return o
wrapc=lambda u,k,p:((u)%1.0001,0)
def scup(s,h=.150,r0=.031,r1=.043):
    f=lambda u,k,p:(u,1-(2+2*(1-(p[1]-.002)/h)*.995)/8)
    s.rev([(r0,.002),(r1,h)],f,40); s.rev([(0,.003),(r0,.002)],lambda u,k,p:cellv('white',.5,.5),40)
def m_soda():
    s=Snk(); scup(s); L=lambda u,k,p:cellv('lid',.5,.5); s.rev([(.0445,.146),(.0455,.149),(.0455,.156),(.041,.158),(.039,.164),(.010,.166),(0,.166)],L,40)
    pts=[(.008,0,.05),(.010,0,.20),(.013,0,.222),(.032,0,.240)]; s.tube(pts,.0037,'straw',10); return s
def m_slush():
    s=Snk(); n=36
    for c,z0,z1 in(('red',.004,.075),('blue',.075,.150)): s.rev([(.030+.012*z0/.15,z0),(.030+.012*z1/.15,z1)],lambda u,k,p,c=c:cellv(c,u*3,p[1]*6),n)
    r=random.Random(5); s.rev([(.042,.150),(.040,.166),(.034,.182),(.022,.194),(0,.198)],lambda u,k,p:cellv('blue',u*3,k),n)
    s.rev([(0,.004),(.030,.004)],lambda u,k,p:cellv('red',.5,.5),n); s.rev([(.0445,.148),(.0455,.150),(.0455,.156),(.044,.157)],lambda u,k,p:cellv('lid',.5,.5),n)
    s.tube([(.006,.004,.06),(.012,.004,.21),(.018,.004,.238)],.0045,'straw',10); return s
def m_hotdog():
    """stands up along z: bite from the top. The sleeve holds the lower half"""
    s=Snk(); H=.185
    def bun(sd):
        def fn(a,b):
            t=b; z=.010+(H-.020)*t; e=(1-abs(2*t-1)**5)**.5; w=math.pi*(a*1.18-.09); x=sd*(.0085+.0205*e*math.sin(w)); y=-.024*e*math.cos(w); return (x,y,z)
        s.grid(fn,16,22,'bun',flip=sd<0); s.grid(lambda a,b:(sd*.009,(-.021+.042*a)*(1-abs(2*b-1)**5)**.5,.012+(H-.024)*b),4,18,'bunin',flip=sd>0)
    bun(1); bun(-1)
    s.tube([(0,-.004,-.004+(H+.012)*k/24) for k in range(25)],lambda t:.0118*max(.12,(1-abs(2*t-1)**14))**.5,'dog',16)
    s.tube([(.0062*math.sin(k*.95),-.0165-.001*math.cos(k*1.9),.012+(H-.020)*k/40) for k in range(41)],.0028,'mustard',8)
    def sl(a,b):
        w=2*math.pi*a; z=-.004+.098*b+.006*math.sin(w*2)*b; r=1+.05*b; return (.0335*math.cos(w)*r,.0285*math.sin(w)*r,z)
    s.grid(sl,32,3,lambda u,v:(((2+2*((u*2+.25)%1.0))/8),1-(4+2*(1-v)*.98)/8)); return s
def m_nachos():
    s=Snk(); r=random.Random(3); X,Y,h=.088,.062,.040
    chk=lambda u,v:((u*1.96+.02)/8,1-(4+v*1.96+.02)/8)
    for a,b in(((-1,-1),(1,-1)),((1,-1),(1,1)),((1,1),(-1,1)),((-1,1),(-1,-1))):
        p=lambda q,k:Vector((q[0]*(X-.016+.016*k),q[1]*(Y-.016+.016*k),.002+h*k)); s.add([p(a,0),p(b,0),p(b,1),p(a,1)],[(0,1,2,3)],[[chk(0,0),chk(.9,0),chk(.9,.3),chk(0,.3)]]); s.add([p(a,0)*.985,p(b,0)*.985,p(b,1)*.985+Vector((0,0,.0006)),p(a,1)*.985+Vector((0,0,.0006))],[(3,2,1,0)],[[cellv('white',.5,.5)]*4])
    s.add([(-X+.016,-Y+.016,.002),(X-.016,-Y+.016,.002),(X-.016,Y-.016,.002),(-X+.016,Y-.016,.002)],[(0,1,2,3)],[[cellv('white',.5,.5)]*4])
    N=22
    for i in range(N):
        t=i/(N-1); a=r.random()*6.3; q=math.sqrt(r.random()); lay=.016+.044*t; x=q*math.cos(a)*(X-.030)*(1-.35*t); y=q*math.sin(a)*(Y-.026)*(1-.35*t); M=Matrix.Translation((x,y,lay))@Euler((r.gauss(0,.45),r.gauss(0,.45),r.random()*6.3)).to_matrix().to_4x4(); cv=r.uniform(4,9); R0=.027
        def tri(u,v,sgn):
            A,B,C=Vector((0,R0)),Vector((-R0*.92,-R0*.6)),Vector((R0*.92,-R0*.6)); p=A*(1-v)+(B*(1-u)+C*u)*v; return M@Vector((p.x,p.y,cv*(p.x**2)-.006+sgn*.0011))
        part=1-(i+.5)/N                                  # the top ones go first
        s.grid(lambda u,v:tri(u,v,1),5,4,'chip',part,flip=True); s.grid(lambda u,v:tri(u,v,-1),5,4,'chip',part)
        if i%2==0 or i>N-7:
            def ch(u,v): p=tri(.12+.76*u,.25+.62*v,1); e=max(0,1-(2*u-1)**4)*max(0,1-(2*v-1)**4); return p+(M.to_3x3()@Vector((0,0,1)))*(.0012+.0034*e**.5)*(1 if e>0 else 0)
            s.grid(ch,8,7,'cheese',part,flip=True)
        if i in(9,14,18,21): 
            c=tri(.5,.62,1)+(M.to_3x3()@Vector((0,0,1)))*.004; K=M.to_3x3().to_4x4(); s.rev([(.0035,.0),(.0035,.003),(.0088,.003),(.0088,0)],lambda u,k,p:cellv('pepper',u,.5),18,part,c,K)
    return s
def m_choc():
    """choc ice on a stick, up along z, bitten from the top"""
    s=Snk(); H0,H=.055,.150
    def fn(k):
        def g(a,b): w=2*math.pi*a; z=H0+(H-H0)*b; e=(1-max(0,(b-.72)/.28)**2.4)**.5; q=abs(math.cos(w))**.5*(1 if math.cos(w)>0 else -1); p=abs(math.sin(w))**.6*(1 if math.sin(w)>0 else -1); return (q*.0265*max(.02,e)*k,p*.0115*max(.10,e)*k,z)
        return g
    s.grid(fn(1),36,20,'choc'); s.add([fn(1)(i/36,0) for i in range(36)],[tuple(range(35,-1,-1))],[[cellv('choc',.5,.5)]*36]); r=random.Random(8)
    for i in range(60):
        p=Vector(fn(1)(r.random(),r.random()*.96)); q=r.uniform(.0010,.0022); s.rev([(0,-q),(q*.9,0),(0,q)],lambda u,k,p:cellv('nut',u,k),5,0,p)
    s.grid(lambda a,b:((-.0048+.0096*a),.0016,.0+.075*b),1,8,'stick',flip=True); s.grid(lambda a,b:((-.0048+.0096*a),-.0016,.0+.075*b),1,8,'stick'); s.grid(lambda a,b:(.0048,-.0016+.0032*a,.0+.075*b),1,8,'stick'); s.grid(lambda a,b:(-.0048,-.0016+.0032*a,.0+.075*b),1,8,'stick',flip=True); return s
def m_sweets():
    s=Snk(); x,y,z=.045,.017,.142; F=lambda u,v:((4+2*u)/8,1-(4+2*v)/8); P=lambda u,v:((6.1+1.8*u)/8,1-(4.1+1.8*v)/8)
    V=[(-x,-y,0),(x,-y,0),(x,y,0),(-x,y,0),(-x,-y,z),(x,-y,z),(x,y,z),(-x,y,z)]
    s.add(V,[(0,1,5,4),(2,3,7,6),(1,2,6,5),(3,0,4,7),(4,5,6,7),(3,2,1,0)],[[F(0,1),F(1,1),F(1,0),F(0,0)]]*2+[[P(0,1),P(.3,1),P(.3,0),P(0,0)]]*2+[[P(0,0),P(1,0),P(1,.3),P(0,.3)]]*2); return s
SNACKS=dict(nachos=m_nachos,hotdog=m_hotdog,soda=m_soda,slush=m_slush,sweets=m_sweets,choc=m_choc)
def put_snack(k,loc,rz=0,sc=1.0,rx=0,ry=0): return SNACKS[k]().obj('snack','prop',Matrix.Translation(loc)@Euler((rx,ry,rz)).to_matrix().to_4x4()@Matrix.Scale(sc,4))
