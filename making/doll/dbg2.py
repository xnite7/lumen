from export import *
from collections import Counter,defaultdict
L,M=rest(); P=[p for p in L if p.cloth=='shirt']
for p in P: print(p.part,len(p.V),len(p.F))
V=np.concatenate([p.V for p in P]); F=[];k=0
for p in P: F.append(quads(p)+k); k+=len(p.V)
F=np.concatenate(F)
for dec in(4,3):
    _,u,inv=np.unique(np.round(V,dec),axis=0,return_index=True,return_inverse=True); inv=inv.ravel(); U=V[u]; G=inv[F]; c=Counter(tuple(sorted(e)) for f in G for e in((f[0],f[1]),(f[1],f[2]),(f[2],f[0])) if e[0]!=e[1]); nb=defaultdict(list)
    for (a,b),n in c.items():
        if n==1: nb[a].append(b); nb[b].append(a)
    seen=set()
    for a in list(nb):
        if a in seen: continue
        st=[a]; comp=[]; seen.add(a)
        while st:
            x=st.pop(); comp.append(x)
            for y in nb[x]:
                if y not in seen: seen.add(y); st.append(y)
        Q=U[comp]; print(dec,len(comp),Q.mean(0).round(3),(Q.max(0)-Q.min(0)).round(3))
