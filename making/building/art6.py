# the cork board: bare (the game pins the stubs on), lit from above; and one with a few on it for the light bake
from PIL import Image,ImageDraw,ImageFilter
import numpy as np
W,H=1296,768; g=np.random.default_rng(4)
def noise(s,seed):
    r=np.random.default_rng(seed).random((H//s+3,W//s+3)).astype('f4'); return np.asarray(Image.fromarray((r*255).astype('u1')).resize((W+2*s,H+2*s),Image.BICUBIC))[s:s+H,s:s+W]/255.
n=.45*noise(3,1)+.30*noise(6,2)+.25*noise(22,3); spk=noise(4,5)
c=np.stack([.70+.30*(n-.5)*1.2,.50+.30*(n-.5)*1.1,.31+.26*(n-.5)],2)
c=np.where((spk>.80)[...,None],c*.62,c); c=np.where((spk<.10)[...,None],c*1.16,c)
y=np.linspace(0,1,H)[:,None]; x=np.linspace(-1,1,W)[None]; L=1.18*np.exp(-y*1.25)*(1-.30*np.abs(x)**2.4)+.20
e=np.minimum(np.minimum(np.linspace(0,1,H),np.linspace(1,0,H))[:,None]*H,np.minimum(np.linspace(0,1,W),np.linspace(1,0,W))[None]*W); L=L*(.62+.38*np.clip(e/34,0,1))
im=np.clip(c*L[...,None],0,1); Image.fromarray((im*255).astype('u1')).save('art/cork.jpg',quality=92)
Image.fromarray((np.clip(L/1.4,0,1)*255).astype('u1')).save('art/cork_light.png')
b=Image.open('art/cork.jpg'); d=ImageDraw.Draw(b)
for i in range(5):
    t=Image.new('RGBA',(250,110),(226,206,170,255)); t=t.rotate(g.uniform(-7,7),expand=True,resample=Image.BICUBIC); b.paste(t,(70+(i%4)*300,80+(i//4)*200),t)
b.save('art/stubs.jpg',quality=92)
