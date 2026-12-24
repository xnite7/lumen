# just the bun, made again and baked, put into what was packed before: bun_only.py OLD_MESH OLD_INFO OUTDIR
import sys; A=sys.argv[1:]; sys.argv=['x']; src=open('options.py').read(); exec(src[:src.index("def build():")])
B=[lumps(p,SEED+i) for i,p in enumerate(body())]; head=[p for p in B if p.part in('head','torso')]+m3.toplock(); f=m3.face(SEED); H=[p for p in hair('bun',4) if p.F]; won(head); won(f); won(H); print('made',len(H),round(time.time()-T0),flush=True)
full=head+f+H; AO={id(p):a for p,a in zip(H,ao2(full,H))}; print('shaded',round(time.time()-T0),flush=True)
old=open(A[0],'rb').read(); info=json.load(open(A[1])); parts=[m for m in info['parts'] if not(m['slot']=='hair' and m['opt']=='bun')]; blob=b''
for m in parts: n=m['nv']*36+m['ni']*4; d=old[m['at']:m['at']+n]; m['at']=len(blob); blob+=d
by={}
for p in H: by.setdefault(p.cloth,[]).append(p)
for c,PL in by.items():
    q=dict(V=[],N=[],U=[],B=[],W=[],L=[],F=[]); k=0
    for p in PL:
        u,F=tidy(p); N=vnorm(p.V,quads(p)); W=weights(p.V,p.part); o=np.argsort(-W,1)[:,:4]; w=np.take_along_axis(W,o,1); w/=w.sum(1)[:,None]; lo,sp=looseness(p); lo=lo*.22; mo=np.zeros(len(p.V))
        q['V'].append(p.V[u]); q['N'].append(N[u]); q['U'].append(p.UV[u]); q['B'].append(o[u]); q['W'].append(w[u]); q['L'].append(np.stack([AO[id(p)][u],np.broadcast_to(lo,len(p.V))[u],np.full(len(u),sp),mo[u]],1)); q['F'].append(F+k); k+=len(u)
    V,N,U,Bn,W,Lo,F=[np.concatenate(q[x]) for x in('V','N','U','B','W','L','F')]; yup=lambda a:np.stack([a[:,0],a[:,2],-a[:,1]],1); V,N=yup(V),yup(N); W8=np.round(W*255).astype(int); W8[:,0]+=255-W8.sum(1)
    parts.append(dict(slot='hair',opt='bun',need={},cloth=c,nv=len(V),ni=F.size,at=len(blob))); print(c,len(V),F.size//3)
    for a in(V.astype('f4'),np.c_[np.round(N*127),np.zeros(len(N))].astype('i1'),U.astype('f4'),Bn.astype('u1'),W8.astype('u1'),np.round(np.clip(Lo,0,1)*255).astype('u1'),F.astype('u4')): blob+=a.tobytes()
info['parts']=parts; open(A[2]+'doll_mesh','wb').write(blob); json.dump(info,open(A[2]+'doll_info','w')); print('bytes',len(blob),'parts',len(parts),round(time.time()-T0))
