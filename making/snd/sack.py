# the noises a stuffed, woolly person makes: fibres rubbing, stuffing shifting, a soft flop. all quiet, no edges
import sys; src=open('/home/claude/cine3/snd/make.py').read(); exec(src[:src.index("os.makedirs('wav'")]); R=np.random.default_rng(77)
def grains(s,e,rate,lo,hi,d=(.0012,.0050)):
    """thousands of tiny fibres letting go of each other. e: how hard they're pulled, over time"""
    n=n_(s); y=np.zeros(n+3000)
    for t in np.sort(R.uniform(0,s,R.poisson(rate*s))):
        k=np.interp(t,np.linspace(0,s,len(e)),e)
        if R.random()>k**.7: continue
        f=np.exp(R.uniform(np.log(lo),np.log(hi))); m=n_(R.uniform(*d)*3); q=np.arange(m)/SR; y[n_(t):n_(t)+m]+=(np.sin(2*np.pi*f*q+R.uniform(0,6))*.35+R.normal(0,.55,m))*np.exp(-q/(m/SR)*5)*np.minimum(1,q/.0004)*k*R.exponential(1)**.8*(2200/f)**.35
    return y[:n]
def swell(n=24,a=.35,p=1.4): t=np.linspace(0,1,n); return np.clip(np.where(t<a,t/a,(1-t)/(1-a)),0,1)**p*(1+.35*np.interp(np.linspace(0,1,n),np.linspace(0,1,7),R.normal(0,1,7))).clip(.2,2)
def warm(x): return bp(x,170,3400,1)
for k in range(10):   # rub: wool on wool as an arm goes past
    s=R.uniform(.16,.34); e=swell(a=R.uniform(.25,.5)); x=grains(s,e,5200,500,4200)*.5; air=bp(nz(s),420,2300)*np.interp(np.linspace(0,1,n_(s)),np.linspace(0,1,len(e)),e)*.26; body=bp(nz(s),110,380)*np.interp(np.linspace(0,1,n_(s)),np.linspace(0,1,len(e)),e)*.30; save(f'rub{k}',warm(x+air+body),.5,.02)
for k in range(7):    # pat: a stuffed foot put down
    f=R.uniform(88,112); x=ring(.20,[(f,.075,1),(f*1.7,.04,.35)],.02)*env(.20,.005,.10)*.8+bp(nz(.20),160,1000)*env(.20,.007,.045)*.30; g=grains(.20,np.r_[0,1,.6,.3,.15,.05,0],3200,500,2600)*.16; save(f'pat{k}',bp(x+g,45,2600),.55,.02)
for k in range(4):    # flop: the whole sack lands, and the stuffing catches up
    f=R.uniform(62,74); s=.62; x=np.zeros(n_(s)); x=put(x,ring(.34,[(f,.16,1),(f*1.62,.08,.5),(f*2.9,.035,.25)],.02)*env(.34,.006,.20),0); x=put(x,bp(nz(.4),130,900)*env(.4,.012,.12)*.34,.004); x=put(x,ring(.2,[(f*1.25,.07,.5)])*env(.2,.02,.12)*.4,.11); x=put(x,grains(.5,np.r_[.4,1,.8,.5,.6,.3,.15,.05,0],4600,400,3000)*.30,.01); save(f'flop{k}',bp(x,40,2800),.75,.03)
for k in range(5):    # squash: stuffing pressed together
    s=R.uniform(.22,.40); e=swell(a=.6,p=1.2); q=np.interp(np.linspace(0,1,n_(s)),np.linspace(0,1,len(e)),e); x=bp(nz(s),90,520)*q*.7+grains(s,e,2600,260,1400,(.003,.010))*.55; save(f'squash{k}',bp(x,80,1800),.5,.03)
print('done')
