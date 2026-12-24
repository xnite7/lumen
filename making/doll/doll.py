# the regulars: cloth people for the midnite. sewn from separate pieces, every number here is in metres (z up, facing -y)
import numpy as np, math
from scipy.interpolate import PchipInterpolator as PI_
TAU=2*np.pi
class Piece:
    """V points, F quads/tris, UV metres of cloth, B the bones that carry each point"""
    def __init__(s,V,F,UV,cloth,part): s.V=np.asarray(V,float); s.F=F; s.UV=np.asarray(UV,float); s.cloth=cloth; s.part=part
def curve(P,n):
    P=np.asarray(P,float); d=np.r_[0,np.cumsum(np.linalg.norm(np.diff(P[:,:3],axis=0),axis=1))]; t=np.linspace(0,d[-1],n); return np.stack([PI_(d,P[:,k])(t) for k in range(P.shape[1])],1),t
def tube(P,n=40,m=36,e=2.0,cap=(1,1),cloth='skin',part='',front=(0,-1,0),lump=0,seed=0,u0=0,arc=(0,TAU),off=0):
    """a stuffed tube. P rows: x,y,z, half width, half depth. cap rounds the ends over"""
    Q,t=curve(P,n); C=Q[:,:3]; rx,ry=Q[:,3]+off,Q[:,4]+off; T=np.gradient(C,axis=0); T/=np.linalg.norm(T,axis=1)[:,None]; fr=np.asarray(front,float); X=np.cross(T,fr); X/=np.linalg.norm(X,axis=1)[:,None]; Y=np.cross(X,T)
    th=np.linspace(arc[0],arc[1],m+1); c,s=np.cos(th),np.sin(th); sx=np.sign(c)*np.abs(c)**(2/e); sy=np.sign(s)*np.abs(s)**(2/e)
    L=t.copy(); extra=[]
    V=C[:,None]+X[:,None]*(rx[:,None]*sx[None])[...,None]+Y[:,None]*(ry[:,None]*sy[None])[...,None]
    if lump:
        g=np.random.default_rng(seed); a=[(g.uniform(1,3.2),g.uniform(4,13),g.uniform(0,6),g.uniform(.4,1)) for _ in range(7)]; f=sum(w*np.sin(np.round(k)*th[None]+q*L[:,None]*2+p) for k,q,p,w in a)/4; N=V-C[:,None]; N/=np.linalg.norm(N,axis=2,keepdims=True)+1e-9; V=V+N*(f*lump)[...,None]
    peri=np.linalg.norm(np.diff(V,axis=1),axis=2).sum(1).max(); U=np.broadcast_to(np.linspace(0,peri,m+1)[None],(n,m+1)); UV=np.stack([U+u0,np.broadcast_to(L[:,None],(n,m+1))],2)
    k=lambda i,j:i*(m+1)+j; F=[(k(i+1,j),k(i+1,j+1),k(i,j+1),k(i,j)) for i in range(n-1) for j in range(m)]
    return Piece(V.reshape(-1,3),F,UV.reshape(-1,2),cloth,part)
def ends(r0,r1,k=6,d=1.0):
    """profile multipliers that close a tube with a round end"""
    a=np.linspace(0,np.pi/2,k+1); return np.sin(a),1-np.cos(a)
def closed(P,round_=(.05,.05),**kw):
    """like tube, with both ends rounded shut"""
    P=[list(p) for p in P]; o=[]
    a,b=np.array(P[0]),np.array(P[1]); d=(a[:3]-b[:3]); d/=np.linalg.norm(d)
    if round_[0]:
        for q in(0.02,.25,.5,.75,.92): s=math.sqrt(1-(1-q)**2); o.append([*(a[:3]+d*round_[0]*(1-q)),a[3]*s,a[4]*s])
    o+=P; a,b=np.array(P[-1]),np.array(P[-2]); d=(a[:3]-b[:3]); d/=np.linalg.norm(d)
    if round_[1]:
        for q in(.92,.75,.5,.25,.02): s=math.sqrt(1-(1-q)**2); o.append([*(a[:3]+d*round_[1]*(1-q)),a[3]*s,a[4]*s])
    return tube(o,**kw)
# ── the head: an egg with a jaw, cheeks and a flat enough face to sew buttons on
HC=np.array([0,-.004,1.040]); HH,HW,HD=.140,.182,.150
def headpt(th,ph,off=0):
    """th round the head from the front (0) to its left, ph up from the chin"""
    th,ph=np.broadcast_arrays(np.asarray(th,float),np.asarray(ph,float)); z=np.sin(ph); r=np.cos(ph); w=np.interp(z,[-1,-.75,-.35,.1,.55,1],[1.02,1.03,1.045,1.01,.97,.93]); r=np.sign(r)*np.abs(r)**.74*w; ct,st=np.cos(th),np.sin(th); x=HW*r*np.sign(st)*np.abs(st)**.93; y=-HD*r*np.sign(ct)*np.abs(ct)**.93
    y=y+.004*np.clip(ct,0,1)**2*np.clip(1-np.abs(z)*.8,0,1); y=y-.0*np.exp(-((np.abs(th)-.75)/.34)**2)*np.exp(-((z+.30)/.26)**2)
    P=np.stack([x,y,HH*z*np.where(z<0,.97,1)],-1); 
    if np.ndim(off) or off: n=np.stack([x/HW**2,y/HD**2,P[...,2]/HH**2],-1); n/=np.linalg.norm(n,axis=-1,keepdims=True); P=P+n*(np.asarray(off)[...,None] if np.ndim(off) else off)
    return P+HC
def head(cloth='skin',n=64,m=72):
    ph=np.linspace(-np.pi/2,np.pi/2,n); th=np.linspace(-np.pi,np.pi,m+1); V=headpt(th[None],ph[:,None]); k=lambda i,j:i*(m+1)+j
    F=[(k(i,j),k(i,j+1),k(i+1,j+1),k(i+1,j)) for i in range(n-1) for j in range(m)]; UV=np.stack([np.broadcast_to(th[None]*HW*1.0,(n,m+1)),np.broadcast_to(ph[:,None]*HH,(n,m+1))],2); return Piece(V.reshape(-1,3),F,UV.reshape(-1,2),cloth,'head')
def facenormal(th,ph,e=.01):
    a=headpt(np.array(th+e),np.array(ph))-headpt(np.array(th-e),np.array(ph)); b=headpt(np.array(th),np.array(ph+e))-headpt(np.array(th),np.array(ph-e)); n=np.cross(a,b); return n/np.linalg.norm(n)
# ── the body
TORSO=[[0,.004,.450,.094,.074],[0,.004,.50,.102,.080],[0,.002,.60,.104,.081],[0,.001,.70,.108,.083],[0,.002,.78,.112,.084],[0,.004,.845,.108,.080],[0,.006,.890,.086,.070],[0,.006,.915,.062,.056]]
# arms are cut held out a little, so there's cloth to spare under them
ADIR=np.array([.906,0,-.423]); AS=np.array([.112,.006,.828])
def ARM(s):
    q=lambda t,y,a,b:[s*(AS[0]+ADIR[0]*t),y,AS[2]+ADIR[2]*t,a,b]
    return [[s*.066,.006,.846,.036,.036],q(0,.006,.044,.046),q(.0625,.008,.047,.049),q(.142,.010,.045,.047),q(.2137,.008,.043,.044),q(.2867,-.004,.042,.042),q(.357,-.020,.038,.038),q(.387,-.027,.035,.035)]
def LEG(s): return [[s*.047,.004,.500,.053,.066],[s*.053,.002,.43,.056,.063],[s*.063,-.002,.34,.053,.057],[s*.073,-.004,.25,.051,.054],[s*.082,.004,.17,.049,.053],[s*.092,.012,.09,.047,.051]]
WR=lambda s:(np.array([s*(AS[0]+ADIR[0]*.387),-.027,AS[2]+ADIR[2]*.387]),np.array([s*.86,-.20,-.46])/np.linalg.norm([.86,.20,.46]))
def body(skin='skin'):
    o=[head(skin),closed(TORSO,(.05,.02),n=46,m=52,e=2.25,cloth=skin,part='torso',lump=.002,seed=2)]
    for s in(-1,1): o.append(closed(ARM(s),(.02,.010),n=44,m=28,cloth=skin,part='arm'+'LR'[int(s>0)],lump=.0015,seed=5+s)); o+=hand(s,skin); o.append(closed(LEG(s),(.03,.01),n=40,m=32,cloth=skin,part='leg'+'LR'[int(s>0)],lump=.002,seed=8+s))
    return o
def hand(s,cloth='skin'):
    w,d=WR(s); pt='hand'+'LR'[s>0]; ax=np.array([1.,0,0]); f=np.cross(d,ax); f/=np.linalg.norm(f); ax=np.cross(f,d)
    if f[1]>0: f=-f
    g=lambda t,a,b,q=0,i=0:[*(w+d*t+f*q+ax*i*-s),a,b]
    return[closed([g(-.014,.030,.031),g(.022,.036,.043),g(.062,.038,.050),g(.104,.034,.046),g(.132,.027,.036)],(.006,.028),n=30,m=30,e=2.15,cloth=cloth,part=pt,front=f,lump=.0015,seed=17+s),closed([g(.026,.019,.019,.026,.002),g(.050,.0195,.0195,.055,.005),g(.076,.0175,.0170,.066,.008)],(.010,.016),n=20,m=18,cloth=cloth,part=pt,front=f)]
# ── clothes: the same shapes, a little further out, with hems that have thickness
def hem(P,m,r=.006,cloth='',part='',squash=1.0,e=2.0,front=(0,-1,0)):
    """a rolled edge along one ring"""
    x,y,z,a,b=P[:5]; th=np.linspace(0,TAU,m+1); c,s=np.cos(th),np.sin(th); return x+a*np.sign(c)*np.abs(c)**(2/e),y+b*np.sign(s)*np.abs(s)**(2/e),z
def band(Pa,Pb,out,cloth,part,m=48,e=2.0,front=(0,-1,0)):
    """a ribbed cuff: out over the cloth and back under itself"""
    a,b=np.array(Pa,float),np.array(Pb,float); o=[]
    for t,k in((0,-.35),(.0,.45),(.12,.85),(.5,1.0),(.88,.85),(1,.45),(1.0,-.35)): p=a+(b-a)*t; o.append([p[0],p[1],p[2]+0,p[3]+out*k,p[4]+out*k])
    o[1][2]-=1e-4; o[-1][2]+=1e-4
    Q=[]; 
    for p in o: Q.append(p)
    V=[];UV=[]; th=np.linspace(0,TAU,m+1); c,s=np.cos(th),np.sin(th); d=b[:3]-a[:3]; d/=np.linalg.norm(d); fr=np.array(front,float); X=np.cross(d,fr); X/=np.linalg.norm(X); Y=np.cross(X,d); v=0; last=None
    for p in Q:
        C=np.array(p[:3]); R=C+X*(p[3]*np.sign(c)*np.abs(c)**(2/e))[:,None]+Y*(p[4]*np.sign(s)*np.abs(s)**(2/e))[:,None]; v+=0 if last is None else np.linalg.norm(R[0]-last[0]); last=R; V.append(R); UV.append(np.stack([th*max(a[3],a[4]),np.full(m+1,v)],1))
    k=lambda i,j:i*(m+1)+j; F=[(k(i+1,j),k(i+1,j+1),k(i,j+1),k(i,j)) for i in range(len(Q)-1) for j in range(m)]; return Piece(np.array(V).reshape(-1,3),F,np.array(UV).reshape(-1,2),cloth,part)
TOR=[[0,.004,.752,.171,.128],[0,.003,.80,.172,.129],[0,0,.90,.163,.122],[0,-.002,1.00,.161,.122],[0,0,1.09,.166,.121],[0,.003,1.150,.153,.107],[0,.004,1.192,.108,.083],[0,.003,1.214,.080,.070]]
def sleeve(s,to,off=.012,wide=0): 
    A=[[s*.118,.004,1.150,.054,.057],[s*.180,.004,1.115,.054,.054],[s*.245,.004,1.005,.049,.049],[s*.292,-.004,.895,.047,.047],[s*.335,-.022,.790,.044,.043]]; Q,t=curve(A,60); k=int(np.argmin(abs(Q[:,2]-to))); Q=Q[:k+1]; Q[:,3:]+=off+wide*np.linspace(0,1,k+1)[:,None]; return Q[np.linspace(0,k,9).astype(int)].tolist()
def shirt(cloth='shirt',trim='trim',to=.995,long=False,loose=0.0):
    T=[[a,b,c,d+loose,e+loose] for a,b,c,d,e in TOR]; o=[tube(T,n=46,m=64,e=2.25,cloth=cloth,part='torso',lump=.004,seed=12),band([0,.003,1.206,.084,.071],[0,.002,1.236,.066,.060],.007,trim,'torso',e=2.0),band(T[0],[0,.004,.752-.034,T[0][3]-.004,T[0][4]-.003],.004,trim if long else cloth,'torso',m=64,e=2.25)]
    for s in(-1,1):
        q=sleeve(s,.800 if long else to,.010 if long else .013,.0 if long else .010); o.append(tube(q,n=30,m=36,cloth=cloth,part='arm'+'LR'[int(s>0)],lump=.003,seed=20+s)); a,b=np.array(q[-1]),np.array(q[-2]); d=a[:3]-b[:3]; d/=np.linalg.norm(d); L=.036 if long else .012; o.append(band(a,[*(a[:3]+d*L),a[3]-(.004 if long else 0),a[4]-(.004 if long else 0)],.005,trim if long else cloth,'arm'+'LR'[int(s>0)],m=36))
    return o
def trousers(cloth='trousers',cuff='trousers'):
    o=[closed([[0,.004,.742,.158,.118],[0,.003,.79,.163,.120],[0,.002,.835,.160,.117]],(.055,0),n=22,m=60,e=2.25,cloth=cloth,part='torso')]
    for s in(-1,1):
        P=[[s*.079,.004,.760,.084,.098],[s*.088,.004,.68,.090,.096],[s*.095,0,.56,.081,.083],[s*.099,-.004,.43,.073,.074],[s*.101,.002,.30,.071,.073],[s*.102,.008,.17,.069,.072],[s*.102,.010,.118,.069,.073]]; o.append(tube(P,n=44,m=40,cloth=cloth,part='leg'+'LR'[int(s>0)],lump=.004,seed=30+s)); o.append(band([s*.102,.010,.112,.070,.074],[s*.102,.010,.152,.071,.075],.006,cuff,'leg'+'LR'[int(s>0)],m=40))
    return o
def shoe(s,cloth='shoe',sole='sole'):
    x=s*.106; P=[]; o=[]
    def loft(rows,cl,e,m=44):
        V=[];UV=[]; th=np.linspace(0,TAU,m+1); c,q=np.cos(th),np.sin(th)
        for z,hw,y0,y1,toe in rows:
            cy,hl=(y0+y1)/2,(y1-y0)/2; w=hw*(1+toe*np.clip(-q,0,1)); V.append(np.stack([x+s*.006*np.clip(-q,0,1)+w*np.sign(c)*np.abs(c)**(2/e),cy+hl*np.sign(q)*np.abs(q)**(2/e),np.full(m+1,z)],1)); UV.append(np.stack([th*.09,np.full(m+1,z*1.6)],1))
        k=lambda i,j:i*(m+1)+j; F=[(k(i,j),k(i,j+1),k(i+1,j+1),k(i+1,j)) for i in range(len(rows)-1) for j in range(m)]; return Piece(np.array(V).reshape(-1,3),F,np.array(UV).reshape(-1,2),cl,'foot'+'LR'[int(s>0)])
    o.append(loft([[.0,.050,-.158,.076,.10],[.002,.056,-.166,.083,.10],[.012,.058,-.169,.086,.10],[.026,.058,-.169,.086,.10],[.034,.056,-.166,.083,.10],[.035,.040,-.14,.06,.1]],sole,2.5))
    rows=[]
    for t in np.linspace(0,1,17): z=.030+t*.085; y0=-.160+.118*np.clip((t-.10)/.62,0,1)**.62+.004; y0=np.interp(t,[0,.12,.28,.45,.62,1],[-.158,-.155,-.128,-.078,-.050,-.046]); hw=np.interp(t,[0,.15,.45,.7,1],[.054,.055,.050,.049,.050]); rows.append([z,hw,y0,np.interp(t,[0,.3,1],[.080,.076,.070]),.06*(1-t)])
    o.append(loft(rows,cloth,2.25)); o.append(band([x,.012,.108,.050,.055],[x,.012,.120,.050,.055],.005,cloth,'foot'+'LR'[int(s>0)],m=36)); return o
