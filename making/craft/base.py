import sys; sys.argv=['x','top']; import paint as Q; from paint import *
b=Q.base.copy(); R=np.random.default_rng(12)
d=np.hypot(xx-P(1.55,0)[0],yy-P(0,.93)[1])+4*np.sin(np.arctan2(yy-P(0,.93)[1],xx-P(1.55,0)[0])*3); b*=(1-.10*np.exp(-((d-118)/5)**2)-.035*(d<118))[...,None]
for _ in range(9): x,y,r=R.uniform(0,W),R.uniform(0,H),R.uniform(24,70); b*=(1-.05*np.exp(-(((xx-x)**2+(yy-y)**2)/r**2)**2))[...,None]
Image.fromarray(np.clip(b,0,255).astype('u1')).save('tex/card_base.png')
# bits of paper with writing on
def note(n,w,h,t,col,ink,sz,rot=0,seed=0,dy=0):
    g=np.random.default_rng(seed); a=np.array(col,'f4')[None,None]*(1+.02*nd.gaussian_filter(g.standard_normal((h,w)),6)[...,None]*8+.012*g.standard_normal((h,w))[...,None]); l=Image.new('L',(w,h),0); dd=ImageDraw.Draw(l); lines=t.split('|')
    for i,q in enumerate(lines): f=F(sz); bb=f.getbbox(q); dd.text(((w-(bb[2]-bb[0]))/2-bb[0],h/2+dy+(i-(len(lines)-1)/2)*sz*.86-(bb[3]+bb[1])/2),q,font=f,fill=255,stroke_width=max(1,sz//50))
    l=l.rotate(rot,3).filter(ImageFilter.GaussianBlur(.8)); m=np.asarray(l,'f4')/255*np.clip(.94+.06*nd.gaussian_filter(g.standard_normal((h,w)),1)*4,0,1); a=a*(1-m[...,None])+np.array(ink,'f4')*m[...,None]; Image.fromarray(np.clip(a,0,255).astype('u1')).save(f'tex/{n}.png')
note('on',420,400,"he's got|it on",(238,232,214),(34,40,92),96,4,1,84); note('left',400,400,"left|foot",(238,232,214),(34,40,92),108,3,4,84); note('right',400,400,"right|foot",(232,224,200),(34,40,92),108,-3,5,84)
for i in range(3): note(f'paper{i}',340,400,"",[(240,234,217),(232,223,199),(243,240,230)][i],(0,0,0),20,0,20+i)
