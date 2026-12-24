# the craft table: a wooden peg, a brass zip one tooth at a time, a marker on cardboard, a wooden dice. all close up and quiet
import sys; src=open('/home/claude/cine3/snd/make.py').read(); exec(src[:src.index("os.makedirs('wav'")]); R=np.random.default_rng(41)
for k in range(5):   # peg: two bits of wood let go, the spring takes up
    f=R.uniform(980,1350); s=.16; x=ring(s,[(f,.018,1),(f*1.83,.010,.6),(f*3.1,.006,.3)],.03)*env(s,.0006,.035)*.8; x=put(np.r_[x,np.zeros(600)],ring(.08,[(f*.81,.012,.7),(f*2.2,.006,.3)],.03)*env(.08,.0005,.022)*.5,R.uniform(.018,.034)); x[:len(x)]+=bp(nz(len(x)/SR)[:len(x)] if len(nz(len(x)/SR))>=len(x) else np.zeros(len(x)),700,3800)*np.exp(-np.arange(len(x))/SR*140)*.20; save(f'peg{k}',small(bp(x,260,5200),.06,.10),.42,.01)
for k in range(8):   # zip: one tooth lets go of the next
    f=R.uniform(1900,3100); s=.040; x=ring(s,[(f,.005,1),(f*1.61,.003,.7),(f*.52,.007,.5)],.04)*env(s,.0003,.011); x+=bp(nz(s),1200,6000)*env(s,.0004,.006)*.35; save(f'zip{k}',bp(x,500,7000),.30,.006)
for k in range(6):   # marker: a felt tip dragged over cardboard, one stroke
    s=R.uniform(.11,.24); n=n_(s); t=np.linspace(0,1,n); sp=np.sin(np.pi*np.clip(t,0,1))**.6*(1+.30*np.interp(t,np.linspace(0,1,6),R.normal(0,1,6))).clip(.3,1.6); x=bp(nz(s),900,3600)*sp*.55+bp(nz(s),2600,5200)*sp**2*.22; fl=1+.55*np.sin(2*np.pi*np.cumsum(sp)*R.uniform(150,210)/SR); save(f'scribble{k}',small(bp(x*fl,500,5200),.05,.08),.26,.03)
for k in range(3):   # dice: lands, knocks twice more, settles
    y=np.zeros(n_(.75)); ts=np.cumsum([0,.115,.085,.055,.040,.03])+R.uniform(0,.01,6)
    for i,t0 in enumerate(ts): f=R.uniform(520,690); g=.80**(i*1.7); y=put(y,(ring(.14,[(f,.020,1),(f*2.1,.011,.55),(f*3.7,.006,.25),(150,.03,.5)],.05)*env(.14,.0006,.045)+bp(nz(.14),500,3000)*env(.14,.0008,.010)*.3)*g,t0)
    save(f'dice{k}',small(bp(y,90,4600),.08,.12),.55,.05)
for k in range(3):   # snip
    s=.17; y=np.zeros(n_(.24)); y=put(y,bp(nz(s),2400,7000)*np.interp(np.linspace(0,1,n_(s)),[0,.1,.75,.85,1],[0,.25,.55,1,0])*.4,0); f=R.uniform(3000,3600); y=put(y,ring(.07,[(f,.012,1),(f*1.47,.008,.6)],.02)*env(.07,.0004,.020)*.5,.135); save(f'snip{k}',small(bp(y,900,7000),.05,.08),.30,.02)
