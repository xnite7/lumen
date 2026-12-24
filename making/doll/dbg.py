from m3 import *
B,P,T=make('you4',3,None,None,dict(seed=1,loose=.030,to=.66,hemz=.418),dict(seed=1,loose=.020,anklez=.052,cuff=False))
for n,X in(('body',B),('pants',P),('tee',T)):
    for p in X: print(n,p.part,p.cloth,len(p.V),p.V.min(0).round(3),p.V.max(0).round(3))
for z in np.arange(.44,.72,.02):
    r=[]
    for X in([p for p in B if p.part=='torso'],P,T):
        V=np.concatenate([p.V for p in X]); m=(abs(V[:,2]-z)<.01)&(V[:,1]<0)&(abs(V[:,0])<.05); r.append((round(-V[m][:,1].max(),3),round(-V[m][:,1].min(),3)) if m.any() else None)
    print(round(z,2),r)
