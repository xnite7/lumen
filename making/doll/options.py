# everything you can put on him, each on its own, so couch can mix them
import export as X; from export import *; import m3, extras, garment as G_, messy
from m1 import hang, lumps
extras.WOOL[:]=[1.9,6]
SEED=3
def sewn(name,fn,kind,legs=None):
    """cut it, hang it on the body, keep it"""
    def f():
        B=[lumps(p,SEED+i) for i,p in enumerate(body())]
        def h(me,k,ring,L,long):
            pin=[(i,1.) for i in ring]
            if kind=='legs': W,_=hang(me,B+[p for s in(-1,1) for p in shoe(s)],34,pin,bend=2.6)
            else:
                if long:   # cuffs hold on to the wrists
                    R=np.array([v.co[:] for v in me.vertices])
                    for r in L:
                        if abs(R[r][:,0].mean())>.3: pin+=[(i,.55) for i in r]
                W,_=hang(me,B+[solid(legs)],44,pin,bend=2.0)
            print(name,round(time.time()-T0),len(W),flush=True); return W
        G_.HANG=h; T=fn(); G_.HANG=None; return T
    return cached('opt_'+name+repr(G_.RES)+'v5',f)
def won(L): 
    for p in L: p.V=m3.wonk4(p.V,SEED)
    return L
def build():
    P=[]; add=lambda slot,opt,L,**need: P.append((slot,opt,need,[p for p in L if p.F]))
    B=[lumps(p,SEED+i) for i,p in enumerate(body())]
    tr=sewn('trousers',lambda:G_.pants(seed=1,loose=.020,anklez=.052,cuff=False),'legs'); sh=sewn('shorts',lambda:G_.pants(seed=2,loose=.028,anklez=.235,cuff=False),'legs')
    tee=sewn('tee',lambda:G_.tee(seed=1,loose=.024,to=.66,hemz=.425),'top',tr); jm=sewn('jumper',lambda:G_.tee(seed=7,loose=.026,long=True,ribhem=True,hemz=.462),'top',tr); st=sewn('shirt',lambda:G_.tee(seed=9,loose=.021,long=True,hemz=.405),'top',tr)
    V=np.concatenate([p.V for p in tr if p.part!='torso']); N=np.concatenate([vnorm(p.V,quads(p)) for p in tr if p.part!='torso']); kn=patch((.072,-.060,.265),(0.05,-1,0),(0,0,1),w=.054,h=.056,seed=4,V=V,Nn=N,part='legR')
    tr=tuck(tr,.585); sh=tuck(sh,.585,.13,.36)
    for T in(tee,jm,st):
        for p in T: m3.collar3(p)
    hem=min((p for p in tee if p.part=='torso'),key=lambda p:p.V[:,2].mean()); q=hem.V[np.argmin(hem.V[:,1]+abs(hem.V[:,0]-.07))]
    top=[('tee',tee+[dangle(q,3,.050,.0011,'thread2')]),('jumper',jm),('shirt',st+G_.buttons(5,.50,.84,cloth='button3',r=.0105))]
    skin=lambda f:[p for p in B if f(p)]
    add('','',skin(lambda p:p.part in('head','torso') or p.part[:4]=='hand')+seams()+m3.toplock()); add('','',skin(lambda p:p.part[:3]=='arm'),top=['tee']); add('','',skin(lambda p:p.part[:3]=='leg'),bottom=['shorts'])
    for k,T in top: add('top',k,T)
    add('bottom','trousers',tr+kn); add('bottom','shorts',sh); rs=shoe(1); [setattr(p,'cloth','shoe2') for p in rs if p.cloth=='shoe']; add('','',shoe(-1)+rs)
    f=m3.face(SEED); mo=m3.mmouth3(SEED); eyes_=f[:-len(mo)]
    add('eyes','buttons',eyes_)
    big=[]; [big:=big+button(th,ph,r,2,c,tilt=a,sag=s) for th,ph,r,c,a,s in((-.44,-.10,.0445,'button',.3,.04),(.45,-.13,.0430,'button2',1.2,.20))]; add('eyes','big',big)
    bd=[]; [bd:=bd+bead(th,ph,.0225) for th,ph in((-.40,-.13),(.41,-.15))]; add('eyes','beads',[setattr(p,'cloth','button') or p for p in bd])
    add('eyes','stitched',[setattr(p,'cloth','stitch') or p for p in cross(-.42,-.12,.030)+cross(.43,-.14,.028)])
    def line(pts,w=.0036): 
        P_=onhead(np.array(pts),.0016+.0018*np.abs(np.sin(np.linspace(-1,1,len(pts))*np.pi*2.6+1))); return tubeline(P_,w,8,'mouth','head')
    t=np.linspace(-1,1,29); g=np.random.default_rng(4); n=lambda a=.0035:(lambda c:c-np.linspace(c[0],c[-1],29))(np.cumsum(g.normal(0,a,29)))
    add('mouth','smile',mo); add('mouth','smirk',[line(np.stack([.07+t*.19,-.52+.07*t+.075*np.clip(t,0,1)**2+n()],1))]); add('mouth','flat',[line(np.stack([.01+t*.13,-.50+n(.005)],1))]); a=np.linspace(0,TAU,29); add('mouth','oh',[line(np.stack([.01+.055*np.cos(a),-.50+.105*np.sin(a)],1),.0040)])
    add('brows','soft',[setattr(p,'cloth','yarn2') or p for p in brows(-.6,'brow')]); add('brows','stern',[setattr(p,'cloth','yarn2') or p for p in brows(1.6,'brow')])
    for h in('mop','bob','curls','bun'):
        w=list(extras.WOOL); extras.WOOL[:]=[1.0,7] if h=='curls' else w   # (rings need to be round)
        add('hair',h,hair(h,SEED if h=='mop' else 4)); extras.WOOL[:]=w
    add('glasses','round',glasses()); add('tache','big',[setattr(p,'cloth','yarn2') or p for p in tache()]); add('hat','beanie',beanie()); add('hat','usher',pillbox())
    for _,_,_,L in P: won(L)
    return P
def worn2(P):
    out={}
    for slot,opt,_,L in P:
        if slot in('top','bottom'):
            for main in(('shirt',) if slot=='top' else ('trousers',)):
                M=[p for p in L if p.cloth==main]
                if M:
                    # the sewing helper expects both, so hand it one garment at a time
                    out.update(X.worn_(L,main))
    return out
def go(out=sys.argv[1] if len(sys.argv)>1 else '../extra/'):
    P=build(); print('pieces',sum(len(x[3]) for x in P),round(time.time()-T0),flush=True); get=lambda s,o:[p for a,b,_,L in P if a==s and b==o for p in L]; base=get('',''); shut(base)
    std=[p for a,b,n,L in P if a=='' and not n.get('bottom') for p in L]+get('top','tee')+get('bottom','trousers'); hide(std)
    legs=[p for a,b,n,L in P if n.get('bottom') for p in L]; hide(legs+get('bottom','shorts')+[p for p in base if p.cloth in('shoe','shoe2','sole')])
    def swap(slot,opt):
        o=[p for a,b,n,L in P if a=='' and not n.get('bottom') for p in L]
        for s,d in(('top','tee'),('bottom','trousers'),('eyes','buttons')): o+=get(s,opt if s==slot else d)
        if slot not in('top','bottom','eyes',''): o+=get(slot,opt)
        return o
    AO={}; done=set()
    for slot,opt,need,L in P:
        key=(slot,opt) if slot else ('','legs' if need.get('bottom') else '')
        if key in done: continue
        done.add(key); full=swap(slot,opt) if key!=('','legs') else legs+get('bottom','shorts')+base; mine=[p for a,b,n,Q in P if a==slot and b==opt and bool(n.get('bottom'))==(key==('','legs')) for p in Q]
        for p,a in zip(mine,ao2(full,mine)): AO[id(p)]=np.maximum(a,.55) if p.cloth in('trousers','shoe','shoe2') else a
        print(key,round(time.time()-T0),flush=True)
    WR_=worn2(P); blob=b''; man=[]
    for slot,opt,need,L in P:
        by={}
        for p in L: by.setdefault(p.cloth,[]).append(p)
        for c,PL in by.items():
            q=dict(V=[],N=[],U=[],B=[],W=[],L=[],F=[]); k=0
            for p in PL:
                if not p.F: continue
                u,F=tidy(p); N=vnorm(p.V,quads(p)); W=WR_[id(p)][0] if id(p) in WR_ else weights(p.V,p.part); o=np.argsort(-W,1)[:,:4]; w=np.take_along_axis(W,o,1); w/=w.sum(1)[:,None]; lo,sp=looseness(p); lo=WR_[id(p)][1] if id(p) in WR_ else lo; mo=np.zeros(len(p.V))
                if slot=='hair' and opt in('curls','bun'): lo=lo*.35
                if c=='mouth' and opt!='oh': mo=.5+.5*np.clip((p.V[:,0]-.006)/.040,-1,1)
                elif c=='mouth': mo=.5+.5*np.clip((p.V[:,0]-.002)/.040,-1,1)
                q['V'].append(p.V[u]); q['N'].append(N[u]); q['U'].append(p.UV[u]); q['B'].append(o[u]); q['W'].append(w[u]); q['L'].append(np.stack([AO[id(p)][u],np.broadcast_to(lo,len(p.V))[u],np.full(len(u),sp),mo[u]],1)); q['F'].append(F+k); k+=len(u)
            if not q['V']: continue
            V,N,U,Bn,W,Lo,F=[np.concatenate(q[x]) for x in('V','N','U','B','W','L','F')]
            yup=lambda a:np.stack([a[:,0],a[:,2],-a[:,1]],1); V,N=yup(V),yup(N); W8=np.round(W*255).astype(int); W8[:,0]+=255-W8.sum(1); man.append(dict(slot=slot,opt=opt,need=need,cloth=c,nv=len(V),ni=F.size,at=len(blob)))
            for a in(V.astype('f4'),np.c_[np.round(N*127),np.zeros(len(N))].astype('i1'),U.astype('f4'),Bn.astype('u1'),W8.astype('u1'),np.round(np.clip(Lo,0,1)*255).astype('u1'),F.astype('u4')): blob+=a.tobytes()
        print(slot,opt,need,sum(m['ni'] for m in man if m['slot']==slot and m['opt']==opt)//3)
    open(out+'doll_mesh','wb').write(blob); json.dump(dict(parts=man,bones=[[n,p,[o[0],o[2],-o[1]]] for n,p,o in BONES],head=[HC[0],HC[2],-HC[1]],headr=[HW,HH,HD]),open(out+'doll_info','w')); print('bytes',len(blob),'parts',len(man))
if __name__=='__main__': go()
