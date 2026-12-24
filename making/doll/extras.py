from doll import *
WOOL=[1.05,9]
def tubeline(P,r,m=8,cloth='yarn',part='head',taper=True):
    P=np.asarray(P,float); wool=cloth in('yarn','brow') and r>.0045
    if wool:   # fat enough to see the three plies wound round each other
        L=np.r_[0,np.cumsum(np.linalg.norm(np.diff(P,axis=0),axis=1))]; q=max(4,int(L[-1]/(r*WOOL[0]))+1); P=np.stack([np.interp(np.linspace(0,L[-1],q),L,P[:,k]) for k in range(3)],1); m=WOOL[1]
    n=len(P); T=np.gradient(P,axis=0); T/=np.linalg.norm(T,axis=1)[:,None]+1e-9; X=np.zeros_like(P); a=np.array([.31,.77,.55]); 
    for i in range(n): a=a-T[i]*np.dot(a,T[i]); a/=np.linalg.norm(a)+1e-9; X[i]=a
    Y=np.cross(T,X); th=np.linspace(0,TAU,m+1); rr=np.full(n,r); 
    if taper: rr[0]*=.35; rr[-1]*=.35; rr[1]*=.85; rr[-2]*=.85
    V=P[:,None]+(X[:,None]*np.cos(th)[None,:,None]+Y[:,None]*np.sin(th)[None,:,None])*(rr[:,None]*(1.03-.24*np.abs(2*((3*th[None]/TAU+.88*np.r_[0,np.cumsum(np.linalg.norm(np.diff(P,axis=0),axis=1))][:,None]/(2*r))%1)-1)**2.2 if wool and WOOL[1]>8 else np.ones((1,m+1))))[:,:,None]; L=np.r_[0,np.cumsum(np.linalg.norm(np.diff(P,axis=0),axis=1))]
    k=lambda i,j:i*(m+1)+j; F=[(k(i,j),k(i,j+1),k(i+1,j+1),k(i+1,j)) for i in range(n-1) for j in range(m)]; UV=np.stack([np.broadcast_to(th[None]/TAU,(n,m+1)),np.broadcast_to((L/(r*2))[:,None],(n,m+1))],2); return Piece(V.reshape(-1,3),F,UV.reshape(-1,2),cloth,part)
def onhead(path,lift): 
    path=np.asarray(path,float); return headpt(path[:,0],path[:,1],np.broadcast_to(np.asarray(lift,float),(len(path),)))
def stitches(P,N,step=.016,ln=.011,r=.0016,cross=True,cloth='thread',part='head'):
    """little threads over a seam. P the seam, N the way out of the cloth"""
    P=np.asarray(P,float); N=np.asarray(N,float); L=np.r_[0,np.cumsum(np.linalg.norm(np.diff(P,axis=0),axis=1))]; o=[]
    for d in np.arange(step/2,L[-1],step):
        p=np.array([np.interp(d,L,P[:,k]) for k in range(3)]); q=np.array([np.interp(d+.001,L,P[:,k]) for k in range(3)]); n=np.array([np.interp(d,L,N[:,k]) for k in range(3)]); n/=np.linalg.norm(n); t=q-p; t/=np.linalg.norm(t)+1e-9; b=np.cross(n,t); a=b if cross else t; a=a+(t*.35 if cross else 0); a/=np.linalg.norm(a)
        o.append(tubeline([p-a*ln/2-n*r,p-a*ln*.36+n*r*.9,p+n*r*1.5,p+a*ln*.36+n*r*.9,p+a*ln/2-n*r],r,6,cloth,part,False))
    return o
def lathe(c,n,prof,m=36,cloth='button',part='head',up=(0,0,1)):
    c,n=np.array(c,float),np.array(n,float); n/=np.linalg.norm(n); X=np.cross(up,n); X/=np.linalg.norm(X); Y=np.cross(n,X); th=np.linspace(0,TAU,m+1); V=np.array([c+n*h+(X*np.cos(a)+Y*np.sin(a))*r for r,h in prof for a in th]); k=lambda i,j:i*(m+1)+j; F=[(k(i,j),k(i,j+1),k(i+1,j+1),k(i+1,j)) for i in range(len(prof)-1) for j in range(m)]; UV=np.array([[r*math.cos(a),r*math.sin(a)] for r,h in prof for a in th]); return Piece(V,F,UV,cloth,part),X,Y,n
def button(th,ph,r=.030,holes=4,cloth='button',thread='sew',tilt=0,lift=.002,sag=0.):
    """sag: how loose the thread has got (0 tight). it slips down and leans out from the top"""
    base=headpt(np.array(th),np.array(ph)); n0=facenormal(th,ph); n0=n0+np.array([0,-.15,0]); n0/=np.linalg.norm(n0); dn=np.array([0,0,-1.])-n0*np.dot([0,0,-1.],n0); dn/=np.linalg.norm(dn); an=sag*.62; n=n0*math.cos(an)+dn*math.sin(an); c=base+n0*(lift+r*math.sin(an)*.92+sag*.004)+dn*sag*r*.42; h=.0075*r/.03
    a,X,Y,n=lathe(c,n,[(r*.86,-.001*0),(r*.98,h*.25),(r,h*.55),(r*.95,h*.95),(r*.86,h),(r*.77,h*.93),(r*.70,h*.66),(r*.60,h*.58),(r*.001,h*.58)],44,cloth); o=[a,lathe(c,-n,[(r*.86,0),(1e-5,0)],44,cloth)[0]]; co,si=math.cos(tilt),math.sin(tilt); hs=[(1,1),(-1,1),(-1,-1),(1,-1)] if holes==4 else [(0,1.15),(0,-1.15)]; d=r*.235; W=[]
    for u,v in hs: u,v=u*co-v*si,u*si+v*co; q=c+X*u*d+Y*v*d; W.append(q); b,*_=lathe(q,n,[(r*.105,h*.585),(r*.10,h*.60),(r*.001,h*.60)],14,'hole'); o.append(b)
    pairs=[(0,2),(1,3)] if holes==4 else [(0,1),(0,1)]
    for k,(i,j) in enumerate(pairs):
        for e in(-1,1): off=np.cross(n,W[j]-W[i]); off=off/np.linalg.norm(off)*e*r*.035; z=h*(.72+.10*k+sag*.35); o.append(tubeline([W[i]+n*h*.45+off,W[i]+n*z+off+(W[j]-W[i])*.08,(W[i]+W[j])/2+n*(z+h*.10)+off,W[j]+n*z+off-(W[j]-W[i])*.08,W[j]+n*h*.45+off],r*.030,6,thread,'head',False))
    if sag>0:
        g=np.random.default_rng(int(r*1e6)); 
        for k,w in enumerate(W): p=base+n0*.0005+(w-c)*.45-dn*r*.10; t=np.linspace(0,1,9)[:,None]; o.append(tubeline(p+(w-p)*t+dn*np.sin(t*np.pi)*.003*sag+np.cross(n0,dn)*np.sin(t*np.pi)*g.normal(0,.002),r*.036,6,thread,'head',False))
    return o
def bead(th,ph,r=.017):
    c=headpt(np.array(th),np.array(ph)); n=facenormal(th,ph); a=np.linspace(0,np.pi/2,9); return[lathe(c-n*.002,n,[(r*math.cos(t)+1e-5,r*.8*math.sin(t)) for t in a],28,'bead')[0]]
def cross(th,ph,r=.022): 
    o=[]
    for s in(-1,1): t=np.linspace(-1,1,9); o.append(tubeline(onhead(np.stack([th+t*r/HW*.9,ph+s*t*r/HH],1),.003+.004*(1-t**2)),.0042,8,'mouth','head'))
    return o
def lid(th,ph,r=.030,shut=.40,cloth='lid',tilt=0):
    """a felt lid over the top of a button: how far down it comes, 0 to 1"""
    c=headpt(np.array(th),np.array(ph)); n=facenormal(th,ph)+np.array([0,-.15,0]); n/=np.linalg.norm(n); X=np.cross([0,0,1.],n); X/=np.linalg.norm(X); Y=np.cross(n,X); X,Y=X*math.cos(tilt)+Y*math.sin(tilt),Y*math.cos(tilt)-X*math.sin(tilt); R_=r*1.13; H=.0135*r/.03; y0=R_*(1-2*shut); hw=math.sqrt(max(R_**2-y0**2,1e-6)); V=[];UV=[]; N,M=22,12
    for i in range(M+1):
        for j in range(N+1): u=-1+2*j/N; xx=u*hw; top=math.sqrt(max(R_**2-xx**2,0)); y=y0+(top-y0)*(i/M); q=max(0,1-(xx*xx+y*y)/R_**2); V.append(c+X*xx+Y*y+n*(H*q**.42-.0015)); UV.append([xx,y])
    k=lambda i,j:i*(N+1)+j; F=[(k(i,j),k(i,j+1),k(i+1,j+1),k(i+1,j)) for i in range(M) for j in range(N)]; t=np.linspace(-1,1,17); e=[c+X*(u*hw)+Y*y0+n*(H*max(0,1-(u*u*hw*hw+y0*y0)/R_**2)**.42-.0006) for u in t]; return[Piece(V,F,UV,cloth,'head'),tubeline(e,.0024*r/.03+.0004,8,cloth,'head')]
def nose(cloth='nose'):
    c=headpt(np.array(0.),np.array(-.10)); n=np.array([0,-1,-.05]); a=np.linspace(0,np.pi/2,9); p,X,Y,n=lathe(c-n*.006,n,[(.0205*math.cos(t)+1e-5,.024*math.sin(t)) for t in a],28,cloth); return[p]
def mouth(kind='smile'):
    t=np.linspace(-1,1,33); w={'smile':.36,'flat':.22,'smirk':.30}[kind]; y={'smile':-.44+.115*t**2,'flat':-.40+.012*np.sin(t*5),'smirk':-.42+.05*t+.07*np.clip(t,0,1)**2}[kind]; o=[tubeline(onhead(np.stack([t*w,y],1),.0015+.0012*np.abs(np.sin(t*np.pi*4.5))),.0034,8,'mouth','head')]
    if kind=='smile':
        for s in(-1,1): u=np.linspace(-1,1,7); o.append(tubeline(onhead(np.stack([s*w+u*.030*s*-.4,-.325+u*.040],1),.002),.0030,7,'mouth','head'))
    return o
def brows(kind=0,col='brow'):
    o=[]; t=np.linspace(-1,1,11)
    for s in(-1,1): o.append(tubeline(onhead(np.stack([s*(.40+t*.13),.40-.030*t**2-kind*.05*t],1),.003),.0052,8,col,'head'))
    return o
def ears(cloth='skin'):
    o=[]
    for s in(-1,1):
        c=headpt(np.array(s*1.62),np.array(-.04)); P=[[*(c+np.array([-s*.012,.004,-.036])),.010,.018],[*(c+np.array([s*.006,.006,-.018])),.013,.024],[*(c+np.array([s*.012,.008,.010])),.014,.027],[*(c+np.array([s*.006,.009,.034])),.011,.022]]; o.append(closed(P,(.012,.012),n=20,m=20,cloth=cloth,part='head',front=(0,-1,0)))
    return o
def headseam():
    """one long seam: up the back of the left cheek, over the top and down behind the right ear"""
    a=np.linspace(-1.15,1.15,60); th=np.where(a<0,-1,1)*1.86; ph=np.pi/2-np.abs(a)*1.45; V=[headpt(np.array(t),np.array(p),np.array(.0005)) for t,p in zip(th,ph)]; N=[facenormal(t,min(p,1.5)) for t,p in zip(th,ph)]; return stitches(V,N,.019,.013,.0018)
WORN=False
def hair(style='mop',seed=1,cloth='yarn'):
    g=np.random.default_rng(seed); o=[]; r=.0115
    def fray(P,rr,cl):
        T=P[-1]-P[-2]; T/=np.linalg.norm(T)+1e-9
        for _ in range(3): d=T+g.normal(0,.38,3)+np.array([0,0,-.25]); d/=np.linalg.norm(d); k=g.normal(0,.5,3); t=np.linspace(0,1,7)[:,None]; o.append(tubeline(P[-1]-T*rr*.6+(d*t+k*t**2)*g.uniform(.012,.026),rr*.42,5,cl,'head'))
    def lay(path,l0,l1,rr=r,curl=0,fq=0,cl=cloth):
        path=np.asarray(path,float); n=len(path); t=np.linspace(0,1,n); lift=l0+(l1-l0)*t+curl*np.sin(t*fq+g.uniform(0,6)); P=onhead(path,lift); 
        if WORN and g.random()<.30: fray(P,rr,cl)
        return tubeline(P,rr,8,cl,'head')
    if style in('mop','bob'):
        r=.0072
        for ring,(rad,num,l) in enumerate([(1,64,.022),(.8,58,.016),(.6,50,.011),(.5,44,.007)]):
            for i in range(num):
                a=(i+.5*(ring%2)+g.uniform(-.35,.35))/num*TAU-np.pi
                if WORN and (g.random()<.13 or abs(a-1.25)<.17 and ring<3 or abs(a+2.3)<.14 and ring<2): continue
                front=abs(a)<.95; side=.95<=abs(a)<1.7
                end=(.52+g.uniform(-.10,.12) if front else (.02+g.uniform(-.14,.12) if side else -.42+g.uniform(-.14,.10))) if style=='mop' else (.44+g.uniform(-.05,.05) if front else -.55+g.uniform(-.06,.05))
                end+=.09*(3-ring)*(.6 if style=='mop' else .15)*(0 if ring>1 else .5); t=np.linspace(0,1,18); part=.55 if style=='bob' else .25
                ph=1.52-(1.52-end)*t**.92; sw=(.34+g.uniform(-.22,.22))*np.sin(t*2.4)*(1 if style=='mop' else .15)-(.34*t**2 if front and style=='mop' else 0)+(np.sign(a+part)*.30*t**1.5 if front and style=='bob' else 0); th=a+sw; o.append(lay(np.stack([th,ph],1),l+.003,l+(.014 if style=='mop' else .006)*1+g.uniform(0,.008),r*g.uniform(.88,1.1),.0022 if style=='mop' else .0008,g.uniform(5,11)))
        if WORN:   # a few have come away and hang by one end
            for a,e in((1.10,.35),(1.42,.15),(-.98,.42),(-1.75,.05),(2.4,.1)):
                p=headpt(np.array(a),np.array(e),np.array(.012)); n=facenormal(a,e); t=np.linspace(0,1,16)[:,None]; L=g.uniform(.085,.135); P=p+n*(.016*np.sin(np.clip(t*1.6,0,1)*np.pi*.6)+.012*t)+np.array([0,0,-1.])*L*t**1.25+np.cross(n,[0,0,1.])*g.normal(0,.016)*t**2+np.cumsum(g.normal(0,.0013,(16,3)),0); o.append(tubeline(P,r,8,cloth,'head')); fray(P,r,cloth)
        if style=='mop':
            for i in range(16): a=g.uniform(-np.pi,np.pi); t=np.linspace(0,1,14); o.append(lay(np.stack([a+t*g.uniform(-.7,.7),1.5-t*g.uniform(.5,1.0)],1),.024,.050+g.uniform(0,.02),r*.95,.004,6))
    if style=='bun':
        # swept back off the face, every strand from the hairline to one spot, and there it's wound up and tied
        D=lambda th,ph:np.array([math.sin(th)*math.cos(ph),-math.cos(th)*math.cos(ph),math.sin(ph)]); K=D(np.pi,1.02)
        def line(a):   # how low the hair starts, going round: high over the forehead, dips at the temples, down to the nape
            q=abs(a); return np.interp(q,[0,.45,.85,1.15,1.45,1.75,2.3,np.pi],[.66,.64,.52,.22,.06,-.12,-.40,-.50])+.012*math.sin(a*7)
        for ring,(num,lift) in enumerate([(66,.004),(60,.0125)]):
            for i in range(num):
                a=((i+.5*ring+g.uniform(-.22,.22))/num*TAU)-np.pi; e=line(a)+(.05 if ring else 0)+g.uniform(-.025,.025); p=D(a,e); w=math.acos(np.clip(p@K,-1,1)); t=np.linspace(0,1,24)[:,None]; q=(np.sin((1-t)*w)*p+np.sin(t*w)*K)/math.sin(w)
                # (combed, not ruled: each one sags a little on its way)
                s_=np.cross(p,K); s_/=np.linalg.norm(s_); q=q+s_*np.sin(t*np.pi)*g.normal(0,.030)-np.array([0,0,1.])*np.sin(t*np.pi)*.05*abs(math.sin(a)); q/=np.linalg.norm(q,axis=1)[:,None]
                th=np.arctan2(q[:,0],-q[:,1]); ph=np.arcsin(np.clip(q[:,2],-1,1)); tt=t[:,0]; l=lift*np.clip(tt/.10,-.6,1)+(.007*np.sin(tt*np.pi*.9))+.010*np.clip((tt-.80)/.2,0,1)-.006*np.clip(1-tt/.07,0,1)+g.normal(0,.0010)
                o.append(tubeline(onhead(np.stack([th,ph],1),l),.0098*g.uniform(.90,1.10),8,cloth,'head',False))
        c0=headpt(np.array(np.pi),np.array(1.02)); n=facenormal(np.pi,1.02); n=n+np.array([0,-.10,.55]); n/=np.linalg.norm(n); X=np.cross(n,[1.,0,0]); X/=np.linalg.norm(X); Y=np.cross(n,X); R_=.066; c=c0+n*.060
        # the tie
        for k in range(2): t=np.linspace(0,TAU,40); o.append(tubeline(c0+n*(.013+.010*k)+(np.cos(t)[:,None]*X+np.sin(t)[:,None]*Y)*(.0375+.003*k),.0075,9,'thread2','head',False))
        # wound round and round on itself, each turn lying where the last one left room
        for k in range(15):
            z=-.80+1.62*k/14; rr=math.sqrt(max(0,1-(z*.93)**2)); t=np.linspace(0,TAU*1.10,46)+k*2.4; tilt=g.normal(0,.13,2); w=n+X*tilt[0]+Y*tilt[1]; w/=np.linalg.norm(w); u=np.cross(w,[.3,.2,.9]); u/=np.linalg.norm(u); v=np.cross(w,u); rad=R_*rr*(1+.05*np.sin(t*2+k)+.02*np.sin(t*5+k*3))+.004
            o.append(tubeline(c+w*(R_*z*.86)[None] if False else c+w*R_*z*.86+(np.cos(t)[:,None]*u+np.sin(t)[:,None]*v)*rad[:,None],.0112*g.uniform(.92,1.10),9,cloth,'head',False))
        for k in range(9):    # and a few thrown over the top of it all
            a=g.uniform(0,TAU); u=np.cos(a)*X+np.sin(a)*Y; v=np.cross(n,u)*g.normal(0,.45)+n; v-=u*(v@u); v/=np.linalg.norm(v); t=np.linspace(-.35,np.pi+.35,26); o.append(tubeline(c+(np.cos(t)[:,None]*u+np.sin(t)[:,None]*v)*(R_*1.06+.004*(k%3)),.0104,9,cloth,'head',False))
        fill=np.linspace(0,TAU,24)
        for k in range(6): z=-.6+1.2*k/5; o.append(tubeline(c+n*R_*z*.7+(np.cos(fill)[:,None]*X+np.sin(fill)[:,None]*Y)*R_*.55*math.sqrt(1-z*z*.8),.020,8,cloth,'head',False))
        # what got away: two by the ears, some at the nape, one or two off the bun
        for a,e,L in((1.32,.16,.115),(-1.30,.18,.10),(1.40,.12,.075),(-1.40,.10,.070),(2.75,-.46,.05),(-2.9,-.48,.045)):
            p=headpt(np.array(a),np.array(e),np.array(.006)); m=facenormal(a,e); t=np.linspace(0,1,18)[:,None]; P=p+m*(.012*np.sin(t*2.6)+.006*t)+np.array([0,0,-1.])*L*t**1.15+np.array([0,-1.,0])*.014*np.sin(t*np.pi*1.2)+np.cumsum(g.normal(0,.0010,(18,3)),0); o.append(tubeline(P,.0066,8,cloth,'head')); fray(P,.0066,cloth)
        for k in range(5): a=g.uniform(0,TAU); u=np.cos(a)*X+np.sin(a)*Y; P0=c+u*R_*.8+n*R_*g.uniform(.1,.7); d=u*.8+n*.7+g.normal(0,.3,3); d/=np.linalg.norm(d); t=np.linspace(0,1,10)[:,None]; o.append(tubeline(P0+d*t*g.uniform(.035,.060)+np.array([0,0,-1.])*.018*t**2,.0060,7,cloth,'head'))
    if style=='curls':
        pts=[]; tries=0
        while len(pts)<190 and tries<16000:
            tries+=1; th=g.uniform(-np.pi,np.pi); ph=math.asin(g.uniform(-.55,1)); lim=.50 if abs(th)<.85 else (.05 if abs(th)<1.75 else -.5)
            if ph<lim: continue
            p=headpt(np.array(th),np.array(ph),np.array(.018+g.uniform(0,.016)))
            if all(np.linalg.norm(p-q)>.0285 for q in pts):
                pts.append(p); n=facenormal(th,min(ph,1.5)); u=np.cross(n,g.normal(size=3)); u/=np.linalg.norm(u); v=np.cross(n,u); t=np.linspace(0,TAU*1.7,24); R_=.0185+.005*g.random(); o.append(tubeline(p+(np.cos(t)[:,None]*u+np.sin(t)[:,None]*v)*(R_*np.linspace(1.05,.45,24))[:,None]+n*(np.linspace(-.006,.018,24))[:,None],r*.82,7,cloth,'head'))
    return o
def beanie(cloth='beanie',cuff='beaniecuff',pom='pom'):
    th=np.linspace(-np.pi,np.pi,65); V=[];UV=[]; rows=[(p,l) for p,l in zip(np.linspace(.34,1.5707,22),.016+.028*np.sin(np.linspace(0,1,22)*np.pi*.9)**1.0+.016*np.linspace(0,1,22))]; top=[]
    for p,l in rows: pp=np.where(np.abs(th)<np.pi,p-.10*(1-np.cos(th))*.5*np.clip((1.2-p),0,1),p); V.append(headpt(th,pp,np.full(65,l))); UV.append(np.stack([th*HW,pp*HH],1))
    m=64; k=lambda i,j:i*(m+1)+j; F=[(k(i,j),k(i,j+1),k(i+1,j+1),k(i+1,j)) for i in range(len(rows)-1) for j in range(m)]; o=[Piece(np.array(V).reshape(-1,3),F,np.array(UV).reshape(-1,2),cloth,'head')]
    V=[];UV=[];v=0
    for dp,l in((.0,.004),(-.01,.020),(.05,.030),(.14,.032),(.23,.029),(.27,.020),(.26,.006)): pp=.30+dp-.10*(1-np.cos(th))*.5; V.append(headpt(th,pp,np.full(65,l))); v+=.02; UV.append(np.stack([th*HW,np.full(65,v)],1))
    F=[(k(i,j),k(i,j+1),k(i+1,j+1),k(i+1,j)) for i in range(6) for j in range(m)]; o.append(Piece(np.array(V).reshape(-1,3),F,np.array(UV).reshape(-1,2),cuff,'head'))
    return o
def glasses(col='frame',r=.052):
    o=[]; C=[]
    for s in(-1,1): c=headpt(np.array(s*.445),np.array(-.115)); c=c+np.array([0,-.026,.002]); C.append(c); t=np.linspace(0,TAU,40); n=np.array([s*.20,-1,0]); n/=np.linalg.norm(n); X=np.cross([0,0,1],n); X/=np.linalg.norm(X); Y=np.cross(n,X); o.append(tubeline(c+(np.cos(t)[:,None]*X+np.sin(t)[:,None]*Y*.92)*r,.0036,10,col,'head',False)); e=headpt(np.array(s*1.60),np.array(.02),np.array(.010)); a=c+X*(r if X[0]*s>0 else -r); o.append(tubeline([a,a+(e-a)*.12+np.array([s*.006,0,0]),a+(e-a)*.6+np.array([s*.008,0,0]),e],.0032,8,col,'head',False))
    t=np.linspace(0,1,9); a,b=C[0]+np.array([r*.98,.004,.004]),C[1]+np.array([-r*.98,.004,.004]); o.append(tubeline(a+(b-a)*t[:,None]+np.array([0,-.004,.010])*np.sin(t*np.pi)[:,None],.0034,8,col,'head',False)); return o
def seams():
    o=[]; th=np.linspace(0,TAU,60)
    for s in(-1,1):  # wrists
        w,d=WR(s); X=np.cross(d,[0,-1,0]); X/=np.linalg.norm(X); Y=np.cross(X,d); R_=np.cos(th)[:,None]*X*.0325+np.sin(th)[:,None]*Y*.0325; o+=stitches(w+R_-d*.006,R_/np.linalg.norm(R_,axis=1)[:,None],.0125,.012,.0015,part='hand'+'LR'[int(s>0)])
    return o

def eyes(r=.027,h=4,shut=.36,x=.44,ph=.03,t=.10): return button(-x,ph,r,h)+button(x,ph,r,h,tilt=.5)+(lid(-x,ph,r,shut,tilt=t)+lid(x,ph,r,shut,tilt=-t) if shut else [])
def pillbox(cloth='hat',band_='brassy',z=.80):
    """an usher's little hat, on at an angle"""
    c=headpt(np.array(.55),np.array(1.12))+np.array([0,0,.008]); n=np.array([.26,-.10,1.]); return[lathe(c,n,[(.074,-.012),(.076,.0),(.0775,.046),(.075,.052),(.066,.055),(1e-5,.057)],48,cloth,up=(0,1,0))[0],lathe(c,n,[(.0755,-.012),(.0795,-.010),(.0800,.006),(.0765,.008)],48,band_,up=(0,1,0))[0]]
def tache(cloth='yarn'):
    o=[]
    for s in(-1,1):
        for k in range(5): t=np.linspace(0,1,10); o.append(tubeline(onhead(np.stack([s*(.03+t*(.24+.02*k)),-.265-.012*k-.06*t**2+.05*t**4*(1.5-k*.2)],1),.003+.007*np.sin(t*np.pi)*(1-abs(k-2)*.2)),.0052,8,cloth,'head'))
    return o
def blush(): return []
