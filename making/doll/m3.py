from m1 import *
import messy
def face(seed): 
    o=[]
    for th,ph,r,h,c,sg,d in((-.445,-.115,.0390,4,'button',.05,.020),(.455,-.150,.0360,4,'button2',.42,.034)):
        o+=button(th,ph,r,h,c,tilt=.5 if c=='button' else .2,sag=sg); p=headpt(np.array(th),np.array(ph)); n=facenormal(th,ph); o.append(dangle(p+n*.008+np.array([0,0,-r*.2-sg*r*.4]),seed+int(r*1e5),d,.0007,'sew','head',n))
    return o+mmouth3(seed)
def mmouth3(seed):
    g=np.random.default_rng(seed); t=np.linspace(-1,1,29); n=np.cumsum(g.normal(0,.0035,29)); n-=np.linspace(n[0],n[-1],29); P=onhead(np.stack([.03+t*.215,-.545+.105*t**2+.012*t+n],1),.0016+.0018*np.abs(np.sin(t*np.pi*2.6+1))); return[tubeline(P,.0036,8,'mouth','head'),dangle(P[-1],seed+3,.020,.0010,'mouth','head')]
def under(P,z0=.548):
    """what's under the shirt doesn't need to be there"""
    for p in P: V=p.V; p.F=[f for f in p.F if min(V[i][2] for i in f)<z0]
    return [p for p in P if p.F]
def toplock(): 
    a=np.linspace(-1.5,1.5,60); th=np.where(a<0,-1,1)*(np.pi/2); ph=np.pi/2-np.abs(a)*1.0; V=[headpt(np.array(t),np.array(p),np.array(.0008)) for t,p in zip(th,ph)]; N=[facenormal(t,min(p,1.5)) for t,p in zip(th,ph)]; return messy.rough(np.array(V),np.array(N),.017,.015,.0019)
from rig import *
def collar3(p):
    V=p.V; k=np.exp(-np.clip(.905-V[:,2],0,1)/.028)*(V[:,2]>.80); fr=np.clip(-V[:,1]/.06,0,1); V[:,2]-=k*(.004+.018*fr); V[:,0]*=1+k*.08; V[:,1]*=1+k*.05
def you3(seed=3,ps=STAND):
    B,P,T=make('you6',seed,None,None,dict(seed=1,loose=.030,to=.66,hemz=.418),dict(seed=1,loose=.020,anklez=.052,cuff=False))
    V=np.concatenate([p.V for p in P if p.part!='torso']); N=np.concatenate([vnorm(p.V,[f[:3] for f in p.F]) for p in P if p.part!='torso']); kn=patch((.096,-.085,.265),(0.05,-1,0),(0,0,1),w=.076,h=.066,seed=4,V=V,Nn=N,part='legR')
    P=under(P); L=B+face(seed)+seams()+toplock()+hair('mop',seed)+T+P+kn+shoe(-1)+shoe(1); hem=min((p for p in T if p.part=='torso'),key=lambda p:p.V[:,2].mean()); q=hem.V[np.argmin(hem.V[:,1]+abs(hem.V[:,0]-.07))]; L+=[dangle(q,3,.050,.0011,'thread2')]
    for p in T: collar3(p)
    for p in L: p.V=wonk4(p.V,seed)
    pose(L,ps); return L,dress(skin=('knit','#c08a5c'),lid=('felt','#9c6a43'),yarn=('yarn','#4a2716'),button2=('gloss','#6b3a1e'),patch=('cord','#a8622c'),shirt=('cotton','#e6dac0',(H,.0,.715,.165)),trousers=('denim','#38517a'))
def wonk4(P,seed): V=np.asarray(P,float); return V+field3(V,.42,seed)*.0075+field3(V,.13,seed+1)*.0028
def wonk3(P,seed):
    V=np.asarray(P,float); g=np.random.default_rng(seed+77); o=V+field3(V,.42,seed)*.0075+field3(V,.13,seed+1)*.0028; h=np.clip((V[:,2]-.90)/.07,0,1); h=h*h*(3-2*h); a,b=.085,.03; c=np.array([0,0,.93]); q=o-c; r=q.copy(); r[:,0]=q[:,0]*math.cos(a)-q[:,2]*math.sin(a); r[:,2]=q[:,0]*math.sin(a)+q[:,2]*math.cos(a); y,z=r[:,1].copy(),r[:,2].copy(); r[:,1]=y*math.cos(b)-z*math.sin(b); r[:,2]=y*math.sin(b)+z*math.cos(b); return o*(1-h[:,None])+(c+r)*h[:,None]
if __name__=='__main__':
    S=stage(); L,M=you3(); e=put(L,M,(0,0,0),0); fuzz(e,FZ); shot(S,'out/y3_f.png',(-.70,-2.75,.98),(0,0,.58),52,640,860); shot(S,'out/y3_c.png',(-.38,-1.45,1.05),(0,0,.86),52,860,860); os.system('python3 pair.py out/y3.jpg out/y3_f.png out/y3_c.png')
