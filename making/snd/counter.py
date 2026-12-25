import soundfile as sf,numpy as np,os
from scipy.signal import resample_poly
O='/home/claude/cine4/extra/'
def rd(n): x,r=sf.read(n+'.wav'); x=x.mean(1) if x.ndim>1 else x; return resample_poly(x,147,160)
def sv(name,x,peak,fi=.004,fo=.08):
    x=x.copy(); a=int(fi*44100); b=int(fo*44100); x[:a]*=np.linspace(0,1,a); x[-b:]*=np.linspace(1,0,b)**1.5; x=x/abs(x).max()*peak; open(O+'snd_'+name,'wb').write(bytes([1,0,0,0])+(x*32767).astype('<i2').tobytes()); print(name,round(len(x)/44100,2))
def c(x,a,b): return x[int(a*44100):int(b*44100)]
def pitch(x,k): i=np.arange(0,len(x)-1,k); return np.interp(i,np.arange(len(x)),x)
sv('pour',c(rd('pour'),.08,1.75),.5,.02,.25); s=c(rd('sip'),.22,.85)
for i,k in enumerate((1,.93,1.07)): sv(f'sip{i}',pitch(s,k),.5,.01,.10)
sv('water',c(rd('water'),.95,3.75),.45,.10,.35)
d=rd('dryer'); d=d.copy(); n=int(.14*44100); d[:n]*=np.linspace(.12,.3,n); sv('dryer',c(d,0,3.55),.5,.02,.5)
sv('flush',c(rd('flush'),0,2.6),.55,.01,.6); sv('shutter',c(rd('shutter'),.08,.62),.7,.002,.15); sv('slush',c(rd('slush'),.38,2.0),.5,.02,.3); sv('lid',c(rd('lid'),1.22,2.0),.5,.01,.2)
if os.path.exists('crunch.wav'):
    x=rd('crunch'); h=441; e=np.array([np.sqrt((x[i:i+h]**2).mean()) for i in range(0,len(x)-h,h)]); on=[]; k=0
    while k<len(e) and len(on)<4:
        if e[k]>e.max()*.35: on.append(k); k+=55
        else: k+=1
    print('crunch at',[o/100 for o in on])
    for i in range(4): o=on[i%len(on)]/100; y=c(x,max(0,o-.03),o+.42); sv(f'crunch{i}',pitch(y,1+.05*(i-len(on)+1) if i>=len(on) else 1),.55,.004,.12)
