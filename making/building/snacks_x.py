# the snacks, one of each, for holding: extra/snacks
import struct,math,sys,numpy as np
src=open('/home/claude/cine2/kit.py').read(); exec(src); A4='/home/claude/cine4/'; AR=A4+'art/'; exec(open(A4+'snacks.py').read())
out=b''; names=['nachos','hotdog','slush','soda','sweets','choc']
for k in names:
    s=SNACKS[k](); V=[Vector(v) for v in s.v]; FN=[]; 
    for f in s.f:
        n=Vector((0,0,0))
        for i in range(len(f)): a,b=V[f[i]],V[f[(i+1)%len(f)]]; n+=Vector(((a.y-b.y)*(a.z+b.z),(a.z-b.z)*(a.x+b.x),(a.x-b.x)*(a.y+b.y)))
        FN.append(n)
    # every piece faces outwards (some of the round ones were made inside out)
    par=list(range(len(V)))
    def root(i):
        while par[i]!=i: par[i]=par[par[i]]; i=par[i]
        return i
    for f in s.f:
        for q in f[1:]: par[root(q)]=root(f[0])
    vol={}; ar={}; flipped=0
    for j,f in enumerate(s.f):
        q=root(f[0]); vol[q]=vol.get(q,0); ar[q]=ar.get(q,0)+FN[j].length/2
        for i in range(1,len(f)-1): vol[q]+=V[f[0]].dot(V[f[i]].cross(V[f[i+1]]))/6
    for j,f in enumerate(s.f):
        q=root(f[0]); c=vol[q]/max(ar[q],1e-9)**1.5
        if c<-.02: s.f[j]=f[::-1]; s.u[j]=s.u[j][::-1]; FN[j]=-FN[j]; flipped+=1
    print(k,'flipped',flipped,'of',len(s.f))
    at={}
    for j,f in enumerate(s.f):
        for i in f: at.setdefault(i,[]).append(j)
    vs={}; O=[]; I=[]
    for j,(f,u) in enumerate(zip(s.f,s.u)):
        nj=FN[j]
        if nj.length<1e-12: continue
        nj=nj.normalized(); ix=[]
        for i,t in zip(f,u):
            n=Vector((0,0,0))
            for q in at[i]:
                if FN[q].length>1e-12 and FN[q].normalized().dot(nj)>.55: n+=FN[q]
            n=n.normalized() if n.length>1e-12 else nj; v=V[i]; key=(i,round(t[0],5),round(t[1],5),round(n.x,2),round(n.y,2),round(n.z,2))
            if key not in vs: vs[key]=len(O); O.append((v.x,v.z,-v.y,n.x,n.z,-n.y,t[0],t[1],s.p[i]))
            ix.append(vs[key])
        for i in range(1,len(ix)-1): I+=[ix[0],ix[i],ix[i+1]]
    a=np.array(O,'<f4'); print(k,len(O),len(I)//3,'y',a[:,1].min().round(3),a[:,1].max().round(3),'x',a[:,0].min().round(3),a[:,0].max().round(3),'z',a[:,2].min().round(3),a[:,2].max().round(3)); out+=struct.pack('<II',len(O),len(I))+a.tobytes()+np.array(I,'<u2').tobytes()
    if len(out)%4: out+=b'\0\0'
open('extra/snacks','wb').write(out)
from PIL import Image; Image.open(AR+'snack.jpg').convert('RGB').resize((1024,1024),Image.LANCZOS).save('extra/snack_sheet',format='JPEG',quality=90); print(len(out))
