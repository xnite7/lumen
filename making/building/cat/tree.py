# the Christmas tree in the lobby: felt, stuffed, with wool wound round it. metres, z up
import sys,math,numpy as np
sys.path.insert(0,'/home/claude/cine3/doll'); sys.path.insert(0,'/home/claude/cine4/cat')
import bpy
from doll import tube,closed,Piece,TAU
from sew import write
BONES=[('all',-1,(0,0,0)),('star',0,(0,0,1.70))]; L=[]; one=lambda n:lambda V:{n:np.ones(len(V))}; g=np.random.default_rng(12)
def add(p,w=one('all')): p.W=w; L.append(p); return p
def lathe(prof,cloth,n=64,wob=None,part='keep',w=one('all'),c=(0,0)):
    """turned round its middle: (how far out, how high); wob(angle, along) pushes it in and out"""
    P=np.array(prof,float); m=len(P); th=np.linspace(0,TAU,n+1); d=np.r_[0,np.cumsum(np.linalg.norm(np.diff(P,axis=0),axis=1))]; V=np.zeros((m,n+1,3)); UV=np.zeros((m,n+1,2))
    for i in range(m):
        dr,dz=(wob(th,i/(m-1)) if wob else (0,0)); r=P[i,0]+dr; V[i,:,0]=c[0]+r*np.cos(th); V[i,:,1]=c[1]+r*np.sin(th); V[i,:,2]=P[i,1]+dz; UV[i,:,0]=th*max(.05,P[:,0].max()*.6); UV[i,:,1]=d[i]
    k=lambda i,j:i*(n+1)+j; return add(Piece(V.reshape(-1,3),[(k(i,j),k(i,j+1),k(i+1,j+1),k(i+1,j)) for i in range(m-1) for j in range(n)],UV.reshape(-1,2),cloth,part),w)
def ball(c,r,cloth,w=one('all'),n=12,m=18):
    ph=np.linspace(-np.pi/2,np.pi/2,n); th=np.linspace(-np.pi,np.pi,m+1); T,Q=np.meshgrid(th,ph); V=np.stack([np.cos(Q)*np.sin(T)*r[0],-np.cos(Q)*np.cos(T)*r[1],np.sin(Q)*r[2]],-1); k=lambda i,j:i*(m+1)+j
    return add(Piece(V.reshape(-1,3)+np.array(c),[(k(i,j),k(i,j+1),k(i+1,j+1),k(i+1,j)) for i in range(n-1) for j in range(m)],np.stack([T*r[0],Q*r[2]],-1).reshape(-1,2),cloth,'ball'),w)
# the pot it's in, and its trunk
lathe([(0,.0),(.135,.0),(.150,.012),(.176,.20),(.180,.215),(.180,.222),(.160,.224),(.150,.200),(0,.196)],'pot'); lathe([(.181,.170),(.188,.176),(.192,.200),(.188,.226),(.176,.232),(.160,.226)],'cream'); lathe([(.040,.18),(.038,.42)],'bark',20)
# four skirts of felt, each a cone with a soft wavy hem that turns under
T=[(.530,.36,.80),(.440,.66,1.08),(.345,.95,1.34),(.245,1.23,1.60)]; HEM=[]
for q,(r,z0,z1) in enumerate(T):
    n_=14-2*q; ph=q*.7
    def wob(th,k,r=r,n_=n_,ph=ph):
        a=np.exp(-((k-.40)/.22)**2); s=np.sin(th*n_+ph); return a*r*.050*s,a*.026*s-.012*a*np.sin(th*3+ph)
    prof=[(.03,z0+.055),(r*.55,z0+.030),(r*.86,z0+.004),(r*.965,z0-.006),(r,z0+.010),(r*.985,z0+.034),(r*.90,z0+.085)]
    for t in np.linspace(.22,1,9): prof.append((r*(1-t)**.92*1.0+.018*(1-t)+.004,z0+.085+(z1-z0-.085)*((t-.10)/.90)))
    lathe(prof,'tree',112,wob); HEM.append((r,z0,z1,n_,ph))
def on(q,th,k):
    """a place on skirt q: round it, and how far up (0 the hem, 1 the top)"""
    r,z0,z1,n_,ph=HEM[q]; t=.16+.80*k; R=r*(1-t)**.92+.018*(1-t)+.004; return np.array([R*math.cos(th),R*math.sin(th),z0+.085+(z1-z0-.085)*((t-.10)/.90)])
# wool wound round it, sagging a little between where it's pinned
for q in range(4):
    r,z0,z1,n_,ph=HEM[q]; P=[]
    for a in np.linspace(0,TAU,64): 
        sag=.030*math.sin(a*(5-q*.7+.0)*1.0+q)**2; p=on(q,a+q,.24-.06*0); o=np.array([math.cos(a+q),math.sin(a+q),0]); P.append([*(p+o*(.030+.010*abs(math.sin(a*2.5)))-np.array([0,0,sag])),.0125,.0125])
    add(tube(P,n=150,m=9,cloth='wool',part='keep',front=(0,0,1)))
# baubles at the hems, no two next to each other the same
C3=['red','gold','cream2']; k_=0
for q,n in enumerate((9,8,6,5)):
    r,z0,z1,n_,ph=HEM[q]
    for i in range(n):
        a=TAU*(i+.5*(q%2))/n+g.normal(0,.05); s=(.036-.004*q)*g.uniform(.92,1.12); p=np.array([math.cos(a)*r*.99,math.sin(a)*r*.99,z0-.012-s]); ball(p,(s,s,s*1.02),C3[k_%3],n=16,m=24); ball(p+np.array([0,0,s*1.02]),(s*.26,s*.26,s*.20),'gold',n=6,m=10); k_+=1
# little lamps on the skirts (each one glows: the list goes to the engine too)
LAMP=[]
for q,n in enumerate((11,9,7,4)):
    for i in range(n):
        a=TAU*(i+.27+.4*q)/n+g.normal(0,.09); p=on(q,a,float(g.uniform(.10,.62))); o=np.array([math.cos(a),math.sin(a),.35]); p=p+o*.012; ball(p,(.0095,.0095,.0125),'bulb',n=8,m=10); LAMP.append([round(float(p[0]),4),round(float(p[2]),4),round(float(-p[1]),4)])
# a fat star on the top
R0,R1=.115,.052; z=1.715
def star(side):
    V=[(0,-side*.030,0)];UV=[(0,0)];F=[]; N=10; M=5
    for i in range(1,M+1):
        for j in range(N*4):
            a=j/(N*4)*TAU; u=(a/TAU*N)%1; k=int(a/TAU*N); r=(R0 if k%2==0 else R1)*(1-u)+(R1 if k%2==0 else R0)*u; q=i/M; V.append((math.sin(a)*r*q,-side*.030*(1-q**2.2),math.cos(a)*r*q)); UV.append((math.sin(a)*r*q,math.cos(a)*r*q))
    K=lambda i,j:1+(i-1)*N*4+j%(N*4); F=[(0,K(1,j),K(1,j+1)) for j in range(N*4)]+[(K(i,j),K(i+1,j),K(i+1,j+1),K(i,j+1)) for i in range(1,M) for j in range(N*4)]
    if side<0: F=[f[::-1] for f in F]
    add(Piece(np.array(V)+np.array([0,0,z]),F,UV,'gold2','keep'),one('star'))
star(1); star(-1)
# and what's under it: three parcels with ribbon round them
def box(c,s,rz,cloth,rib):
    x,y,h=s; e=.012; co,si=math.cos(rz),math.sin(rz); Rz=np.array([[co,-si,0],[si,co,0],[0,0,1]])
    def rounded(sx,sy,sz,o,cl,n=8):
        # a cube puffed a little, corners rounded
        for ax in range(3):
            for sg in(-1,1):
                u,v=np.meshgrid(np.linspace(-1,1,n),np.linspace(-1,1,n)); P=np.zeros((n,n,3)); P[...,ax]=sg; P[...,(ax+1)%3]=u; P[...,(ax+2)%3]=v
                S=np.array([sx,sy,sz])/2; Q=P*S; I=np.clip(Q,-(S-e),S-e); D=Q-I; l=np.linalg.norm(D,axis=-1,keepdims=True); Q=I+np.where(l>0,D/np.maximum(l,1e-9)*e,0); puff=(1-u**2)*(1-v**2)*.006; Q[...,ax]+=sg*puff
                k=lambda i,j:i*n+j; F=[(k(i,j),k(i,j+1),k(i+1,j+1),k(i+1,j)) if sg>0 else (k(i,j),k(i+1,j),k(i+1,j+1),k(i,j+1)) for i in range(n-1) for j in range(n-1)]
                add(Piece((Q.reshape(-1,3)+np.array(o))@Rz.T+np.array(c)+np.array([0,0,h/2]),F,np.stack([u*S[(ax+1)%3],v*S[(ax+2)%3]],-1).reshape(-1,2),cl,'keep'))
    rounded(x,y,h,(0,0,0),cloth); w=.030; rounded(w,y+.008,h+.008,(0,0,0),rib,6); rounded(x+.008,w,h+.008,(0,0,0),rib,6)
    for s_ in(-1,1):
        P=[[0,0,h/2+.004,.010,.003],[s_*.035,.010,h/2+.032,.015,.003],[s_*.066,.012,h/2+.030,.016,.003],[s_*.058,.004,h/2+.010,.013,.003],[s_*.012,0,h/2+.006,.009,.003]]
        p=closed(P,(.003,.003),n=22,m=10,cloth=rib,part='ball',front=(0,1,0)); p.V=p.V@Rz.T+np.array(c)+np.array([0,0,h/2]); add(p)
box((.40,-.34,0),(.26,.20,.15),.5,'paper','red2'); box((-.30,-.45,0),(.19,.19,.20),-.3,'red2','cream'); box((.06,-.56,0),(.30,.15,.09),.12,'paper2','gold2')
write(L,BONES,'tree','tree',np.array([0,0,.8]),reach=.20,rays=36)
import json; i=json.load(open('/home/claude/cine4/extra/tree_info')); i['lamps']=LAMP; json.dump(i,open('/home/claude/cine4/extra/tree_info','w'),separators=(',',':')); print('lamps',len(LAMP))
