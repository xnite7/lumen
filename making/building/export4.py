import bpy, numpy as np, json, sys, os, pickle, io, math, glob
from PIL import Image
from scipy import ndimage as nd
D=sys.argv[1]; OUT='/home/claude/cine4/web/'; os.makedirs(OUT,exist_ok=True); A='/home/claude/cine2/'
bpy.ops.wm.open_mainfile(filepath=D+'baked.blend'); MI=pickle.load(open(D+'mi.pkl','rb'))
GL={}
for f in glob.glob(A+'assets/mdl/*/*.gltf'):
    j=json.load(open(f)); b=os.path.dirname(f)+'/'; T=lambda i:b+j['images'][j['textures'][i]['source']]['uri'].replace('%20',' ')
    for m in j.get('materials',[]):
        p=m.get('pbrMetallicRoughness',{}); g=lambda x:T(x['index']) if x else None
        GL[m['name']]=dict(d=g(p.get('baseColorTexture')),orm=g(p.get('metallicRoughnessTexture')),n=g(m.get('normalTexture')),tint=p.get('baseColorFactor',[1,1,1,1])[:3],alpha=m.get('alphaMode','OPAQUE'),ds=m.get('doubleSided',False),nstr=m.get('normalTexture',{}).get('scale',1) if m.get('normalTexture') else 1)
for k_ in list(GL):
    if k_.lower().startswith('armchair'): GL[k_]['tint']=[.60,.34,.20]
    if k_.startswith('throw_pillows'): GL[k_]['tint']=[1.,.80,.56]
if 'rug' in MI: MI['rug']['tint']=(.62,.52,.44)
if 'snack' in MI: MI['snack']['ds']=True
if 'brass' in MI: MI['brass']['rough']=MI['brass'].get('rough',1.)*1.75    # (brushed, not a mirror: a mirror shows how small the picture it's got of the room is)
bin_=bytearray(); tex={}; man=dict(tex=[],mats=[],mesh=[])
def put(b):
    while len(bin_)%8: bin_.append(0)
    o=len(bin_); bin_.extend(b); return [o,len(b)]
def addtex(p,mx,q=82,kind='c'):
    k=(p,mx)
    if k in tex: return tex[k]
    im=Image.open(p); im=im.convert('RGBA' if im.mode in('RGBA','LA','P') and kind=='a' else 'RGB'); 
    if max(im.size)>mx: s=mx/max(im.size); im=im.resize((max(1,round(im.width*s)),max(1,round(im.height*s))),Image.LANCZOS)
    b=io.BytesIO(); im.save(b,'WEBP',quality=q,method=6); tex[k]=len(man['tex']); man['tex'].append(put(b.getvalue())+[os.path.basename(p),im.size,kind]); return tex[k]
SZ={**{f'poster{i}':(64,0) for i in range(16)},**{f'ad{i}':(64,0) for i in range(4)},**{f'door{i}':(64,0) for i in range(1,5)},'fire':(64,0),'rug':(1024,512),'menu0':(1280,0),'menu1':(1280,0),'menu2':(1280,0),'tile':(1024,1024),'snack':(2048,0),'cut_deep':(1024,0),'cut_lamp':(1024,0),'rosewood':(2048,1024),'carpet':(2048,1024),'checker':(2048,512),'blackmarble':(1024,256),'jacquard':(1024,1024),'velvet':(1024,1024),'plaster':(512,512),'cherry':(1024,512),'leather':(512,512),'brass':(1024,512),'steel':(512,512),'gilt':(512,512),'candy':(2048,0),'bucket':(1024,0),'board':(64,0),'menu':(2048,0),'kiosk':(64,0),'street':(2048,0)}
mid={}
def material(name):
    n=name.split('.')[0]
    if n in mid: return mid[n]
    if n in MI:
        m=MI[n]; a,b=SZ.get(n,(1024,512)); e=dict(name=n,tint=m['tint'],metal=m['metal'],rough=m['rough'],nstr=m['nstr'],emit=m['emit'],ds=m['ds'],size=m['size'])
        if m['d']: e['d']=addtex(m['d'],a,88 if n in('snack','menu0','menu1','menu2','carpet') else 80)
        if m['n']: e['n']=addtex(m['n'],b,84,'n')
        if m['r']: e['r']=addtex(m['r'],512,78,'n')
    else:
        g=GL.get(name) or GL.get(n)
        if not g: print('no material',name); g=dict(d=None,orm=None,n=None,tint=[.5,.5,.5],alpha='OPAQUE',ds=False,nstr=1)
        e=dict(name=n,tint=g['tint'],metal=1 if g['orm'] else 0,rough=1,nstr=g['nstr'],emit=0,ds=g['ds'],alpha=g['alpha'],model=1); s=1024 if any(k in n for k in('Cash','proj','sofa')) else 512
        if g['d']: e['d']=addtex(g['d'],s,80,'a' if g['alpha']!='OPAQUE' else 'c')
        if g['n']: e['n']=addtex(g['n'],s,82,'n')
        if g['orm']: e['orm']=addtex(g['orm'],512,80,'n')
    mid[n]=len(man['mats']); man['mats'].append(e); return mid[n]
def rgbm(c,mx=16.):
    c=np.clip(c,0,mx); s=(c/mx)**(1/2.4); m=np.clip(np.ceil(s.max(1)*255)/255,1/255,1); return np.concatenate([np.round(s/m[:,None]*255),m[:,None]*255],1).astype('u1')
def dump(o,kind):
    me=o.data; me.calc_loop_triangles(); nl=len(me.loops); nv=len(me.vertices); co=np.empty(nv*3,'f4'); me.vertices.foreach_get('co',co); co=co.reshape(-1,3)
    lv=np.empty(nl,'i4'); me.loops.foreach_get('vertex_index',lv); no=np.empty(nl*3,'f4'); me.corner_normals.foreach_get('vector',no); no=no.reshape(-1,3); uv=np.empty(nl*2,'f4'); me.uv_layers['UV'].uv.foreach_get('vector',uv); uv=uv.reshape(-1,2)
    lt=len(me.loop_triangles); tl=np.empty(lt*3,'i4'); me.loop_triangles.foreach_get('loops',tl); tl=tl.reshape(-1,3); tm=np.empty(lt,'i4'); me.loop_triangles.foreach_get('material_index',tm); ex=None
    if kind=='flat': ex=np.empty(nl*2,'f4'); me.uv_layers['LM'].uv.foreach_get('vector',ex); ex=ex.reshape(-1,2)
    if kind=='vtx':
        c=np.empty(nv*4,'f4'); me.color_attributes['L'].data.foreach_get('color',c); c=c.reshape(-1,4)[:,:3]
        # corners buried in another piece come out black: borrow from their neighbours
        ed=np.empty(len(me.edges)*2,'i4'); me.edges.foreach_get('vertices',ed); ed=ed.reshape(-1,2); L=c.mean(1)
        for it in range(3):
            s=np.zeros((nv,3)); w=np.zeros(nv); np.add.at(s,ed[:,0],c[ed[:,1]]); np.add.at(s,ed[:,1],c[ed[:,0]]); np.add.at(w,ed[:,0],1); np.add.at(w,ed[:,1],1); avg=s/np.maximum(w,1)[:,None]; L=c.mean(1); bad=L<avg.mean(1)*.35; c=np.where(bad[:,None],avg*.8,c*.72+avg*.28 if it==0 else c)
        from scipy.sparse import coo_matrix; from scipy.sparse.csgraph import connected_components
        nc,lab=connected_components(coo_matrix((np.ones(len(ed)),(ed[:,0],ed[:,1])),shape=(nv,nv)),directed=False); L=c.mean(1); od=np.lexsort((L,lab)); cnt=np.bincount(lab,minlength=nc); st=np.concatenate([[0],np.cumsum(cnt)[:-1]]); hi=od[np.minimum(st+(cnt*.62).astype(int),st+cnt-1)]; ref=c[hi][lab]; c=np.maximum(c,ref*.33)
        ex=c[lv]
    cx=co[lv][tl].mean(1)[:,0]; cy_=co[lv][tl].mean(1)[:,1]; reg=(cx>5.55).astype(int); reg[(cx>5.6)&(cy_>8.93)]=3
    for s in range(len(me.materials)):
        for r in(0,1,3):
            T=tl[(tm==s)&(reg==r)]
            if not len(T): continue
            if me.materials[s].name.split('.')[0]=='rosewood' and r==0:         # the panelling stops where the firebox starts
                q_=co[lv][T].mean(1); T=T[~((q_[:,0]<-5.17)&(q_[:,1]>5.44)&(q_[:,1]<6.56)&(q_[:,2]>.05)&(q_[:,2]<.735))]
            if kind=='vtx' and r==3 and me.materials[s].name.split('.')[0]=='porcelain':
                # basins turned inside out: no light found them, so turn them back and light them from the ceiling
                T=T.copy(); dk=ex[T].mean((1,2))<.012; T[dk]=T[dk][:,::-1]; w=np.unique(T[dk]); no[w]=-no[w]; ex[w]=np.array([.46,.36,.27])*(.42+.58*np.clip(no[w][:,2:3]*.5+.5,0,1)); print('porcelain turned',int(dk.sum()),'of',len(T),'region',r)
            nm_=me.materials[s].name.split('.')[0]
            if kind=='vtx' and r==0 and nm_=='snack':
                # sausages (and straws) made inside out: no light found them. Turned back, and lit like what's round them
                # (the bottoms of the trays face the counter, and that's all there is of them: seen from inside, so lit from inside)
                q0=np.unique(T); dn=q0[(no[q0][:,2]<-.6)&(ex[q0].mean(1)<.12)]; up_=q0[ex[q0].mean(1)>.12]
                from scipy.spatial import cKDTree
                _,i_=cKDTree(co[lv[up_]]).query(co[lv[dn]],k=40); near_=ex[up_][i_]; flat_=no[dn][:,2]<-.97; ex[dn]=np.where(flat_[:,None],np.percentile(near_,85,axis=1)*.85,np.median(near_,1)*.62); print('tray bottoms',len(dn))
                T=T.copy(); cl=lab[lv[T[:,0]]]; dk=[]
                for c_ in np.unique(cl):
                    k_=cl==c_; Q=co[lv[T[k_]]].astype('f8'); m_=Q.reshape(-1,3).mean(0); q_=Q-m_; vol=np.einsum('ij,ij->i',q_[:,0],np.cross(q_[:,1],q_[:,2])).sum()/6
                    if vol<0 and ex[T[k_]].mean()<.035: dk.append(k_)
                if dk:
                    dk=np.any(dk,0); T[dk]=T[dk][:,::-1]; w=np.unique(T[dk]); ok=np.unique(T[~dk]); ok=ok[ex[ok].mean(1)>.03]; no[w]=-no[w]
                    from scipy.spatial import cKDTree
                    d_,i_=cKDTree(co[lv[ok]]).query(co[lv[w]],k=60); near=np.median(ex[ok][i_],1); ex[w]=np.maximum(near,[.10,.070,.045])*(.55+.55*np.clip(no[w][:,2:3],-.6,1)); print('snacks turned',int(dk.sum()),'of',len(T))
            if kind=='vtx' and nm_ in('slushb','slushr'):
                w=np.unique(T); L_=ex[w].mean(1); top=ex[w][L_>=np.percentile(L_,70)].mean(0); ex[w]=np.maximum(ex[w],top*(.80+.20*np.clip(no[w][:,2:3],-1,1))); print(nm_,'lit',top)
            u,inv=np.unique(T.ravel(),return_inverse=True); P=co[lv[u]]; N=no[u]; UV=uv[u].copy(); E=ex[u] if ex is not None else None
            key=np.concatenate([np.round(P*4000),np.round(N*60),np.round(UV*4000)]+([np.round(E*(8000 if kind=='flat' else 200))] if E is not None else []),1).astype('i8'); _,f,inv2=np.unique(key,axis=0,return_index=True,return_inverse=True); inv2=inv2.ravel(); I=inv2[inv]; P,N,UV=P[f],N[f],UV[f]; E=E[f] if E is not None else None
            if kind=='vtx' and nm_ in('slushb','slushr'):
                # (its corners were lost on the way: made again, a box with round edges)
                lo_,hi_=P.min(0),P.max(0); R_=.045; K=11; g_=np.linspace(-1,1,K); ps,ii=[],[]
                for ax in range(3):
                    for sg in(-1,1):
                        A_,B_=np.meshgrid(g_,g_,indexing='ij'); q_=np.zeros((K*K,3)); q_[:,ax]=sg; q_[:,(ax+1)%3]=A_.ravel(); q_[:,(ax+2)%3]=B_.ravel(); b0=len(ps)*K*K; ps.append(q_)
                        for a0 in range(K-1):
                            for b1 in range(K-1): v0=b0+a0*K+b1; c4=(v0,v0+K,v0+K+1,v0+1); c4=c4 if sg>0 else c4[::-1]; ii+=[c4[0],c4[1],c4[2],c4[0],c4[2],c4[3]]
                q_=np.concatenate(ps); half=(hi_-lo_)/2; mid_=(hi_+lo_)/2; q_=np.sign(q_)*np.abs(q_)**.55*half; inn=np.clip(q_,-(half-R_),half-R_); d_=q_-inn; l_=np.linalg.norm(d_,axis=1,keepdims=True); N=(d_/np.maximum(l_,1e-9)).astype('f4'); flat_=l_[:,0]<1e-6
                P=(mid_+inn+N*R_).astype('f4'); UV=np.zeros((len(P),2),'f4'); E=(top*(.80+.20*N[:,2:3])).astype('f4'); I=np.array(ii); print(nm_,'made again',len(P),'flat',int(flat_.sum()))
            P=np.stack([P[:,0],P[:,2],-P[:,1]],1); N=np.stack([N[:,0],N[:,2],-N[:,1]],1); lo,hi=P.min(0),P.max(0); q=np.round((P-lo)/np.maximum(hi-lo,1e-6)*65535).astype('u2'); q=np.concatenate([q,np.zeros((len(q),1),'u2')],1); n8=np.concatenate([np.round(N*127),np.zeros((len(N),1))],1).astype('i1')
            m=dict(m=material(me.materials[s].name),r=r,k=kind,nv=len(P),lo=lo.tolist(),hi=hi.tolist(),p=put(q.tobytes())[0],n=put(n8.tobytes())[0],u=put(UV.astype('f4').tobytes())[0],i=put(I.astype('u4' if len(P)>65535 else 'u2').tobytes())[0],ni=len(I),w=len(P)>65535)
            if kind=='flat': m['l']=put(np.round(np.clip(E,0,1)*65535).astype('u2').tobytes())[0]
            if kind=='vtx': m['c']=put(rgbm(E).tobytes())[0]
            man['mesh'].append(m)
def braces():
    # what holds the cutouts up belongs behind them
    me=bpy.data.objects['VTX'].data; nv=len(me.vertices); co=np.empty(nv*3,'f4'); me.vertices.foreach_get('co',co); co=co.reshape(-1,3); ed=np.empty(len(me.edges)*2,'i4'); me.edges.foreach_get('vertices',ed); ed=ed.reshape(-1,2)
    from scipy.sparse import coo_matrix; from scipy.sparse.csgraph import connected_components
    for x,y,a in((-4.35,8.55,math.radians(52)),(13.35,5.97,math.pi)):
        i=np.where((abs(co[:,0]-x)<.45)&(abs(co[:,1]-y)<.45)&(co[:,2]<.66))[0]; m=-np.ones(nv,'i8'); m[i]=np.arange(len(i)); e=ed[(m[ed[:,0]]>=0)&(m[ed[:,1]]>=0)]; nc,lab=connected_components(coo_matrix((np.ones(len(e)),(m[e[:,0]],m[e[:,1]])),shape=(len(i),len(i))),directed=False); u=np.array([math.cos(a),math.sin(a)]); b=np.array([-math.sin(a),math.cos(a)]); p=(co[i,:2]-[x,y])@np.stack([u,b],1); n=0
        for c in range(nc):
            q=lab==c
            if np.ptp(p[q,0])<.03 and q.sum()>=8 and abs(abs(p[q,0].mean())-.22)<.02: co[i[q],:2]+=b*.055; n+=1
        print('braces moved',n)
    me.vertices.foreach_set('co',co.ravel()); me.update()
def thin(o,want):
    # the scanned plants are far finer than anyone will ever see: fewer corners, same light
    import bmesh
    me=o.data; ix={i:want[m.name.split('.')[0]] for i,m in enumerate(me.materials) if m and m.name.split('.')[0] in want}; out=[]
    for i,k in ix.items():
        c=bpy.data.objects.new('thin%d'%i,me.copy()); bpy.context.scene.collection.objects.link(c); bm=bmesh.new(); bm.from_mesh(c.data); bmesh.ops.delete(bm,geom=[f for f in bm.faces if f.material_index!=i],context='FACES'); bmesh.ops.remove_doubles(bm,verts=bm.verts,dist=1e-5) if k<.2 else None; bm.to_mesh(c.data); bm.free(); a=len(c.data.polygons)
        m=c.modifiers.new('d','DECIMATE'); m.ratio=k; bpy.context.view_layer.update(); n=bpy.data.meshes.new_from_object(c.evaluated_get(bpy.context.evaluated_depsgraph_get())); c.modifiers.clear(); c.data=n; print('thin',me.materials[i].name,a,len(n.polygons)); out.append(c)
    bm=bmesh.new(); bm.from_mesh(me); bmesh.ops.delete(bm,geom=[f for f in bm.faces if f.material_index in ix],context='FACES'); bm.to_mesh(me); bm.free(); return out
THIN=thin(bpy.data.objects['VTX'],{'potted_plant_01_leaves':.34,'potted_plant_01_pot':.10,'potted_plant_02_pot':.22,'korean_fire_extinguisher_01_body':.3})
def off_the_wall():
    # the wide screen over the sofa hangs across a pillar: out in front of it, not behind
    for ob in('FLAT','VTX','PLAIN'):
        me=bpy.data.objects[ob].data; nv=len(me.vertices); co=np.empty(nv*3,'f4'); me.vertices.foreach_get('co',co); co=co.reshape(-1,3)
        near=(co[:,0]>5.0)&(co[:,0]<5.41)&(co[:,1]>2.25)&(co[:,1]<2.75)
        if near.any(): print('pillar',ob,round(float(5.4-co[near&(co[:,2]>2.8),0].min()),3) if (near&(co[:,2]>2.8)).any() else None)
        rose={k for k,m in enumerate(me.materials) if m and m.name.startswith('rosewood')}; keep=np.zeros(nv,bool)
        for f in me.polygons:
            if f.material_index in rose: keep[list(f.vertices)]=True
        q=~keep&(co[:,0]>5.4-.078)&(co[:,0]<5.4-.020)&(co[:,1]>1.34)&(co[:,1]<3.66)&(co[:,2]>1.345)&(co[:,2]<2.715)
        co[q,0]-=.062; print('out',ob,int(q.sum()))
        me.vertices.foreach_set('co',co.ravel()); me.update()
off_the_wall(); braces(); dump(bpy.data.objects['FLAT'],'flat'); dump(bpy.data.objects['VTX'],'vtx'); dump(bpy.data.objects['PLAIN'],'plain')
for o_ in THIN: dump(o_,'vtx')
lm=np.load(D+'lm.npy')[::-1]; h=lm.shape[0]
cov=lm.max(2)>0
def oidn_(a):
    import ctypes,glob as G; [ctypes.CDLL(p,mode=ctypes.RTLD_GLOBAL) for p in G.glob('/usr/local/lib/libtbb.so.12')[:1]]; import oidn
    a=np.ascontiguousarray(a.astype('f4')); d=oidn.NewDevice(); oidn.CommitDevice(d); f=oidn.NewFilter(d,'RTLightmap'); r=np.zeros_like(a); oidn.SetSharedFilterImage(f,'color',a,oidn.FORMAT_FLOAT3,a.shape[1],a.shape[0]); oidn.SetSharedFilterImage(f,'output',r,oidn.FORMAT_FLOAT3,a.shape[1],a.shape[0]); oidn.CommitFilter(f); oidn.ExecuteFilter(f); print('oidn',oidn.GetDeviceError(d) if hasattr(oidn,'GetDeviceError') else ''); return r
# gaps between pieces: spread the nearest light into them, so edges don't bleed dark
idx=nd.distance_transform_edt(~cov,return_distances=False,return_indices=True); lm=lm[idx[0],idx[1]]
try: r=oidn_(lm); assert r.max()>0; lm=r
except Exception as e: print('no oidn:',repr(e)); lm=np.dstack([nd.gaussian_filter(lm[...,i],1.4) for i in range(3)])
print('light',np.percentile(lm[cov],[5,50,95,99.5]))
MX=16.; s=(np.clip(lm,0,MX)/MX)**(1/2.4); s=s+(np.random.default_rng(1).random(s.shape)-.5)/255; b=io.BytesIO(); Image.fromarray((np.clip(s,0,1)*255+.5).astype('u1')).save(b,'WEBP',quality=94,method=6); man['lm']=put(b.getvalue())
K=json.load(open(D+'kern.json')); KG=[]
for k in range(5):
    me=bpy.data.meshes[f'kern{k}']; me.calc_loop_triangles(); co=np.array([v.co for v in me.vertices],'f4'); no=np.array([v.normal for v in me.vertices],'f4'); I=np.array([t.vertices for t in me.loop_triangles],'u2'); KG.append([len(co),put(co.tobytes())[0],put(no.tobytes())[0],I.size,put(I.tobytes())[0]])
man['kern']=dict(geo=KG,inst=K)
man['size']=len(bin_)
open(OUT+'room.bin','wb').write(bin_); json.dump(man,open(OUT+'room.json','w'),separators=(',',':'))
print('bin',len(bin_)/1e6,'tex',sum(t[1] for t in man['tex'])/1e6,len(man['tex']),'mesh',len(man['mesh']),'verts',sum(m['nv'] for m in man['mesh']),'tris',sum(m['ni'] for m in man['mesh'])/3)
for t in sorted(man['tex'],key=lambda t:-t[1])[:14]: print(t[1]//1000,t[2],t[3])
