from PIL import Image, ImageDraw, ImageFont
import random; random.seed(2)
F=lambda n,s:ImageFont.truetype(f'assets/font/{n}',s)
B=[('LOUD','DROPS','#b5191c','#f3d488','#1b1210','AlfaSlabOne-Regular.ttf'),('MOON','MINTS','#0d2f4a','#e9e2cf','#c9a24a','Chonburi-Regular.ttf'),('SOUR','MOB','#d6b21f','#17120f','#a51c1c','Anton-Regular.ttf'),('TOFFEE','BRICKS','#4a2312','#e0a848','#f1dfb4','Ultra-Regular.ttf'),('FIZZ','BOMBS','#0f5a3c','#f0dfae','#c8321f','BowlbyOne-Regular.ttf'),('CHERRY','LACES','#6e0f1c','#f2dcc0','#e0a848','Limelight-Regular.ttf'),('COLA','STICKS','#22140f','#d8361f','#f1dfb4','FrancoisOne-Regular.ttf'),('SALT','NUTS','#e7d8b2','#17305a','#b5191c','Rye-Regular.ttf')]
im=Image.new('RGB',(2048,1024)); d=ImageDraw.Draw(im)
def st(t,x0,y0,x1,y1,c,f):
    f=F(f,200); b=f.getbbox(t); L=Image.new('L',(b[2]-b[0],b[3]-b[1])); ImageDraw.Draw(L).text((-b[0],-b[1]),t,255,f); im.paste(c,(x0,y0),L.resize((x1-x0,y1-y0),3))
for i,(a,b,bg,fg,ac,f) in enumerate(B):
    x,y=(i%4)*512,(i//4)*512; d.rectangle([x,y,x+511,y+511],fill=bg); k=i%4
    if k==0:
        for j in range(16): d.pieslice([x-200,y-60,x+712,y+852],j*22.5,j*22.5+11,fill=ac if j%2 else bg)
        d.rounded_rectangle([x+40,y+60,x+472,y+330],26,fill=bg,outline=fg,width=9)
    if k==1: d.ellipse([x+130,y+330,x+382,y+582],fill=ac); d.rectangle([x,y,x+511,y+26],fill=ac)
    if k==2:
        for j in range(-6,12): d.polygon([(x+j*80,y+511),(x+j*80+40,y+511),(x+j*80+160,y+350),(x+j*80+120,y+350)],fill=ac)
        d.rectangle([x,y+340,x+511,y+352],fill=fg)
    if k==3:
        for j in range(5): d.rectangle([x,y+370+j*28,x+511,y+384+j*28],fill=ac)
    st(a,x+70,y+88,x+442,y+190,fg,f); st(b,x+70,y+206,x+442,y+306,fg,f); d.text((x+256,y+470),'net wt. a handful',fg,F('OldStandard-Bold.ttf',30),anchor='mm')
im.save('art/candy.jpg',quality=93)
w=Image.new('RGB',(1024,512),'#eadbb8'); d=ImageDraw.Draw(w)
for i in range(16): d.rectangle([i*64,0,i*64+31,511],fill='#9c1417')
for cx in(256,768): d.ellipse([cx-150,120,cx+150,400],fill='#eadbb8',outline='#9c1417',width=8); d.text((cx,235),'midnite',fill='#1d1210',font=F('Yellowtail-Regular.ttf',98),anchor='mm'); d.text((cx,320),'POPCORN',fill='#9c1417',font=F('Anton-Regular.ttf',50),anchor='mm')
w.save('art/bucket.jpg',quality=93)
