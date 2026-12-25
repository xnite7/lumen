# flat pictures for the new parts of the building
import numpy as np, math, random
from PIL import Image, ImageDraw, ImageFont, ImageFilter, ImageChops
O='/home/claude/cine4/art/'; FD='/home/claude/cine2/assets/font/'; IN='/home/claude/lumen/desktop/assets/fonts/Inter-'
F=lambda n,s: ImageFont.truetype({'gothic':FD+'LeagueGothic%5Bwdth%5D.ttf','script':FD+'Yellowtail-Regular.ttf','anton':FD+'Anton-Regular.ttf','alfa':FD+'AlfaSlabOne-Regular.ttf','hand':FD+'GochiHand.ttf','b':IN+'Bold.ttf','sb':IN+'SemiBold.ttf','m':IN+'Medium.ttf','r':IN+'Regular.ttf','xb':IN+'ExtraBold.ttf'}[n],s)
rng=np.random.default_rng(4)
# ── upright glazed tiles, stacked: 8 across and 3 up in 60 cm
def tiles():
    W,H=1024,1024; nx,ny=8,3; tw,th=W/nx,H/ny; y,x=np.mgrid[0:H,0:W].astype(float); ix,iy=(x//tw).astype(int),(y//th).astype(int); u,v=x%tw,y%th; g=5.5; d=np.minimum(np.minimum(u,tw-u),np.minimum(v,th-v)); inn=np.clip((d-g)/10,0,1); h=np.where(d<g,0,.35+.65*np.sqrt(1-(1-inn)**2))
    tone=rng.uniform(.72,1.18,(ny,nx))[iy,ix]; tx,ty=rng.normal(0,.05,(ny,nx))[iy,ix],rng.normal(0,.05,(ny,nx))[iy,ix]
    from scipy import ndimage as nd
    n=lambda s:(lambda a:a/a.std())(nd.gaussian_filter(rng.normal(0,1,(H,W)),s,mode='wrap')); wob=n(22)*.10+n(8)*.02
    c=np.array([18,74,56])/255.; col=(c[None,None]*tone[...,None])*(1+.10*n(30)[...,None]); edge=np.exp(-((d-g)/7.)**2)*(d>=g); col=col*(1+.35*edge[...,None]); gr=np.array([150,142,126])/255.*(1+.05*n(2)[...,None]); a=(d>=g)[...,None]; col=np.where(a,col,gr)
    Image.fromarray((np.clip(col,0,1)*255).astype('u1')).save(O+'tile_d.jpg',quality=92)
    hh=h*7+wob*3; dx=np.roll(hh,-1,1)-np.roll(hh,1,1); dy=np.roll(hh,-1,0)-np.roll(hh,1,0); N=np.dstack([-dx*.5+tx*(d>=g),dy*.5+ty*(d>=g),np.ones_like(dx)]); N/=np.linalg.norm(N,axis=2,keepdims=True); Image.fromarray(((N*.5+.5)*255).astype('u1')).save(O+'tile_n.jpg',quality=93)
    r=np.where(d>=g,.10+.05*np.clip(n(12),0,3),.85); Image.fromarray((np.clip(r,0,1)*255).astype('u1')).save(O+'tile_r.jpg',quality=90)
tiles()
def sign(name,w,h,draw,bg=(12,10,9)):
    im=Image.new('RGB',(w,h),bg); draw(ImageDraw.Draw(im),im); im.save(O+name+'.jpg',quality=94)
W_=(247,240,226); G_=(226,170,84)
sign('s_wc',900,260,lambda g,im:(g.text((340,130),'restrooms',font=F('sb',112),fill=W_,anchor='lm'),person(g,120,130,1.0,0),person(g,235,130,1.0,1))) if 0 else None
def person(g,x,y,s,dress,c=W_):
    g.ellipse((x-22*s,y-96*s,x+22*s,y-52*s),fill=c)
    if dress: g.polygon([(x-20*s,y-44*s),(x+20*s,y-44*s),(x+48*s,y+38*s),(x-48*s,y+38*s)],fill=c); g.rectangle((x-20*s,y+36*s,x-4*s,y+92*s),fill=c); g.rectangle((x+4*s,y+36*s,x+20*s,y+92*s),fill=c)
    else: g.rounded_rectangle((x-32*s,y-44*s,x+32*s,y+30*s),14*s,fill=c); g.rectangle((x-20*s,y+20*s,x-3*s,y+92*s),fill=c); g.rectangle((x+3*s,y+20*s,x+20*s,y+92*s),fill=c)
sign('s_wc',900,260,lambda g,im:(person(g,110,132,1.0,0),person(g,235,132,1.0,1),g.text((330,130),'Restrooms',font=F('sb',108),fill=W_,anchor='lm')))
sign('s_all',1200,220,lambda g,im:(g.text((70,110),'Screens 1 to 4',font=F('sb',112),fill=W_,anchor='lm'),g.line([(1010,110),(1120,110)],fill=G_,width=14),g.line([(1080,66),(1124,110),(1080,154)],fill=G_,width=14,joint='curve')))
sign('s_order',900,160,lambda g,im:g.text((450,80),'Everything\u2019s on the house',font=F('sb',64),fill=W_,anchor='mm'))
sign('s_tick',700,130,lambda g,im:g.text((350,65),'Tickets',font=F('sb',82),fill=W_,anchor='mm'))
def pos(g,im):
    g.text((40,62),'Order 214',font=F('sb',44),fill=W_,anchor='lm'); y=130
    for a in('Popcorn, large','Nachos, extra cheese','Slush, blue','Hot dog'): g.text((40,y),a,font=F('m',34),fill=(190,182,170),anchor='lm'); g.text((760,y),'free',font=F('m',34),fill=(130,122,112),anchor='rm'); y+=62
    g.line([(40,400),(760,400)],fill=(60,54,50),width=3); g.text((40,450),'Total',font=F('sb',46),fill=W_,anchor='lm'); g.text((760,450),'on the house',font=F('sb',46),fill=G_,anchor='rm')
sign('s_pos',800,510,pos)
def soda(g,im):
    g.text((300,70),'Pick a drink',font=F('sb',52),fill=W_,anchor='mm'); C=[((150,24,24),'cola'),((240,140,20),'orange'),((70,160,60),'lime'),((120,60,170),'grape'),((230,80,130),'cherry'),((60,130,210),'water')]
    for i,(c,n) in enumerate(C): x,y=120+(i%3)*180,230+(i//3)*250; g.ellipse((x-68,y-68,x+68,y+68),fill=c); g.ellipse((x-40,y-48,x+6,y-14),fill=tuple(min(255,v+70) for v in c)); g.text((x,y+104),n,font=F('m',36),fill=W_,anchor='mm')
sign('s_soda',600,640,soda)
# the snacks' own printing: one sheet, 8 by 8 squares
def atlas():
    im=Image.new('RGB',(2048,2048),(128,128,128)); g=ImageDraw.Draw(im); q=256
    def cell(x,y,c): g.rectangle((x*q,y*q,x*q+q-1,y*q+q-1),fill=c)
    SW=dict(chip=(0,0,(226,160,58)),cheese=(1,0,(250,170,24)),pepper=(2,0,(70,122,44)),bun=(3,0,(206,134,62)),bunin=(4,0,(246,226,184)),dog=(5,0,(146,52,28)),mustard=(6,0,(246,190,20)),choc=(7,0,(62,30,18)),stick=(0,1,(222,186,132)),blue=(1,1,(24,96,220)),red=(2,1,(206,30,44)),lid=(3,1,(236,234,228)),straw=(4,1,(210,34,40)),white=(5,1,(244,238,226)),cream=(6,1,(250,238,208)),nut=(7,1,(196,140,80)))
    for n,(x,y,c) in SW.items(): cell(x,y,c)
    a=np.array(im).astype(float); 
    for n in('chip','bun','dog','choc','stick','nut'):
        x,y,c=SW[n]; from scipy import ndimage as nd; k=nd.gaussian_filter(rng.normal(0,1,(q,q)),6,mode='wrap'); k=k/k.std(); k2=nd.gaussian_filter(rng.normal(0,1,(q,q)),1.5,mode='wrap'); k2/=k2.std(); m=1+.10*k+.05*k2; a[y*q:y*q+q,x*q:x*q+q]*=m[...,None]
    im=Image.fromarray(np.clip(a,0,255).astype('u1')); g=ImageDraw.Draw(im)
    for i in range(16): g.polygon([(4*q+i*32-256,2*q),(4*q+i*32-240,2*q),(4*q+i*32+16,2*q),(4*q+i*32,2*q)],fill=(255,255,255))
    # the cup, all the way round: 2 rows high, full width
    y0=2*q; g.rectangle((0,y0,2047,y0+2*q-1),fill=(150,20,24)); 
    for i in range(32): 
        if i%2==0: g.rectangle((i*64,y0,i*64+31,y0+2*q-1),fill=(170,28,30))
    g.rectangle((0,y0+40,2047,y0+54),fill=G_); g.rectangle((0,y0+2*q-60,2047,y0+2*q-46),fill=G_)
    for cx in(512,1536): 
        f=F('script',190); g.text((cx,y0+250),'The Theatre',font=f,fill=(250,240,216),anchor='mm')
        g.text((cx,y0+400),'OPEN LATE',font=F('gothic',72),fill=G_,anchor='mm')
    # tray and sleeve: small red checks on cream; candy box front; ice wrapper
    y0=4*q
    for i in range(16):
        for j in range(16): g.rectangle((i*32,y0+j*32,i*32+31,y0+j*32+31),fill=(190,36,34) if (i+j)%2==0 else (246,236,214))
    g.rectangle((512,y0,1023,y0+511),fill=(246,236,214)); 
    for i in range(8): g.rectangle((512+i*64,y0,512+i*64+31,y0+511),fill=(190,36,34))
    g.rounded_rectangle((560,y0+150,976,y0+360),30,fill=(246,236,214)); g.text((768,y0+252),'hot dog',font=F('script',130),fill=(150,20,24),anchor='mm')
    # a box of sweets: front, then a plain side
    g.rectangle((1024,y0,1535,y0+511),fill=(30,24,60)); 
    for i in range(60): 
        x,y=1024+rng.integers(20,492),y0+rng.integers(20,492); r=rng.integers(8,26); g.ellipse((x-r,y-r,x+r,y+r),fill=[(236,92,120),(250,190,60),(96,190,150),(120,130,240)][i%4])
    g.rounded_rectangle((1060,y0+170,1500,y0+350),24,fill=(30,24,60)); g.text((1280,y0+262),'MOON GUMS',font=F('anton',92),fill=(250,238,208),anchor='mm')
    g.rectangle((1536,y0,2047,y0+511),fill=(30,24,60))
    im.save(O+'snack.jpg',quality=95); return SW
atlas()
# ── cutouts: something to put your head through
def deep():
    W,H=1100,1500; S=2; im=Image.new('RGBA',(W*S,H*S),(0,0,0,0)); g=ImageDraw.Draw(im); s=lambda *a:tuple(v*S for v in a)
    # a couch in orbit, an astronaut on it; the helmet's empty
    g.rounded_rectangle(s(70,700,1030,1120),90*S,fill=(150,88,34)); g.rounded_rectangle(s(110,740,540,1010),46*S,fill=(186,114,48)); g.rounded_rectangle(s(560,740,990,1010),46*S,fill=(186,114,48))
    g.rounded_rectangle(s(20,860,190,1300),60*S,fill=(168,100,40)); g.rounded_rectangle(s(910,860,1080,1300),60*S,fill=(168,100,40)); g.rounded_rectangle(s(150,1000,950,1220),50*S,fill=(198,124,54)); g.rectangle(s(150,1190,950,1290),fill=(134,78,30))
    for x in(210,820): g.rectangle(s(x,1290,x+70,1500),fill=(60,38,24))
    g.rectangle(s(250,1400,850,1500),fill=(40,34,60)); g.rounded_rectangle(s(190,1380,910,1500),40*S,fill=(34,30,56))
    w=(238,234,226); d=(200,196,190); g.rounded_rectangle(s(370,600,730,1080),110*S,fill=w); g.rounded_rectangle(s(250,640,420,980),80*S,fill=w); g.rounded_rectangle(s(680,640,850,980),80*S,fill=w); g.ellipse(s(228,920,400,1060),fill=(196,60,40)); g.ellipse(s(700,920,872,1060),fill=(196,60,40))
    g.rounded_rectangle(s(380,1000,545,1400),70*S,fill=w); g.rounded_rectangle(s(560,1000,725,1400),70*S,fill=w); g.rounded_rectangle(s(340,1340,550,1440),46*S,fill=(196,60,40)); g.rounded_rectangle(s(560,1340,770,1440),46*S,fill=(196,60,40))
    g.rounded_rectangle(s(450,760,650,890),18*S,fill=d); 
    for i,c in enumerate(((200,50,40),(230,170,60),(70,140,110))): g.ellipse(s(476+i*54,790,512+i*54,826),fill=c)
    g.rectangle(s(476,846,624,862),fill=(90,88,86)); g.ellipse(s(296,176,804,684),fill=w); g.ellipse(s(330,210,770,650),fill=(226,170,84)); 
    f=F('gothic',150*S); g.text(s(550,1440),'DEEP SEAT',font=F('gothic',104*S),fill=(238,230,210),anchor='mm')
    hole=Image.new('L',im.size,255); ImageDraw.Draw(hole).ellipse(s(350,230,750,630),fill=0); im.putalpha(ImageChops.multiply(im.getchannel('A'),hole)); im=im.resize((W,H),Image.LANCZOS); im.save(O+'cut_deep.png'); return im
def lamp():
    W,H=1000,1500; S=2; im=Image.new('RGBA',(W*S,H*S),(0,0,0,0)); g=ImageDraw.Draw(im); s=lambda *a:tuple(v*S for v in a)
    # someone in striped pyjamas with a lampshade for a head: the face goes where the bulb would be
    g.polygon(s(300,60)+s(700,60)+s(880,560)+s(120,560),fill=(244,214,150)); 
    for i in range(9): t=i/8; g.line(s(300+400*t,60)+s(120+760*t,560),fill=(226,184,108),width=6*S)
    g.rectangle(s(290,40,710,84),fill=(176,120,44)); g.rectangle(s(108,540,892,590),fill=(176,120,44))
    g.rounded_rectangle(s(270,600,730,1080),100*S,fill=(70,96,140)); g.rounded_rectangle(s(150,640,320,1060),80*S,fill=(70,96,140)); g.rounded_rectangle(s(680,640,850,1060),80*S,fill=(70,96,140))
    g.rounded_rectangle(s(290,1000,490,1420),60*S,fill=(70,96,140)); g.rounded_rectangle(s(510,1000,710,1420),60*S,fill=(70,96,140))
    for y in range(640,1410,58): g.rectangle(s(150,y,850,y+14),fill=(150,176,210)) if 0 else None
    m=im.getchannel('A').copy(); st=Image.new('RGBA',im.size,(0,0,0,0)); q=ImageDraw.Draw(st)
    for x in range(160,850,46): q.rectangle(s(x,600,x+12,1420),fill=(214,222,236,255))
    a=ImageChops.multiply(st.getchannel('A'),m); lampbit=im.crop((0,0,W*S,598*S)); im.paste(st,(0,0),a); im.paste(lampbit,(0,0),lampbit); g=ImageDraw.Draw(im)
    for x in(150,680): g.ellipse(s(x+10,1010,x+160,1130),fill=(222,176,136))
    g.rounded_rectangle(s(250,1380,500,1470),44*S,fill=(150,40,44)); g.rounded_rectangle(s(500,1380,750,1470),44*S,fill=(150,40,44)); g.rectangle(s(200,1450,800,1500),fill=(30,24,22))
    g.rounded_rectangle(s(330,760,670,900),20*S,fill=(24,18,16)); g.text(s(500,830),'LAMP',font=F('gothic',130*S),fill=(250,206,120),anchor='mm')
    hole=Image.new('L',im.size,255); ImageDraw.Draw(hole).ellipse(s(300,130,700,530),fill=0); im.putalpha(ImageChops.multiply(im.getchannel('A'),hole)); im=im.resize((W,H),Image.LANCZOS); im.save(O+'cut_lamp.png'); return im
a,b=deep(),lamp(); c=Image.new('RGB',(2200,1500),(90,90,90)); c.paste(a,(0,0),a); c.paste(b,(1150,0),b); c.resize((1100,750)).save('/tmp/cut.jpg')
s=Image.new('RGB',(1500,900),(60,60,60)); 
x=y=0
for n in('s_wc','s_all','s_order','s_tick','s_pos','s_soda','tile_d'): i=Image.open(O+n+'.jpg'); i.thumbnail((480,280)); s.paste(i,(x,y)); x+=490; 
s2=Image.open(O+'snack.jpg').resize((600,600)); s.paste(s2,(0,290)); s.save('/tmp/signs.jpg')
