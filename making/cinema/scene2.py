# ═════════ snacks counter: front face at y=9.75
CX,CF,CT=3.5,9.75,1.08
def glassp(pts,**k): return quad('glass',pts,grp='glass')
FC=Fr((-CX,CF,0),(1,0,0),(0,-1,0)); W=2*CX
box('black',-CX+.06,CF+.07,0,CX-.06,CF+.7,.12,bev=0,grp='counter')                       # kick
g0,g1=2.05,4.95                                                                         # the glass case, middle bay
for a,b in((0,g0),(g1,W)):
    FC.box('rosewood',a,b,-.70,-.02,.10,CT-.04,bev=.002,grp='counter'); k=3; w=(b-a-.12)/k
    for i in range(k):
        p,q=a+.06+i*w,a+.06+(i+1)*w
        for r in((p,p+.07,.14,1.0,0),(q-.07,q,.14,1.0,0),(p+.07,q-.07,.14,.21,1),(p+.07,q-.07,.93,1.0,1)): FC.box('rosewood',r[0],r[1],-.03,.012,r[2],r[3],bev=.004,grp='counter',grain=r[4])
        FC.box('leather',p+.075,q-.075,-.03,.004,.215,.925,bev=.03,seg=4,grp='counter')
        for u in(p+.10,q-.10):
            for j in range(9): lathe('brass',[(.009,0),(.006,.005),(0,.007)],FC.P(u,.002,.25+j*.08),grp='counter',n=7,M=Matrix.Rotation(math.pi/2,4,'X'),lm=.2)
FC.box('rosewood',g0,g1,-.70,-.02,.10,.26,bev=.003,grp='counter',grain=1); FC.box('rosewood',g0,g1,-.70,-.66,.26,CT-.04,bev=0,grp='counter',grain=1)
for u in(g0,g1-.05): FC.box('rosewood',u,u+.05,-.66,-.02,.26,CT-.04,bev=.003,grp='counter')
for z in(.255,CT-.075): FC.box('brass',g0+.05,g1-.05,-.04,-.012,z,z+.03,bev=.004,grp='counter',grain=1)
for u in(g0+.05,(g0+g1)/2-.012,g1-.075): FC.box('brass',u,u+.025,-.04,-.012,.285,CT-.075,bev=.004,grp='counter')
glassp([FC.P(g0+.06,-.025,.28),FC.P(g1-.06,-.025,.28),FC.P(g1-.06,-.025,CT-.07),FC.P(g0+.06,-.025,CT-.07)])
for z,dd in((.52,.56),(.76,.46)): FC.box('glass',g0+.06,g1-.06,-.12-dd,-.10,z,z+.010,bev=.001,grp='glass'); FC.box('brass',g0+.06,g1-.06,-.106,-.098,z-.002,z+.012,bev=.001,grp='counter',lm=.3)
FC.box('tube',g0+.12,g1-.12,-.075,-.055,CT-.062,CT-.052,bev=0); lamp('AREA',FC.P((g0+g1)/2,-.09,CT-.075),20,(1,.82,.58),size=2.6,sy=.04)
# sweets, stacked by someone in a hurry
def candybox(i,loc,rz=0,s=(.105,.045,.155)):
    bm=bmesh.new(); bmesh.ops.create_cube(bm,size=1); bmesh.ops.bevel(bm,geom=bm.edges[:],offset=.012,segments=1,affect='EDGES'); u=bm.loops.layers.uv.verify(); bm.normal_update(); cx,cy=(i%4)*.25,.5-(i//4)*.5
    for f in bm.faces:
        n=f.normal
        for lp in f.loops:
            c=lp.vert.co
            if abs(n.y)>.5: a,b=(c.x*(-1 if n.y>0 else 1)+.5,c.z+.5)
            elif abs(n.x)>.5: a,b=(.03+.04*(c.y+.5),c.z+.5)
            else: a,b=(c.x+.5,.965+.03*(c.y+.5)*.9)
            lp[u].uv=(cx+(.012+a*.976)*.25,cy+(.012+min(b,1)*.976)*.5)
    bmesh.ops.transform(bm,matrix=Matrix.Translation(Vector(loc)+Vector((0,0,s[2]/2)))@Matrix.Rotation(rz,4,'Z')@Matrix.Diagonal((*s,1)),verts=bm.verts); return obj('candy',bm,'candy','prop',lm=.7)
for z,dep,rows in((.265,.50,3),(.532,.40,2),(.772,.32,2)):
    u=g0+.14; k=0
    while u<g1-.16:
        i=[0,3,1,5,2,7,4,6][(k+int(z*10))%8]; n=2
        for c in range(n):
            for r in range(rows): 
                if random.random()>.06: candybox(i,FC.P(u+c*.116,-.16-r*.075-random.random()*.01,z),random.gauss(0,.05))
            if random.random()>.55: candybox(i,FC.P(u+c*.116,-.18,z+.156),random.gauss(0,.09))
        u+=n*.116+.045; k+=1
        if u>(g0+g1)/2-.10 and u<(g0+g1)/2+.02: u=(g0+g1)/2+.09
box('blackmarble',-CX-.06,CF-.07,CT-.04,CX+.06,CF+.76,CT,bev=.012,seg=4,grp='counter')
tube('brass',[(-CX+.1,CF-.16,.17),(CX-.1,CF-.16,.17)],.022,grp='counter',n=16)
for i in range(7):
    x=-CX+.25+i*(W-.5)/6; tube('brass',[(x,CF-.16,.17),(x,CF-.05,.17),(x,CF+.02,.17)],.012,grp='counter')
# ── back bar
BY=YB-.62; box('rosewood',-3.4,BY,.0,3.4,YB,.90,bev=.004,grp='counter',grain=1)
for i in range(8): box('rosewood',-3.36+i*.843,BY-.02,.10,-3.36+i*.843+.80,BY+.01,.86,bev=.006,grp='counter'); lathe('brass',[(0,0),(.013,.002),(.016,.012),(.010,.02),(.006,.03)][::-1],(-3.36+i*.843+(.72 if i%2==0 else .08),BY-.05,.55),n=16,grp='counter',M=Matrix.Rotation(-math.pi/2,4,'X'),lm=.3)
box('blackmarble',-3.45,BY-.03,.90,3.45,YB,.935,bev=.008,seg=3,grp='counter')
FBk=Fr((-3.3,YB-.07,0),(1,0,0),(0,-1,0)); FBk.pic('mirror',0.06,6.54,1.02,2.06,.0,grp='prop'); 
for u in(0,3.27,6.54): FBk.box('brass',u,u+.06,-.02,.03,.94,2.14,bev=.006,grp='counter')
FBk.box('brass',0,6.6,-.02,.03,2.07,2.12,bev=.006,grp='counter',grain=1)
for z in(1.38,1.74):
    FBk.box('glass',.06,6.54,.01,.20,z,z+.012,bev=.001,grp='glass')
    for u in(.6,2.4,4.2,6.0): FBk.box('brass',u,u+.012,.0,.19,z-.02,z,bev=.002,grp='counter',lm=.3)
cup=lambda x,y,z,s=1,n=6:[lathe('bucket',[(.030*s,0),(.0325*s,.004),(.041*s,.098*s),(.0425*s,.10*s)],(x,y,z+k*.013*s),n=24,uvr=1,rz=random.random()*6,lm=.35) for k in range(n)]
for i in range(9): cup(-3.05+i*.115,YB-.18,1.395,1,5+random.randint(0,7))
for i in range(6): cup(-1.75+i*.17,YB-.19,1.755,1.55,3+random.randint(0,4))
for i in range(16): candybox((i*5)%8,(.35+i*.125,YB-.17,1.395),random.gauss(0,.08))
for i in range(11): candybox((i*3+1)%8,(-.35+i*.15,YB-.17,1.755),random.gauss(0,.06),(.13,.05,.19))
for k,(x,z) in enumerate(((2.75,1.395),(2.3,1.755),(2.9,1.755))): model('brass_vase_03' if k==1 else 'brass_vase_01',(x,YB-.17,z-.0),sc=.55 if k==1 else .7,lm=.4)
model('wine_bottles_01',(2.55,YB-.17,1.395),lm=.4)
# menu light box
box('black',-3.2,YB-.26,2.24,3.2,YB,3.14,bev=.01,grp='counter'); quad('menu',[(-3.15,YB-.262,2.29),(3.15,YB-.262,2.29),(3.15,YB-.262,3.09),(-3.15,YB-.262,3.09)],grp='sign')
for (a,b,c,d) in((-3.2,3.2,2.24,2.29),(-3.2,3.2,3.09,3.14)): box('brass',a,YB-.285,c,b,YB-.25,d,bev=.006,grp='counter',grain=1)
for x in(-3.2,-1.075,1.05,3.15): box('brass',x,YB-.283,2.29,x+(.05 if abs(x)>3 else .025),YB-.25,3.09,bev=.005,grp='counter')
# ── popcorn: one kernel made five ways, then a lot of them
def kernel(k):
    r=random.Random(k*7+1); mb=bpy.data.metaballs.new('m'); mb.resolution=.09; mb.threshold=.35; o=bpy.data.objects.new('m',mb); COL.objects.link(o)
    for i in range(7+k%3):
        e=mb.elements.new(); v=Vector((r.gauss(0,1),r.gauss(0,1),r.gauss(0,.8))); v.normalize(); e.co=v*r.uniform(.30,.62); e.radius=r.uniform(.38,.62)
    e=mb.elements.new(); e.co=(0,0,0); e.radius=.7; bpy.context.view_layer.update(); me=bpy.data.meshes.new_from_object(o.evaluated_get(bpy.context.evaluated_depsgraph_get())); bpy.data.objects.remove(o)
    bm=bmesh.new(); bm.from_mesh(me)
    for v in bm.verts: v.co+=v.normal*(.055*math.sin(v.co.x*11+k)*math.sin(v.co.y*10)*math.sin(v.co.z*12+1))
    bm.to_mesh(me); bm.free(); o=bpy.data.objects.new('k',me); COL.objects.link(o); m=o.modifiers.new('d','DECIMATE'); m.ratio=min(1,190/len(me.polygons)); bpy.context.view_layer.update(); m2=bpy.data.meshes.new_from_object(o.evaluated_get(bpy.context.evaluated_depsgraph_get())); bpy.data.objects.remove(o)
    for p in m2.polygons: p.use_smooth=True
    rad=max(v.co.length for v in m2.vertices); m2.transform(Matrix.Scale(1/rad,4)); m2.materials.clear(); m2.materials.append(bpy.data.materials['pop1']); m2.name=f'kern{k}'; return m2
KERN=[kernel(k) for k in range(5)]; KI=[]
def kern_at(p,s):
    k=random.randrange(5); o=bpy.data.objects.new('kern',KERN[k]); o.matrix_world=Matrix.Translation(p)@Euler([random.random()*6.3 for _ in range(3)]).to_matrix().to_4x4()@Matrix.Scale(s,4); COL.objects.link(o); KI.append(o); o['k']=k
PX,PY=-2.72,CF+.36
def popmachine(X,Y,Z):
    w,d=.37,.29; box('enamel',X-w,Y-d,Z,X+w,Y+d,Z+.24,bev=.018,seg=4,grp='counter'); box('brass',X-w-.004,Y-d-.004,Z+.235,X+w+.004,Y+d+.004,Z+.25,bev=.004,grp='counter')
    box('black',X-.17,Y-d-.008,Z+.045,X+.17,Y-d+.01,Z+.19,bev=.006,grp='counter'); box('brass',X-.05,Y-d-.03,Z+.115,X+.05,Y-d-.014,Z+.128,bev=.004,grp='counter')
    for a in(-1,1):
        for b in(-1,1): box('steel',X+a*(w-.012)-.012,Y+b*(d-.012)-.012,Z+.25,X+a*(w-.012)+.012,Y+b*(d-.012)+.012,Z+.92,bev=.003,grp='counter')
    for q in([(X-w+.02,Y-d+.012),(X+w-.02,Y-d+.012)],[(X+w-.012,Y-d+.02),(X+w-.012,Y+d-.02)],[(X-w+.012,Y+d-.02),(X-w+.012,Y-d+.02)]): glassp([(*q[0],Z+.25),(*q[1],Z+.25),(*q[1],Z+.92),(*q[0],Z+.92)])
    box('steel',X-w+.02,Y+d-.02,Z+.25,X+w-.02,Y+d-.012,Z+.92,bev=0,grp='counter'); box('steel',X-w+.02,Y-d+.02,Z+.25,X+w-.02,Y+d-.02,Z+.262,bev=.002,grp='counter')
    # canopy
    for i,(o,z0,z1) in enumerate(((.012,.92,.955),(.0,.955,1.11),(.02,1.11,1.14),(-.03,1.14,1.19),(-.09,1.19,1.225))): box('brass' if i in(0,2) else 'enamel',X-w-o,Y-d-o,Z+z0,X+w+o,Y+d+o,Z+z1,bev=.008,seg=3,grp='counter')
    quad('s_pop',[(X-.30,Y-d-.0015,Z+.968),(X+.30,Y-d-.0015,Z+.968),(X+.30,Y-d-.0015,Z+1.098),(X-.30,Y-d-.0015,Z+1.098)],grp='prop')
    lathe('brass',[(.0,.0),(.03,.0),(.035,.01),(.018,.025),(.03,.045),(.03,.065),(.0,.085)][0:1]+[(.035,0),(.036,.01),(.018,.025),(.032,.045),(.028,.068),(.0,.085)],(X,Y,Z+1.225),n=20,grp='counter')
    # kettle, hung from the roof
    KX,KZ=X+.04,Z+.62; lathe('steel',[(0,0),(.10,.004),(.115,.018),(.12,.05),(.12,.135),(.125,.14),(.125,.148),(.05,.17),(0,.172)],(KX,Y,KZ),grp='counter'); tube('steel',[(KX-.135,Y,KZ+.07),(KX-.16,Y,KZ+.07),(KX-.16,Y,Z+.92)],.008,grp='counter'); tube('steel',[(KX+.12,Y,KZ+.07),(KX+.16,Y,KZ+.07),(KX+.16,Y,Z+.92)],.008,grp='counter'); tube('black',[(KX,Y-.12,KZ+.05),(KX,Y-.20,KZ+.02)],.011,grp='counter')
    lathe('bulb',[(0,0),(.022,.012),(.027,.035),(.012,.06)],(X-.22,Y-.05,Z+.86)); lamp('POINT',(X-.22,Y-.07,Z+.85),9,(1,.66,.34),.03); lamp('POINT',(X+.22,Y-.07,Z+.87),5,(1,.66,.34),.03)
    for i in range(1150):
        a=random.random()*6.3; r=math.sqrt(random.random()); x=r*math.cos(a)*.335; y=r*math.sin(a)*.25; x=max(-.325,min(.325,x*1.25)); y=max(-.245,min(.245,y*1.25)); top=.06+.21*math.exp(-((x+.05)**2/.055+(y-.03)**2/.045)); lay=random.random()**.35
        kern_at((X+x,Y+y,Z+.272+lay*top),random.uniform(.0125,.019))
popmachine(PX,PY,CT)
def bucket(x,y,z,s=1,full=True):
    lathe('bucket',[(.058*s,0),(.060*s,.004),(.085*s,.185*s),(.087*s,.19*s)],(x,y,z),n=40,uvr=1,lm=1,rz=-2.4); lathe('bucket',[(0,.004),(.058*s,.004)],(x,y,z),n=40)
    if full:
        for i in range(int(110*s)): a=random.random()*6.3; r=math.sqrt(random.random())*.078*s; kern_at((x+r*math.cos(a),y+r*math.sin(a),z+(.168+.050*(1-(r/(.082*s))**2)*random.uniform(.55,1))*s),random.uniform(.0125,.018))
bucket(-2.13,CF+.14,CT); bucket(-1.93,CF+.27,CT,.8)
# on the counter
model('CashRegister_01',(2.62,CF+.38,CT),rz=0,lm=1.0)
def dispenser(x,y):
    lathe('steel',[(.05,0),(.052,.006),(.05,.012),(.045,.02),(.045,.17),(.048,.175),(.044,.175),(.044,.03),(0,.03)],(x,y,CT),grp='counter')
    for i in range(26): a=random.random()*6.3; r=random.random()*.034; t=random.uniform(-.05,.05); tube('ivory' if i%3 else 'enamel',[(x+r*math.cos(a),y+r*math.sin(a),CT+.035),(x+r*math.cos(a)*1.25+t*.2,y+r*math.sin(a)*1.25,CT+.235+random.random()*.01)],.0032,n=8,lm=.15)
dispenser(-1.5,CF+.2); dispenser(1.95,CF+.22)
# soda machine on the back bar
sx=2.15
box('steel',sx-.34,BY+.05,.935,sx+.34,BY+.50,1.53,bev=.02,seg=4,grp='counter'); box('black',sx-.30,BY+.0,.945,sx+.30,BY+.07,.975,bev=.004,grp='counter'); box('enamel',sx-.31,BY+.035,1.33,sx+.31,BY+.06,1.50,bev=.01,grp='counter')
for i in range(4): x=sx-.225+i*.15; box('black',x-.022,BY-.03,1.215,x+.022,BY+.06,1.30,bev=.008,seg=3,grp='counter'); tube('steel',[(x,BY-.01,1.215),(x,BY-.01,1.175)],.008,grp='counter'); box('ivory',x-.026,BY-.036,1.245,x+.026,BY-.028,1.29,bev=.003,grp='counter')
# three brass shades over the counter
for x in(-1.9,0,1.9):
    y=CF+.25; z=2.42; lathe('brass',[(.17,0),(.172,.004),(.165,.03),(.13,.09),(.07,.14),(.032,.165),(.03,.21),(.0,.215)],(x,y,z),n=48,lm=.6); lathe('ivory',[(.0,.150),(.05,.142),(.12,.088),(.158,.03),(.166,.002)],(x,y,z-.0),n=48,lm=.4); lathe('bulb',[(0,.03),(.03,.045),(.036,.075),(.018,.115)],(x,y,z)); tube('black',[(x,y,z+.21),(x,y,ZC)],.005,lm=.2); lathe('brass',[(.055,-.03),(.055,-.005),(.05,0)],(x,y,ZC-.0),n=24,lm=.3); lamp('SPOT',(x,y,z+.03),120,W30,.04,spot=132,blend=.6)
# ═════════ the chalkboard
FBd=Fr((XL,4.475,0),(0,1,0),(1,0,0)); bw,bh=3.05,1.76; bz=1.27
FBd.box('cherry',-.09,bw+.09,0,.072,bz-.09,bz+bh+.09,bev=.004,grp='wood',grain=1); q=FBd.pic('board',0,bw,bz,bz+bh,.078,grp='flat',lm=1.6)
for (a,b,c,d,g) in((-.10,0,bz-.10,bz+bh+.10,0),(bw,bw+.10,bz-.10,bz+bh+.10,0),(0,bw,bz-.10,bz,1),(0,bw,bz+bh,bz+bh+.10,1)): FBd.box('cherry',a,b,.0,.112,c,d,bev=.014,seg=3,grain=g)
FBd.box('cherry',-.02,bw+.02,.05,.20,bz-.115,bz-.09,bev=.006,grain=1)
for i,(u,m) in enumerate(((.4,'ivory'),(.47,'ivory'),(1.1,'ivory'),(2.3,'enamel'),(2.42,'ivory'))): a=FBd.P(u,.155,bz-.082); tube(m,[a,a+Vector((.01*(i%2),.07,0))],.006,lm=.2)
FBd.box('cherry',1.6,1.76,.12,.18,bz-.09,bz-.045,bev=.006); FBd.box('black',1.6,1.76,.122,.178,bz-.052,bz-.04,bev=.003)
for u in(.55,1.525,2.5):
    zt=bz+bh+.19; tube('brass',[FBd.P(u,.03,zt),FBd.P(u,.14,zt+.09),FBd.P(u,.33,zt+.10),FBd.P(u,.42,zt+.04)],.008); tube('brass',[FBd.P(u-.2,.42,zt+.02),FBd.P(u+.2,.42,zt+.02)],.032,n=18); FBd.box('bulb',u-.18,u+.18,.408,.432,zt-.016,zt-.010,bev=0); lamp('AREA',FBd.P(u,.40,zt-.03),26,W30,size=.36,sy=.05,rot=Vector((-.52,0,-1)).to_track_quat('-Z','Y').to_euler())
# ═════════ ticket machines
def kiosk(y,live=True):
    F=Fr((XL+.12,y-.34,0),(0,1,0),(1,0,0)); w=.68
    F.box('rosewood',0,w,0,.36,.08,1.98,bev=.012,seg=3,grp='counter'); F.box('black',.03,w-.03,.02,.33,0,.09,bev=0,grp='counter'); F.box('brass',-.004,w+.004,-.0,.364,.10,.13,bev=.004,grp='counter',grain=1)
    F.box('brass',.05,w-.05,.35,.372,.93,1.75,bev=.010,seg=3,grp='counter'); F.box('blackgloss',.066,w-.066,.36,.376,.946,1.734,bev=.003,grp='counter'); F.pic('kiosk',.09,w-.09,.965,1.715,.3775,grp='sign')
    F.box('brass',.17,w-.17,.352,.366,.70,.83,bev=.006,grp='counter'); F.box('black',.20,w-.20,.36,.368,.757,.773,bev=.001,grp='counter')
    F.box('steel',.17,w-.17,.33,.44,.60,.612,bev=.003,grp='counter'); F.box('steel',.17,w-.17,.43,.442,.60,.64,bev=.003,grp='counter')
    F.box('black',.05,w-.05,.34,.37,1.80,1.945,bev=.004,grp='counter'); F.pic('s_tix',.06,w-.06,1.812,1.933,.3715,grp='sign'); F.box('rosewood',-.02,w+.02,0,.385,1.98,2.02,bev=.008,grp='counter',grain=1); lamp('AREA',F.P(w/2,.42,1.34),2.2,(1,.80,.55),size=.5,sy=.7,rot=(math.pi/2,0,math.pi/2+0) if 0 else Vector((1,0,0)).to_track_quat('-Z','Y').to_euler())
kiosk(.78); kiosk(1.62)
# ═════════ sofa side
model('sofa_02',(XR-.52,2.55,0),rz=-math.pi/2,lm=1.6)
FS_=Fr((XR,0,0),(0,-1,0),(-1,0,0))
FS=FS_; 
picframe(FS,'poster0',-1.01,2.13,.86,1.29); picframe(FS,'poster8',-3.03,2.13,.86,1.29); picframe(FS,'poster2',-5.04,2.13,.86,1.29); picframe(FS,'poster4',-9.11,2.13,.86,1.29)
picframe(FL,'poster3',3.6,2.13,.86,1.29); picframe(FL,'poster6',8.4,2.13,.86,1.29); picframe(FB,'poster7',1.35,2.13,.80,1.20); picframe(FB,'poster1',9.45,2.13,.80,1.20)
model('potted_plant_02',(XR-.42,.62,0),sc=1.5,lm=.8); model('pachira_aquatica_01',(0,0,-50),lm=.1,drop=('_a','_b','_c','_d')) if 0 else None
model('korean_public_payphone_01',(XR-.075,10.1,1.26),rz=-math.pi/2,lm=.6) 
model('korean_fire_extinguisher_01',(XL+.28,9.75,0),rz=.6,lm=.5)
# an old projector on show, on a plinth in the middle, roped
QX=4.25
box('rosewood',QX+-.40,4.37,0,QX+.40,5.07,.10,bev=.012,grp='counter',grain=1); box('rosewood',QX+-.34,4.43,.10,QX+.34,5.01,.80,bev=.004,grp='counter'); box('rosewood',QX+-.40,4.37,.80,QX+.40,5.07,.84,bev=.010,seg=3,grp='counter',grain=1); box('leather',QX+-.36,4.41,.838,QX+.36,5.03,.846,bev=.004,grp='counter')
model('filmstrip_projector_8mm',(QX,4.72,.846),rz=.5,sc=1.7,lm=.8,drop=('cord','cable','plug'))
def post(x,y): lathe('brass',[(.17,0),(.172,.008),(.165,.02),(.06,.045),(.028,.06),(.024,.10),(.024,.84),(.03,.85),(.034,.87),(.03,.89),(.024,.90),(.03,.915),(.042,.94),(.042,.965),(.025,.99),(0,.997)],(x,y,0),n=32,lm=.8)
def rope(a,b,sag=.26):
    pts=[(a[0]+(b[0]-a[0])*t,a[1]+(b[1]-a[1])*t,.875-sag*(1-(2*t-1)**2)) for t in [i/22 for i in range(23)]]; tube('velvet',pts,.021,n=14,lm=.6)
    for p,q in((pts[0],pts[1]),(pts[-1],pts[-2])): tube('brass',[p,tuple(p[i]+(q[i]-p[i])*1.3 for i in range(3))],.026,n=14,lm=.3)
RP=[(QX+.75,3.98),(QX-.72,3.98),(QX-.72,5.46),(QX+.75,5.46)]
for p in RP: post(*p)
for i in range(3): rope(RP[i],RP[i+1])
# ═════════ the way to the screens
def drape(x,y0,y1,z0,z1,side,n=130,m=36):
    """velvet hung at an opening and tied back. side: which end it's gathered to"""
    bm=bmesh.new(); g=[]; Wd=y1-y0
    for j in range(m+1):
        z=z1+(z0-z1)*j/m; h=(z-z0)/(z1-z0); tie=.40; k=1-.60*math.exp(-((h-tie)/.20)**2)-(.22 if h<tie else 0)*min(1,(tie-h)/.25); w=Wd*max(.32,k); row=[]
        for i in range(n+1):
            t=i/n; y=(y0+t*w) if side<0 else (y1-t*w); am=.055*(1-.35*h)+.012; d=am*math.sin(t*math.pi*2*7.5+.5*math.sin(3*t+h*2))+.014*math.sin(t*41+h*5); row.append(bm.verts.new((x+d,y,z)))
        g.append(row)
    u=bm.loops.layers.uv.verify(); s=MI['velvet']['size']
    for j in range(m):
        for i in range(n):
            f=bm.faces.new((g[j][i],g[j+1][i],g[j+1][i+1],g[j][i+1]))
            for lp,(a,b) in zip(f.loops,((i,j),(i,j+1),(i+1,j+1),(i+1,j))): lp[u].uv=(a/n*Wd*1.9/s,-b/m*(z1-z0)/s)
    bm.normal_update(); obj('velvet',bm,'velvet','flat',lm=1.3)
    zt=z0+.40*(z1-z0); yy=(y0+.0,y0+Wd*.42) if side<0 else (y1,y1-Wd*.42); tube('gilt',[(x-.09,yy[0],zt+.10),(x-.10,(yy[0]+yy[1])/2,zt-.02),(x-.02,yy[1],zt+.05),(x+.08,(yy[0]+yy[1])/2,zt-.02),(x+.09,yy[0],zt+.10)],.016,lm=.3)
drape(XR+.10,CY0+.02,CY0+.95,.02,2.55,-1); drape(XR+.10,CY1-.95,CY1-.02,.02,2.55,1)
tube('brass',[(XR+.10,CY0,2.57),(XR+.10,CY1,2.57)],.02,n=16)
FO=Fr((XR,CY1,0),(0,-1,0),(-1,0,0)); cw=CY1-CY0
for u in(-.0,cw-.10): FO.box('rosewood',u,u+.10,-.14,.05,0,2.62,bev=.008)
FO.box('rosewood',0,cw,-.14,.05,2.55,2.64,bev=.008,grain=1); FO.box('black',.30,cw-.30,.0,.12,2.70,3.0,bev=.006,grp='counter'); FO.pic('s_screens',.33,cw-.33,2.725,2.975,.1215,grp='sign')
for a in((.30,cw-.30,2.69,2.725),(.30,cw-.30,2.975,3.01)): FO.box('brass',a[0],a[1],.11,.135,a[2],a[3],bev=.006,grp='counter',grain=1)
CE=11.6; flat('carpet',[(XR,CY0,0),(CE,CY0,0),(CE,CY1,0),(XR,CY1,0)]); flat('plaster',[(XR,CY1,2.9),(CE,CY1,2.9),(CE,CY0,2.9),(XR,CY0,2.9)])
def cwall(F,L,doors):
    e=[0]+[v for d in doors for v in(d-.92,d+.92)]+[L]
    for i in range(0,len(e),2):
        a,b=e[i],e[i+1]
        if b-a<.1: continue
        F.box('jacquard',a,b,-.02,0,1.2,2.9,bev=0,grp='flat',jit=False); F.run('rosewood',[(.0,0),(.045,0),(.045,.13),(.03,.17),(0,.19)],a,b,0); F.run('rosewood',[(0,0),(.034,0),(.058,.034),(.066,.066),(0,.08)],a,b,1.12); k=max(1,round((b-a)/.75)); w=(b-a)/k
        for j in range(k): panel(F,a+j*w,a+(j+1)*w,.19,1.12)
    F.run('plaster',[(0,0),(.03,0)]+[(.03+d,.01+h) for d,h in OGEE(.09,.11)]+[(.13,.13)],0,L,2.77,grp='flat',grain=0)
    for n,d in enumerate(doors): door(F,d)
DN=[1,2,3,4]
def door(F,u):
    k=DN.pop(0)
    for a,b in((u-.92,u-.80),(u+.80,u+.92)): F.box('rosewood',a,b,-.10,.05,0,2.32,bev=.008)
    F.box('rosewood',u-.92,u+.92,-.10,.05,2.22,2.34,bev=.008,grain=1); F.box('jacquard',u-.92,u+.92,-.02,0,2.34,2.9,bev=0,grp='flat',jit=False)
    for s in(-1,1):
        a,b=(u-.795,u-.004) if s<0 else (u+.004,u+.795); F.box('leather',a,b,-.07,-.03,.01,2.215,bev=.010,seg=3,grp='counter')
        for i in range(4):
            for j in range(11): lathe('brass',[(.012,0),(.008,.007),(0,.009)],F.P(a+.10+i*(.79-.2)/3,-.031,.42+j*.165),n=7,grp='counter',M=(Vector(F.n)).to_track_quat('Z','Y').to_matrix().to_4x4(),lm=.15)
        F.box('brass',a+.03,b-.03,-.032,-.024,.03,.28,bev=.003,grp='counter',grain=1); h=u+s*.10; tube('brass',[F.P(h,-.03,.92),F.P(h,.03,.94),F.P(h,.03,1.36),F.P(h,-.03,1.38)],.014,n=14)
        M=(Vector(F.n)).to_track_quat('Z','Y').to_matrix().to_4x4(); lathe('brass',[(.17,-.01),(.17,.012),(.155,.018),(.14,.010),(.14,-.01)],F.P((a+b)/2,-.03,1.62),n=40,M=M); lathe('blackgloss',[(0,.0),(.145,.0)][::-1],F.P((a+b)/2,-.026,1.62),n=40,M=M)
    F.box('black',u-.05,u+.05,.02,.40,2.40,2.74,bev=.006,grp='counter'); F.box('brass',u-.02,u+.02,-.02,.03,2.52,2.62,bev=.004,grp='counter')
    for q in(-1,1):
        e=[F.P(u+q*.0515,.05,2.42),F.P(u+q*.0515,.37,2.42),F.P(u+q*.0515,.37,2.72),F.P(u+q*.0515,.05,2.72)]; nn=(e[1]-e[0]).cross(e[3]-e[0])
        if nn.dot(F.t*q)<0: e=[e[1],e[0],e[3],e[2]]
        quad(f's_{k}',e,grp='sign')
    n=F.n; lamp('AREA',F.P(u,.16,2.55),12,W30,size=.3,sy=.2,rot=(Vector((0,0,-1))+n*.35).to_track_quat('-Z','Y').to_euler())
cL=CE-XR; cwall(Fr((XR,CY1,0),(1,0,0),(0,-1,0)),cL,[1.75,4.45]); cwall(Fr((CE,CY0,0),(-1,0,0),(0,1,0)),cL,[cL-4.45,cL-1.75]); cwall(Fr((CE,CY1,0),(0,-1,0),(-1,0,0)),cw,[])
picframe(Fr((CE,CY1,0),(0,-1,0),(-1,0,0)),'poster5',cw/2,1.95,.86,1.29,W=9)
for x in(XR+3.1,XR+5.7):
    for y,n in((CY1,-1),(CY0,1)):
        p=(x,y+n*.10,1.95); lathe('ivory',[(.035,0),(.06,.04),(.085,.13),(.09,.15)],p,n=28,lm=.4); lathe('brass',[(0,-.05),(.02,-.045),(.028,-.02),(.038,0),(.03,.004)],p,n=20,lm=.3); tube('brass',[(x,y,1.90),(x,y+n*.05,1.89),(x,y+n*.10,1.91)],.009,lm=.2); lamp('POINT',(x,y+n*.10,2.13),34,W30,.04)
# ═════════ street doors and the street
FD=Fr((-2.68,0,0),(1,0,0),(0,1,0)); 
for i in range(4):
    a=.0+i*1.34; b=a+1.34
    for (p,q,r,s,g) in((a+.015,a+.085,0,2.45,0),(b-.085,b-.015,0,2.45,0),(a+.085,b-.085,0,.24,1),(a+.085,b-.085,2.36,2.45,1)): FD.box('brass',p,q,-.09,-.04,r,s,bev=.006,grain=g)
    glassp([FD.P(b-.08,-.065,.24),FD.P(a+.08,-.065,.24),FD.P(a+.08,-.065,2.36),FD.P(b-.08,-.065,2.36)]); 
    u=a+.17 if i%2 else b-.17; tube('brass',[FD.P(u,-.05,.86),FD.P(u,.01,.88),FD.P(u,.01,1.40),FD.P(u,-.05,1.42)],.013,n=14)
FD.box('brass',0,5.36,-.11,-.02,2.45,2.53,bev=.006,grain=1); FD.box('rosewood',-.05,5.41,-.12,-.0,2.53,2.74,bev=.004,grain=1); FD.box('black',2.43,2.93,-.0,.05,2.54,2.74,bev=.004,grp='counter'); quad('s_exit',[FD.P(2.90,.0515,2.555),FD.P(2.46,.0515,2.555),FD.P(2.46,.0515,2.725),FD.P(2.90,.0515,2.725)],grp='sign')
# outside: a real street at night, on a curved sheet
bm=bmesh.new(); u_=bm.loops.layers.uv.verify(); n=40; R=9.0; pr=None
mat('street',(ART+'street.jpg',None,None),1,rough=1,emit=.8,emap=ART+'street.jpg'); MI['street']['ds']=True
for i in range(n+1):
    a=-math.pi*.5+math.pi*i/n; x=R*math.sin(a); y=-R*math.cos(a)*.75-.4; uu=.30+.40*i/n; c=(bm.verts.new((x,y,-1.6)),bm.verts.new((x,y,7.0)),uu)
    if pr: 
        f=bm.faces.new((pr[0],c[0],c[1],pr[1]))
        for lp,t in zip(f.loops,((pr[2],.33),(c[2],.33),(c[2],.80),(pr[2],.80))): lp[u_].uv=t
    pr=c
obj('street',bm,'street','sign'); flat('blackmarble',[(-4,-3.2,-.02),(4,-3.2,-.02),(4,-.0,-.02),(-4,-.0,-.02)],lm=.4)
lamp('AREA',(0,-1.4,2.9),45,(1,.80,.55),size=5,sy=1.6)
# chandelier light: one in each shade
cz=CH[0]; 
for i in range(6): a=math.pi/3*i+CHA; lamp('POINT',(CHR*math.cos(a),4.9+CHR*math.sin(a),CHZ),62,W30,.045)
lamp('AREA',(0,4.9,3.62),230,(1,.76,.50),size=5.4,sy=5.0); lamp('AREA',(0,10.0,3.6),70,(1,.76,.50),size=7,sy=1.6)
lamp('AREA',(XR+3.1,7.1,2.85),26,(1,.76,.50),size=4.6,sy=.7); lamp('AREA',(3.9,3.0,3.55),40,(1,.76,.50),size=1.6,sy=3)
W_=bpy.data.worlds.new('w'); S.world=W_; W_.use_nodes=True; bg=W_.node_tree.nodes.get('Background') or W_.node_tree.nodes.new('ShaderNodeBackground'); bg.inputs[0].default_value=(.06,.045,.036,1); bg.inputs[1].default_value=.4
S.render.engine='CYCLES'; S.cycles.device='CPU'; S.cycles.use_denoising=True; S.cycles.denoiser='OPENIMAGEDENOISE'; S.cycles.max_bounces=7; S.cycles.diffuse_bounces=4; S.cycles.glossy_bounces=4; S.cycles.transmission_bounces=6; S.cycles.caustics_reflective=False; S.cycles.caustics_refractive=False; S.cycles.sample_clamp_indirect=6; S.render.threads_mode='AUTO'
S.view_settings.view_transform='AgX'; S.view_settings.look='AgX - Medium High Contrast'; S.view_settings.exposure=float(os.environ.get('EXP','0'))
def cam(loc,to,fov=70):
    c=bpy.data.cameras.new('c'); c.lens_unit='FOV'; c.angle=math.radians(fov); o=bpy.data.objects.new('c',c); COL.objects.link(o); o.location=loc; o.rotation_euler=(Vector(to)-Vector(loc)).to_track_quat('-Z','Y').to_euler(); S.camera=o
print('objects',len(OBJ),'tris',sum(sum(len(p.vertices)-2 for p in o.data.polygons) for o in OBJ),'kernels',len(KI))
V={'in':((-.9,1.1,1.62),(.5,9.5,1.45),78),'left':((2.2,6.9,1.62),(-5.2,4.2,1.5),74),'snack':((-1.0,7.6,1.62),(-1.4,11,1.25),70),'right':((-3.2,3.0,1.62),(5.4,5.4,1.5),76),'close':((-1.9,8.75,1.45),(-2.75,10.1,1.38),52),'back':((1.8,9.0,1.62),(-1.5,0,1.5),78),'hall':((5.2,7.1,1.6),(11.6,7.1,1.45),70),'ch':((1.5,3.2,1.7),(0,4.9,3.0),50),'kiosk':((-3.6,1.7,1.5),(-5.4,1.2,1.3),62),'chalk':((-2.6,6.1,1.62),(-5.4,6.1,1.95),70)}
if os.environ.get('SHOT'):
    w,h=map(int,os.environ.get('RES','960x540').split('x')); S.render.resolution_x=w; S.render.resolution_y=h; S.cycles.samples=int(os.environ.get('SPP','48')); os.makedirs(A+'out',exist_ok=True)
    import time
    for k in os.environ['SHOT'].split(','): cam(*V[k]); S.render.filepath=A+f'out/{k}.png'; t=time.time(); bpy.ops.render.render(write_still=True); print('shot',k,round(time.time()-t,1))
if os.environ.get('STAT'):
    from collections import Counter
    c=Counter()
    for o in OBJ: c[o.name.split('.')[0]+'/'+o['grp']]+=sum(len(p.vertices)-2 for p in o.data.polygons)
    print(c.most_common(30))
if os.environ.get('SAVE'): bpy.ops.wm.save_as_mainfile(filepath=A+'room.blend')
