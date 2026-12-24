# every sound in the building, built from what makes it: things that ring, things that rub, things that crackle
import numpy as np, os, soundfile as sf
from scipy.signal import butter,sosfilt,fftconvolve,resample_poly
SR=44100; O='../extra/'; os.makedirs(O,exist_ok=True); R=np.random.default_rng(11)
def bp(x,lo=None,hi=None,o=2):
    if lo: x=sosfilt(butter(o,lo,'high',fs=SR,output='sos'),x,axis=0)
    if hi: x=sosfilt(butter(o,hi,'low',fs=SR,output='sos'),x,axis=0)
    return x
n_=lambda s:int(s*SR); T=lambda s:np.arange(n_(s))/SR; nz=lambda s:R.normal(0,1,n_(s))
def ring(s,modes,jit=.03):
    """a struck thing: (pitch, seconds to fade, loudness) for each way it rings"""
    t=T(s); y=np.zeros(len(t))
    for f,d,a in modes: y+=a*np.sin(2*np.pi*f*(1+R.normal(0,jit))*t+R.uniform(0,6))*np.exp(-t*6.9/d)
    return y
def env(s,at,dc,p=1.): t=T(s); return np.minimum(1,t/at)**p*np.exp(-np.maximum(0,t-at)*6.9/dc)
def put(y,x,t,g=1.):
    i=n_(t); 
    if i+len(x)>len(y): y=np.r_[y,np.zeros(i+len(x)-len(y))]
    y[i:i+len(x)]+=x*g; return y
def crackle(s,rate,lo,hi,d=(.001,.006),amp=1.4):
    y=np.zeros(n_(s)+2000)
    for t in np.sort(R.uniform(0,s,R.poisson(rate*s))): k=R.uniform(*d); f=np.exp(R.uniform(np.log(lo),np.log(hi))); m=n_(k*4); q=np.arange(m)/SR; y[n_(t):n_(t)+m]+=(np.sin(2*np.pi*f*q)*.5+R.normal(0,.6,m))*np.exp(-q/k)*R.pareto(amp+1)*.4
    return y[:n_(s)]
def small(x,t=.10,w=.12): n=n_(t*1.5); ir=R.normal(0,1,n)*np.exp(-np.arange(n)/SR*6.9/t); ir=bp(ir,250,5200); ir/=np.sqrt((ir**2).sum()); return np.r_[x,np.zeros(n-1)]+fftconvolve(x,ir)*w
def save(name,x,peak=.8,fade=.01):
    x=np.asarray(x,float); x=x-(x.mean(0) if fade else 0); k=n_(fade); 
    if fade: x[-k:]*=np.linspace(1,0,k) if x.ndim==1 else np.linspace(1,0,k)[:,None]
    x=x/abs(x).max()*peak; sf.write(f'wav/{name}.wav',x,SR,subtype='PCM_16'); d=(x*32767).astype('<i2'); open(O+f'snd_{name}','wb').write(bytes([x.ndim if x.ndim==1 else 2,0,0,0])+d.tobytes()); return x
os.makedirs('wav',exist_ok=True)
def step(hard,k):
    y=np.zeros(n_(.34)); r=.055+.02*R.random(); toe=.075+.025*R.random()
    thud=ring(.16,[(68+R.normal(0,5),.10,1.),(118,.06,.45),(190,.035,.2)])*env(.16,.003,.12)
    if hard:
        click=ring(.05,[(1150,.014,.7),(2050,.010,.5),(3300,.007,.34),(4800,.005,.2)],.06)+bp(nz(.05),1500,9000)*env(.05,.0004,.012)*.5
        y=put(y,thud*.55,.0); y=put(y,click*.55,.001); y=put(y,click[:n_(.03)]*.22+bp(nz(.03),900,6000)*env(.03,.001,.02)*.10,toe); y=put(y,thud*.22,toe); y=put(y,bp(nz(.09),2500,7000)*env(.09,.03,.05)*.012,toe+.02); return small(y,.09,.16)
    scuff=bp(nz(.13),240,1900)*env(.13,.012,.10,1.4)*.10+bp(nz(.13),2200,6500)*env(.13,.02,.08)*.012
    y=put(y,thud*.80,0); y=put(y,scuff,.004); y=put(y,thud*.34,toe); y=put(y,scuff*.8,toe+.006); return small(y,.06,.08)
for k in range(6): save(f'step_soft{k}',step(0,k),.75); save(f'step_hard{k}',step(1,k),.7)
def creak(s,f0,f1,wob=.2):
    t=T(s); f=np.interp(t,[0,s*.4,s],[f0,(f0+f1)/2*1.15,f1])*(1+wob*bp(nz(s),None,9)*6); ph=np.cumsum(f)/SR; sl=np.where((ph%1)<.06,1.,0)*(.6+.4*R.random()); x=np.zeros(len(t))
    for fr,q,a in((620,14,1),(1080,18,.7),(1740,20,.45),(2600,22,.25)): x+=a*sosfilt(butter(1,[fr*(1-.5/q),fr*(1+.5/q)],'band',fs=SR,output='sos'),sl+nz(s)*.02)
    return x/abs(x).max()*np.sin(np.pi*np.clip(t/s,0,1))**.6
y=np.zeros(n_(1.5)); latch=ring(.12,[(420,.05,.6),(980,.03,.5),(1650,.02,.4),(2900,.012,.3)])+bp(nz(.12),900,6000)*env(.12,.0005,.02)*.5; y=put(y,latch*.6,0); y=put(y,latch[:n_(.06)]*.4,.055); y=put(y,ring(.25,[(74,.2,1),(131,.12,.5),(212,.08,.3)])*env(.25,.004,.2)*.9,.03); y=put(y,bp(nz(1.1),110,900)*np.sin(np.pi*np.linspace(0,1,n_(1.1)))**1.5*.10,.08); y=put(y,creak(.62,46,30,.10)*.10,.16); save('door_open',small(y,.3,.14),.75)
y=np.zeros(n_(1.9)); 
for t,g in((0,1),(.33,.46),(.60,.23),(.83,.11),(1.02,.05)): y=put(y,(ring(.3,[(62,.24,1),(109,.16,.6),(178,.10,.35),(330,.05,.2)])*env(.3,.003,.26)+bp(nz(.3),160,1500)*env(.3,.002,.05)*.35)*g,t+R.normal(0,.008)); y=put(y,bp(nz(.24),140,1000)*env(.24,.10,.12)*.05*g,max(0,t-.02))
save('door_shut',small(y,.35,.16),.8)
y=np.zeros(n_(.7)); [y:=put(y,(ring(.2,[(96,.10,1),(170,.07,.5),(410,.03,.3)])+latch.repeat(2)[:n_(.2)]*.22)*g,t) for t,g in((0,1),(.13,.6),(.21,.35))]; save('door_stuck',small(y,.2,.14),.7)
t=T(.09); save('beep',(np.sin(2*np.pi*1318*t)+.35*np.sin(2*np.pi*2637*t)+.12*np.sin(2*np.pi*3955*t))*env(.09,.003,.07),.32)
y=np.zeros(n_(1.9))
for i in range(30): y=put(y,(bp(nz(.030),1700+500*(i%2),6200)*env(.03,.001,.022)*.5+ring(.03,[(310+20*(i%3),.02,.5),(890,.012,.4)])*.7)*(.8+.2*R.random()),.22+i*.043+R.normal(0,.001))
y=put(y,bp(np.sign(np.sin(2*np.pi*(118*T(1.45)+2*np.sin(T(1.45)*9))))*1.,200,1400)*env(1.45,.05,9)*.05,.16); y=put(y,ring(.12,[(240,.06,.8),(760,.03,.6),(1900,.015,.5)])*.9,.05); y=put(y,bp(nz(.09),2600,11000)*env(.09,.004,.05)*.55+ring(.09,[(1400,.02,.5),(3100,.012,.4)])*.6,1.60); save('print',small(y,.08,.12),.7)
y=np.zeros(n_(.42)); y=put(y,crackle(.16,900,1800,9000,(.0004,.0016))*np.linspace(.4,1,n_(.16))*.7,0); y=put(y,bp(nz(.24),1400,9000)*env(.24,.02,.14)*.16,.10); y=put(y,crackle(.2,240,900,5200,(.0008,.003))*.35,.14); save('paper',y,.6)
y=np.zeros(n_(.75)); y=put(y,ring(.12,[(210,.05,1),(340,.04,.6),(620,.02,.4)])*.8,0); y=put(y,crackle(.6,420,500,4200,(.0008,.004))*np.exp(-T(.6)*5)*.55,.02); y=put(y,bp(nz(.5),700,3800)*env(.5,.05,.35)*.05,.02); save('bucket',small(y,.06,.10),.7)
for k in range(4):
    y=np.zeros(n_(1.35)); y=put(y,crackle(.22,360,700,4000,(.0008,.003))*np.exp(-T(.22)*9)*.30,0)
    for j,t in enumerate((.34,.60,.85,1.07)):
        c=crackle(.13,1500*(.85**j),500,3400,(.0008,.0042))*np.exp(-T(.13)*16); c=bp(c,320,3600); c=c+1.2*bp(c,650,1100)+.8*bp(c,1800,2500); y=put(y,c*(.95**j)*(.8+.3*R.random()),t+R.normal(0,.02)); y=put(y,ring(.08,[(140,.04,.6),(260,.03,.3)])*.18,t)
    save(f'munch{k}',y,.62)
for k in range(6):
    f=R.uniform(480,900); y=ring(.10,[(f,.018,1),(f*1.9,.012,.6),(f*3.3,.008,.4),(2650+R.normal(0,200),.030,.10)])+bp(nz(.10),700,9000)*env(.10,.0003,.010)*.9; save(f'pop{k}',small(y,.05,.18),.6)
y=np.zeros(n_(1.2)); y=put(y,creak(.34,62,38,.12)*.16,.02); y=put(y,bp(nz(.5),110,820)*env(.5,.10,.30,1.3)*.17,.14); y=put(y,ring(.2,[(92,.12,1),(160,.08,.5),(300,.04,.3)])*env(.2,.004,.16)*.75,.30); y=put(y,crackle(.4,60,900,3000,(.001,.004))*.08,.30); save('seat_down',small(y,.12,.12),.75)
y=np.zeros(n_(.9)); y=put(y,creak(.20,48,80,.12)*.10,0); [y:=put(y,(ring(.16,[(128,.08,1),(240,.05,.7),(520,.03,.5),(1150,.015,.3)])+bp(nz(.16),400,3000)*env(.16,.0008,.02)*.4)*g,t) for t,g in((.20,1),(.31,.45),(.39,.2))]; save('seat_up',small(y,.15,.14),.75)
d=6.8; t=T(d); e=np.minimum(1,t/.5)*np.minimum(1,(d-t)/.5); hum=sum(a*np.sin(2*np.pi*f*t+3*np.sin(t*2)*.05+R.uniform(0,6)) for f,a in((50,.5),(100,1),(150,.35),(200,.4),(300,.18)))*.05; rat=crackle(d,26,900,4200,(.001,.005),2.2)*.10+bp(nz(d),220,520)*(.55+.45*np.sin(2*np.pi*7.3*t)**2)*.05; sw=bp(nz(d),380,2600)*(.6+.4*bp(nz(d),None,3)*12).clip(0,2)*.028; y=(hum+rat+sw)*e; y=put(y,latch*.35,.0); y=put(y,ring(.25,[(84,.16,1),(150,.1,.5),(420,.04,.3)])*.35,d-.62); save('curtain',small(y,.5,.18),.6)
d=3.0; t=T(d); f=np.interp(t,[0,.8,d],[4,24,24]); ph=np.cumsum(f)/SR; tick=np.where(np.diff(np.floor(ph*1),prepend=0)>0,1.,0); k=ring(.03,[(1400,.012,1),(2600,.008,.6),(520,.02,.6)]); y=fftconvolve(tick,k)[:len(t)]*.30+bp(nz(d),500,2400)*np.minimum(1,t/.8)*.035; y*=np.minimum(1,(d-t)/1.3)**1.5; y=put(y,latch*.7,0); save('projector',y,.5)
# places, going round for ever (stereo, joined end to start)
def loop(name,x,peak,over=1.5):
    k=n_(over); a=x[:k]*np.sqrt(np.linspace(0,1,k))[:,None]+x[-k:]*np.sqrt(np.linspace(1,0,k))[:,None]; y=np.r_[a,x[k:-k]]; return save(name,y,peak,0)
st=lambda s:R.normal(0,1,(n_(s),2)); d=19.5; t=T(d)[:,None]
air=bp(st(d),40,260)*.9+bp(st(d),300,2200)*.05; fridge=(np.sin(2*np.pi*100*t)*.5+np.sin(2*np.pi*200*t+1)*.25+np.sin(2*np.pi*300*t+2)*.12)*(1+.12*np.sin(2*np.pi*.8*t))*.05*np.array([[.6,1.0]])
far=np.zeros((n_(d),2)); 
for a in np.arange(.5,d-3,2.6): f0=R.choice([92,104,117,139]); s_=R.uniform(1.0,2.2); q=T(s_); v=np.sign(np.sin(2*np.pi*f0*q*(1+.03*np.sin(q*7))))*.4+nz(s_)*.05; v=v*(.5+.5*np.sin(2*np.pi*4.1*q+R.uniform(0,6)))*np.sin(np.pi*q/s_)**.5; far[n_(a):n_(a)+len(q)]+=v[:,None]*np.array([[.5,1.]])
far=bp(bp(far,70),None,340,3)*.13; cars=np.zeros((n_(d),2))
for a,p in((2.5,-1),(9.8,1),(14.1,-1)): q=T(5.); g=np.exp(-((q-2.5)/1.1)**2); cars[n_(a):n_(a)+len(q)][:]+=(bp(nz(5.),70,620)*g)[:len(cars)-n_(a),None]*np.stack([.5-.5*p*np.tanh((q-2.5)),.5+.5*p*np.tanh(q-2.5)],1)[:len(cars)-n_(a)]
loop('lobby',air*.10+fridge+far+cars*.14,.30)
d=16.5; t=T(d)[:,None]; loop('theatre',bp(st(d),28,130)*1.0+bp(st(d),200,900)*.05+np.sin(2*np.pi*50*t)*.02,.22)
print(sorted((f,os.path.getsize(O+f)//1024) for f in os.listdir(O) if f.startswith('snd')), sum(os.path.getsize(O+f) for f in os.listdir(O))//1024,'KB')
