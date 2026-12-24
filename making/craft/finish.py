# the last bits (prints, cut-out shapes, the marker ring), and everything put where the packer finds it
import numpy as np,json,math,os,glob,sys
from PIL import Image,ImageDraw,ImageFont,ImageFilter
from scipy import ndimage as nd
EX='/home/claude/cine3/extra/'; os.makedirs('prints',exist_ok=True); N=768
F=lambda s:ImageFont.truetype('GochiHand.ttf',s)
def rough(m,seed,k=1.):
    """cut out of half a potato and pressed on: edges not quite true, ink thin in places"""
    g=np.random.default_rng(seed); m=np.asarray(m,'f4')/255; w=lambda s,a:nd.gaussian_filter(g.standard_normal((N,N)),s)*s*3.5*a; y,x=np.mgrid[0:N,0:N].astype('f4'); m=nd.map_coordinates(m,[y+w(14,2.6*k)+w(3.,.7*k),x+w(14,2.6*k)+w(3.,.7*k)],order=1); thin=.90+.16*np.clip(nd.gaussian_filter(g.standard_normal((N,N)),2.2)*7,-2,1)+.10*np.clip(nd.gaussian_filter(g.standard_normal((N,N)),26)*70,-1,1); edge=nd.gaussian_filter(m,5); return np.clip(m*np.clip(thin+.25*(edge<.75),0,1),0,1)
def layer(fn): l=Image.new('L',(N*2,N*2),0); fn(ImageDraw.Draw(l),2); return l.resize((N,N),3)
def ink(n,*L):
    rgb=np.zeros((N,N,3),'f4'); a=np.zeros((N,N),'f4')
    for i,(fn,c,k) in enumerate(L): m=rough(layer(fn) if callable(fn) else fn,hash(n)%97+i*7 if False else sum(map(ord,n))+i*7,k); rgb=rgb*(1-m[...,None])+np.array([int(c[j:j+2],16) for j in(0,2,4)],'f4')*m[...,None]; a=a+m*(1-a)
    rgb=np.where(a[...,None]>.003,rgb/np.maximum(a[...,None],.003),0); Image.fromarray(np.dstack([np.clip(rgb,0,255),a*255]).astype('u1'),'RGBA').save(f'prints/{n}.png')
P=lambda q,k:[(x*k,y*k) for x,y in q]
def moon(d,k): d.ellipse([150*k,130*k,610*k,590*k],fill=255); d.ellipse([285*k,90*k,690*k,495*k],fill=0)
def stars(d,k):
    for x,y,r in((560,230,62),(480,390,36),(630,420,28)): d.polygon(P([(x+(r if i%2==0 else r*.42)*math.sin(i*math.pi/5),y-(r if i%2==0 else r*.42)*math.cos(i*math.pi/5)) for i in range(10)],k),fill=255)
def box(d,k): d.polygon(P([(215,350),(553,350),(505,690),(263,690)],k),fill=255)
def bars(d,k): 
    for i in range(3): x=292+i*92; d.polygon(P([(x-22,360),(x+22,360),(x+16-(i-1)*8,682),(x-16-(i-1)*8,682)],k),fill=255)
def corn(d,k):
    for x,y,r in((235,310,58),(320,250,66),(400,215,60),(470,255,64),(535,312,56),(300,330,50),(385,300,66),(465,335,52),(180,205,34),(585,165,38),(410,120,32)): 
        for a in range(4): d.ellipse([(x+r*.42*math.cos(a*1.57+x)-r*.62)*k,(y+r*.42*math.sin(a*1.57+x)-r*.62)*k,(x+r*.42*math.cos(a*1.57+x)+r*.62)*k,(y+r*.42*math.sin(a*1.57+x)+r*.62)*k],fill=255)
def ghost(d,k): d.pieslice([200*k,110*k,568*k,478*k],180,360,fill=255); d.polygon(P([(200,290),(568,290),(575,640),(520,590),(455,665),(388,600),(318,668),(252,596),(193,645)],k),fill=255); d.ellipse([290*k,262*k,346*k,346*k],fill=0); d.ellipse([418*k,250*k,478*k,342*k],fill=0); d.arc([345*k,350*k,430*k,420*k],10,165,fill=0,width=15*k)
def heart(d,k): d.ellipse([165*k,165*k,405*k,405*k],fill=255); d.ellipse([372*k,150*k,618*k,398*k],fill=255); d.polygon(P([(176,325),(388,270),(612,310),(410,650),(372,655)],k),fill=255)
def stitch(d,k):
    for i in range(6): x,y=300+i*32,300+i*46; d.line(P([(x-34,y+20),(x+34,y-20)],k),fill=255,width=11*k)
    d.line(P([(292,288),(470,540)],k),fill=255,width=8*k)
def bolt(d,k): d.polygon(P([(430,90),(205,430),(360,425),(290,690),(570,320),(408,330),(520,95)],k),fill=255)
def reel_(d,k):
    d.ellipse([130*k,130*k,638*k,638*k],fill=255)
    for i in range(5): a=i*TAU/5-.3; x,y=384+150*math.cos(a),384+150*math.sin(a); d.ellipse([(x-62)*k,(y-62)*k,(x+62)*k,(y+62)*k],fill=0)
    d.ellipse([356*k,356*k,412*k,412*k],fill=0)
TAU=2*math.pi
def text(t,s):
    def f(d,k):
        q=F(s*k); b=q.getbbox(t); d.text((N*k/2-(b[0]+b[2])/2,N*k/2-(b[1]+b[3])/2),t,font=q,fill=255,stroke_width=5*k)
    return f
lg=Image.open('/home/claude/mlogo/Midnite M - black.png').convert('RGBA'); m=Image.new('L',(N,N),0); A=lg.split()[3]; A=A.crop(A.getbbox()); w=560; h=round(w*A.height/A.width); m.paste(A.resize((w,h),3),((N-w)//2,(N-h)//2))
D,C='201a20','f0e6d0'
ink('m_d',(m,D,.25)); ink('m_l',(m,C,.25)); ink('moon',(moon,'d39a2c',1),(stars,'d39a2c',1)); ink('popcorn',(corn,'e9c873',1),(box,'b0302a',.8),(bars,'f0e2c4',.8)); ink('ghost_d',(ghost,D,1)); ink('ghost_l',(ghost,C,1)); ink('heart',(heart,'b5342c',1),(stitch,'f0e2c4',.4)); ink('bolt',(bolt,'d9a02c',1)); ink('reel_d',(reel_,D,.8)); ink('reel_l',(reel_,C,.8)); ink('midnite_d',(text('midnite',206),D,.5)); ink('midnite_l',(text('midnite',206),C,.5))
# shapes scissors have been round
def cut(n,J,extra=None,rot=-6):
    l=Image.new('L',(480,360),255); d=ImageDraw.Draw(l); g=np.random.default_rng(3)
    for j in J: d.polygon([(x+g.normal(0,2.2),y+g.normal(0,2.2)) for x,y in j],fill=0)
    if extra: extra(d)
    l.rotate(rot,2,fillcolor=255).filter(ImageFilter.GaussianBlur(1)).save(f'tex/cut_{n}.png')
cut('top',[[(240+(x-300)*1.02,186+(y-232)*1.02) for x,y in[(228,120),(262,132),(300,138),(338,132),(372,120),(420,150),(478,262),(436,290),(392,214),(388,336),(300,342),(212,338),(208,214),(166,292),(122,264),(182,148)]]])
cut('legs',[[(172,70),(308,66),(316,140),(330,300),(262,304),(242,160),(222,304),(152,300),(166,140)]],rot=5)
cut('feet',[[(140,120),(214,118),(226,176),(318,206),(352,236),(350,268),(138,270),(132,200)]],rot=4)
cut('hat',[[(134,232),(346,232),(350,276),(130,276)],[(150,224),(166,150),(206,108),(240,98),(276,108),(314,150),(332,224)]],lambda d:d.ellipse([218,58,262,102],fill=0),rot=-7)
cut('skin',[],lambda d:(d.ellipse([200,36,284,120],fill=0),d.line([(240,120),(240,226)],fill=0,width=74),[d.line(q,fill=0,width=42) for q in([(240,150),(156,178)],[(240,150),(324,172)],[(228,210),(194,306)],[(252,210),(286,306)])],[d.ellipse([x-21,y-21,x+21,y+21],fill=0) for x,y in((156,178),(324,172),(194,306),(286,306))]),rot=5)
# a ring round something, drawn with a marker: how dark, and when
S=512; im=Image.new('L',(S,S),0); tm=Image.new('F',(S,S),0); d,e=ImageDraw.Draw(im),ImageDraw.Draw(tm); g=np.random.default_rng(6)
for u in np.linspace(0,1,2600): a=-2.0-u*TAU*1.16; r=.415+.024*math.sin(a*2+1)+.030*(u-.5)+.008*math.sin(a*5); x,y=S/2+S*r*math.cos(a)*1.04,S/2-S*r*math.sin(a)*.98; w=5.0+1.5*math.sin(u*17+1)-2.5*max(0,(u-.93)/.07); d.ellipse([x-w,y-w,x+w,y+w],fill=255); e.ellipse([x-w-3,y-w-3,x+w+3,y+w+3],fill=float(u))
a=np.asarray(im.filter(ImageFilter.GaussianBlur(.8)),'f4')*np.clip(.9+.1*g.standard_normal((S,S)),0,1); Image.fromarray(np.dstack([np.zeros((S,S)),np.clip(a,0,255),np.asarray(tm)*255]).astype('u1')).save('tex/ring.png')
def out():
    [os.remove(f) for f in glob.glob(EX+'dress_*')]; J=dict(parts=json.load(open('parts/parts.json')),ink=json.load(open('ink/ink.json')))
    for f in glob.glob('parts/*.png'):
        n=os.path.basename(f)[:-4]
        if n=='_' or n not in J['parts']: continue
        if n=='plate': Image.open(f).convert('RGB').save(EX+'dress_plate',format='JPEG',quality=91,subsampling=0)
        else:
            # a shadow fades to nothing before the edge of its picture (else you'd see the edge)
            q=np.asarray(Image.open(f).convert('RGBA')).astype('f4'); al=q[...,3]; h,w=al.shape; dark=np.clip(1-q[...,:3].max(-1)/26,0,1)*(al<236); y,x=np.mgrid[0:h,0:w]; e=np.minimum(np.minimum(x,w-1-x),np.minimum(y,h-1-y)).astype('f4'); fe=np.clip(e/30,0,1); fe=fe*fe*(3-2*fe); sh=np.clip((al-7)*255/248,0,255)*fe; q[...,3]=al*(1-dark)+sh*dark; Image.fromarray(np.clip(q,0,255).astype('u1'),'RGBA').save(EX+'dress_'+n,format='WEBP',quality=92,alpha_quality=96,method=6,exact=True)
    for f in glob.glob('ink/*.png'): Image.open(f).save(EX+'dress_ink_'+os.path.basename(f)[:-4],format='PNG',optimize=True)
    for f in glob.glob('prints/*.png'): Image.open(f).resize((512,512),3).save(EX+'dress_print_'+os.path.basename(f)[:-4],format='WEBP',quality=90,alpha_quality=95,method=6)
    for n in('top','legs','feet','hat','skin'): Image.open(f'tex/cut_{n}.png').save(EX+'dress_cut_'+n,format='PNG')
    Image.open('tex/ring.png').save(EX+'dress_ring',format='PNG'); json.dump(J,open(EX+'dress_info','w')); fs=glob.glob(EX+'dress_*'); print(len(fs),'files',round(sum(map(os.path.getsize,fs))/1e6,2),'MB')
if __name__=='__main__':
    if 'out' in sys.argv: out()
    fs=sorted(glob.glob('prints/*.png')); W=Image.new('RGB',(6*260,2*260+200),(214,204,184))
    for i,f in enumerate(fs): q=Image.open(f).resize((250,250)); W.paste((120,60,50) if f.endswith('_l.png') else (214,204,184),(i%6*260,i//6*260,i%6*260+258,i//6*260+258)); W.paste(q,(i%6*260+4,i//6*260+4),q)
    for i,n in enumerate(('top','legs','feet','hat','skin')): W.paste(Image.open(f'tex/cut_{n}.png').resize((240,180)),(i*250,530))
    W.paste(Image.open('tex/ring.png').split()[1].resize((190,190)),(1300,525)); W.save('prints.jpg',quality=88)
