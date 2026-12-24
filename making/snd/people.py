# not words: what a stuffed person says when you're in the way. And popcorn that sounds eaten.
import sys; src=open('/home/claude/cine3/snd/make.py').read(); exec(src[:src.index("os.makedirs('wav'")]); R=np.random.default_rng(int(sys.argv[1]) if len(sys.argv)>1 else 5)
from scipy.signal import lfilter
def even(x,q=99.2,d=1.0): x=x/np.percentile(abs(x)[abs(x)>1e-5],q); return np.tanh(x*d)
def curve(p,n): p=np.asarray(p,float); x=np.linspace(0,1,len(p)); from scipy.interpolate import PchipInterpolator as I; return I(x,p)(np.linspace(0,1,n))
def res(x,f,bw):
    """one resonance of a mouth, moving. f: per sample"""
    y=np.zeros(len(x)); B=256; zi=np.zeros(2)
    for i in range(0,len(x),B):
        r=np.exp(-np.pi*bw/SR); th=2*np.pi*f[min(i,len(f)-1)]/SR; a=[1,-2*r*np.cos(th),r*r]; g=(1-r)*np.sqrt(1-2*r*np.cos(2*th)+r*r); y[i:i+B],zi=lfilter([g],a,x[i:i+B],zi=zi)
    return y
def voice(s,f0,amp,shape,breath=.25,shut=0.,rough=.02):
    """f0, loudness, mouth (0 mm .. 1 ah), breathiness over time; shut: how muffled"""
    n=n_(s); f=curve(f0,n)*(1+rough*bp(nz(s),None,14)*7)*(1+.012*np.sin(2*np.pi*5.6*T(s)[:n]+R.uniform(0,6))); ph=np.cumsum(f)/SR; u=ph%1
    g=np.where(u<.58,.5*(1-np.cos(np.pi*u/.58)),np.where(u<.74,np.cos(np.pi*.5*(u-.58)/.16),0)); g=np.diff(np.r_[0,g])*22   # the pulse of a small throat
    a=curve(amp,n).clip(0); m=curve(shape,n).clip(0,1); air=nz(s)*(.35+.65*g.clip(0,1)); x=g*(1-breath*.6)+air*breath*.55
    F1=310+520*m; F2=1150+650*m-250*np.sin(m*3); F3=np.full(n,3050.); y=res(x,F1,95)*1.0+res(x,F2,150)*.55*(.25+.75*m)+res(x,F3,260)*.16*m+res(x,np.full(n,265.),70)*.9*(1-m)
    y*=a; y=bp(y,130,3000-1700*shut,1); return bp(y,None,4200-2600*shut,2)   # all through a layer of felt
def puff(s,amp,lo=420,hi=2600,f=900):
    n=n_(s); a=curve(amp,n).clip(0); x=nz(s); y=res(x,np.full(n,f)*curve([1.05,1.2,.86],n),420)*1.0+res(x,np.full(n,f*2.3),700)*.45+bp(x,lo,hi)*.10; return bp(y*a,lo*.6,hi,1)
def felt(x): n=n_(.03); return small(x,.05,.10)
for k in range(4):   # huh?: up at the end, mouth opening
    s=R.uniform(.34,.44); b=R.uniform(215,262); x=voice(s,[b*.93,b*.90,b*1.12,b*1.52,b*1.62],[0,.75,.9,1,.55,0],[.15,.45,.7,.55,.3],.34,.35); x=put(x,puff(.09,[0,1,.2,0],f=1100)*.20,0); save(f'huh{k}',felt(x),.55,.03)
for k in range(5):   # huff: air out through the nose and the lips, with a bit of a grumble under it
    s=R.uniform(.42,.60); b=R.uniform(165,200); a=[0,.35,1,.82,.42,.14,0]; x=puff(s,a,f=R.uniform(760,980))*.95; v=voice(s,[b*1.12,b*1.05,b*.92,b*.80],[0,.5,.8,.35,.08,0],[.02,.10,.05,0],.45,.7)*.55; lip=1-.45*np.clip(np.sin(2*np.pi*curve([24,19,15],n_(s)).cumsum()/SR),0,1)*curve([0,0,.9,.7,.2],n_(s)); save(f'huff{k}',felt((x+v)*lip),.55,.04)
for k in range(7):   # mutter: three to five mumbled lumps, no words in it, mostly downhill
    y=np.zeros(1); t=0; m=int(R.integers(3,6)); b=R.uniform(172,215)
    for j in range(m):
        d=R.uniform(.085,.19)*(1.35 if j==m-1 else 1); c=b*(1.10-.07*j)*R.uniform(.92,1.10); o=R.uniform(.05,.42); x=voice(d,[c*R.uniform(.94,1.1),c*1.06,c*R.uniform(.82,.98)],[0,.8,1,.7,0],[R.uniform(0,.12),o,R.uniform(0,.15)],.30,.75,.03)*R.uniform(.6,1); y=put(y,x,t); 
        if R.random()<.45: y=put(y,puff(.06,[0,1,.3,0],f=R.uniform(700,1500))*.10,t+d*.8)
        t+=d*R.uniform(.80,1.12)+(.05 if R.random()<.25 else 0)
    if k%3==0: y=put(y,puff(.22,[0,1,.5,0],f=820)*.42,t)
    save(f'mutter{k}',felt(y),.5,.04)
for k in range(4):   # whimper: thin, shaky, falling, and one little breath in
    s=R.uniform(.62,.86); b=R.uniform(330,385); n=n_(s); sh=1+.055*np.sin(2*np.pi*np.cumsum(curve([6.5,8,7],n))/SR); x=voice(s,[b*.90,b*1.10,b*1.02,b*.90,b*.74],[0,.55,.9,.65,.35,0],[0,.10,.16,.06,0],.42,.55,.015); x=x*(1-.42*np.clip(np.sin(2*np.pi*np.cumsum(curve([6.5,8,7],n))/SR),0,1)); y=put(x,puff(.16,[0,.4,1,.1,0],f=1350)*.16,s+.06); 
    if k%2: y=put(y,voice(.20,[b*1.0,b*1.06,b*.86],[0,.7,.6,0],[0,.08,0],.45,.6)*.55,s+.24)
    save(f'whimper{k}',felt(y),.5,.05)
for k in range(5):   # oof: the air knocked out of him
    b=R.uniform(225,285); x=voice(.24,[b*1.35,b*1.15,b*.80,b*.62],[.2,1,.6,.2,0],[.8,.55,.25,.05],.40,.30); y=put(puff(.20,[.4,1,.3,0],f=760)*.75,x,.004); save(f'oof{k}',felt(y),.6,.03)
exec(open('/home/claude/cine3/snd/sack.py').read().split("for k in range(10)")[0].split("R=np.random.default_rng(77)")[1])
for k in range(3):   # thump: a fist into a cushion
    f=R.uniform(54,63); x=ring(.40,[(f,.17,1),(f*1.8,.07,.55),(f*3.3,.03,.35)],.02)*env(.40,.003,.20); x=put(x,bp(nz(.16),150,1500)*env(.16,.0015,.035)*.62,0); x=put(x,bp(nz(.03),900,3800)*env(.03,.0005,.007)*.16,0); x=put(x,grains(.36,np.r_[1,.8,.4,.3,.15,.05,0],4600,350,2200)*.26,.008); save(f'thump{k}',np.tanh(bp(x,38,3600)*1.5),.88,.03)
for k in range(3):   # slap: a flat felt hand on a felt cheek
    x=bp(nz(.12),700,5200)*env(.12,.0004,.016)*.95+bp(nz(.12),240,900)*env(.12,.001,.034)*.75; x=put(x,ring(.14,[(R.uniform(150,185),.045,.7),(410,.02,.35)])*env(.14,.001,.06),.0); x=put(x,bp(nz(.05),1500,5200)*env(.05,.0004,.008)*.30,R.uniform(.008,.013)); x=put(x,grains(.22,np.r_[.7,.3,.15,0],3600,600,3600)*.20,.012); save(f'slap{k}',even(small(x,.05,.12),99.,1.1),.85,.03)

# popcorn. what makes it popcorn is the small stuff: hundreds of thin walls of foam snapping, each a click with a ring to it, in bunches as the teeth close
def snap(f,q,a):
    m=n_(q*7); t=np.arange(m)/SR; return a*(np.sin(2*np.pi*f*t+R.uniform(0,6))+.55*np.sin(2*np.pi*f*R.uniform(1.6,2.3)*t)+R.normal(0,.7,m))*np.exp(-t/q)*np.minimum(1,t/.00006)
def bite(s,n,lo,hi,hard=1.,soft=0.):
    """teeth closing: a few loud cracks as the big walls go, then a rush of little ones, then crumbs"""
    y=np.zeros(n_(s)+6000); c=np.sort(R.beta(1.5,2.6,int(R.integers(5,9))))*s*.72
    for j,t in enumerate(c): 
        w=R.uniform(.55,1.25)*hard; f=np.exp(R.uniform(np.log(lo*.55),np.log(hi*.42))); x=snap(f,R.uniform(.0009,.0026),w); i=n_(t); y[i:i+len(x)]+=x
        for _ in range(int(R.integers(n//14,n//6))):   # what that one set off
            dt=R.exponential(.0075); f=np.exp(R.uniform(np.log(lo),np.log(hi))); x=snap(f,R.uniform(.00022,.0010),R.pareto(2.1)*.17*w); i=n_(min(t+dt,s)); y[i:i+len(x)]+=x
    for t in R.beta(1.7,2.4,n)*s: f=np.exp(R.uniform(np.log(lo),np.log(hi))); x=snap(f,R.uniform(.0002,.0008),R.pareto(2.4)*.085); i=n_(t); y[i:i+len(x)]+=x
    y=y[:n_(s)+3000]
    if soft: y=bp(y,None,hi*(1-soft*.72),1)
    return y
def mouthful(x,shut):
    """heard from outside: a cheek in the way"""
    n=len(x); return res(x,np.full(n,520.),260)*2.6*shut+res(x,np.full(n,1350.),500)*1.7*shut+x*(1-.62*shut)
for k in range(5):
    y=np.zeros(1); a=bite(.17,150,1500,8800,1.15); y=put(y,mouthful(a,.12),.0); y=put(y,ring(.06,[(170,.03,.35)])*.35,.012); t=.36+R.uniform(0,.05)
    for j in range(int(R.integers(3,5))):   # chewed with the mouth shut, less and less left
        d=R.uniform(.13,.18); q=.62*(.74**j); b=bite(d,int(110*.78**j),900,6200,.9,.25+.13*j); y=put(y,mouthful(b,.55+.1*j)*q*1.5,t); y=put(y,bp(nz(d),220,1500)*curve([0,1,.5,0],n_(d))*.035*(1-.1*j),t); y=put(y,ring(.05,[(140,.03,.4)])*.16*q,t); t+=R.uniform(.265,.33)
    save(f'munch{k}',even(bp(small(y,.045,.10),110,10500,1),98.4,.9),.78,.04)
for k in range(4):   # a hand in the tub: light, hollow, papery, tumbling
    s=R.uniform(.34,.46); y=np.zeros(n_(s)+4000); e=lambda t:np.interp(t/s,[0,.15,.5,.8,1],[.2,1,.7,.9,0])
    for t in np.sort(R.uniform(0,s,int(R.integers(46,64)))): f=np.exp(R.uniform(np.log(620),np.log(3400))); x=snap(f,R.uniform(.0010,.0034),e(t)*R.exponential(.5)); i=n_(t); y[i:i+len(x)]+=bp(x,350,6000,1)
    x=y+np.interp(np.arange(len(y))/SR,np.linspace(0,s,9),np.r_[0,R.uniform(.3,1,7),0])*bp(R.normal(0,1,len(y)),900,5200)*.045; x=x+res(x,np.full(len(x),430.),130)*1.5; save(f'rustle{k}',even(small(x,.05,.10),98.5,.9),.55,.04)
for k in range(8):   # a pop: a small burst with air in it, then it lands on the others or rings the kettle
    f=R.uniform(330,620); n=n_(.045); t=np.arange(n)/SR; th=np.sin(2*np.pi*np.cumsum(f*(1+1.7*np.exp(-t/.0028)))/SR)*np.exp(-t/.0095)*np.minimum(1,t/.0003); y=put(np.zeros(1),th,.0); y=put(y,bp(nz(.03),1100,7800)*env(.03,.00015,.0065)*.85,.0)
    for _ in range(int(R.integers(4,9))): y=put(y,snap(np.exp(R.uniform(np.log(1800),np.log(7800))),R.uniform(.0002,.0007),R.uniform(.1,.35)),R.exponential(.005))
    if k%2: y=put(y,ring(.35,[(R.uniform(1480,1560),.16,.10),(R.uniform(2300,2500),.10,.07),(3720,.07,.04)],.01),R.uniform(.05,.12))   # tin
    else: y=put(y,snap(R.uniform(700,1300),.0022,.22),R.uniform(.09,.17)); y=put(y,snap(R.uniform(900,1700),.0016,.12),R.uniform(.19,.24))
    save(f'pop{k}',even(small(y,.05,.15),99.,.8),.66)
print('done')
