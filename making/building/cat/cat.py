# the cinema's cat: a stuffed one, sewn like everyone else in there. metres, z up, facing -y, standing
import sys,json,struct,math,numpy as np
sys.path.insert(0,'/home/claude/cine3/doll'); 
from doll import tube,closed,Piece,TAU
import bpy; from mathutils.bvhtree import BVHTree; from mathutils import Vector
BONES=[('rump',-1,(0,.09,.160)),('chest',0,(0,-.01,.165)),('head',1,(0,-.135,.215)),('earL',2,(-.050,-.205,.312)),('earR',2,(.050,-.205,.312)),('tail1',0,(0,.150,.180)),('tail2',5,(0,.213,.196)),('tail3',6,(0,.272,.224)),('tail4',7,(0,.322,.262)),
 ('fL',1,(-.043,-.095,.135)),('fR',1,(.043,-.095,.135)),('bL',0,(-.046,.098,.135)),('bR',0,(.046,.098,.135)),('lids',2,(0,-.200,.262))]
BI={b[0]:i for i,b in enumerate(BONES)}; L=[]
def add(p,w): p.W=w; L.append(p); return p
def ball(c,r,cloth,w,n=20,m=28,tilt=0,part='',uv=1.0):
    ph=np.linspace(-np.pi/2,np.pi/2,n); th=np.linspace(-np.pi,np.pi,m+1); T,Q=np.meshgrid(th,ph); V=np.stack([np.cos(Q)*np.sin(T)*r[0],-np.cos(Q)*np.cos(T)*r[1],np.sin(Q)*r[2]],-1)
    if tilt: a=tilt; R=np.array([[1,0,0],[0,math.cos(a),-math.sin(a)],[0,math.sin(a),math.cos(a)]]); V=V@R.T
    k=lambda i,j:i*(m+1)+j; F=[(k(i,j),k(i,j+1),k(i+1,j+1),k(i+1,j)) for i in range(n-1) for j in range(m)]; UV=np.stack([T*r[0],Q*r[2]],-1)*uv
    return add(Piece(V.reshape(-1,3)+np.array(c),F,UV.reshape(-1,2),cloth,part),w)
ss=lambda a,b,v:(lambda t:t*t*(3-2*t))(np.clip((v-a)/(b-a),0,1))
def one(n): return lambda V:{n:np.ones(len(V))}
def spine(V):
    k=ss(.085,-.055,V[:,1]); return {'rump':1-k,'chest':k}
def neck(V):
    k=ss(-.105,-.165,V[:,1]); return {'chest':1-k,'head':k}
# body
TOR=[[0,-.130,.172,.048,.052],[0,-.092,.169,.064,.066],[0,-.03,.163,.069,.068],[0,.04,.161,.071,.069],[0,.10,.164,.073,.071],[0,.142,.170,.056,.058]]
UP=(0,0,1); H=np.pi/2
add(closed(TOR,(.030,.030),n=44,m=44,e=2.1,cloth='fur',part='torso',front=UP,lump=.002,seed=2),spine)
from scipy.interpolate import PchipInterpolator as PI_
T_=np.array(TOR); at=lambda y:[float(PI_(T_[:,1],T_[:,k])(y)) for k in range(5)]
for y,w,a in((-.070,.013,.95),(-.022,.015,1.10),(.028,.015,1.12),(.078,.014,1.05),(.120,.012,.90)):
    P=[]
    for q in np.linspace(-1,1,7): r=at(y+q*w); s=math.sqrt(max(0,1-(abs(q))**5))*.0034-.0012; P.append([r[0],y+q*w,r[2],r[3]+s,r[4]+s])
    add(tube(P,n=12,m=30,e=2.1,cloth='stripe',part='stripe',front=UP,arc=(H-a,H+a)),spine)
ball((0,-.137,.176),(.041,.030,.045),'cream',one('chest'),18,24)
add(closed([[0,-.098,.182,.044,.047],[0,-.130,.206,.044,.045],[0,-.165,.232,.050,.048]],(.01,.01),n=20,m=30,cloth='fur',part='neck',front=UP),neck)
# head: wider than it's high, fat in the cheeks
C=np.array([0,-.205,.262])
def headpt(th,ph,off=0):
    x,y,z=np.cos(ph)*np.sin(th),-np.cos(ph)*np.cos(th),np.sin(ph); w=.089*(1+.10*np.exp(-((z+.25)/.45)**2)); return np.stack([x*(w+off),y*(.075+off),z*(.071+off)],-1)+C
n,m=40,48; ph=np.linspace(-np.pi/2,np.pi/2,n); th=np.linspace(-np.pi,np.pi,m+1); TT,PP=np.meshgrid(th,ph); k=lambda i,j:i*(m+1)+j
add(Piece(headpt(TT,PP).reshape(-1,3),[(k(i,j),k(i,j+1),k(i+1,j+1),k(i+1,j)) for i in range(n-1) for j in range(m)],np.stack([TT*.089,PP*.071],-1).reshape(-1,2),'fur','head'),one('head'))
for s in(-1,1): ball((s*.0195,-.272,.236),(.0245,.021,.0185),'cream',one('head'),14,18)
ball((0,-.262,.221),(.017,.016,.012),'cream',one('head'),10,14); ball((0,-.2925,.2495),(.0085,.0060,.0062),'nose',one('head'),10,14)
def thread(P,r=.0019,cloth='thread',w=one('head'),n=14): P=[[*p,r,r] for p in P]; add(tube(P,n=n,m=7,cloth=cloth,part='thread',front=(0,-1,.02)),w)
hp=lambda t,p,o=0:headpt(np.array(t),np.array(p),o).tolist()
for s in(-1,1): thread([(0,-.2935,.243),(s*.006,-.2925,.235),(s*.0155,-.2890,.231),(s*.024,-.283,.233)],.0014)
# eyes: a felt ring, a bead with a slit's shape, and a lid that comes down over the lot
for s in(-1,1):
    t,p=s*.50,.10; c=np.array(hp(t,p)); d=(c-C)/np.array([.089,.075,.071])**2; d/=np.linalg.norm(d)
    up=np.array([0,0,1.])-d*d[2]; up/=np.linalg.norm(up); X=np.cross(up,d)
    def disc(r0,r1,h,cloth,off,w,n=9,m=24,uv=1.):
        V=[c+d*(off+h)];UV=[[0,0]];F=[]
        for i in range(1,n+1):
            q=i/n
            for j in range(m): a=j/m*TAU; V.append(c+d*(off+h*max(0,1-q*q)**.5)+X*math.cos(a)*r0*q+up*math.sin(a)*r1*q); UV.append([math.cos(a)*r0*q*uv,math.sin(a)*r1*q*uv])
        K=lambda i,j:1+(i-1)*m+j%m; F=[(0,K(1,j),K(1,j+1)) for j in range(m)]+[(K(i,j),K(i+1,j),K(i+1,j+1),K(i,j+1)) for i in range(1,n) for j in range(m)]; add(Piece(V,F,UV,cloth,'eye'),w)
    disc(.0185,.0185,.0050,'eye',.0005,one('head')); disc(.0068,.0145,.0066,'bead',.0008,one('head'))
    disc(.0215,.0210,.0105,'fur',-.0004,one('lids')); thread([c+d*.0098*1.0+X*a*.0185+up*(-.0035-.0065*(1-a*a))+d*(-.0068*a*a) for a in np.linspace(-1,1,7)],.0017,'thread',one('lids'))
# ears, pink inside
for s,b in((-1,'earL'),(1,'earR')):
    A=np.array([s*.047,-.203,.306]); B=np.array([s*.070,-.200,.378]); row=lambda t,a,b_:[*(A+(B-A)*t),a,b_]
    add(closed([row(-.15,.034,.015),row(.15,.032,.0135),row(.50,.022,.0100),row(.82,.0105,.0066),row(.95,.0050,.0045)],(.0,.004),n=22,m=22,cloth='fur',part='ear',front=(0,-1,0)),one(b))
    add(closed([row(.06,.0235,.0060),row(.45,.0150,.0050),row(.78,.0055,.0035)],(.004,.004),n=16,m=16,cloth='nose',part='ear',front=(0,-1,0)),one(b)); L[-1].V=L[-1].V+np.array([0,-.0085,0])
# three marks on the forehead
for x in(-.030,0,.030): thread([hp(x*7.0,.62,.0012),hp(x*7.4,.84,.0016),hp(x*8.6,1.08,.0012)],.0052 if x==0 else .0044,'stripe',n=12)
# legs, white socks
for n_,x,y in(('fL',-.043,-.095),('fR',.043,-.095),('bL',-.046,.098),('bR',.046,.098)):
    add(closed([[x*.9,y,.150,.031,.036],[x,y,.105,.028,.031],[x,y,.060,.0255,.0265],[x,y-.003,.028,.0255,.0275]],(.012,.008),n=26,m=24,cloth='fur',part='leg',front=(0,-1,0),lump=.001,seed=int(abs(x*1e4)+y*1e3)%97),one(n_))
    ball((x,y-.013,.0185),(.0290,.0385,.0190),'cream',one(n_),14,20)
    for t in(-1,1): thread([(x+t*.0085,y-.0500,.0200),(x+t*.0092,y-.0455,.0295)],.0012,'thread',one(n_),5)
for s,b in((-1,'bL'),(1,'bR')): ball((s*.049,.090,.140),(.031,.050,.050),'fur',(lambda b:lambda V:{'rump':np.full(len(V),.65),b:np.full(len(V),.35)})(b),20,26)
# tail
TL=[(0,.128,.178),(0,.168,.183),(0,.213,.196),(0,.272,.224),(0,.322,.262),(0,.352,.312)]; tr=[.0230,.0225,.0215,.0205,.0195,.0180]
def tailw(V):
    P=np.array(TL); d=np.linalg.norm(V[:,None]-P[None],axis=2); u=(V[:,1]); w={}
    a,b,c,e=ss(.128,.160,u),ss(.200,.228,u),ss(.258,.286,u),ss(.310,.330,u); return {'rump':1-a,'tail1':a*(1-b),'tail2':a*b*(1-c),'tail3':a*b*c*(1-e),'tail4':a*b*c*e}
add(closed([[*p,r,r] for p,r in zip(TL,tr)],(.01,.018),n=48,m=22,cloth='fur',part='tail',front=(1,0,0),lump=.001,seed=8),tailw)
import scipy.interpolate as si
d=np.r_[0,np.cumsum(np.linalg.norm(np.diff(np.array(TL),axis=0),axis=1))]; TI=lambda u:np.array([float(si.PchipInterpolator(d,np.array(TL)[:,k])(u)) for k in range(3)]); RI=lambda u:float(np.interp(u,d,tr))
for u in(.075,.130,.185): add(tube([[*TI(u+q*.011),RI(u+q*.011)+math.sqrt(max(0,1-abs(q)**5))*.0030-.0010,RI(u+q*.011)+math.sqrt(max(0,1-abs(q)**5))*.0030-.0010] for q in np.linspace(-1,1,7)],n=10,m=22,cloth='stripe',part='ring',front=(1,0,0)),tailw)
q=closed([[*TI(d[-1]-.022),.0205,.0205],[*TI(d[-1]-.002),.0195,.0195]],(.002,.0200),n=16,m=22,cloth='cream',part='tip',front=(1,0,0)); add(q,tailw)
from sew import write
write(L,BONES,'cat','cat',C)
