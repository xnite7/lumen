exec(open('/home/claude/cine3/craft/set.py').read())
import json
def dolls(wear,only=None):
    """his bits, ready for Blender: picks -> pieces, and what they're made of"""
    P=O.build(); return P
def stage_():
    S=stage(); [bpy.data.objects.remove(o) for o in list(bpy.context.collection.objects)]; mats()
    w=S.world.node_tree.nodes['Background']; w.inputs[0].default_value=(.085,.075,.068,1); w.inputs[1].default_value=1
    light((-1.9,-2.5,3.5),(-.1,.2,.95),.8,215,(1,.90,.76)); light((3.4,-3.4,2.0),(.6,.2,.8),2.2,62,(.78,.87,1)); light((.8,-1.3,3.4),(.6,.35,1.4),1.0,30,(1,.86,.68)); return S
def dress_(e): return e
def go(page='top',out='set',w=1600,h=900,sample=40):
    S=stage_(); P=O.build(); get=lambda s,o:[p for a,b,n,L in P if a==s and b==o for p in L]; nd_=lambda q:[p for a,b,n,L in P if a=='' and n.get('top')==q for p in L]
    # ── the table and the box
    t=mesh('table',[(-3.4,-2.2,0),(3.4,-2.2,0),(3.4,.95,0),(-3.4,.95,0)],[(0,1,2,3)],M['table'],uv=[(0,0),(1,0),(1,.45),(0,.45)],smooth=False)
    card=pic('card',C+f'tex/card_{page}.png',C+'tex/card_b.png',.92,.55,.008); bend=lambda x,z:-.05*math.exp(-((x+.86)/.10)**2)*.6+.035*math.sin(x*1.3+z*.8)-.02*math.cos(z*2.2)
    sheet('card',-2.2,2.2,-.18,2.5,.42,card,bend,140,90,.030,(-.02,0,0),seed=4,cen=(0,0))
    # its corrugated edge along the top and a torn corner
    for a,b,l,ww,ro,sd in((-2.02,2.18,.50,.13,.75,1),(2.05,2.10,.46,.13,-.8,2),(-2.06,.30,.42,.13,-.62,3),(2.06,.42,.38,.13,.5,4),(-.84,1.05,.34,.12,.08,5)): tape(a,b,l,ww,ro,.405+bend(a,b)-.012,sd)
    mesh('wall',[(-4,.9,-1),(4,.9,-1),(4,.9,4),(-4,.9,4)],[(0,1,2,3)],rough_('wall','2a211b',3,.2,.2),smooth=False)
    # ── the reel he stands on
    X=-1.06; Y=-.18; lathem('reel',[(.02,0),(.30,0),(.315,.012),(.315,.040),(.29,.056),(.185,.062),(.185,.150),(.29,.156),(.315,.172),(.315,.198),(.30,.212),(.045,.212),(.045,.12)],M['reel'],(X,Y,0),m=72)
    red=cloth('rt','yarn','b3402c'); Q=[]
    for k in range(7): Q.append(tubeline(np.array([(X+.232*math.cos(a),Y+.232*math.sin(a),.070+k*.0135+.003*math.sin(a*3+k)) for a in np.linspace(0,TAU,60)]),.0075,9,'yarn','x',False))
    put(Q,{'yarn':red},(0,0,0))
    # ── him
    LK=json.load(open(C+'look.json')) if os.path.exists(C+'look.json') else {}
    him=get('','')+nd_(['tee'])*(page=='pic')+get('top',{'pic':'tee'}.get(page,'jumper'))+get('bottom','trousers')+get('eyes','buttons')+get('mouth','smile')+get('hair','mop')
    ps=dict(STAND); ps.update(armL=(6,-30,10),foreL=(-16,-10,0),armR=(-6,36,-10),foreR=(-26,14,0),head=(-4,-9,-20),chest=(1,2,-6));
    WW=O.worn2(P); Mx=[]
    for i,(n,p,o) in enumerate(rig.BONES): o=np.array(o,float); m=np.eye(4); m[:3,:3]=rig.rot(*ps.get(n,(0,0,0))); m[:3,3]=o-m[:3,:3]@o; Mx.append(m if p<0 else Mx[p]@m)
    Mx=np.array(Mx); hm=[]
    for q in him: W=WW[id(q)][0] if id(q) in WW else rig.weights(q.V,q.part); hm.append(Piece(np.einsum('nb,bij,nj->ni',W,Mx[:,:3],np.c_[q.V,np.ones(len(q.V))]),q.F,q.UV,q.cloth,q.part))
    him=hm; mt=dress(skin=('knit','#c08a5c'),yarn=('yarn','#4a2716'),button2=('gloss','#6b3a1e'),patch=('cord','#a8622c'),shirt=('knit','#c98a2e') if page!='pic' else ('cotton','#e6dac0',(H,.0,.715,.165)),trim=('rib','#c98a2e' if page!='pic' else '#b3402c'),trousers=('denim','#38517a'),shoe=('felt','#b8372a'))
    e=put(him,mt,(X,Y,.212),.24); fuzz(e,FZ,18000)
    # ── bunting: what you're looking at
    names=['face','hair','hat','top','legs','feet','picture']; fab=[('felt','8a3b2c'),('cord','5d4a34'),('cotton','2f5a45'),('knit','c98a2e'),('denim','38517a'),('felt','6b2430'),('cotton','3a3f58')]
    f=lambda x:2.185-.085*math.sin((x+.80)/2.92*math.pi)+.02*math.sin(x*3); xs=np.linspace(-.80,2.12,80); put([tubeline(np.array([(x,.335,f(x)) for x in xs]),.0095,9,'yarn','x',False)],{'yarn':M['string']},(0,0,0))
    for i,(n,(fb,c)) in enumerate(zip(names,fab)):
        on=n==dict(top='top',face='face',pic='picture')[page]; x=-.56+i*.405; s=1.16 if on else .90; W_,H_=.335*s,.355*s; g=np.random.default_rng(i+40); V=[];U=[]; q=16
        for j in range(q+1):
            for k in range(q+1): v=j/q; u=(k/q*2-1); ww=W_/2*(1-v*.97)+.004; z=-v*H_; V.append((u*ww+.004*math.sin(v*9+i),-.036-.012*math.sin(v*2.2+i)-.018*math.sin(u*2+i)*v-(.05 if on else .012)*v,z)); U.append((u*ww,z))
        k_=lambda k,j:j*(q+1)+k; m_=cloth('flag'+n,fb,c,(C+f'tex/flag_{n}.png',0,-H_*.36,W_*1.02)); o=mesh('flag'+n,V,[(k_(k,j+1),k_(k+1,j+1),k_(k+1,j),k_(k,j)) for j in range(q) for k in range(q)],m_,(x,.350-(.03 if on else 0),f(x)),(0,g.normal(0,.05),0),U,True,0,1,.007)
        # sewn over the string
        T=[]
        for k in range(7): a=(-.44+k*.1467)*W_; T.append(tubeline(np.array([(a,-.012,-.022),(a+.004,-.022,.004),(a+.008,.004,.020)]),.0042,8,'thread','x',False))
        e_=put(T,{'thread':plain('ts','efe3c8',.8)},(x,.318-(.03 if on else 0),f(x)))
    # ── the washing line
    if page=='top':
        l=lambda x:1.605-.055*math.sin((x+.66)/2.72*math.pi); xs=np.linspace(-.66,2.06,80); put([tubeline(np.array([(x,.300,l(x)) for x in xs]),.0085,9,'yarn','x',False)],{'yarn':M['string']},(0,0,0)); [pin(a,l(a),.36,c) for a,c in((-.66,'b3402c'),(2.06,'2f5a45'))]
        def hang_(L,mt,x,s,rot): 
            L=[Piece(p.V.copy(),p.F,p.UV,p.cloth,p.part) for p in L]; e=put(L,mt,(x,.285,l(x)-.868*s-.004),0); e.scale=(s,s*.62,s); e.rotation_euler=(0,rot,0); fuzz(e,FZ,7000); return e
        s=.95; hang_(get('top','tee'),dress(shirt=('cotton','#e6dac0',(H,.0,.715,.165)),trim=('rib','#b3402c')),-.18,s,.03); hang_(get('top','shirt'),dress(shirt=('felt','#8f1f22'),trim=('felt','#d9a441'),button3=('gloss','#d9a441')),1.46,s,-.025)
        for x in(-.18-.085,-.18+.095,1.46-.09,1.46+.085): peg(x,l(x)+.022,.262,R.normal(0,.10))
        for x in(.55,.80): peg(x,l(x)+.022,.275,R.normal(0,.12))
        sheet('note',.565,.795,1.325,1.515,.262,pic('onn',C+'tex/on.png'),lambda x,z:-.02*math.sin((z-1.29)*9),16,12,.006,(0,.07,0),seed=9)
        for i,(fb,c) in enumerate((('cotton','efe4cc'),('knit','c98a2e'),('felt','2f5a45'),('cord','8a5a30'),('denim','38517a'))): scrap(fb,c,.16+i*.425,.835+.014*(-1)**i,.375,.265,(-.10,.07,-.05,.10,-.08)[i],.345-.012*(i%2),i+70,('b3402c','27374f','d9a441','efe4cc','b3402c')[i],hole='hole' if i==1 else 0)
        H_=carton(1.08,.315,-.02,1.90,.62,6,2,1.10); WC=['efe4cc','b8452c','8f1f22','a87a3e','5a3a24','2f5a45','c98a2e','4f6b52','27374f','38517a','8fa2a6','1c1a1b']; k=0; ws={}
        for r_ in(1,0):
            for c_ in range(6):
                p=H_[r_][c_]
                if WC[k]=='c98a2e': hole=p
                else: ball(p,.104,WC[k],k+5,ws)
                k+=1
        # the one he's wearing: its wool runs off to his jumper
        t=np.linspace(0,1,120)[:,None]; a=np.array([(hole[0]+.02,hole[1]-.02,hole[2]-.03),(hole[0]-.03,hole[1]-.16,hole[2]+.05),(hole[0]-.10,-.40,.06),(.02,-.44,.012),(-.12,-.33,.012),(-.02,-.24,.012),(-.10,-.36,.016),(-.45,-.47,.012),(-.70,-.44,.05),(X+.17,Y-.12,.40),(X+.125,Y-.09,.675)]); from scipy.interpolate import splprep,splev; tk,_=splprep(a.T,s=0,k=3); put([tubeline(np.array(splev(np.linspace(0,1,150),tk)).T,.0085,9,'yarn','x',False)],{'yarn':cloth('mw','yarn','c98a2e')},(0,0,0))
    if page=='face':
        XS=(.08,.63,1.18,1.73); g=np.random.default_rng(17)
        for x,o_ in zip(XS,('buttons','big','beads','stitched')):   # sold in pairs, sewn on a card
            rz=g.normal(0,.045); sheet('bc',x-.215,x+.215,1.36,1.60,.362,plain('bc'+o_,'e9dfc6',.85),lambda a,b:.006*math.sin(a*14+x),16,10,.004,(0,rz,0),seed=int(x*100)); L=get('eyes',o_); q=np.concatenate([p.V for p in L]); c0=(q.min(0)+q.max(0))/2; L=[Piece(np.c_[(p.V[:,0]-c0[0])*1.0,(p.V[:,1]-c0[1])*.85,p.V[:,2]-c0[2]],p.F,p.UV,p.cloth,p.part) for p in L]; 
            if o_=='buttons':   # he's got these on: just the holes and a bit of thread left
                [lathem('nh',[(.0042,-.001),(.0042,.0012)],plain('nh','2a1c14',.9),(x+a*.112+b*.014,.352,1.484+d*.014),(math.pi/2,0,0),12) for a in(-1,1) for b in(-1,1) for d in(-1,1)]; [tubeo('nt',[(x+a*.112-.014,.350,1.498),(x+a*.112+.002,.342,1.486),(x+a*.112+.020,.338,1.470),(x+a*.112+.026,.336,1.440)],.0034,plain('ntm','efe3c8',.9)) for a in(-1,1)]; pin(x+rz*.2,1.578,.350,'b3402c'); continue
            e=put(L,dress(button=('gloss',dict(buttons='#3a2116',big='#8a1f1a').get(o_,'#0c0a0a')),button2=('gloss',dict(big='#24506b').get(o_,'#6b3a1e')),stitch=('matte','#b3402c')),(x,.326,1.485),0); e.scale=(1.75,)*3; e.rotation_euler=(0,rz,0); pin(x+rz*.2,1.578,.350,('b3402c','27374f','d9a441','2f5a45')[XS.index(x)])
        sm=cloth('sampler','knit','c08a5c'); o=sheet('sampler',-.16,1.97,.985,1.215,.350,sm,lambda a,b:.010*math.sin(a*5)+.006*math.sin(b*20),90,12,.012,seed=5); [u.uv.__setattr__('xy',(u.uv[0]*2.13,u.uv[1]*.23)) for u in o.data.uv_layers[0].data]
        for a in np.linspace(-1,1,8): lathem('nh',[(.0050,-.001),(.0050,.0012)],plain('nh2','4a2c1a',.9),(XS[0]+a*.115,.332,1.078+.040*a*a),(math.pi/2,0,0),12)
        for x,o_ in list(zip(XS,('smile','smirk','flat','oh')))[1:]: L=get('mouth',o_); q=np.concatenate([p.V for p in L]); c0=(q.min(0)+q.max(0))/2; L=[Piece(np.c_[p.V[:,0]-c0[0],(p.V[:,1]-c0[1])*.25,p.V[:,2]-c0[2]],p.F,p.UV,p.cloth,p.part) for p in L]; e=put(L,dress(),(x,.330-.0,1.10),0); e.scale=(2.7,)*3
        for a,c in((-.13,'d9a441'),(.36,'b3402c'),(.905,'efe4cc'),(1.45,'27374f'),(1.945,'b3402c')): pin(a,1.19,.345,c)
        for x,k,o_,s,z in((XS[0],'brows','soft',2.3,.735),(XS[1],'brows','stern',2.3,.735),(XS[2],'glasses','round',1.55,.735),(XS[3],'tache','big',2.2,.735)):
            L=get(k,o_); q=np.concatenate([p.V for p in L if p.cloth!='brass' or 1]); c0=(q.min(0)+q.max(0))/2; L=[Piece(np.c_[p.V[:,0]-c0[0],(p.V[:,1]-c0[1])*.5,p.V[:,2]-c0[2]],p.F,p.UV,p.cloth,p.part) for p in L]; e=put(L,dress(yarn2=('yarn','#4a2716')),(x,.325,z),0); e.scale=(s,s,s*(1.7 if k=='tache' else 1)); e.rotation_euler=(0,g.normal(0,.05),0); pin(x+.01,z+.075 if k=='glasses' else z+(.045 if k=='tache' else .02),.32,('d9a441','b3402c','efe4cc','27374f')[XS.index(x)])
        sheet('strip',.10,2.03,.185,.395,.345,cloth('strip','denim','27374f'),lambda a,b:.008*math.sin(a*6),80,10,.012,seed=8)
        for i,(fb,c) in enumerate((('knit','e2b88e'),('felt','cf9a68'),('knit','c08a5c'),('felt','8a5a38'),('knit','55341f'),('felt','8d97a8'))): scrap(fb,c,.30+i*.335,.30+.012*(-1)**i,.305,.27,(-.08,.06,-.04,.09,-.06,.05)[i],.30-.01*(i%2),i+90,('b3402c','27374f','d9a441','efe4cc','b3402c','d9a441')[i],hole='hole2' if c=='c08a5c' else 0)
    # ── the zip: more stuffing, less stuffing
    zx,zy=-1.86,.372; za,zb=.88,1.655; mid=1.20; sheet('zf',zx-.140,zx+.140,za-.03,zb+.03,zy,cloth('zf','felt','6b2430'),lambda x,z:0,20,40,.012,seed=21); op=lambda z:.074*max(0,(z-mid)/(zb-mid))**.75
    tp=cloth('zt','cotton','1c1a1b')
    for s in(-1,1):
        V=[];n=40
        for j in range(n+1): z=za+(zb-za)*j/n; V+=[(zx+s*(op(z)+.003),zy-.014,z),(zx+s*(op(z)+.040),zy-.010,z)]
        mesh('zt',V,[(2*j,2*j+1,2*j+3,2*j+2)[::s] for j in range(n)],tp,uv=[(v[0],v[2]) for v in V],solid_=.004)
        for j in range(int((zb-za)/.0165)): z=za+.008+j*.0165+(.00825 if s>0 else 0); boxm('tooth',.022,.013,.0095,M['brassz'],(zx+s*(op(z)+.002),zy-.022,z),(0,0,0),.0025)
    boxm('slider',.056,.026,.062,M['brassz'],(zx,zy-.032,mid),(0,0,0),.010); tubeo('pull',[(zx+.016*math.cos(a),zy-.052-.01*math.sin(a),mid-.030+.026*math.sin(a)) for a in np.linspace(0,TAU,24)],.0045,M['brassz']); boxm('tag',.036,.007,.090,M['brassz'],(zx+.004,zy-.052,mid-.095),(.10,.08,0),.008)
    fl=[]; g=np.random.default_rng(8)
    for k in range(30):
        z=g.uniform(mid+.10,zb+.02); ww=op(min(z,zb)); bpy.ops.mesh.primitive_ico_sphere_add(subdivisions=3,radius=g.uniform(.030,.058),location=(zx+g.uniform(-1,1)*ww*.75,zy-.020-g.uniform(0,.020)*(1+(z-mid)*1.5),z)); o=bpy.context.object; o.data.shade_smooth(); o.data.materials.append(M['fluff']); d=o.modifiers.new('d','DISPLACE'); tx=bpy.data.textures.new('c%d'%k,'CLOUDS'); tx.noise_scale=.03; d.texture=tx; d.strength=.034; d.mid_level=.5; d.texture_coords='GLOBAL'
    T=[]
    for s in(-1,1):
        for j in range(26): z=za-.01+j*(zb-za+.02)/25; x=zx+s*.124; T.append(tubeline(np.array([(x-.008,zy-.004,z-.004),(x,zy-.011,z),(x+.009,zy-.004,z+.004)])+g.normal(0,.0015,(3,3)),.0028,7,'thread','x',False))
    put(T,{'thread':plain('zs','d9a441',.8)},(0,0,0))
    # ── done, and pot luck
    sheet('done',-2.04,-1.52,.06,.335,-.44,pic('dn',C+'tex/done.png'),lambda x,z:.012*math.sin(x*14),20,12,.008,(-.22,-.05,.12),seed=13); boxm('stick',.050,.012,.30,M['peg'],(-1.78,-.405,.10),(-.22,.03,.12),.006)
    dz=boxm('dice',.17,.17,.17,rough_('dw','d8b47c',30,.2,.3,.6),(-.50,-.20,.086),(0,0,.5),.024); dk=plain('dk','1c1a1b',.6)
    for n_,L in(((0,-1,0),[(-1,-1),(1,1),(0,0)]),((0,0,1),[(-1,-1),(1,1),(-1,1),(1,-1),(0,0)]),((1,0,0),[(0,0)]),((-1,0,0),[(-1,1),(1,-1)])):
        n_=Vector(n_); u=Vector((1,0,0)) if abs(n_.z)>.5 else Vector((-n_.y,n_.x,0)); v=n_.cross(u)
        for a,b in L: o=lathem('dot',[(.0165,-.004),(.0165,.0008),(.012,.0014)],dk,(0,0,0),(0,0,0),20); o.parent=dz; o.location=n_*.0852+u*a*.043+v*b*.043; o.rotation_euler=n_.to_track_quat('Z','Y').to_euler()
    # things left lying about
    pc=wood('pencil','c9962f',(10,10,2),.1); a=lathem('pencil',[(.022,0),(.022,.62)],pc,(1.30,-.36,.022),(math.pi/2,0,1.72),6); lathem('tip',[(.022,0),(.006,.055),(.001,.066)],wood('pw','e2c08c'),(1.30,-.36,.022),(-math.pi/2,0,1.72),20)
    for x,y,c,r_ in((.42,-.38,'8f1f22',.045),(.55,-.33,'efe4cc',.034),(2.02,-.36,'27374f',.05)): L=lathe(np.array([x,y,.006]),np.array([0,0,1.]),[(r_*.86,0),(r_*.98,.004),(r_,.009),(r_*.95,.014),(r_*.86,.015),(r_*.77,.014),(r_*.70,.010),(1e-5,.009)],40,'b','x',(0,1,0)); put([L[0]],{'b':plain('lb'+c,c,.2,0,0,.5)},(0,0,0)); [lathem('h',[(.005,0),(.005,.0008)],dk,(x+u*r_*.22,y+v*r_*.22,.0152),(0,0,0),12) for u in(-1,1) for v in(-1,1)]
    g=np.random.default_rng(31)
    for k in range(16): x,y=g.uniform(-2,2.1),g.uniform(-.50,-.25); t=np.cumsum(np.r_[[(0,0)],g.normal(0,.018,(9,2))],0); tubeo('off',[(x+q[0]*1.6,y+q[1],.004) for q in t],.0032,plain('of%d'%k,('b3402c','c98a2e','efe3c8','27374f')[k%4],.9))
    c=bpy.data.cameras.new('c'); o=bpy.data.objects.new('c',c); bpy.context.collection.objects.link(o); o.location=(0,-8.4,2.30); look(o,(0,.2,1.005)); c.lens=36*8.7/4.36; S.camera=o; c.dof.use_dof=True; c.dof.focus_distance=8.55; c.dof.aperture_fstop=1.4
    S.render.resolution_x=w; S.render.resolution_y=h; S.cycles.samples=sample; S.render.filepath=C+f'out/{out}.png'; bpy.ops.render.render(write_still=True)
if __name__=='__main__':
    os.makedirs(C+'out',exist_ok=True); a=sys.argv[1:]; import rig; go(a[0],a[1],int(a[2]),int(a[3]),int(a[4]))
