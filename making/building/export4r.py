import sys
D=sys.argv[1]; src=open('/home/claude/cine4/export4.py').read()
# the same packing tools as the lobby, up to where it starts writing the lobby out
i=src.index("dump(bpy.data.objects['FLAT'],'flat')"); exec(src[:i])
lob=json.load(open('/home/claude/cine4/pub/room.json')); LT={t[2]:k for k,t in enumerate(lob['tex'])}; NL=len(lob['tex']); _add=addtex; new=[]
for k_ in('poster2','poster5'): MI[k_]['d']='/home/claude/cine4/art/old'+k_[-1]+'.jpg'          # they said the old name
def addtex(p,mx,q=82,kind='c'):
    b=os.path.basename(p)
    if b in LT and not b.startswith('poster'): return LT[b]
    if b in [n[1] for n in new]: return NL+[n[1] for n in new].index(b)
    k=_add(p,mx,q,kind); new.append((k,b)); return NL+len(new)-1
SZ.update({'poster2':(1024,0),'poster5':(1024,0),'carpet2':(2048,1024),'seatvelvet':(1024,1024)}); 
def enc(v,mx=16.): return np.round((np.clip(v,0,mx)/mx)**(1/2.4)*255).astype('u1')
def geo(me,sel=None):
    me.calc_loop_triangles(); nl=len(me.loops); nv=len(me.vertices); co=np.empty(nv*3,'f4'); me.vertices.foreach_get('co',co); co=co.reshape(-1,3); lv=np.empty(nl,'i4'); me.loops.foreach_get('vertex_index',lv); no=np.empty(nl*3,'f4'); me.corner_normals.foreach_get('vector',no); uv=np.empty(nl*2,'f4'); me.uv_layers[0].uv.foreach_get('vector',uv); lt=len(me.loop_triangles); tl=np.empty(lt*3,'i4'); me.loop_triangles.foreach_get('loops',tl); tm=np.empty(lt,'i4'); me.loop_triangles.foreach_get('material_index',tm); return co,lv,no.reshape(-1,3),uv.reshape(-1,2),tl.reshape(-1,3),tm
def col(me,n): c=np.empty(len(me.vertices)*4,'f4'); me.color_attributes[n].data.foreach_get('color',c); return c.reshape(-1,4)[:,:3].astype(float)
def clean(me,c):
    from scipy.sparse import coo_matrix; from scipy.sparse.csgraph import connected_components
    nv=len(me.vertices); ed=np.empty(len(me.edges)*2,'i4'); me.edges.foreach_get('vertices',ed); ed=ed.reshape(-1,2)
    for it in range(3):
        s=np.zeros((nv,3)); w=np.zeros(nv); np.add.at(s,ed[:,0],c[ed[:,1]]); np.add.at(s,ed[:,1],c[ed[:,0]]); np.add.at(w,ed[:,0],1); np.add.at(w,ed[:,1],1); avg=s/np.maximum(w,1)[:,None]; L=c.mean(1); bad=L<avg.mean(1)*.35; c=np.where(bad[:,None],avg*.8,c*.7+avg*.3 if it==0 else c)
    nc,lab=connected_components(coo_matrix((np.ones(len(ed)),(ed[:,0],ed[:,1])),shape=(nv,nv)),directed=False); L=c.mean(1); od=np.lexsort((L,lab)); cnt=np.bincount(lab,minlength=nc); st=np.concatenate([[0],np.cumsum(cnt)[:-1]]); hi=od[np.minimum(st+(cnt*.62).astype(int),st+cnt-1)]; return np.maximum(c,c[hi][lab]*.30)
def emit(P,N,UV,I,ex,m):
    key=np.concatenate([np.round(P*4000),np.round(N*60),np.round(UV*4000)]+[np.round(np.asarray(e,float)) for e in ex.values()],1).astype('i8'); _,f,inv=np.unique(key,axis=0,return_index=True,return_inverse=True); I=inv.ravel()[I]; P,N,UV=P[f],N[f],UV[f]
    P=np.stack([P[:,0],P[:,2],-P[:,1]],1); N=np.stack([N[:,0],N[:,2],-N[:,1]],1); lo,hi=P.min(0),P.max(0); q=np.round((P-lo)/np.maximum(hi-lo,1e-6)*65535).astype('u2'); q=np.concatenate([q,np.zeros((len(q),1),'u2')],1); n8=np.concatenate([np.round(N*127),np.zeros((len(N),1))],1).astype('i1')
    m.update(nv=len(P),lo=lo.tolist(),hi=hi.tolist(),p=put(q.tobytes())[0],n=put(n8.tobytes())[0],u=put(UV.astype('f4').tobytes())[0],i=put(I.astype('u4' if len(P)>65535 else 'u2').tobytes())[0],ni=len(I),w=len(P)>65535)
    for k,e in ex.items(): m[k]=put(np.ascontiguousarray(e[f]).tobytes())[0]
    return m
def frame_smooth(o):
    # the pale band round the picture: long and even, so its light is too
    me=o.data; nv=len(me.vertices); co=np.empty(nv*3,'f4'); me.vertices.foreach_get('co',co); co=co.reshape(-1,3); ed=np.empty(len(me.edges)*2,'i4'); me.edges.foreach_get('vertices',ed); ed=ed.reshape(-1,2)
    k=(co[:,1]>1.28)&(co[:,1]<1.50)&(co[:,2]>.29)&(abs(co[:,0])<3.62)&((abs(co[:,0])>3.27)|(co[:,2]>3.52)); e=ed[k[ed[:,0]]&k[ed[:,1]]]
    for q in 'HBDS':
        c=np.empty(nv*4,'f4'); at=me.color_attributes['L'+q].data; at.foreach_get('color',c); c=c.reshape(-1,4)
        for _ in range(40):
            s=c[:,:3].copy(); w=np.ones(nv); np.add.at(s,e[:,0],c[e[:,1],:3]); np.add.at(s,e[:,1],c[e[:,0],:3]); np.add.at(w,e[:,0],1); np.add.at(w,e[:,1],1); c[k,:3]=(s/w[:,None])[k]
        at.foreach_set('color',c.ravel())
    print('smoothed',int(k.sum()))
def dump2(o,kind):
    me=o.data; co,lv,no,uv,tl,tm=geo(me); X={}
    if kind=='flat': l=np.empty(len(me.loops)*2,'f4'); me.uv_layers['LM'].uv.foreach_get('vector',l); X['l']=np.round(np.clip(l.reshape(-1,2),0,1)*65535).astype('u2')
    if kind=='vtx':
        C={k:clean(me,col(me,'L'+k)) for k in 'HBDS'}; X['c']=rgbm(C['H'])[lv]; X['s']=rgbm(C['S'])[lv]; z=np.zeros(len(me.vertices)); X['b']=np.stack([enc(C['B'].mean(1)),enc(C['D'].mean(1)),z,z],1).astype('u1')[lv]
    for s in range(len(me.materials)):
        T=tl[tm==s]
        if len(T): u,inv=np.unique(T.ravel(),return_inverse=True); man['mesh'].append(emit(co[lv[u]],no[u],uv[u],inv,{k:v[u] for k,v in X.items()},dict(m=material(me.materials[s].name),k=kind)))
def oidn2(lm):
    import ctypes; ctypes.CDLL('/usr/local/lib/libtbb.so.12',mode=ctypes.RTLD_GLOBAL); import oidn
    cov=lm.max(2)>0; idx=nd.distance_transform_edt(~cov,return_distances=False,return_indices=True); a=np.ascontiguousarray(lm[idx[0],idx[1]].astype('f4')); d=oidn.NewDevice(); oidn.CommitDevice(d); f=oidn.NewFilter(d,'RTLightmap'); r=np.zeros_like(a); oidn.SetSharedFilterImage(f,'color',a,oidn.FORMAT_FLOAT3,a.shape[1],a.shape[0]); oidn.SetSharedFilterImage(f,'output',r,oidn.FORMAT_FLOAT3,a.shape[1],a.shape[0]); oidn.CommitFilter(f); oidn.ExecuteFilter(f); return r
man['seat']={}
for k in('SBACK','SPAN','SSIDE'):
    me=bpy.data.objects[k].data; co,lv,no,uv,tl,tm=geo(me); ao=np.clip(col(me,'AO').mean(1),0,1); L=[]
    for s in range(len(me.materials)):
        T=tl[tm==s]
        if len(T): u,inv=np.unique(T.ravel(),return_inverse=True); a=np.round(ao*255).astype('u1'); L.append(emit(co[lv[u]],no[u],uv[u],inv,{'a':np.stack([a]*4,1)[lv[u]]},dict(m=material(me.materials[s].name),k='seat')))
    man['seat'][k]=L
frame_smooth(bpy.data.objects['VTX']); dump2(bpy.data.objects['FLAT'],'flat'); dump2(bpy.data.objects['VTX'],'vtx'); dump2(bpy.data.objects['PLAIN'],'plain'); dump2(bpy.data.objects['SCREEN'],'plain')
pr=bpy.data.objects['PROBE'].data; PRB={k:col(pr,'L'+k).reshape(-1,6,4,3).mean(2) for k in 'HBDS'}; man['probe']={k:np.round(v if k in 'HS' else v.mean(2),4).tolist() for k,v in PRB.items()}   # faces: +x -x +y -y +z -z (blender)
for e_ in man['mats']:
    if e_['name'].startswith('poster'): e_['name']='old'+e_['name'][6:]        # paper, not a screen
man['info']=json.load(open(D+'info.json'))
LM={k:oidn2(np.load(D+f'lm_{k}.npy')[::-1]) for k in 'HBDS'}; rg=np.random.default_rng(1)
def sv(a): s=(np.clip(a,0,16)/16)**(1/2.4); s=s+(rg.random(s.shape)-.5)/255; b=io.BytesIO(); Image.fromarray((np.clip(s,0,1)*255+.5).astype('u1')).save(b,'WEBP',quality=93,method=6); return b.getvalue()
PIC=[(b,bytes(bin_[man['tex'][k][0]:man['tex'][k][0]+man['tex'][k][1]]),man['tex'][k][4]) for k,b in new]
bd=np.dstack([LM['B'].mean(2),LM['D'].mean(2),LM['D'].mean(2)]); PIC+=[('light-house',sv(LM['H']),'n'),('light-stage',sv(bd),'n'),('light-screen',sv(LM['S']),'n')]
import base64; open('/home/claude/cine4/pub/pictures-room.json','w').write('[\n'+',\n'.join(json.dumps({'name':n,'kind':k,'src':'data:image/webp;base64,'+base64.b64encode(b).decode()}) for n,b,k in PIC)+'\n]\n')
# leave the pictures out of the shapes
ts=sorted((t[0],t[0]+t[1]) for t in man['tex']); out=bytearray(); mp=[]; pos=0
for a,b in ts+[(len(bin_),len(bin_))]:
    s=pos+(-pos%8)
    if a>s:
        while len(out)%8: out.append(0)
        mp.append((s,a,len(out)-s)); out+=bin_[s:a]
    pos=b
def f(v):
    for a,b,d in mp:
        if a<=v<b: return v+d
    raise SystemExit('lost')
for g in man['mesh']+[m for l in man['seat'].values() for m in l]:
    for k in 'pnuilcsba':
        if k in g: g[k]=f(g[k])
del man['tex']; man['size']=len(out); man['nl']=NL; open('/home/claude/cine4/pub/shapes-room.bin','wb').write(out); json.dump(man,open('/home/claude/cine4/pub/screen.json','w'),separators=(',',':'))
print('bin',len(out)/1e6,'pics',os.path.getsize('/home/claude/cine4/pub/pictures-room.json')/1e6,[n for n,_,_ in PIC],'verts',sum(m['nv'] for m in man['mesh']),'tris',sum(m['ni'] for m in man['mesh'])/3,'seat tris',sum(m['ni'] for l in man['seat'].values() for m in l)/3); print({k:np.round(np.percentile(LM[k],[5,50,95]),3).tolist() for k in LM}); print('probe',{k:np.round(v.mean((0,1)),3).tolist() for k,v in PRB.items()})
