# from the drawn frames to what the apps carry
import cv2, numpy as np, subprocess, os, re
from PIL import Image
H='/home/claude/gift/'; R='/home/claude/lumen/'; D=R+'desktop/assets/brand/'; I=R+'ios/Couch/Resources/'
S=1080
y,x=np.mgrid[0:S,0:S]/S
sm=lambda a,b,v:(lambda u:u*u*(3-2*u))(np.clip((v-a)/(b-a),0,1))
mask=(1-sm(.86,.985,y))*sm(0,.03,x)*(1-sm(.97,1,x))*sm(0,.095,y)
M=(mask*256).astype(np.uint16)[...,None]
def frame(i):
    f=cv2.imread(f'{H}hi/{i:04d}.png').astype(np.uint16)
    f=np.maximum(f,2)-2                                    # (the floor's last grey step: truly black)
    return ((f*M)>>8).astype(np.uint8)
fr=[frame(i) for i in range(173)]
# the phone: a film, its sound in it, black at the end
p=subprocess.Popen(['ffmpeg','-y','-loglevel','error','-f','rawvideo','-pix_fmt','bgr24','-s','1080x1080','-r','60','-i','-','-i',H+'gift.wav','-c:v','libx264','-profile:v','high','-crf','18','-preset','slow','-g','60','-pix_fmt','yuv420p','-vf','scale=out_color_matrix=bt709:out_range=tv','-colorspace','bt709','-color_primaries','bt709','-color_trc','bt709','-c:a','aac','-b:a','160k','-movflags','+faststart',I+'gift.mp4'],stdin=subprocess.PIPE)
for f in fr: p.stdin.write(f.tobytes())
z=np.zeros_like(fr[0]).tobytes()
for _ in range(258-173): p.stdin.write(z)
p.stdin.close(); p.wait()
# the computer: moving pictures at five sixths the size, every frame while things fly, every other one before and after.
# (each one whole: kept as changes to the one before, the dark floor came out in blocks, with white specks)
use=[*range(0,80,2),*range(80,146),*range(146,173,2)]
nx=use[1:]+[173]; ms=[]; t=0
for a,b in zip(use,nx): e=round(b*1000/60); ms.append(e-t); t=e
im=[Image.fromarray(cv2.cvtColor(cv2.resize(fr[i],(900,900),interpolation=cv2.INTER_AREA),cv2.COLOR_BGR2RGB)) for i in use]
im[0].save(D+'gift.webp',save_all=True,append_images=im[1:],duration=ms,quality=80,method=6,loop=1,kmin=0,kmax=1,allow_mixed=False)
# the bauble by itself, and where it is; the print on it too (where.py says)
PRINT=(0.401580,0.237068,0.599647,0.368836)
a=Image.open(H+'hi/alone.png').convert('RGBA'); box=a.getchannel('A').point(lambda v:255 if v>8 else 0).getbbox(); c=a.crop(box); print('box',box)
at=(box[0]/S,box[1]/S,(box[2]-box[0])/S,(box[3]-box[1])/S); pr=(PRINT[0],PRINT[1],PRINT[2]-PRINT[0],PRINT[3]-PRINT[1])
f4=lambda q:'('+', '.join(f'{v:.5f}' for v in q)+')'
open(D+'gift-at.txt','w').write('('+f4(at)+', '+f4(pr)+')')
p=R+'ios/Couch/Views/Common/GiftIntro.swift'; t=open(p).read()
for n,q in (('whole',at),('print',pr)): t=re.sub(r'static let '+n+r' = CGRect\(.*?\)',f'static let {n} = CGRect(x: {q[0]:.5f}, y: {q[1]:.5f}, width: {q[2]:.5f}, height: {q[3]:.5f})',t)
open(p,'w').write(t)
for n,k in (('gift-bauble',1),('gift-bauble-2',.5),('gift-bauble-3',.25)): c.resize((round(c.width*k),round(c.height*k)),Image.LANCZOS).save(D+n+'.png')
c.save(I+'Assets.xcassets/GiftBauble.imageset/bauble.png'); print('from',at)
subprocess.run(['cp',H+'gift.wav',D+'gift.wav'])
for f in (D+'gift.webp',I+'gift.mp4',D+'gift.wav'): print(f.split('/')[-1],os.path.getsize(f)//1024,'KB')
