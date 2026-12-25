import cairocffi as ca, math, subprocess
from PIL import Image, ImageEnhance
import io,numpy as np
O='/home/claude/cine4/'; W,H=1280,540; F='/home/claude/lumen/desktop/assets/fonts/'
import cv2
from PIL import ImageFont, ImageDraw
f=lambda n,s:ImageFont.truetype(F+n,s)
def food(k,h):
    im=Image.open(O+f'out/m_{k}.png').convert('RGBA'); im=im.crop(im.getchannel('A').point(lambda v:255 if v>12 else 0).getbbox()); a=np.asarray(im).astype(float); c=a[...,:3]/255; c=np.clip(c*1.42,0,1)**.92; a=np.dstack([c*255,a[...,3]]).astype('u1'); im=Image.fromarray(a); s=h/im.height; return im.resize((round(im.width*s),h),Image.LANCZOS)
def page(cols,out):
    a=np.zeros((H,W,3),float); n=len(cols); yy,xx=np.mgrid[0:H,0:W]
    a[:]=np.array([16,12,10])
    for i,(k,h,t,s,p,g) in enumerate(cols):
        cx=W*(i+.5)/n; d=np.exp(-(((xx-cx)/(W/n*.42))**2+((yy-235)/190)**2)*1.3)[...,None]; a+=d*np.array(g)
    im=Image.fromarray(np.clip(a+np.random.default_rng(1).normal(0,.7,a.shape),0,255).astype('u1')); d=ImageDraw.Draw(im)
    for i,(k,h,t,s,p,g) in enumerate(cols):
        cx=W*(i+.5)/n; m=food(k,h); y=392-m.height; sh=Image.new('L',(W,H),0); ImageDraw.Draw(sh).ellipse([cx-m.width*.52,384,cx+m.width*.52,404],fill=190); sh=sh.filter(__import__('PIL.ImageFilter',fromlist=['x']).GaussianBlur(9)); im.paste((5,3,2),(0,0),sh); im.paste(m,(round(cx-m.width/2),y),m)
        d.text((cx,446),t,font=f('Inter-Bold.ttf',44),fill=(246,239,228),anchor='mm'); d.text((cx,492),s,font=f('Inter-Medium.ttf',27),fill=(168,156,141),anchor='mm')
    im.save(out,quality=95)
page([('corn',318,'Popcorn','Salty, sweet, or half and half',0,(58,30,14)),('nachos',208,'Nachos','Warm cheese, jalapeños',0,(52,34,10))],O+'art/menu0.jpg')
page([('hotdog',318,'Hot dog','Mustard on top',0,(58,34,12)),('choc',268,'Choc ice','From the chest at the end',0,(44,24,18)),('sweets',250,'Moon gums','They glow a bit',0,(22,22,52))],O+'art/menu1.jpg')
page([('soda',330,'Soda','Free refills, always',0,(58,16,14)),('slush',330,'Slush','Blue, red, or both',0,(14,28,62))],O+'art/menu2.jpg')
