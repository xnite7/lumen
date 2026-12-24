# cloth, made from scratch: height first, then colour and bumps from it. all tile, all square, 1024
import numpy as np
from PIL import Image
from scipy import ndimage as nd
N=1024; yy,xx=np.mgrid[0:N,0:N]/N; R=np.random.default_rng(3)
def noise(s,seed,ax=None):
    g=np.random.default_rng(seed).standard_normal((N,N)); g=nd.gaussian_filter(g,s,mode='wrap'); return g/g.std()
def save(name,h,alb,rough,bump):
    h=h.astype(float); dx=(np.roll(h,-1,1)-np.roll(h,1,1))*bump; dy=(np.roll(h,-1,0)-np.roll(h,1,0))*bump; n=np.dstack([-dx,dy,np.ones_like(h)]); n/=np.linalg.norm(n,axis=2,keepdims=True)
    Image.fromarray((np.clip(n*.5+.5,0,1)*255).astype('u1')).save(f'tex/{name}_n.png')
    # one picture: brightness, shade between threads, roughness
    Image.fromarray((np.clip(np.dstack([alb,nd.gaussian_filter(h,2,mode='wrap')*0+np.clip(.35+.65*h/h.max(),0,1),rough*np.ones_like(h)]),0,1)*255).astype('u1')).save(f'tex/{name}_a.png')
def strand(px,py,ax,ay,bx,by,r):
    dx,dy=bx-ax,by-ay; L=np.hypot(dx,dy); t=np.clip(((px-ax)*dx+(py-ay)*dy)/L**2,0,1); cx,cy=px-ax-t*dx,py-ay-t*dy; d=np.hypot(cx,cy); s=(cx*dy-cy*dx)/L; return np.sqrt(np.clip(1-(d/r)**2,0,1)),t*L,s/r
def knit(name='knit',nx=11,ny=14):
    """thick, hand-made, hairy: every stitch pulled a bit differently, each strand twisted from three"""
    g=np.random.default_rng(21); X,Y=xx*nx,yy*ny; wx,wy=noise(26,31)*.055+noise(9,33)*.030,noise(26,32)*.055+noise(9,34)*.030; X=X+wx; Y=Y+wy; H=np.zeros((N,N)); F=np.zeros((N,N)); C=np.zeros((N,N)); tab=g.normal(0,1,(ny,nx,2,4))
    for ox in(-1,0,1):
        for oy in(-2,-1,0,1,2):
            fx,fy=np.floor(X)+ox,np.floor(Y)+oy; ix,iy=(fx%nx).astype(int),(fy%ny).astype(int)
            for k,sg in enumerate((-1,1)):
                q=tab[iy,ix,k]; r=.215+.022*q[...,0]; j=q[...,1]*.030; h,a,s=strand(X-fx,(Y-fy)*.78,.5+sg*.36+j,-.32+.03*q[...,2],.5+sg*.115+j*.5,.62,r); tw=(a*8.5+sg*s*1.15+q[...,3]*.3)*np.pi; ply=np.abs(np.cos(tw*1.0)); fib=.5+.5*np.sin((a*46+s*9*sg+q[...,3]*3)*2.); h2=h*(.74+.26*ply**.6)+(h>0)*(.035*fib+.10*(1-np.clip(a/.95,0,1))); m=h2>H; H=np.where(m,h2,H); F=np.where(m,fib,F); C=np.where(m,q[...,3]*(h>0),C)
    # loose hairs lying across it all
    hair=np.zeros((N,N))
    from PIL import ImageDraw
    im=Image.new('L',(N*2,N*2)); d=ImageDraw.Draw(im)
    for _ in range(2600):
        x,y,a=g.uniform(0,N*2),g.uniform(0,N*2),g.uniform(0,6.3); c=g.normal(0,.10); p=[(x,y)]
        for _ in range(int(g.uniform(5,13))): a+=c+g.normal(0,.12); x+=9*np.cos(a); y+=9*np.sin(a); p.append((x,y))
        for sx in(-2*N,0,2*N):
            for sy in(-2*N,0,2*N): d.line([(u+sx,v+sy) for u,v in p],fill=int(g.uniform(70,220)),width=1)
    hair=np.asarray(im.resize((N,N),3),float)/255; H=nd.gaussian_filter(H,.8,mode='wrap'); H=np.maximum(H,0)+.16*hair+.02*noise(1.0,5); alb=.17+.72*np.clip(H,0,1)**.85+.055*F*(H>.2)+.045*C+.16*hair+.05*noise(60,41)+.02*noise(1,6); save(name,H,np.clip(alb,0,1),.95,9.5); return H
def felt():
    h=np.zeros((N,N))
    for k in range(16):
        a=k*np.pi/16+.1; g=R.standard_normal((N,N)); f=np.fft.fft2(g); u=np.fft.fftfreq(N)[None]; v=np.fft.fftfreq(N)[:,None]; al=u*np.cos(a)+v*np.sin(a); ac=-u*np.sin(a)+v*np.cos(a); w=np.exp(-(al/.010)**2-(ac/.16)**2); q=np.real(np.fft.ifft2(f*w)); h=np.maximum(h,q/q.std()*(.85+.15*R.random()))
    h=(h-h.min())/(h.max()-h.min()); h=h+.10*noise(14,2)*.3; alb=.80+.30*(h-.5)+.018*noise(24,8); save('felt',h,alb,.96,3.2)
def cord(n=26):
    w=(xx*n)%1; h=np.sqrt(np.clip(1-((w-.5)/.44)**2,0,1)); h=h*(1+.05*noise(1.4,4))+.05*nd.gaussian_filter(np.random.default_rng(9).standard_normal((N,N)),(1,.6),mode='wrap')*3; alb=.50+.42*h+.03*noise(2,4); save('cord',h,alb,.88,9.0)
def denim(n=96):
    a=(xx*n+yy*n)%1; b=(xx*n-yy*n*2)%1; h=.6*np.sqrt(np.clip(1-((a-.5)/.42)**2,0,1))+.25*np.sin(b*2*np.pi)*.3; h+=.10*noise(1,1); slub=nd.gaussian_filter(np.random.default_rng(11).standard_normal((N,N)),(22,.8),mode='wrap'); slub/=slub.std(); alb=.62+.26*h+.075*slub+.03*noise(40,7); save('denim',h,alb,.85,3.0)
def cotton(n=120):
    u,v=xx*n,yy*n; o=(np.floor(u)+np.floor(v))%2; a=np.sin((u%1)*np.pi); b=np.sin((v%1)*np.pi); h=np.where(o>0,a*(.6+.4*b),b*(.6+.4*a)); alb=.84+.13*h+.02*noise(3,2); save('cotton',h,alb,.86,2.0)
def rib(n=30):
    w=(xx*n)%1; h=np.sqrt(np.clip(1-((w-.5)/.40)**2,0,1)); s=np.abs(((yy*70+np.abs(w-.5)*1.1)%1)-.5)*2; h=h*(.78+.22*np.sqrt(np.clip(1-s**2*.9,0,1))); h=nd.gaussian_filter(h,.8,mode='wrap'); save('rib',h,.58+.36*h,.92,7.0)
def ply():
    """wool wound from three. across is round the strand, up is along it"""
    g=np.random.default_rng(5); X=xx*3+yy*4+noise(30,51)*.035; f=X%1; s=(f-.5)*2; h=np.sqrt(np.clip(1-(s/1.04)**2,0,1)); fib=np.zeros((N,N))
    for k in range(5): fr=(9,13,17,23,31)[k]; ph=noise(36,60+k)*.9; fib+=np.sin((xx*3*fr*.34//1*0+ (f*fr*.55)+yy*(3+k)*2+ph)*2*np.pi)*(.5,.4,.35,.3,.25)[k]
    fib=fib/np.abs(fib).max(); from PIL import ImageDraw; im=Image.new('L',(N*2,N*2)); d=ImageDraw.Draw(im)
    for _ in range(900):
        x,y,a=g.uniform(0,2*N),g.uniform(0,2*N),np.pi/2+.55+g.normal(0,.5); c=g.normal(0,.08); p=[(x,y)]
        for _ in range(int(g.uniform(6,18))): a+=c+g.normal(0,.10); x+=14*np.cos(a); y+=14*np.sin(a); p.append((x,y))
        for sx in(-2*N,0,2*N):
            for sy in(-2*N,0,2*N): d.line([(u+sx,v+sy) for u,v in p],fill=int(g.uniform(80,230)),width=3)
    hair=np.asarray(im.resize((N,N),3),float)/255; H=h*(.86+.14*fib)+.14*hair; H=nd.gaussian_filter(H,1.6,mode='wrap'); save('ply',H,np.clip(.20+.66*np.clip(H,0,1)**1.3+.10*fib*h+.16*hair+.04*noise(80,71),0,1),.95,20.)
if __name__=='__main__':
    import sys
    if len(sys.argv)>1: [globals()[a]() for a in sys.argv[1:]]; sys.exit()
    knit(); felt(); cord(); denim(); cotton(); rib()
    W=Image.new('RGB',(6*330,330))
    for i,n in enumerate(['knit','felt','cord','denim','cotton','rib']): W.paste(Image.open(f'tex/{n}_a.png').split()[0].convert('RGB').resize((512,512),3).crop((0,0,326,326)),(i*330,0))
    W.save('out/fab.png')
