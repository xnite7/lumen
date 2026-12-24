# everything written on the cardboard, a page at a time, and when each stroke was written (so it can be written again)
import json,sys; sys.argv=['x']; import paint as Q; from paint import *
S=587; B=(-2.2,2.2,.02,2.18)   # what part of the card a page covers
IW,IH=int((B[1]-B[0])*S),int((B[3]-B[2])*S)
class Page:
    def __init__(s): s.a=np.zeros((IH,IW),'f4'); s.r=np.zeros((IH,IW),'f4'); s.t=np.zeros((IH,IW),'f4'); s.now=0.
    def px(s,x,z): return (x-B[0])*S,(B[3]-z)*S
    def lay(s,m,t,red,dur):
        m=np.asarray(m,'f4')/255; k=m>.02; s.t[k]=(s.now+t*dur)[k] if np.ndim(t) else s.now+t*dur; d=s.r if red else s.a; d[:]=np.maximum(d,m); s.now+=dur
    def word(s,t,x,z,size,rot=0,red=False):
        f=F(round(size*S/650)); b=f.getbbox(t); w,h=b[2]-b[0]+40,b[3]-b[1]+40; l=Image.new('L',(w,h),0); ImageDraw.Draw(l).text((20-b[0],20-b[1]),t,font=f,fill=255,stroke_width=max(0,round(size)//60)); l=l.rotate(rot,3,expand=True); im=Image.new('L',(IW,IH),0); px,py=s.px(x,z); o=(int(px-l.width/2),int(py-l.height/2)); im.paste(l,o); xs=np.clip((np.arange(IW)-o[0]-18)/max(1,l.width-36),0,1); s.lay(im.filter(ImageFilter.GaussianBlur(.6)),np.broadcast_to(xs[None],(IH,IW)),red,.035*len(t)+.05)
    def pen(s,pts,w=7,seed=0,red=False,gap=.04):
        from scipy.interpolate import splprep,splev
        g=np.random.default_rng(seed); p=np.array([s.px(*q) for q in pts],float); p+=g.normal(0,2.,p.shape); k=min(3,len(p)-1); tck,_=splprep(p.T,s=0,k=k); L=np.abs(np.diff(p,axis=0)).sum(); u=np.linspace(0,1,max(40,int(L/2))); x,y=splev(u,tck); im=Image.new('L',(IW,IH),0); tm=Image.new('F',(IW,IH),0); d,e=ImageDraw.Draw(im),ImageDraw.Draw(tm); ww=w*S/650*(1+.22*np.interp(u,np.linspace(0,1,8),g.normal(0,1,8)))
        for i in range(len(u)): r=ww[i]/2; q=[x[i]-r,y[i]-r,x[i]+r,y[i]+r]; d.ellipse(q,fill=255); e.ellipse([q[0]-2,q[1]-2,q[2]+2,q[3]+2],fill=float(u[i]))
        s.lay(im.filter(ImageFilter.GaussianBlur(.7)),np.asarray(tm),red,L/2600+gap)
    def arrow(s,pts,seed=0,w=6,hd=.035):
        s.pen(pts,w,seed); a,b=np.array(pts[-2]),np.array(pts[-1]); v=(b-a)/np.linalg.norm(b-a)
        for q in(-1,1): c,n=math.cos(q*2.55),math.sin(q*2.55); s.pen([b,b+hd*np.array([v[0]*c-v[1]*n,v[0]*n+v[1]*c])],w,seed+q+5,gap=.01)
    def star(s,x,z,r,k):
        for q in range(3): a=q*math.pi/3+.2; s.pen([(x-r*math.cos(a),z-r*math.sin(a)),(x+r*math.cos(a),z+r*math.sin(a))],5,40+k*5+q,gap=.01)
    def moon(s,x,z,k=1.): s.pen([(x+a*k,z+b*k) for a,b in((.02,.09),(-.06,.05),(-.07,-.05),(.01,-.10),(.08,-.09),(.02,-.05),(.005,.02),(.04,.08))],6,20)
    def save(s,n):
        a=s.a*np.clip(.93+.05*np.random.default_rng(3).standard_normal(s.a.shape),0,1); r=s.r*np.clip(.92+.05*np.random.default_rng(4).standard_normal(s.a.shape),0,1); m=(s.a+s.r)>.004; y,x=np.where(m); y0,y1,x0,x1=y.min(),y.max()+1,x.min(),x.max()+1; o=np.stack([a,r,s.t/max(s.now,1e-6)],2)[y0:y1,x0:x1]; Image.fromarray(np.clip(o*255,0,255).astype('u1')).save(f'ink/{n}.png'); return[B[0]+x0/S,B[3]-y1/S,B[0]+x1/S,B[3]-y0/S,round(s.now,3)]
P={}
def page(n): P[n]=Page(); return P[n]
p=page('always'); p.word("what's he",-1.17,2.075,104,3); p.word("wearing",-1.15,1.945,104,1); p.word("tonight?",-1.12,1.80,112,4,True); p.pen([(-1.33,1.705),(-1.13,1.715),(-.92,1.735)],7,3,True); p.pen([(-1.29,1.685),(-1.10,1.692),(-.95,1.708)],6,4,True)
p.word('more',-1.86,1.80,54,-5); p.word('stuffing',-1.85,1.735,54,-3); p.word('less',-1.86,.765,54,3); p.word('pot luck',-.50,.57,62,-6); p.arrow([(-.52,.51),(-.55,.44),(-.52,.355)],14)
def cloth(p,made=True):
    if made: p.word('made of',-.50,.90,66,4); p.arrow([(-.345,.875),(-.24,.855),(-.085,.865)],8)
    p.word('colour',-.27,.655,66,-3); p.arrow([(-.13,.625),(-.07,.59),(-.02,.54)],9)
p=page('top'); p.word('tee',-.20,1.045,58,-3); p.word('jumpr',.50,1.035,56,4); p.pen([(.40,1.025),(.50,1.035),(.60,1.05)],6,60,True); p.word('jumper',.77,1.045,58,2); p.word('the posh one',1.52,1.022,58,-2); cloth(p); p.star(2.10,1.02,.024,1); p.star(-.62,1.30,.028,3); p.star(2.12,.72,.022,5)
p=page('legs'); p.word('long ones',.16,1.065,60,2); p.word('short ones',1.24,1.10,60,-3); cloth(p); p.word('(mind the patch)',1.86,1.33,46,-7); p.star(-.62,1.30,.028,3); p.star(2.12,.72,.022,5)
p=page('feet'); p.word('both the same,',.72,1.20,60,2); p.word('or odd ones?',.86,1.115,60,1); p.pen([(.62,1.055),(.86,1.066),(1.09,1.07)],6,31,True); cloth(p); p.star(2.05,1.15,.026,1); p.star(-.58,1.22,.028,3); p.moon(2.03,1.36,.8)
p=page('hat'); p.word('woolly',.16,1.16,60,-3); p.word("don't tell the usher",1.27,1.15,56,2); cloth(p); p.star(-.62,1.30,.028,3); p.star(2.12,.72,.022,5); p.moon(2.06,1.08,.8)
p=page('hair'); p.word('just got up',-.22,1.115,54,-3); p.word('neat',.48,1.10,56,3); p.word('curly',1.14,1.115,56,-2); p.word('bun',1.80,1.125,56,4); cloth(p,False); p.word('bad hair day?',.62,.90,62,-2); p.word('hats are up there',1.32,.87,62,2); p.arrow([(1.72,.90),(1.86,.98),(1.90,1.02)],33); p.star(-.60,1.32,.026,3)
p=page('face'); p.word('eyes',-.42,1.56,72,4); p.arrow([(-.33,1.52),(-.28,1.49),(-.20,1.485)],8)
for t,x in(('buttons',.08),('odd pair',.63),('beads',1.18),('kisses',1.73)): p.word(t,x,1.29+.006*math.sin(x*9),54,2*math.sin(x*7))
p.word('mouth',-.45,1.16,72,-4); p.arrow([(-.33,1.13),(-.28,1.10),(-.20,1.095)],9)
for t,x in(('happy',.08),('up to something',.63),('not impressed',1.18),('oh!',1.73)): p.word(t,x,.895+.006*math.sin(x*5),52,2*math.sin(x*5))
p.word('bits',-.40,.80,72,5); p.arrow([(-.31,.77),(-.26,.745),(-.19,.74)],10); p.word('soft',.08,.60,52,2); p.word('cross',.63,.59,52,-2); p.word("grandad's",1.18,.575,52,-2); p.word('borrowed',1.73,.60,52,3); p.word('skin',-.10,.42,66,3); p.arrow([(-.02,.385),(.02,.365),(.08,.36)],11); p.star(2.12,1.18,.024,1); p.star(-.66,1.34,.028,3)
p=page('picture'); p.word('prints',-.62,1.30,70,5); p.arrow([(-.56,1.35),(-.52,1.40),(-.46,1.42)],41); p.word('words',-.17,.455,70,-3); p.arrow([(-.08,.415),(-.03,.385),(.055,.378)],42); p.word('(just type)',.64,.185,52,2); p.word('or one',1.36,.50,56,-3); p.word('of yours',1.37,.43,56,1); p.arrow([(1.48,.40),(1.54,.375),(1.60,.38)],43); p.star(2.12,1.10,.024,1)
import os; os.makedirs('ink',exist_ok=True); json.dump({n:q.save(n) for n,q in P.items()},open('ink/ink.json','w')); print({n:round(q.now,2) for n,q in P.items()})
