from show import *; import garment as G_; from messy import *; import messy, sys, time
H='/home/claude/mlogo/Midnite M - black.png'
def make(name,seed,skinp,face,top,leg,extra=None):
    def f():
        t0=time.time(); B=[lumps(p,seed+i) for i,p in enumerate(body())]; hold={}
        def h(me,kind,ring,L,long):
            on=B if kind=='legs' else B+[solid(hold['legs'])]; pin=[(i,1.) for i in ring]
            if kind=='legs': W,_=hang(me,B+[p for s in(-1,1) for p in shoe(s)],34,pin,bend=2.6)
            else: W,_=hang(me,on,42,pin,bend=2.0)
            print(name,kind,round(time.time()-t0),'s',len(W),flush=True); return W
        G_.HANG=h; hold['legs']=G_.pants(**leg); T=G_.tee(**top); G_.HANG=None; return B,hold['legs'],T
    return cached(name+repr((seed,top,leg,G_.RES,'v1')),f)
def you(seed=3):
    B,P,T=make('you',seed,None,None,dict(seed=1,loose=.034,to=.70,hemz=.690,neckw=.002),dict(seed=1,loose=.020,anklez=.055,cuff=False))
    V=np.concatenate([p.V for p in P if p.part!='torso']); N=np.concatenate([vnorm(p.V,[f[:3] for f in p.F]) for p in P if p.part!='torso']); kn=patch((.098,-.075,.455),(0.05,-1,0),(0,0,1),seed=4,V=V,Nn=N,part='legR')
    L=B+[lumps(p,seed+40,.002) for p in ears()]+meyes(seed)+nose()+mmouth(seed)+mbrows(seed)+seams()+hair('mop',seed)+T+P+kn+shoe(-1)+shoe(1); hem=min((p for p in T if p.part=='torso'),key=lambda p:p.V[:,2].mean()); q=hem.V[np.argmin(hem.V[:,1]+abs(hem.V[:,0]-.05))]; L+=[dangle(q,3,.055,.0011,'thread2'),dangle(q+np.array([.012,0,0]),4,.030,.0011,'thread2')]
    L=[stretch(p) for p in L] if 0 else L
    for p in T: collar(p)
    for p in L: p.V=wonk(p.V,seed)
    return L,dress(skin=('knit','#c08a5c'),lid=('felt','#9c6a43'),yarn=('yarn','#4a2716'),button2=('gloss','#6b3a1e'),patch=('cord','#a8622c'),shirt=('cotton','#e6dac0',(H,.0,1.00,.20)),trousers=('denim','#38517a'))
def collar(p):
    'a neck that has been pulled over a big head too many times'
    V=p.V; k=np.exp(-np.clip(1.232-V[:,2],0,1)/.030)*(V[:,2]>1.12); fr=np.clip(-V[:,1]/.06,0,1); V[:,2]-=k*(.004+.022*fr); V[:,0]*=1+k*.10; V[:,1]*=1+k*.06
def fuzz(e,names,n=26000,ln=(.004,.011),r=.00016,seed=0):
    """stray fibres standing off the wool"""
    g=np.random.default_rng(seed)
    for o in list(e.children):
        if o.name.split('.')[0] not in names: continue
        me=o.data; me.calc_loop_triangles(); T_=np.empty(len(me.loop_triangles)*3,'i4'); me.loop_triangles.foreach_get('vertices',T_); T_=T_.reshape(-1,3); V=np.empty(len(me.vertices)*3); me.vertices.foreach_get('co',V); V=V.reshape(-1,3); a,b,c=V[T_[:,0]],V[T_[:,1]],V[T_[:,2]]; nn=np.cross(b-a,c-a); ar=np.linalg.norm(nn,axis=1); N_=int(n*names[o.name.split('.')[0]]); i=g.choice(len(T_),N_,p=ar/ar.sum()); u,v=g.random(N_),g.random(N_); m=u+v>1; u[m],v[m]=1-u[m],1-v[m]; P=a[i]+(b-a)[i]*u[:,None]+(c-a)[i]*v[:,None]; nn=nn[i]/ar[i][:,None]; d=nn*.75+g.normal(0,.75,(N_,3)); d/=np.linalg.norm(d,axis=1)[:,None]; l=g.uniform(*ln,N_)[:,None]*g.random((N_,1))**.5; k=g.normal(0,.5,(N_,3)); t=np.linspace(0,1,5); Q=P[:,None]+(d[:,None]*t[None,:,None]+k[:,None]*(t**2)[None,:,None])*l[:,None]; hc=bpy.data.hair_curves.new('fz'); hc.add_curves([5]*N_); hc.attributes['position'].data.foreach_set('vector',Q.astype('f4').ravel()); rr=hc.attributes.get('radius') or hc.attributes.new('radius','FLOAT','POINT'); rr.data.foreach_set('value',np.tile(r*np.array([1,.95,.8,.55,.2]),N_).astype('f4')); h=bpy.data.objects.new('fz',hc); bpy.context.collection.objects.link(h); h.parent=o.parent; base=o.active_material.node_tree.nodes; col=[x for x in base if x.type=='MIX'][0].inputs[6].default_value[:] if any(x.type=='MIX' for x in base) else base['Principled BSDF'].inputs['Base Color'].default_value[:]; mt=bpy.data.materials.new('fz'); mt.use_nodes=True; bs=mt.node_tree.nodes['Principled BSDF']; bs.inputs['Base Color'].default_value=tuple(min(1,c_*1.25+.02) for c_ in col[:3])+(1,); bs.inputs['Roughness'].default_value=.9; hc.materials.append(mt)
FZ=dict(skin=1.,shirt=.35,trim=.12,lid=.02,nose=.02,beanie=.5,beaniecuff=.2,yarn=.6,shoe=.1,trousers=.25,patch=.05)
if __name__=='__main__':
    S=stage(); w=sys.argv[1]; L,M=globals()[w](); e=put(L,M,(0,0,0),0); fuzz(e,FZ); shot(S,f'out/{w}_f.png',(-.75,-3.3,1.2),(0,0,.83),52,640,860); shot(S,f'out/{w}_c.png',(-.40,-1.5,1.42),(0,0,1.22),52,860,860); os.system(f'python3 pair.py out/{w}.jpg out/{w}_f.png out/{w}_c.png')
