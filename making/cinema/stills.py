import json,subprocess,os,cv2,numpy as np
from concurrent.futures import ThreadPoolExecutor as TP
# film, photo, where to look (0..1 round, tilt up), how wide, grade
P=[('whiplash','theater_01',.50,2,62,(1.10,.90,.78),1.25,.80),('odyssey','secluded_beach',.56,3,50,(1.08,.94,.80),1.35,.62),('coherence','street_lamp',.10,8,62,(.80,.94,1.18),1.25,.62),('klaus','snowy_forest_path_01',.47,8,60,(.92,1.0,1.12),1.15,.86),('madmax','dry_cracked_lake',.72,-6,62,(1.28,.94,.60),1.35,.86),('thefall','bellapais_abbey_ruins',.27,10,66,(1.10,1.0,.84),1.25,.84),('spiderman','shanghai_bund',.55,7,34,(.95,.90,1.15),1.25,.95),('homealone','christmas_photo_studio_01',.70,-3,66,(1.12,.95,.76),1.2,.82),('singstreet','urban_street_04',.545,8,54,(.98,1.0,1.02),1.15,.78),('inception','large_corridor',.605,2,66,(1.02,.98,.92),1.3,.76),('backrooms','unfinished_office_night',.60,4,86,(1.14,1.06,.66),1.1,.84),('diehard','modern_buildings_night',.52,14,74,(.90,1.0,1.12),1.2,.80)]
def get(p):
    k=p[1]; f=f'stills/{k}.jpg'
    if not os.path.exists(f) or os.path.getsize(f)<1e5:
        j=json.loads(subprocess.run(['curl','-sL','-m','60',f'https://api.polyhaven.com/files/{k}'],capture_output=True).stdout); subprocess.run(['curl','-sL','-m','240','--retry','3','-o',f,j['tonemapped']['url']])
    return f
with TP(6) as t: F=list(t.map(get,P))
W,H=480,640; rng=np.random.default_rng(3)
for (n,k,u,tilt,fov,tint,con,ex),f in zip(P,F):
    im=cv2.imread(f); h,w=im.shape[:2]; fl=(H/2)/np.tan(np.radians(fov)/2); x,y=np.meshgrid((np.arange(W)-W/2+.5)/fl,-(np.arange(H)-H/2+.5)/fl); z=np.ones_like(x); t=np.radians(tilt); y2=y*np.cos(t)+z*np.sin(t); z2=z*np.cos(t)-y*np.sin(t); lon=np.arctan2(x,z2); lat=np.arctan2(y2,np.hypot(x,z2))
    mx=((u+lon/(2*np.pi))%1*w).astype('f4'); my=((.5-lat/np.pi)*h).astype('f4'); sc=max(1,(w*fov/360)/H); src=cv2.GaussianBlur(im,(0,0),sc*.45) if sc>1.3 else im
    o=cv2.remap(src,mx,my,cv2.INTER_CUBIC,borderMode=cv2.BORDER_WRAP).astype('f4')[...,::-1]/255
    o=np.clip(o,0,1)**1.25*np.array(tint)*ex*1.28; L=o.mean(2,keepdims=True); o=L+(o-L)*.86; o=np.clip(o,0,1); s=o*o*(3-2*o); o=o*(1-(con-1)*2)+s*(con-1)*2
    yy,xx=np.mgrid[-1:1:H*1j,-1:1:W*1j]; o*=(1-.42*np.clip(xx**2*.7+yy**2*.8,0,1.4)**1.3)[...,None]; o+=rng.normal(0,.018,(H,W,1)); cv2.imwrite(f'stills/f_{n}.png',(np.clip(o,0,1)[...,::-1]*255).astype('u1')); cv2.imwrite(f'stills/f_{n}.webp',(np.clip(o,0,1)[...,::-1]*255).astype('u1'),[cv2.IMWRITE_WEBP_QUALITY,82])
