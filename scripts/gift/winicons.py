# the Santa-hat icon in every size the computers ask for
from PIL import Image, ImageFilter
import glob, os, io, struct
R='/home/claude/lumen/desktop/resources/'; C=R+'christmas/'
def cut(f):
    i=Image.open(f).convert('RGBA'); return i.crop(i.getchannel('A').point(lambda v:255 if v>24 else 0).getbbox())
white,dark=cut('/home/claude/gift/big/icon-clear.png'),cut('/home/claude/gift/big/icon-dark.png'); print('clear',white.size)
def fit(n,part=1.0,h=None,im=None):
    im=im or white; h=h or n; k=min(n*part/im.width,h*part/im.height); w_,h_=max(1,round(im.width*k)),max(1,round(im.height*k))
    s=im.convert('RGBa').resize((w_,h_),Image.LANCZOS).convert('RGBA')
    if n<=48: s=s.filter(ImageFilter.UnsharpMask(.6,70,0))
    o=Image.new('RGBA',(n,h),(0,0,0,0)); o.alpha_composite(s,((n-w_)//2,(h-h_)//2)); return o
for f in sorted(glob.glob(R+'package/*.png'))+sorted(glob.glob(R+'tiles/*.png')):
    old=Image.open(f).convert('RGBA'); b=old.getchannel('A').getbbox(); part=min(1,max((b[2]-b[0])/old.width,(b[3]-b[1])/old.height)); 
    if 'Wide' in f: part=min(1,(b[3]-b[1])/old.height*1.3)
    elif 'targetsize' not in f: part=min(.98,part*1.12)
    fit(old.width,part,old.height,dark if 'lightunplated' in f else white).save(C+('tiles/' if '/tiles/' in f else 'package/')+os.path.basename(f))
def ico(path,sizes=(16,20,24,32,40,48,64,128,256)):
    d=[]
    for s in sizes: b=io.BytesIO(); fit(s).save(b,'PNG'); d.append(b.getvalue())
    at=6+16*len(sizes); h=struct.pack('<HHH',0,1,len(sizes))
    for s,x in zip(sizes,d): h+=struct.pack('<BBBBHHII',s%256,s%256,0,0,1,32,len(x),at); at+=len(x)
    open(path,'wb').write(h+b''.join(d))
ico(C+'couch.ico')
# the Mac: in the same rounded square as its own icon
m=Image.open(R+'mac/icon-1024.png').convert('RGBA'); a=m.getchannel('A'); bb=a.getbbox(); full=Image.open('/home/claude/gift/big/icon.png').convert('RGBA').resize((bb[2]-bb[0],bb[3]-bb[1]),Image.LANCZOS)
o=Image.new('RGBA',m.size,(0,0,0,0)); o.paste(full,bb[:2]); o.putalpha(a); o.save(C+'mac/icon-1024.png'); print('mac',bb)
