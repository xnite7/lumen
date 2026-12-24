# the back of a popcorn box, opened out flat, and everything somebody has scribbled on it
import numpy as np,math,sys
PAGE=sys.argv[1] if len(sys.argv)>1 else 'top'
from PIL import Image,ImageDraw,ImageFont,ImageFilter
from scipy import ndimage as nd
W,H=2860,1740   # 4.4 x 2.68 units, 650 a unit
U=650; X0,Z0=-2.2,-.18
R=np.random.default_rng(12); F=lambda s:ImageFont.truetype('GochiHand.ttf',s); LG=lambda s:ImageFont.truetype('../card/f/LeagueGothic.ttf',s)
P=lambda x,z:((x-X0)*U,(H-(z-Z0)*U))
def nz(s,sd,a=None):
    g=np.random.default_rng(sd).standard_normal((H//2,W//2) ); g=nd.gaussian_filter(g,s if a is None else a,mode='wrap'); g/=g.std(); return np.asarray(Image.fromarray(g.astype('f4')).resize((W,H),3))
yy,xx=np.mgrid[0:H,0:W].astype('f4')
base=np.array([190,145,95.],'f4')[None,None]*(1+.030*nz(60,1)+.022*nz((1.2,.5),2,(3,.6))+.014*nz(.6,3))[...,None]
flute=np.sin(xx*2*np.pi/15.); base*=(1+.016*flute)[...,None]
bump=.10*flute+.10*nz((3,.6),4,(4,.7))+.25*nz(34,5)
def crease(x0,y0,x1,y1,w=5,a=1.):
    global base,bump
    dx,dy=x1-x0,y1-y0; L=math.hypot(dx,dy); d=((xx-x0)*dy-(yy-y0)*dx)/L+3*np.sin(yy/70)+2*np.sin(xx/53); t=np.clip(((xx-x0)*dx+(yy-y0)*dy)/L/L,0,1); m=np.exp(-(d/w)**2)*(t>0)*(t<1); bump-=2.6*m*a; base*=(1-.13*np.exp(-((d-w)/w)**2)*(t>0)*(t<1)*a+.10*np.exp(-((d+w)/w)**2)*(t>0)*(t<1)*a)[...,None]
crease(870,0,884,H,6); crease(0,H-196,W,H-188,6); crease(2360,250,2560,60,3,.6); crease(300,1100,520,1240,3,.5); crease(1500,1690,1720,1560,3,.4)
# the box's own print, worn
pr=Image.new('L',(W,H),0); d=ImageDraw.Draw(pr); d.text(P(-2.10,2.25),'MIDNITE',font=LG(150),fill=255); d.text(P(-2.10,2.01),'POPCORN  48 BAGS',font=LG(62),fill=255)
for k in(0,1): x,y=P(-1.98+k*.22,.42); d.polygon([(x,y-95),(x+46,y-38),(x+19,y-38),(x+19,y+42),(x-19,y+42),(x-19,y-38),(x-46,y-38)],fill=255)
d.rectangle([P(-2.08,0)[0],P(0,.335)[1],P(-1.64,0)[0],P(0,.32)[1]],fill=255)
pm=np.asarray(pr.filter(ImageFilter.GaussianBlur(.8)),'f4')/255*np.clip(.62+.30*nz(2.2,7)+.16*nz(20,8),0,.9); ink=np.array([92,40,26.],'f4'); base=base*(1-pm[...,None])+ink*pm[...,None]*.95+base*0
# marker pen
mk=Image.new('L',(W,H),0); D=ImageDraw.Draw(mk); rd=Image.new('L',(W,H),0); DR=ImageDraw.Draw(rd); wh=Image.new('L',(W,H),0); DW=ImageDraw.Draw(wh)
def word(im,t,x,z,s,rot=0,anchor='mm'):
    f=F(s); b=f.getbbox(t); w,h=b[2]-b[0]+40,b[3]-b[1]+40; l=Image.new('L',(w,h),0); dd=ImageDraw.Draw(l); dd.text((20-b[0],20-b[1]),t,font=f,fill=255,stroke_width=max(0,s//60)); l=l.rotate(rot,3,expand=True); px,py=P(x,z); o=(int(px-(l.width/2 if anchor[0]=='m' else 20)),int(py-l.height/2)); im.paste(255,o,l)
def pen(im,pts,w=7,seed=0,closed=False):
    from scipy.interpolate import splprep,splev
    g=np.random.default_rng(seed); p=np.array([P(*q) for q in pts],float); p+=g.normal(0,2.2,p.shape); k=min(3,len(p)-1); tck,_=splprep(p.T,s=0,k=k,per=closed); u=np.linspace(0,1,max(40,int(np.abs(np.diff(p,axis=0)).sum()/3))); x,y=splev(u,tck); dd=ImageDraw.Draw(im); n=len(u); ww=w*(1+.22*np.interp(u,np.linspace(0,1,8),g.normal(0,1,8)))
    for i in range(n): r=ww[i]/2; dd.ellipse([x[i]-r,y[i]-r,x[i]+r,y[i]+r],fill=255)
def arrow(im,pts,seed=0,w=7,hd=.05):
    pen(im,pts,w,seed); a,b=np.array(pts[-2]),np.array(pts[-1]); v=(b-a)/np.linalg.norm(b-a); 
    for s in(-1,1): c,q=math.cos(s*2.55),math.sin(s*2.55); pen(im,[b,b+hd*np.array([v[0]*c-v[1]*q,v[0]*q+v[1]*c])],w,seed+s+5)
if __name__=='__main__':
    word(mk,"what's he",-1.17,2.075,104,3); word(mk,"wearing",-1.15,1.945,104,1)
    word(rd,"tonight?",-1.12,1.80,112,4); pen(rd,[(-1.33,1.705),(-1.13,1.715),(-.92,1.735)],7,3); pen(rd,[(-1.29,1.685),(-1.10,1.692),(-.95,1.708)],6,4)
    word(mk,'more',-1.86,1.80,54,-5); word(mk,'stuffing',-1.85,1.735,54,-3); word(mk,'less',-1.86,.765,54,3)
    word(mk,'pot luck',-.50,.57,62,-6); arrow(mk,[(-.52,.51),(-.55,.44),(-.52,.355)],14,6,.035)
    if PAGE=='top':
        word(mk,'made of',-.50,.90,66,4); arrow(mk,[(-.345,.875),(-.24,.855),(-.085,.865)],8,6,.035)
        word(mk,'colour',-.27,.655,66,-3); arrow(mk,[(-.13,.625),(-.07,.59),(-.02,.54)],9,6,.035)
        word(mk,'tee',-.20,1.045,58,-3); word(mk,'jumpr',.52,1.145,56,4); pen(rd,[(.42,1.135),(.52,1.145),(.62,1.16)],6,60); word(mk,'jumper',.79,1.155,58,2); word(mk,'the posh one',1.50,1.030,58,-2)
        st=((2.10,1.02,.024,1),(-.62,1.30,.028,3),(2.12,.72,.022,5)); mo=(0,-.02)
    if PAGE=='face':
        word(mk,'eyes',-.42,1.56,72,4); arrow(mk,[(-.33,1.52),(-.28,1.49),(-.20,1.485)],8,6,.035)
        for t,x in(('buttons',.08),('odd pair',.63),('beads',1.18),('kisses',1.73)): word(mk,t,x,1.29+.006*math.sin(x*9),54,2*math.sin(x*7))
        word(mk,'mouth',-.45,1.16,72,-4); arrow(mk,[(-.33,1.13),(-.28,1.10),(-.20,1.095)],9,6,.035)
        for t,x in(('happy',.08),('up to something',.63),('not impressed',1.18),('oh!',1.73)): word(mk,t,x,.895+.006*math.sin(x*5),52,2*math.sin(x*5))
        word(mk,'bits',-.40,.80,72,5); arrow(mk,[(-.31,.77),(-.26,.745),(-.19,.74)],10,6,.035)
        word(mk,"grandad's",1.18,.575,52,-2); word(mk,'borrowed',1.73,.60,52,3); word(mk,'soft',.08,.60,52,2); word(mk,'cross',.63,.59,52,-2)
        word(mk,'skin',-.10,.42,66,3); arrow(mk,[(-.02,.385),(.02,.365),(.08,.36)],11,6,.035)
        st=((2.12,1.18,.024,1),(-.66,1.34,.028,3),(2.10,.52,.022,5)); mo=(0,-.30)
    for x,z,s,k in st:
        for q in range(3): a=q*math.pi/3+.2; pen(mk,[(x-s*math.cos(a),z-s*math.sin(a)),(x+s*math.cos(a),z+s*math.sin(a))],5,40+k*5+q)
    def lay(im,col,a,sd):
        global base
        m=np.asarray(im.filter(ImageFilter.GaussianBlur(.9)),'f4')/255; m=m*np.clip(a+.07*nz(1.1,sd)+.05*flute,0,1); base=base*(1-m[...,None])+np.array(col,'f4')*m[...,None]
    lay(mk,(30,24,30),.93,30); lay(rd,(176,38,28),.92,31)
    # a tea ring, fingerprints of grease
    d=np.hypot(xx-P(1.55,0)[0],yy-P(0,.93)[1])+4*np.sin(np.arctan2(yy-P(0,.93)[1],xx-P(1.55,0)[0])*3); base*=(1-.10*np.exp(-((d-118)/5)**2)-.035*(d<118))[...,None]
    for _ in range(9): x,y,r=R.uniform(0,W),R.uniform(0,H),R.uniform(24,70); base*=(1-.05*np.exp(-(((xx-x)**2+(yy-y)**2)/r**2)**2))[...,None]
    # bits of paper with writing on
    def note(n,w,h,t,col,ink,sz,rot=0,seed=0,extra=None):
        g=np.random.default_rng(seed); a=np.array(col,'f4')[None,None]*(1+.02*nd.gaussian_filter(g.standard_normal((h,w)),6)[...,None]*8+.012*g.standard_normal((h,w))[...,None]); l=Image.new('L',(w,h),0); dd=ImageDraw.Draw(l); lines=t.split('|'); 
        for i,q in enumerate(lines): f=F(sz); b=f.getbbox(q); dd.text(((w-(b[2]-b[0]))/2-b[0],h/2+(i-(len(lines)-1)/2)*sz*.86-(b[3]+b[1])/2),q,font=f,fill=255,stroke_width=max(1,sz//50))
        l=l.rotate(rot,3).filter(ImageFilter.GaussianBlur(.8)); m=np.asarray(l,'f4')/255*np.clip(.94+.06*nd.gaussian_filter(g.standard_normal((h,w)),1)*4,0,1); a=a*(1-m[...,None])+np.array(ink,'f4')*m[...,None]; Image.fromarray(np.clip(a,0,255).astype('u1')).save(f'tex/{n}.png')
    note('on',360,300,"he's got|it on",(238,232,214),(34,40,92),96,5,1); note('done',620,330,"that'll do!",(226,205,160),(176,38,28),138,3,2)
    for n in('face','hair','hat','top','legs','feet','picture'):   # sewn on to the flags in thread
        S=300; l=Image.new('L',(S,S),0); dd=ImageDraw.Draw(l); f=F(104 if len(n)<6 else 74); b=f.getbbox(n); dd.text(((S-b[2]+b[0])/2-b[0],96-(b[3]+b[1])/2),n,font=f,fill=255,stroke_width=2); a=np.asarray(l.filter(ImageFilter.GaussianBlur(.7)),'f4'); y_,x_=np.mgrid[0:S,0:S]; th=.86+.14*np.sin((x_+y_*.8)*.9); Image.fromarray(np.dstack([(np.array([58,30,18.]) if n=='top' else np.array([255,250,236.]))[None,None]*np.ones((S,S,3))*th[...,None],a]).astype('u1'),'RGBA').save(f'tex/flag_{n}.png')
    # the jumper somebody cut out of the scrap
    l=Image.new('L',(600,450),255); dd=ImageDraw.Draw(l); J=[(300+(x-300)*1.32,232+(y-232)*1.32) for x,y in [(228,120),(262,132),(300,138),(338,132),(372,120),(420,150),(478,262),(436,290),(392,214),(388,336),(300,342),(212,338),(208,214),(166,292),(122,264),(182,148)]]; g=np.random.default_rng(3); dd.polygon([(x+g.normal(0,3),y+g.normal(0,3)) for x,y in J],fill=0); l=l.rotate(-7,2,fillcolor=255).filter(ImageFilter.GaussianBlur(1)); Image.merge('RGBA',(l,l,l,l)).save('tex/hole.png')
    l=Image.new('L',(600,450),255); dd=ImageDraw.Draw(l); dd.ellipse([248,46,352,150],fill=0); dd.line([(300,150),(300,280)],fill=0,width=92); [dd.line(q,fill=0,width=52) for q in([(300,186),(196,222)],[(300,186),(404,214)],[(286,262),(244,384)],[(314,262),(356,384)])]; [dd.ellipse([x-26,y-26,x+26,y+26],fill=0) for x,y in((196,222),(404,214),(244,384),(356,384))]; l=l.rotate(5,2,fillcolor=255).filter(ImageFilter.GaussianBlur(1)); Image.merge('RGBA',(l,l,l,l)).save('tex/hole2.png')
    Image.fromarray(np.clip(base,0,255).astype('u1')).save(f'tex/card_{PAGE}.png'); b=bump-bump.min(); Image.fromarray((np.clip((bump+4)/6,0,1)*65535).astype('u2')).save('tex/card_b.png'); Image.fromarray(np.clip(base,0,255).astype('u1')).resize((1430,870),3).save(f'card_{PAGE}.jpg',quality=88)
