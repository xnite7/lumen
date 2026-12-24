# bones, what each point hangs from, and poses. the same numbers go into the cinema
from doll import *; from garment import field
BONES=[('root',-1,(0,0,.47)),('belly',0,(0,0,.58)),('chest',1,(0,.002,.74)),('head',2,(0,.004,.905))]
for s,n in((-1,'L'),(1,'R')): BONES+=[('arm'+n,2,(s*AS[0],.006,AS[2])),('fore'+n,len(BONES),(s*(AS[0]+ADIR[0]*.2137),.008,AS[2]+ADIR[2]*.2137)),('hand'+n,len(BONES)+1,(s*(AS[0]+ADIR[0]*.387),-.027,AS[2]+ADIR[2]*.387))]
for s,n in((-1,'L'),(1,'R')): BONES+=[('leg'+n,0,(s*.051,.002,.46)),('shin'+n,len(BONES),(s*.073,-.004,.25)),('foot'+n,len(BONES)+1,(s*.092,.012,.085))]
BI={b[0]:i for i,b in enumerate(BONES)}
ss=lambda a,b,v:(lambda t:t*t*(3-2*t))(np.clip((v-a)/(b-a),0,1))
def weights(V,part):
    n=len(V); W=np.zeros((n,len(BONES))); z=V[:,2]
    if part=='head': W[:,3]=1; return W
    if part[:4]=='hand': W[:,BI['hand'+part[4]]]=1; return W
    if part[:4]=='foot': W[:,BI['foot'+part[4]]]=1; return W
    b,c=ss(.50,.62,z),ss(.64,.80,z); W[:,0]=1-b; W[:,1]=b*(1-c); W[:,2]=b*c
    for s,k in((-1,'L'),(1,'R')):
        S=np.array([s*AS[0],.006,AS[2]]); d=np.array([s*ADIR[0],0,ADIR[2]]); t=(V-S)@d; near=np.ones(n) if part=='arm'+k else ss(.035,-.03,field([(ARM(s),2)],V)-field([(TORSO,2.25)],V))*(V[:,0]*s>.05); a=ss(-.045,.055,t)*near; e=ss(.165,.250,t); h=ss(.350,.395,t); W*=(1-a)[:,None]; W[:,BI['arm'+k]]+=a*(1-e); W[:,BI['fore'+k]]+=a*e*(1-h); W[:,BI['hand'+k]]+=a*e*h
    legs=part[:3]=='leg'; l=ss(.52,.40,z)*(1. if legs else .55); W*=(1-l)[:,None]
    side=ss(-.035,.035,V[:,0]) if not legs else np.full(n,1. if part[3]=='R' else 0.); kn=ss(.30,.20,z); an=ss(.12,.07,z)*(1. if legs else 0)
    for q,k in((1-side,'L'),(side,'R')): W[:,BI['leg'+k]]+=l*q*(1-kn); W[:,BI['shin'+k]]+=l*q*kn*(1-an); W[:,BI['foot'+k]]+=l*q*kn*an
    return W
def rot(rx=0,ry=0,rz=0):
    a,b,c=[math.radians(v) for v in(rx,ry,rz)]; X=np.array([[1,0,0],[0,math.cos(a),-math.sin(a)],[0,math.sin(a),math.cos(a)]]); Y=np.array([[math.cos(b),0,math.sin(b)],[0,1,0],[-math.sin(b),0,math.cos(b)]]); Z=np.array([[math.cos(c),-math.sin(c),0],[math.sin(c),math.cos(c),0],[0,0,1]]); return Z@Y@X
def pose(P,R,move=(0,0,0)):
    """R: bone name -> (x,y,z) degrees round its joint"""
    M=[]
    for i,(n,p,o) in enumerate(BONES):
        o=np.array(o,float); m=np.eye(4); m[:3,:3]=rot(*R.get(n,(0,0,0))); m[:3,3]=o-m[:3,:3]@o; 
        if p<0: m[:3,3]+=move
        M.append(m if p<0 else M[p]@m)
    M=np.array(M)
    for q in P: W=weights(q.V,q.part); H=np.c_[q.V,np.ones(len(q.V))]; q.V=np.einsum('nb,bij,nj->ni',W,M[:,:3],H)
    return P
STAND=dict(armL=(4,-22,8),foreL=(-14,-8,0),handL=(-8,-10,0),armR=(-3,27,-6),foreR=(-20,10,0),handR=(-6,12,8),head=(3,-7,6),chest=(2,1,2),belly=(-3,-2,0),legL=(0,2,4),legR=(-3,-3,-6))
