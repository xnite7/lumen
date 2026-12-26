# the arcade machine's marquee, and what the bake sees on its screen
from PIL import Image,ImageDraw,ImageFont,ImageFilter
import math,random
FD='/home/claude/cine2/assets/font/'; F=lambda n,s:ImageFont.truetype(FD+n,s)
CREAM=(244,232,206); RED=(150,26,22); DEEP=(74,12,12); GOLD=(236,178,74); INK=(38,16,12)
def kernel(d,x,y,r,s=1,rot=0,butter=True):
    """popped: a few fat lobes round a scrap of hull"""
    L=[(-.62,-.10,.50),(-.22,.56,.42),(.66,-.34,.40),(-.10,-.56,.66),(.46,.34,.62),(0,.02,.62)]
    q=[(x+r*(a*math.cos(rot)-b*math.sin(rot)),y+r*(a*math.sin(rot)+b*math.cos(rot)),r*c) for a,b,c in L]
    for a,b,c in q: d.ellipse((a-c-3*s,b-c-3*s,a+c+3*s,b+c+3*s),fill=INK)
    for a,b,c in q: d.ellipse((a-c,b-c,a+c,b+c),fill=CREAM)
    for a,b,c in q[2:5]: d.ellipse((a-c*.62,b-c*.70,a+c*.42,b+c*.34),fill=(255,250,236))
    hx,hy=x+r*(-.16*math.cos(rot)-.30*math.sin(rot)),y+r*(-.16*math.sin(rot)+.30*math.cos(rot)); d.ellipse((hx-r*.22,hy-r*.15,hx+r*.22,hy+r*.17),fill=(206,138,52))
def marquee():
    S=2; W,H=1240*S,420*S; im=Image.new('RGB',(W,H),RED); d=ImageDraw.Draw(im)
    for i in range(6):
        for side in(0,1):
            x=i*34*S*2; a=(x,0,x+34*S,H) if not side else (W-x-34*S,0,W-x,H); d.rectangle(a,fill=CREAM)
    d.rectangle((400*S-40*S,0,W-(400*S-40*S),H),fill=RED)
    d.rectangle((150*S,34*S,W-150*S,H-34*S),fill=RED); d.rectangle((150*S,34*S,W-150*S,H-34*S),outline=CREAM,width=8*S); d.rectangle((168*S,52*S,W-168*S,H-52*S),outline=GOLD,width=3*S)
    f=F('AlfaSlabOne-Regular.ttf',150*S); 
    for t,y in(('KERNEL',124*S),('PANIC',286*S)):
        w=d.textlength(t,font=f); x=W/2-w/2; d.text((x+7*S,y+7*S),t,font=f,fill=DEEP,anchor='lm'); d.text((x,y),t,font=f,fill=CREAM,anchor='lm')
    kernel(d,250*S,286*S,46*S,S,.3); kernel(d,W-250*S,286*S,46*S,S,-.4); 
    im.resize((1240,420),Image.LANCZOS).save('art/arc_top.jpg',quality=93)
def screen():
    # (the game draws its own; this is only for the light it throws)
    im=Image.new('RGB',(600,720),(40,12,14)); d=ImageDraw.Draw(im); d.rectangle((0,560,600,720),fill=(92,26,20)); d.text((300,240),'KERNEL',font=F('AlfaSlabOne-Regular.ttf',104),fill=CREAM,anchor='mm'); d.text((300,350),'PANIC',font=F('AlfaSlabOne-Regular.ttf',104),fill=GOLD,anchor='mm'); random.seed(3)
    for i in range(9): kernel(d,60+i*62,470+random.randint(-60,60),22,1,i)
    im.save('art/arcade.jpg',quality=93)
marquee(); screen()
