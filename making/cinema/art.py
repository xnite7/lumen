import numpy as np, math, random, sys
from PIL import Image, ImageDraw, ImageFont, ImageFilter, ImageChops
from scipy import ndimage as nd
R=np.random.default_rng(4); random.seed(4)
F=lambda n,s:ImageFont.truetype(f'assets/font/{n}',s)
AN,LG,AM='Anton-Regular.ttf','LeagueGothic%5Bwdth%5D.ttf','AmaticSC-Bold.ttf'
hexc=lambda h:np.array([int(h[i:i+2],16) for i in (1,3,5)],float)/255
save=lambda a,p,q=93:Image.fromarray((np.clip(a,0,1)*255).astype('uint8')).save(p,quality=q)
def noise(h,w,s,seed=0,wrap=False):
    r=np.random.default_rng(seed).standard_normal((h,w)); n=nd.gaussian_filter(r,s,mode='wrap' if wrap else 'reflect'); return n/n.std()
def carpet():
    N=300; T=7; y,x=np.mgrid[0:N,0:N].astype(float); u=(x+.5)/N; v=(y+.5)/N
    ground,ox,rust,och,gr,cr=0,1,2,3,4,5; P=np.zeros((N,N),int)
    def med(cx,cy):
        du=(u-cx+.5)%1-.5; dv=(v-cy+.5)%1-.5; return np.hypot(du,dv),np.arctan2(dv,du),du,dv
    # soft two-tone ground
    P[((x+y)%6<1)]=ox
    # ogee ribbons
    for k in (0,1):
        for s in (1,-1):
            c=(k*.5+s*.25*np.sin(2*math.pi*v)*.98); d=np.abs(((u-c-.25)+.5)%.5-.25); d=np.abs(((u-(.25+s*.245*np.cos(2*math.pi*v))+.5)%1)-.5)
            P[d<.030]=ox; P[(d<.030)&(d>.021)]=och; P[d<.006]=rust
    for cx,cy,big in ((.25,.0,1),(.75,.5,1),(.75,0,0),(.25,.5,0)):
        r,a,du,dv=med(cx,cy)
        if big:
            f=.118+.032*np.cos(8*a); P[r<f+.016]=och; P[r<f+.007]=ground; P[r<f-.004]=ox
            P[(r<.098+.026*np.cos(8*a+math.pi))]=rust; P[r<.075+.012*np.cos(8*a)]=gr; P[r<.05]=och; P[r<.041]=ox
            P[(np.abs(r-.041)<0)]=cr; P[(r<.024)&(np.hypot(du+.011,dv-.004)>.021)]=cr
            sp=(np.abs(np.sin(4*a))<.10)&(r>.075)&(r<.10); P[sp]=och
        else:
            d=np.abs(du)*1.0+np.abs(dv)*.62; P[d<.088]=och; P[d<.079]=gr; P[(d<.056)&(d>.049)]=och; P[d<.03]=rust; P[d<.013]=cr
    yarn=np.array([hexc(c) for c in ['#1d100e','#571418','#863419','#a97b2c','#22402f','#c2ad85']])
    c=yarn[P]*(1+R.normal(0,.13,(N,N,1)))*(1+.10*noise(N,N,14,3,True)[...,None]); c+=R.normal(0,.008,(N,N,3))
    S=N*T; big=np.kron(c,np.ones((T,T,1)))
    ty,tx=np.mgrid[0:S,0:S]; jx=np.kron(R.uniform(-.9,.9,(N,N)),np.ones((T,T))); jy=np.kron(R.uniform(-.9,.9,(N,N)),np.ones((T,T)))
    lx=(tx%T)-(T-1)/2-jx; ly=(ty%T)-(T-1)/2-jy; hgt=np.clip(1-(lx**2+ly**2)/(T*.62)**2,0,1)**.6*np.kron(R.uniform(.72,1,(N,N)),np.ones((T,T)))
    hgt=nd.gaussian_filter(hgt,.7,mode='wrap'); fib=noise(S,S,.7,5,True)*.06
    big=big*(.42+.72*hgt+fib)[...,None]; save(big,'art/carpet_d.jpg')
    g=(hgt+fib)*2.2; dx=(np.roll(g,-1,1)-np.roll(g,1,1)); dy=(np.roll(g,-1,0)-np.roll(g,1,0)); n=np.dstack([-dx,dy,np.ones_like(g)]); n/=np.linalg.norm(n,axis=2,keepdims=True); save(n*.5+.5,'art/carpet_n.jpg')
# ── chalk
class Chalk:
    def __init__(s,w,h): s.w,s.h=w,h; s.a=np.zeros((h,w,3)); s.grain=np.clip(.5+.33*noise(h,w,.9,8)+.16*noise(h,w,3,9),0,1); s.dx=noise(h,w,26,1)*2.2; s.dy=noise(h,w,26,2)*2.2
    def lay(s,m,col,press=.9):
        m=np.asarray(m,float)/255; yy,xx=np.mgrid[0:s.h,0:s.w]; m=nd.map_coordinates(m,[yy+s.dy,xx+s.dx],order=1)
        e=nd.gaussian_filter(m,1.1); k=np.clip((e*1.45+s.grain*.95-1.02)*2.4,0,1)*press; dust=nd.gaussian_filter(m,9)*.055
        k=np.maximum(k,dust)[...,None]; s.a=s.a*(1-k)+hexc(col)*k
    def new(s): im=Image.new('L',(s.w,s.h)); return im,ImageDraw.Draw(im)
    def text(s,t,x,y,font,size,col,anchor='ls',press=.92,jit=1.0,bold=0,track=0):
        im,d=s.new(); f=F(font,size); tw=sum(f.getlength(c)+track for c in t)-track; x0=x-(tw/2 if anchor[0]=='m' else tw if anchor[0]=='r' else 0); cx=x0
        for c in t:
            L=Image.new('L',(int(size*1.7),int(size*1.9))); ImageDraw.Draw(L).text((size*.35,size*1.3),c,255,f,anchor='ls',stroke_width=bold); L=L.rotate(random.gauss(0,1.5*jit),resample=3,center=(size*.5,size)); im.paste(255,(int(cx-size*.35),int(y-size*1.3+random.gauss(0,size*.012*jit))),L); cx+=f.getlength(c)+track
        s.lay(im,col,press); return x0,cx
    def stroke(s,pts,col,w=6,press=.85):
        im,d=s.new(); p=[]
        for i in range(len(pts)-1):
            for t in np.linspace(0,1,14): p.append((pts[i][0]*(1-t)+pts[i+1][0]*t,pts[i][1]*(1-t)+pts[i+1][1]*t))
        p=np.array(p); p=nd.gaussian_filter1d(p,5,axis=0,mode='nearest')
        for i in range(len(p)-1):
            ww=w*(1+.25*math.sin(i*.31)+random.gauss(0,.08)); d.line([tuple(p[i]),tuple(p[i+1])],255,max(1,int(ww))); d.ellipse([p[i][0]-ww/2,p[i][1]-ww/2,p[i][0]+ww/2,p[i][1]+ww/2],255)
        s.lay(im,col,press)
W,Y,PK,BL,GN='#ebe4d4','#e2b84e','#c4513a','#ebe4d4','#e2b84e'
ROOMS=[('JUST OUT','no camera copies',[('THE ODYSSEY','7.10'),('SPIDER-MAN: BRAND NEW DAY','9.40'),('BACKROOMS','12.00')],Y),
 ('2010s CLASSICS','every night',[('WHIPLASH','6.45'),('MAD MAX: FURY ROAD','9.15'),('INCEPTION','11.50')],Y),
 ('HIDDEN GEMS','staff picks',[('COHERENCE','7.30'),('THE FALL','9.30'),('SING STREET','11.30')],Y),
 ('XMAS NIGHTS','all december',[('KLAUS','8.00'),('HOME ALONE','10.15'),('DIE HARD (yes it counts)','12.20')],Y)]
def board():
    w,h=2600,1500; C=Chalk(w,h); 
    x0,x1=C.text('now showing',w/2,215,'Yellowtail-Regular.ttf',210,W,'ms',jit=.3); C.stroke([(x0-20,262),(w/2-200,250),(w/2+200,270),(x1+30,240)],Y,8); C.stroke([(x0+60,286),(w/2,276),(x1-60,268)],Y,5,.6)
    # moon, popcorn
    a=np.linspace(-2.1,1.9,16); C.stroke([(330+92*math.cos(t),165+92*math.sin(t)) for t in a],W,9); C.stroke([(330+31+66*math.cos(t),165-20+80*math.sin(t)) for t in np.linspace(-2.0,1.75,14)],W,7)
    for sx,sy in((500,95),(210,300),(560,250)): 
        for an in(0,1.05,2.1): C.stroke([(sx-14*math.cos(an),sy-14*math.sin(an)),(sx+14*math.cos(an),sy+14*math.sin(an))],Y,5,.8)
    bx,by=2230,150; C.stroke([(bx-75,by-10),(bx-52,by+130),(bx+52,by+130),(bx+75,by-10)],PK,8); 
    for i in(-1,0,1): C.stroke([(bx+i*36,by+2),(bx+i*27,by+126)],PK,9,.7)
    for px,py in((-62,-24),(-28,-48),(12,-56),(48,-36),(68,-18),(-10,-22),(30,-20)): C.stroke([(bx+px+24*math.cos(t),by+py+21*math.sin(t)) for t in np.linspace(0,6.4,10)],W,6)
    for i,(n,sub,fl,col) in enumerate(ROOMS):
        X=130+(i%2)*1230; YY=420+(i//2)*505
        C.stroke([(X+58+62*math.cos(t),YY-6+60*math.sin(t)) for t in np.linspace(-.6,6.1,18)],col,8); C.text(str(i+1),X+58,YY+38,AM,128,col,'ms',bold=2)
        a0,a1=C.text(n,X+160,YY+30,AM,150,col,bold=2,track=5); C.text(sub,a1+34,YY+24,'ReenieBeanie.ttf',62 if i==0 else 74,W,press=.75)
        for j,(t,tm) in enumerate(fl):
            y=YY+138+j*96; m=t.split(' (')
            z=102
            while sum(F(AM,z).getlength(c)+4 for c in m[0])>760: z-=3
            b0,b1=C.text(m[0],X+162,y,AM,z,W,bold=1,track=4)
            if len(m)>1: _,b1=C.text('('+m[1],b1+20,y-6,'ReenieBeanie.ttf',66,W,press=.7)
            C.text(tm,X+1120,y,AM,104,col,'rs',bold=1,track=3)
            if b1+40<X+960: C.stroke([(k,y-12+random.gauss(0,1.5)) for k in np.arange(b1+30,X+965,60)],W,2,.35)
    C.stroke([(1300,360),(1296,800),(1303,1290)],W,4,.45); C.stroke([(120,1352),(1300,1344),(2480,1350)],W,4,.5)
    C.text('horror night fridays  ·  after midnight sat  ·  anime sunday  ·  90s rental shelf wed',w/2,1440,'ReenieBeanie.ttf',78,W,'ms',press=.8)
    # the slate itself: old wipes, ghosts of last week
    b=np.array([.040,.046,.043])*(1+.10*noise(h,w,60,20)[...,None]+.05*noise(h,w,1.0,21)[...,None])
    wipe=np.zeros((h,w))
    for k in range(46):
        im=Image.new('L',(w,h)); d=ImageDraw.Draw(im); x=random.random()*w; y=random.random()*h; L=random.uniform(250,900); an=random.gauss(-.25,.25); d.line([(x,y),(x+L*math.cos(an),y+L*math.sin(an))],255,int(random.uniform(50,120))); wipe+=np.asarray(im,float)/255*random.uniform(.2,1)
    st=nd.gaussian_filter(R.standard_normal((h,w)),(1.2,40)); st/=st.std(); wipe=nd.gaussian_filter(wipe,(7,16))*(.6+.25*st); G=Chalk(w,h); G.text('LAST WEEK: ALIEN  ·  HEAT  ·  PARIS, TEXAS',1300,900,AM,170,W,'ms'); G.text('sold out',1900,1210,'Yellowtail-Regular.ttf',190,W,'ms'); gh=nd.gaussian_filter(G.a[...,0],(3,8))
    b=b+np.clip(wipe,0,3)[...,None]*.016*hexc('#e9e4d6')+gh[...,None]*.035
    k=np.clip(C.a.max(axis=2),0,1)[...,None]; save(np.sqrt(np.clip(b,0,1))*1.0*(1-k)+C.a*1.0+0*k,'art/board.jpg')
def menu():
    w,h=2400,400; rows=[[('SNACKS',0,'r'),('ALL ON THE HOUSE TONIGHT',760,'k')],[('POPCORN',0,'k'),('NACHOS',760,'k'),('HOT DOG',1330,'k'),('SWEETS',1900,'k')],[('SODA',0,'k'),('SLUSH',760,'k'),('CHOC ICE',1330,'k'),('TEA',1900,'k')]]
    im=Image.new('RGB',(w,h),(252,236,200)); a=np.asarray(im,float)/255; y=np.arange(h)
    a=a*(.80+.20*np.exp(-((y-h*.27)/70)**2)+.20*np.exp(-((y-h*.75)/70)**2))[:,None,None]*(1+.015*noise(h,w,40,30)[...,None]); im=Image.fromarray((np.clip(a,0,1)*255).astype('uint8')); d=ImageDraw.Draw(im)
    for i in range(3):
        for k in(0,1): yy=22+i*122+k*108; d.line([(0,yy),(w,yy)],(188,168,130),4); d.line([(0,yy+4),(w,yy+4)],(255,246,222),2)
    for i,r in enumerate(rows):
        for t,x,c in r:
            cx=60+x
            for ch in t:
                f=F(LG if random.random()>.07 else AN,98 if True else 0); f=F(LG,104) if f.path.endswith('ttf') and random.random()>.05 else F(AN,83)
                if ch!=' ': d.text((cx,22+i*122+103+random.choice([0,0,0,1,-1])),ch,(150,22,20) if c=='r' else (26,18,16),f,anchor='ls')
                cx+=f.getlength(ch)+(9 if ch!=' ' else 18)+random.choice([0,0,1,-1,2])
    im.save('art/menu.jpg',quality=93)
def sign(t,p,w,h,fs,bg,fg,font=AN,track=6):
    im=Image.new('RGB',(w,h),bg); d=ImageDraw.Draw(im); f=F(font,fs); tw=sum(f.getlength(c)+track for c in t)-track; x=(w-tw)/2; b=f.getbbox('H'); yy=h/2-(b[1]+b[3])/2
    for c in t: d.text((x,yy),c,fg,f); x+=f.getlength(c)+track
    im.save(p,quality=93)
POST=[('WHIPLASH',['WHIP','LASH'],'2010s classics','screen 2, 6.45','#1b1512','#b3271e','#d9c39a'),('THE THING',['THE','THING'],'horror night','fridays, 9.00','#12201f','#12201f','#cfc3a4'),('DRIVE',['DRIVE'],'after midnight','saturday, 12.15','#7a1220','#1a1413','#d8c08e'),('COHERENCE',['CO','HER','ENCE'],'hidden gems','screen 3, 7.30','#1c3550','#1b1512','#dacdac'),('KLAUS',['KLAUS'],'xmas nights','screen 4, 8.00','#a3221c','#17382a','#e0d1ab'),('INTERSTELLAR',['INTER','STELLAR'],'the long sit','sunday, 6.00','#141312','#9a4a18','#d6c49c'),('PERFECT BLUE',['PERFECT','BLUE'],'anime sunday','10.30','#17406b','#1b1512','#dccfb0'),('SING STREET',['SING','STREET'],'hidden gems','screen 3, 11.30','#17382a','#b0331f','#dcc894'),('HEAT',['HEAT'],'90s rental shelf','wednesday, 8.20','#8f1d17','#1b1512','#d9c598')]
def posters():
    paper=np.asarray(Image.open('assets/tex/Paper005/Paper005_1K-JPG_Color.jpg').convert('L').resize((720,1080)),float)/255; paper=paper/paper.mean()
    for n,(nm,lines,rot,when,c1,c2,pc) in enumerate(POST):
        w,h=720,1080; pap=hexc(pc)[None,None]*(paper**1.3)[...,None]*(1-.10*np.clip(noise(h,w,120,40+n),-1,2)[...,None]*.6); ed=np.minimum.reduce([np.mgrid[0:h,0:w][0],np.mgrid[0:h,0:w][1],h-np.mgrid[0:h,0:w][0],w-np.mgrid[0:h,0:w][1]]); pap*=(1-.22*np.exp(-ed/34.))[...,None]
        def ink(draw,col,dx=0):
            nonlocal pap
            m=Image.new('L',(w,h)); draw(m,ImageDraw.Draw(m)); m=nd.shift(np.asarray(m,float)/255,(dx,dx)); m=nd.gaussian_filter(m,.7)
            g=np.clip(1.12-.34*np.clip(noise(h,w,.8,60+n)-.6,0,3)-.22*np.clip(noise(h,w,5,61+n)-1,0,3),0,1); m=(m*g*.95)[...,None]; pap=pap*(1-m)+hexc(col)*m
        def stretch(m,t,x0,x1,y0,y1,font):
            f=F(font,300); b=f.getbbox(t); L=Image.new('L',(b[2]-b[0],b[3]-b[1])); ImageDraw.Draw(L).text((-b[0],-b[1]),t,255,f); m.paste(255,(int(x0),int(y0)),L.resize((int(x1-x0),int(y1-y0)),3))
        fonts=[AN,'AlfaSlabOne-Regular.ttf','BowlbyOne-Regular.ttf',LG,'Ultra-Regular.ttf']; top,bot=205,835; k=len(lines); wt=[1.0/max(2,len(l))**.35 for l in lines]; S=sum(wt); ys=[top]
        for a in wt: ys.append(ys[-1]+(bot-top)*a/S)
        def big(m,d):
            for i,l in enumerate(lines): stretch(m,l,48,w-48,ys[i]+8,ys[i+1]-8,fonts[(n+i*2)%5] if len(l)>3 else fonts[(n+i)%3])
        def small(m,d):
            stretch(m,'THE MIDNITE',48,w-48,52,120,'Chonburi-Regular.ttf'); d.rectangle([48,140,w-48,148],fill=255); d.rectangle([48,154,w-48,156],fill=255); d.text((w/2,182),'FOUR SCREENS  ·  OPEN LATE',255,F('OldStandard-Bold.ttf',27),anchor='mm')
            d.rectangle([48,850,w-48,858],fill=255); stretch(m,rot.upper(),48,w-48,874,944,AN if n%2 else LG); d.text((w/2,985),when,255,F('OldStandard-Bold.ttf',50),anchor='mm'); d.text((w/2,1036),'popcorn on the house',255,F('OldStandard-Bold.ttf',26),anchor='mm')
        ink(big,c1,0); ink(small,c2,1.2); save(pap,f'art/poster{n}.jpg',91)
def kiosk():
    w,h=900,1400; im=Image.new('RGB',(w,h),(20,13,11)); d=ImageDraw.Draw(im); c=(238,222,190); dim=(150,128,102); d.text((52,46),'TONIGHT',c,F(LG,150)); d.text((w-52,120),'wed 23 dec',dim,F('OldStandard-Bold.ttf',42),anchor='rs'); d.rectangle([52,206,w-52,211],fill=c)
    L=sorted([(tm,t.split(' (')[0],i+1) for i,(n,s,fl,_) in enumerate(ROOMS) for t,tm in fl],key=lambda a:(float(a[0])%12.01 if not a[0].startswith('12') else 12+float(a[0])%1))
    for k,(tm,t,s) in enumerate(L):
        y=290+k*88; d.text((52,y),tm,(226,170,84),F(LG,76),anchor='ls'); sz=76; f=F(LG,sz)
        while f.getlength(t)>560: sz-=2; f=F(LG,sz)
        d.text((205,y),t,c,f,anchor='ls'); d.text((w-52,y-4),f'scr {s}',dim,F('OldStandard-Bold.ttf',34),anchor='rs'); d.line([(52,y+20),(w-52,y+20)],(60,42,34),2)
    d.text((52,1366),'touch a film',dim,F('OldStandard-Bold.ttf',38),anchor='ls'); im.save('art/kiosk.jpg',quality=94)
if __name__=='__main__':
    carpet(); board(); menu(); posters(); kiosk()
    sign('SCREENS 1-4','art/s_screens.jpg',1400,230,150,(250,226,178),(120,16,16),AN,14); sign('POPCORN','art/s_pop.jpg',900,190,140,(120,14,14),(240,206,140),'Ultra-Regular.ttf',4); sign('EXIT','art/s_exit.jpg',420,170,130,(16,70,44),(236,250,232)); sign('TICKETS','art/s_tix.jpg',900,170,126,(250,226,178),(30,18,14),AN,16)
    for i in range(4): sign(str(i+1),f'art/s_{i+1}.jpg',256,256,210,(250,226,178),(120,16,16))
