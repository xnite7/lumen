# a purr: the voice box opening and shutting 25 times a second, in and out
import numpy as np, wave
from scipy.signal import butter,sosfilt
SR=44100; T=3.5; n=int(T*SR); t=np.arange(n)/SR; g=np.random.default_rng(6)
def bp(x,a,b,o=2): return sosfilt(butter(o,(a,b),'band',fs=SR,output='sos'),x)
cyc=1.75; ph=(t%cyc)/cyc; out=ph<.56                                             # out, a bit longer than in
rate=np.where(out,24.2,26.6)*(1+.025*np.interp(t,np.linspace(0,T,40),g.normal(0,1,40))); p=np.cumsum(rate)/SR; f=p%1
puff=np.exp(-f*5.2)*np.minimum(1,f/.05); amp=.8+.2*np.interp(p,np.arange(int(p[-1])+2),g.random(int(p[-1])+2)); puff*=amp
env=np.where(out,np.sin(np.pi*np.clip(ph/.56,0,1))**.55,.62*np.sin(np.pi*np.clip((ph-.56)/.44,0,1))**.7)
x=g.normal(0,1,n); body=bp(x,45,190)*2.6+bp(x,190,520)*.9; hiss=bp(x,700,2600)*np.where(out,.16,.26)
y=(body+hiss)*puff*env+.10*bp(x,300,1800)*env; y+=.35*np.sin(2*np.pi*p*2)*puff*env*.4
y*=np.minimum(1,np.minimum(t/.25,(T-t)/.35)); y=y/abs(y).max()*.72; b=(y*32767).astype('<i2')
open('/home/claude/cine4/extra/snd_purr','wb').write(b'\0\0\0\0'+b.tobytes()); w=wave.open('/tmp/purr.wav','wb'); w.setnchannels(1); w.setsampwidth(2); w.setframerate(SR); w.writeframes(b.tobytes()); w.close()
