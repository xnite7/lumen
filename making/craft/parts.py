# the craft table in pieces: the table itself as one photo, and everything that moves as a cut-out with its own shadow
exec(open('/home/claude/cine3/craft/set.py').read())
import json,time; from PIL import Image
from bpy_extras.object_utils import world_to_camera_view as wv
from scipy.interpolate import splprep,splev
OUT=C+'parts/'; os.makedirs(OUT,exist_ok=True); PX=587; T0=time.time()
f=lambda x:2.185-.085*math.sin((x+.80)/2.92*math.pi)+.02*math.sin(x*3)
l=lambda x:1.605-.055*math.sin((x+.66)/2.72*math.pi)
WC=['efe4cc','b8452c','8f1f22','a87a3e','5a3a24','2f5a45','c98a2e','4f6b52','27374f','38517a','8fa2a6','1c1a1b']
def begin():
    global S,CAM,L0
    S=stage(); [bpy.data.objects.remove(o) for o in list(bpy.context.collection.objects)]; mats()
    w=S.world.node_tree.nodes['Background']; w.inputs[0].default_value=(.085,.075,.068,1); w.inputs[1].default_value=1
    light((-1.9,-2.5,3.5),(-.1,.2,.95),.8,215,(1,.90,.76)); light((3.4,-3.4,2.0),(.6,.2,.8),2.2,62,(.78,.87,1)); light((.8,-1.3,3.4),(.6,.35,1.4),1.0,30,(1,.86,.68))
    c=bpy.data.cameras.new('c'); CAM=bpy.data.objects.new('c',c); bpy.context.collection.objects.link(CAM); CAM.location=(0,-8.4,2.30); look(CAM,(0,.2,1.005)); S.camera=CAM; frame(4.36,16/9)
def frame(w,asp,k=1.): CAM.data.lens=36*8.7/w; S.render.resolution_x=round(w*PX*k); S.render.resolution_y=round(w*PX*k/asp); bpy.context.view_layer.update()
class Group:
    """everything made while it's open belongs to it"""
    def __init__(s,*n): s.n=n
    def __enter__(s): s.b=set(bpy.data.objects); return s
    def __exit__(s,*a): s.o=[o for o in bpy.data.objects if o not in s.b]
def there(objs,on):
    for o in objs: o.hide_render=not on
def ground():
    """what things throw their shadows on"""
    t=mesh('table',[(-4,-2.6,0),(4,-2.6,0),(4,.95,0),(-4,.95,0)],[(0,1,2,3)],M['table'],uv=[(-.09,-.12),(1.09,-.12),(1.09,.52),(-.09,.52)],smooth=False)
    card=pic('card',C+'tex/card_base.png',C+'tex/card_b.png',.92,.55,.008); bend=lambda x,z:-.05*math.exp(-((x+.86)/.10)**2)*.6+.035*math.sin(x*1.3+z*.8)-.02*math.cos(z*2.2)
    c=sheet('card',-2.2,2.2,-.18,2.5,.42,card,bend,140,90,.030,(-.02,0,0),seed=4,cen=(0,0)); w=mesh('wall',[(-5,.9,-1),(5,.9,-1),(5,.9,5),(-5,.9,5)],[(0,1,2,3)],rough_('wall','2a211b',3,.2,.2),smooth=False); return t,c,w,bend
def save(n,catch,g,spp=72,pad=.17,pivot=None,rec=None):
    """one cut-out: just this, and its shadow"""
    for o in bpy.context.scene.objects:
        if o.type not in('LIGHT','CAMERA'): o.hide_render=True
    there(catch,True); there(g.o,True); [setattr(o,'is_shadow_catcher',True) for o in catch]; S.render.film_transparent=True; bpy.context.view_layer.update(); dg=bpy.context.evaluated_depsgraph_get(); q=[]
    for o in g.o:
        if o.type=='MESH': e=o.evaluated_get(dg); q+=[wv(S,CAM,o.matrix_world@Vector(v)) for v in e.bound_box]
        if o.type=='CURVE': q+=[wv(S,CAM,o.matrix_world@Vector(p.co[:3])) for z in o.data.splines for p in z.points]
    q=np.array([(a.x,a.y) for a in q]); W_,H_=S.render.resolution_x,S.render.resolution_y; p=np.array([pad*.55*PX/W_,pad*PX/H_]); a,b=q.min(0)-p,q.max(0)+np.array([pad*PX/W_,pad*.55*PX/H_]); N_=np.array([W_,H_]); A_=np.floor(np.clip(a,0,1)*N_).astype(int); B_=np.ceil(np.clip(b,0,1)*N_).astype(int); a,b=(A_+1e-4)/N_,(B_+1e-4)/N_; r=S.render; r.use_persistent_data=True; r.use_border=True; r.use_crop_to_border=True; r.border_min_x,r.border_min_y=a; r.border_max_x,r.border_max_y=b
    r.image_settings.file_format='PNG'; r.image_settings.color_mode='RGBA'; S.cycles.samples=spp; S.cycles.use_adaptive_sampling=True; S.cycles.adaptive_threshold=.035; S.cycles.adaptive_min_samples=16; S.cycles.max_bounces=3; r.filepath=OUT+'_.png'; bpy.ops.render.render(write_still=True)
    im=np.asarray(Image.open(OUT+'_.png')).copy(); y,x=np.where(im[...,3]>2); y0,y1,x0,x1=y.min(),y.max()+1,x.min(),x.max()+1; Image.fromarray(im[y0:y1,x0:x1]).save(OUT+n+'.png')
    fr=lambda px,py:((px-W_/2)/PX,(H_/2-py)/PX); assert im.shape[:2]==(B_[1]-A_[1],B_[0]-A_[0]),(im.shape,A_,B_); oy=H_-B_[1]; u0,v1=fr(A_[0]+x0,oy+y0); u1,v0=fr(A_[0]+x1,oy+y1); R_=dict(at=[round(v,5) for v in(u0,v0,u1,v1)])
    if pivot is not None: z=wv(S,CAM,Vector(pivot)); R_['pivot']=[round((z.x-.5)*W_/PX,5),round((z.y-.5)*H_/PX,5)]
    MAN[n]=R_; json.dump(MAN,open(OUT+'parts.json','w')); print(n,round(time.time()-T0),(x1-x0,y1-y0),flush=True); r.use_border=False
MAN=json.load(open(OUT+'parts.json')) if os.path.exists(OUT+'parts.json') else {}
def things(bend):
    for a,b,L_,ww,ro,sd in((-2.02,2.18,.50,.13,.75,1),(2.05,2.10,.46,.13,-.8,2),(-2.06,.30,.42,.13,-.62,3),(2.06,.42,.38,.13,.5,4),(-.84,1.05,.34,.12,.08,5)): tape(a,b,L_,ww,ro,.405+bend(a,b)-.012,sd)
    X,Y=-1.06,-.18; lathem('reel',[(.02,0),(.30,0),(.315,.012),(.315,.040),(.29,.056),(.185,.062),(.185,.150),(.29,.156),(.315,.172),(.315,.198),(.30,.212),(.045,.212),(.045,.12)],M['reel'],(X,Y,0),m=72); red=cloth('rt','yarn','b3402c')
    put([tubeline(np.array([(X+.232*math.cos(a),Y+.232*math.sin(a),.070+k*.0135+.003*math.sin(a*3+k)) for a in np.linspace(0,TAU,60)]),.0075,9,'yarn','x',False) for k in range(7)],{'yarn':red},(0,0,0))
    xs=np.linspace(-.80,2.12,80); put([tubeline(np.array([(x,.335,f(x)) for x in xs]),.0095,9,'yarn','x',False)],{'yarn':M['string']},(0,0,0))
    pc=wood('pencil','c9962f',(10,10,2),.1); lathem('pencil',[(.022,0),(.022,.62)],pc,(1.30,-.36,.022),(math.pi/2,0,1.72),6); lathem('tip',[(.022,0),(.006,.055),(.001,.066)],wood('pw','e2c08c'),(1.30,-.36,.022),(-math.pi/2,0,1.72),20); dk=plain('dk0','1c1a1b',.6)
    for x,y,c,r_ in((.42,-.38,'8f1f22',.045),(.55,-.33,'efe4cc',.034),(2.02,-.36,'27374f',.05)): L_=lathe(np.array([x,y,.006]),np.array([0,0,1.]),[(r_*.86,0),(r_*.98,.004),(r_,.009),(r_*.95,.014),(r_*.86,.015),(r_*.77,.014),(r_*.70,.010),(1e-5,.009)],40,'b','x',(0,1,0)); put([L_[0]],{'b':plain('lb'+c,c,.2,0,0,.5)},(0,0,0)); [lathem('h',[(.005,0),(.005,.0008)],dk,(x+u*r_*.22,y+v*r_*.22,.0152),(0,0,0),12) for u in(-1,1) for v in(-1,1)]
    g=np.random.default_rng(31)
    for k in range(16): x,y=g.uniform(-2,2.1),g.uniform(-.50,-.25); t=np.cumsum(np.r_[[(0,0)],g.normal(0,.018,(9,2))],0); tubeo('off',[(x+q[0]*1.6,y+q[1],.004) for q in t],.0032,plain('of%d'%k,('b3402c','c98a2e','efe3c8','27374f')[k%4],.9))
def flag(n,i,fb,c):
    x=-.56+i*.405; s=1.16; W_,H_=.335*s,.355*s; g=np.random.default_rng(i+40); V=[];U=[]; q=16
    for j in range(q+1):
        for k in range(q+1): v=j/q; u=(k/q*2-1); ww=W_/2*(1-v*.97)+.004; z=-v*H_; V.append((u*ww+.004*math.sin(v*9+i),-.036-.012*math.sin(v*2.2+i)-.018*math.sin(u*2+i)*v-.03*v,z)); U.append((u*ww,z))
    k_=lambda k,j:j*(q+1)+k; m_=cloth('flag'+n,fb,c,(C+f'tex/flag_{n}.png',0,-H_*.36,W_*1.02)); mesh('flag'+n,V,[(k_(k,j+1),k_(k+1,j+1),k_(k+1,j),k_(k,j)) for j in range(q) for k in range(q)],m_,(x,.335,f(x)),(0,g.normal(0,.04),0),U,True,0,1,.007)
    T=[]
    for k in range(7): a=(-.44+k*.1467)*W_; T.append(tubeline(np.array([(a,-.012,-.022),(a+.004,-.022,.004),(a+.008,.004,.020)]),.0042,8,'thread','x',False))
    put(T,{'thread':plain('ts','efe3c8',.8)},(x,.318,f(x))); return(x,.335,f(x))
def zip_(k,n=13):
    zx,zy,za,zb=-1.86,.372,.88,1.655; q=k/(n-1); mid=1.585-(1.585-1.00)*q; mx=.030+.055*q; op=lambda z:mx*max(0,(z-mid)/(zb-mid))**.70
    sheet('zf',zx-.140,zx+.140,za-.03,zb+.03,zy,cloth('zf','felt','6b2430'),lambda x,z:0,20,40,.012,seed=21); tp=cloth('zt','cotton','1c1a1b')
    for s in(-1,1):
        V=[];m=40
        for j in range(m+1): z=za+(zb-za)*j/m; V+=[(zx+s*(op(z)+.003),zy-.014,z),(zx+s*(op(z)+.040),zy-.010,z)]
        mesh('zt',V,[(2*j,2*j+1,2*j+3,2*j+2)[::s] for j in range(m)],tp,uv=[(v[0],v[2]) for v in V],solid_=.004)
        for j in range(int((zb-za)/.0165)): z=za+.008+j*.0165+(.00825 if s>0 else 0); boxm('tooth',.022,.013,.0095,M['brassz'],(zx+s*(op(z)+.002),zy-.022,z),(0,0,0),.0025)
    boxm('slider',.056,.026,.062,M['brassz'],(zx,zy-.032,mid),(0,0,0),.010); tubeo('pull',[(zx+.016*math.cos(a),zy-.052-.01*math.sin(a),mid-.030+.026*math.sin(a)) for a in np.linspace(0,TAU,24)],.0045,M['brassz']); boxm('tag',.036,.007,.090,M['brassz'],(zx+.004,zy-.052,mid-.095),(.10,.08,0),.008)
    g=np.random.default_rng(8); e=bpy.data.objects.new('fl',None); bpy.context.collection.objects.link(e); B=[(g.uniform(0,1),g.uniform(-1,1),g.uniform(.030,.055),g.uniform(0,.020)) for _ in range(34)]
    for i,(a,b,r_,d_) in enumerate(B):   # tufts, squeezed out more the wider it's open
        z=mid+.07+a*(zb-mid-.05); 
        if z>zb+.01 or zb-mid<.08: continue
        ww=op(min(z,zb)); r2=min(r_,ww*.95+.012); bpy.ops.mesh.primitive_ico_sphere_add(subdivisions=3,radius=r2,location=(zx+b*max(0,ww-r2*.4),zy-.018-d_*(1+q*1.4),z)); o=bpy.context.object; o.name='fluff%d'%i; o.data.shade_smooth(); o.data.materials.append(M['fluff']); d=o.modifiers.new('d','DISPLACE'); tx=bpy.data.textures.new('c%d'%i,'CLOUDS'); tx.noise_scale=.022; d.texture=tx; d.strength=.030; d.mid_level=.5; d.texture_coords='GLOBAL'
        # wisps
        hh=np.random.default_rng(i); H1=[]
        for _ in range(46): v=hh.normal(size=3); v[1]=-abs(v[1]); v/=np.linalg.norm(v); p0=np.array(o.location)+v*r2*.92; w_=v+hh.normal(0,.6,3); t=np.linspace(0,1,6)[:,None]; H1.append(p0+w_*t*hh.uniform(.010,.030)+hh.normal(0,.010,3)*t**2)
        for t in H1: tubeo('wisp',t,.0008,M['fluff'],4)
    T=[]; g=np.random.default_rng(9)
    for s in(-1,1):
        for j in range(26): z=za-.01+j*(zb-za+.02)/25; x=zx+s*.124; T.append(tubeline(np.array([(x-.008,zy-.004,z-.004),(x,zy-.011,z),(x+.009,zy-.004,z+.004)])+g.normal(0,.0015,(3,3)),.0028,7,'thread','x',False))
    put(T,{'thread':plain('zs','d9a441',.8)},(0,0,0)); return(zx,zy-.032,mid)
FACE=[((0,-1,0),3),((0,0,1),5),((1,0,0),1),((-1,0,0),6),((0,0,-1),2),((0,1,0),4)]; DOTS={1:[(0,0)],2:[(-1,1),(1,-1)],3:[(-1,-1),(1,1),(0,0)],4:[(-1,-1),(1,1),(-1,1),(1,-1)],5:[(-1,-1),(1,1),(-1,1),(1,-1),(0,0)],6:[(-1,-1),(1,1),(-1,1),(1,-1),(-1,0),(1,0)]}
def dice(k):
    r=[(0,0,.5),(math.pi/2,0,.35),(0,math.pi/2,.62),(math.pi,0,.42),(0,-math.pi/2,.3),(-math.pi/2,0,.55)][k]; dz=boxm('dice',.17,.17,.17,rough_('dw','d8b47c',30,.2,.3,.6),(-.50,-.20,.086),(0,0,0),.024); dz.rotation_euler=(Euler((0,0,r[2])).to_matrix()@Euler((r[0],r[1],0)).to_matrix()).to_euler(); dk=plain('dk','1c1a1b',.6)
    for n_,m in FACE:
        n_=Vector(n_); u=Vector((1,0,0)) if abs(n_.z)>.5 else Vector((-n_.y,n_.x,0)); v=n_.cross(u)
        for a,b in DOTS[m]: o=lathem('dot',[(.0165,-.004),(.0165,.0008),(.012,.0014)],dk,(0,0,0),(0,0,0),20); o.parent=dz; o.location=n_*.0852+u*a*.043+v*b*.043; o.rotation_euler=n_.to_track_quat('Z','Y').to_euler()
FAB=[('felt','8a3b2c'),('cord','5d4a34'),('cotton','2f5a45'),('knit','c98a2e'),('denim','38517a'),('felt','6b2430'),('cotton','3a3f58')]; NAMES=['face','hair','hat','top','legs','feet','picture']
SKINS=(('knit','e2b88e'),('felt','cf9a68'),('knit','c08a5c'),('felt','8a5a38'),('knit','55341f'),('felt','8d97a8')); SCR=(('cotton','efe4cc'),('knit','c98a2e'),('felt','2f5a45'),('cord','8a5a30'),('denim','38517a'))
XS=(.08,.63,1.18,1.73); PINS=['b3402c','27374f','d9a441','efe4cc','b3402c','d9a441']
def paper(n,tex,x,z,w,h,y,rot,seed,pinned=None):
    sheet('note',x-w/2,x+w/2,z-h/2,z+h/2,y,pic('p'+n,tex),lambda a,b:-.012*math.sin((b-z)*9+seed)-.006*math.sin((a-x)*11),16,14,.005,(0,rot,0),seed=seed)
    if pinned: pin(x+rot*.1,z+h/2-.028,y-.010,pinned)
def go(want):
    begin(); t,c,w,bend=ground(); G=[t,c,w]; tx=lambda n:C+f'tex/{n}.png'
    if want('plate'):
        with Group() as g: things(bend)
        for o in G: o.hide_render=False
        frame(6.0,6/3.3); S.render.film_transparent=False; S.render.image_settings.file_format='PNG'; S.render.image_settings.color_mode='RGB'; S.cycles.samples=44; S.cycles.use_adaptive_sampling=True; S.cycles.adaptive_threshold=.03; S.cycles.adaptive_min_samples=20; S.cycles.max_bounces=5; S.render.filepath=OUT+'plate.png'; bpy.ops.render.render(write_still=True); print('plate',round(time.time()-T0),flush=True); there(g.o,False); frame(4.36,16/9); MAN['plate']=dict(at=[-3.0,-1.65,3.0,1.65])
    if want('flag'):
        for i,(n,(fb,cc)) in enumerate(zip(NAMES,FAB)):
            with Group() as g: p=flag(n,i,fb,cc)
            save('flag_'+n,G[:2],g,pivot=p)
    if want('line'):
        with Group() as g: xs=np.linspace(-.66,2.06,80); put([tubeline(np.array([(x,.300,l(x)) for x in xs]),.0085,9,'yarn','x',False)],{'yarn':M['string']},(0,0,0)); [pin(a,l(a),.36,cc) for a,cc in((-.66,'b3402c'),(2.06,'2f5a45'))]
        save('line',G[:2],g)
    if want('peg'):
        for k in range(3):
            with Group() as g: peg(.6,l(.6)+.022,.262,(-.07,.04,.10)[k])
            save(f'peg{k}',G[:2],g,pivot=(.6,.262,l(.6)),pad=.13)
    if want('note'):
        for n,ww in(('on',.263),('left',.25),('right',.25)):
            with Group() as g: paper(n,tx(n),.6,1.42,ww,.25,.262,.04,9)
            save('note_'+n,G[:2],g,pivot=(.6,.262,l(.6)))
    if want('box'):
        with Group() as g: H_=carton(1.08,.315,-.02,1.90,.62,6,2,1.10)
        save('box',G,g,96); K=[H_[r_][c_] for r_ in(1,0) for c_ in range(6)]; ws={}
        for k,p in enumerate(K):
            with Group() as b: ball(p,.104,WC[k],k+5,ws)
            save(f'ball{k}',G[:2]+[o for o in g.o if o.type=='MESH'],b,pivot=p,pad=.10); MAN[f'ball{k}']['xyz']=[round(v,4) for v in p]
        [bpy.data.objects.remove(o) for o in g.o]
    if want('scrap'):
        for i,(fb,cc) in enumerate(SCR):
            with Group() as g: x,z=.16+i*.425,.835+.014*(-1)**i; scrap(fb,cc,x,z,.375,.265,(-.10,.07,-.05,.10,-.08)[i],.345-.012*(i%2),i+70,PINS[i])
            save(f'scrap{i}',G[:2],g,pivot=(x,.34,z+.265*.36))
    if want('skin'):
        with Group() as g: sheet('strip',.10,2.03,.185,.395,.345,cloth('strip','denim','27374f'),lambda a,b:.008*math.sin(a*6),80,10,.012,seed=8)
        save('strip',G[:2],g)
        for i,(fb,cc) in enumerate(SKINS):
            with Group() as g: x,z=.30+i*.335,.30+.012*(-1)**i; scrap(fb,cc,x,z,.305,.27,(-.08,.06,-.04,.09,-.06,.05)[i],.30-.01*(i%2),i+90,PINS[i])
            save(f'skin{i}',G[:2],g,pivot=(x,.29,z+.27*.36))
    if want('card'):
        gg=np.random.default_rng(17)
        for i,x in enumerate(XS):
            rz=gg.normal(0,.045)
            with Group() as g: sheet('bc',x-.215,x+.215,1.36,1.60,.362,plain('bc%d'%i,'e9dfc6',.85),lambda a,b:.006*math.sin(a*14+x),16,10,.004,(0,rz,0),seed=int(x*100)); pin(x+rz*.2,1.578,.350,('b3402c','27374f','d9a441','2f5a45')[i])
            save(f'card{i}',G[:2],g,pivot=(x,.35,1.578)); MAN[f'card{i}']['rot']=round(float(rz),4)
    if want('sampler'):
        with Group() as g:
            o=sheet('sampler',-.16,1.97,.985,1.215,.350,cloth('sampler','knit','c08a5c'),lambda a,b:.010*math.sin(a*5)+.006*math.sin(b*20),90,12,.012,seed=5); [u.uv.__setattr__('xy',(u.uv[0]*2.13,u.uv[1]*.23)) for u in o.data.uv_layers[0].data]
            for a,cc in((-.13,'d9a441'),(.36,'b3402c'),(.905,'efe4cc'),(1.45,'27374f'),(1.945,'b3402c')): pin(a,1.19,.345,cc)
        save('sampler',G[:2],g)
    if want('pin'):
        for i,cc in enumerate(('b3402c','27374f','d9a441','efe4cc')):
            with Group() as g: globals().update(R=np.random.default_rng(5)); pin(.6,.8,.35,cc)
            save(f'pin{i}',G[:2],g,pivot=(.6,.35,.8),pad=.10)
    if want('paper'):
        for i in range(3):
            with Group() as g: paper(f'q{i}',tx(f'paper{i}'),.6,.93,.33,.39,.352,(-.05,.04,.015)[i],30+i)
            save(f'paper{i}',G[:2],g,pivot=(.6,.35,1.09)); MAN[f'paper{i}']['rot']=(-.05,.04,.015)[i]
        with Group() as g: tape(.62,.355,1.04,.20,-.02,.40,77)
        save('strip2',G[:2],g,pivot=(.62,.40,.355))
        with Group() as g: sheet('pol',1.60,1.92,.18,.56,.352,plain('polw','f1ece0',.5,0,0,.3),lambda a,b:-.010*math.sin(b*8),14,14,.001,(0,.06,0),seed=3); boxm('dk',.262,.004,.262,plain('dkp','17151a',.25,0,0,.5),(1.763,.338,.395),(0,.06,0),.002); tape(1.76,.565,.20,.085,-.10,.338,31)
        save('polaroid',G[:2],g,pivot=(1.76,.35,.56))
    if want('sign'):
        with Group() as g: sheet('done',-2.04,-1.52,.06,.335,-.44,pic('dn',tx('done')),lambda x,z:.012*math.sin(x*14),20,12,.008,(-.22,-.05,.12),seed=13); boxm('stick',.050,.012,.30,M['peg'],(-1.78,-.405,.10),(-.22,.03,.12),.006)
        save('sign',G,g,pivot=(-1.78,-.42,.0))
    if want('dice'):
        for k in range(6):
            with Group() as g: dice(k)
            save(f'dice{k}',G,g,pivot=(-.50,-.20,.0))
    if want('zip'):
        for k in range(int(os.environ.get('ZIP','0')),13):
            with Group() as g: p=zip_(k)
            save(f'zip{k:02d}',G[:2],g,pivot=p,spp=56); [bpy.data.objects.remove(o) for o in g.o]
if __name__=='__main__':
    a=sys.argv[1:]; go(lambda n:not a or n in a); json.dump(MAN,open(OUT+'parts.json','w')); print('finished',round(time.time()-T0))
