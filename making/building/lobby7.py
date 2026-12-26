CHAIRFIX=0
exec(open('/home/claude/cine2/kit.py').read()); A4='/home/claude/cine4/'; AR=A4+'art/'
exec(open(A4+'snacks.py').read())
def redo(n,*a,**k): bpy.data.materials.remove(bpy.data.materials[n]) if n in bpy.data.materials else None; mat(n,*a,**k)
redo('rosewood',ph('rosewood_veneer1'),1.3,(.66,.46,.36),rough=.80,coat=.35); redo('velvet',ph('velour_velvet'),.8,(.66,.27,.26),sheen=.7,ds=True); redo('plaster',ph('plastered_wall_04'),2.6,(.78,.60,.42),nstr=.8); redo('jacquard',(ART+'jacq_d.jpg',)+ph('quatrefoil_jacquard_fabric')[1:],.62,(1.0,1.02,.96),sheen=.3)
redo('cove',tint=(1,.50,.20),emit=2.6); redo('bulb',tint=(1,.62,.30),emit=13)
mat('shade',(AR+'shade.jpg',None,None),1,rough=.8,emit=4.2,emap=AR+'shade.jpg'); mat('dome',(AR+'dome.jpg',None,None),1,rough=.35,emit=5,emap=AR+'dome.jpg'); mat('fire',(AR+'fire.jpg',None,None),1,rough=1,emit=5,emap=AR+'fire.jpg'); mat('rug',(AR+'rug.jpg',ph('wool_boucle')[1],None),1,(1.5,1.35,1.2),rough=1); mat('stone',ph('white_plaster_02'),1.2,(.105,.088,.075),rough=.8); mat('soot',(None,None,None),1,(.010,.008,.007),rough=1); mat('ember',(None,None,None),1,(1,.20,.03),emit=5); mat('log',ph('dark_wood'),.5,(.35,.25,.2),rough=1)
WARM=(1,.60,.30); DIMW=(1,.52,.23); LH=[]
S2=open('/home/claude/cine2/scene2.py').read(); S1=open('/home/claude/cine2/scene.py').read()
def cutsrc(s,a,b): i=s.index(a); return s[i:s.index(b,i)]
ND_=lambda n:(None,None,None)
# ── screens: whatever they show tonight is drawn by the game; these are what the light bake sees
for i in range(16):
    f=f'poster{i%9}.jpg'; m=bpy.data.materials.get(f'poster{i}')
    if m: bpy.data.materials.remove(m)
    mat(f'poster{i}',(ART+f,None,None),1,rough=.25,emit=2.0,emap=ART+f)
for i in range(4): mat(f'ad{i}',(AR+'ad_deep.jpg',None,None),1,rough=.25,emit=1.9,emap=AR+'ad_deep.jpg')
for i in range(3): mat(f'menu{i}',(AR+f'menu{i}.jpg',None,None),1,rough=.3,emit=2.4,emap=AR+f'menu{i}.jpg')
for k,e in(('board',1.7),('kiosk',1.4)):
    bpy.data.materials.remove(bpy.data.materials[k]); mat(k,(ART+k+'.jpg',None,None),1,rough=.25,emit=e,emap=ART+k+'.jpg')
for k,e in(('s_wc',2.2),('s_all',2.4),('s_order',2.0),('s_tick',2.2),('s_pos',1.8),('s_soda',1.8)): mat(k,(AR+k+'.jpg',None,None),1,rough=.3,emit=e,emap=AR+k+'.jpg')
for k in range(1,5): mat(f'door{k}',(ART+f's_{k}.jpg',None,None),1,rough=.3,emit=2.0,emap=ART+f's_{k}.jpg')
mat('tile',(AR+'tile_d.jpg',AR+'tile_n.jpg',AR+'tile_r.jpg'),.6,(1.15,1.15,1.1),rough=1.0,nstr=.8)
mat('porcelain',tint=(.82,.80,.75),rough=.12,coat=.5); mat('led',tint=(1,.50,.20),emit=2.4); mat('ledcool',tint=(1,.70,.44),emit=4)
mat('slushb',tint=(.02,.16,.62),rough=.25,emit=.25); mat('slushr',tint=(.62,.02,.05),rough=.25,emit=.25)
for k in('deep','lamp'): mat('cut_'+k,(AR+f'cut_{k}.jpg',None,None),1,rough=.55)
mat('card',tint=(.62,.52,.38),rough=.9)
XL,XR,YB,ZC=-5.4,5.4,12.0,3.72; HX1,CY0,CY1,HZ=20.4,5.35,8.85,3.05
# ═════════ the lobby's shell: as it was, with a wide way through on the right
src=cutsrc(S1,"# floor\n","# the chandelier"); src=src.replace("CY0,CY1=6.05,8.15","").replace("wall(FRt,0,YB-CY1,2,ends=(True,True))","wall(FRt,0,YB-CY1,1,ends=(True,True))").replace("wall(FRt,YB-CY0,YB,3)","wall(FRt,YB-CY0,YB,2)").replace("head(FRt,YB-CY1,YB-CY0,2.62)","head(FRt,YB-CY1,YB-CY0,2.80)"); exec(src)
exec(cutsrc(S1,"# the chandelier","exec(open(A+'scene2.py')"))
def dpost(F,mt,u,z=1.62,w=.92,h=1.38,glow_=3.0):
    """a screen where a framed poster used to hang: black glass, a thin line of brass"""
    F.box('blackgloss',u-w/2-.035,u+w/2+.035,.0,.052,z-h/2-.035,z+h/2+.035,bev=.008,seg=3,grp='counter'); F.pic(mt,u-w/2,u+w/2,z-h/2,z+h/2,.0535,grp='sign')
    for a,b,c,d,g in((u-w/2-.047,u-w/2-.035,z-h/2-.047,z+h/2+.047,0),(u+w/2+.035,u+w/2+.047,z-h/2-.047,z+h/2+.047,0),(u-w/2-.035,u+w/2+.035,z-h/2-.047,z-h/2-.035,1),(u-w/2-.035,u+w/2+.035,z+h/2+.035,z+h/2+.047,1)): F.box('brass',a,b,.0,.060,c,d,bev=.003,grp='counter',grain=g)
    n=F.n; lamp('AREA',F.P(u,.10,z),glow_*w*h*2.2,(1,.90,.78),size=w,sy=h,rot=n.to_track_quat('-Z','Z').to_euler() if 0 else (n).to_track_quat('-Z','Y').to_euler())
# ═════════ the counter
CX,CF,CT=3.5,9.75,.72; W=2*CX; FC=Fr((-CX,CF,0),(1,0,0),(0,-1,0))
def glassp(pts,**k): return quad('glass',pts,grp='glass')
g0,g1=2.45,4.75
box('black',-CX+.06,CF+.07,0,CX-.06,CF+.7,.10,bev=0,grp='counter'); FC.box('led',.10,W-.10,-.085,-.075,.045,.060,bev=0,grp='sign')
for a,b in((0,g0),(g1,W)):
    FC.box('rosewood',a,b,-.70,-.035,.10,CT-.05,bev=.002,grp='counter'); n=int((b-a)/.062)
    for i in range(n): u=a+(i+.5)*(b-a)/n; tube('rosewood',[FC.P(u,-.030,.12),FC.P(u,-.030,CT-.085)],.0265,grp='counter',n=8)
    FC.box('brass',a,b,-.03,.006,.10,.122,bev=.003,grp='counter',grain=1)
FC.box('led',.02,W-.02,-.012,-.004,CT-.062,CT-.052,bev=0,grp='sign'); lamp('AREA',FC.P(W/2,.03,CT-.07),34,(1,.80,.55),size=6.8,sy=.03)
FC.box('rosewood',g0,g1,-.70,-.02,.10,.22,bev=.003,grp='counter',grain=1); FC.box('blackgloss',g0,g1,-.70,-.66,.22,CT-.04,bev=0,grp='counter')
for u in(g0,g1-.03): FC.box('blackgloss',u,u+.03,-.66,-.02,.22,CT-.04,bev=.002,grp='counter')
glassp([FC.P(g0+.03,-.02,.225),FC.P(g1-.03,-.02,.225),FC.P(g1-.03,-.02,CT-.06),FC.P(g0+.03,-.02,CT-.06)])
for z,dd in((.44,.54),): FC.box('glass',g0+.03,g1-.03,-.10-dd,-.08,z,z+.010,bev=.001,grp='glass'); FC.box('brass',g0+.03,g1-.03,-.086,-.078,z-.002,z+.012,bev=.001,grp='counter',lm=.3); FC.box('ledcool',g0+.05,g1-.05,-.094,-.088,z-.006,z-.002,bev=0,grp='sign')
lamp('AREA',FC.P((g0+g1)/2,-.09,CT-.075),24,(1,.88,.70),size=2.2,sy=.04); lamp('AREA',FC.P((g0+g1)/2,-.10,.43),7,(1,.88,.70),size=2.2,sy=.03)
exec(cutsrc(S2,"def candybox","for z,dep,rows in"))
for z,dep,rows in((.225,.50,3),(.452,.40,3)):
    u=g0+.12; k=0
    while u<g1-.14:
        i=[0,3,1,5,2,7,4,6][(k+int(z*10))%8]; moon=(k+int(z*9))%4==1; n=2
        for c in range(n):
            for r in range(rows):
                if random.random()>.05:
                    p=FC.P(u+c*.116,-.14-r*.075-random.random()*.01,z)
                    if moon: put_snack('sweets',p,random.gauss(0,.05),1.08)
                    else: candybox(i,p,random.gauss(0,.05))
        u+=n*.116+.045; k+=1
box('blackmarble',-CX-.06,CF-.07,CT-.04,CX+.06,CF+.76,CT,bev=.012,seg=4,grp='counter')
exec(cutsrc(S2,"def kernel(k):","# on the counter"))                                      # popcorn, its machine, two tubs
# nachos: a warm glass cabinet with trays in it, one out for you
def cabinet(X,Y,Z,w,d,h):
    box('steel',X-w,Y-d,Z,X+w,Y+d,Z+.06,bev=.008,seg=3,grp='counter'); box('blackgloss',X-w,Y-d,Z+h,X+w,Y+d,Z+h+.07,bev=.012,seg=3,grp='counter'); FF_=Fr((X-w,Y-d,0),(1,0,0),(0,-1,0)); FF_.box('brass',0,2*w,-.002,.004,Z+h+.004,Z+h+.012,bev=.001,grp='counter',grain=1)
    for a in(-1,1):
        for b in(-1,1): box('steel',X+a*(w-.010)-.008,Y+b*(d-.010)-.008,Z+.06,X+a*(w-.010)+.008,Y+b*(d-.010)+.008,Z+h,bev=.002,grp='counter')
    for q in([(X-w+.02,Y-d+.01),(X+w-.02,Y-d+.01)],[(X+w-.01,Y-d+.02),(X+w-.01,Y+d-.02)],[(X-w+.01,Y+d-.02),(X-w+.01,Y-d+.02)]): glassp([(*q[0],Z+.06),(*q[1],Z+.06),(*q[1],Z+h),(*q[0],Z+h)])
    box('bulb',X-w*.7,Y-.012,Z+h-.016,X+w*.7,Y+.012,Z+h-.006,bev=0,grp='sign'); lamp('AREA',(X,Y,Z+h-.03),11,(1,.66,.34),size=w*1.5,sy=d*1.2)
NX=-1.42; cabinet(NX,CF+.36,CT,.32,.23,.42); box('glass',NX-.30,CF+.16,CT+.245,NX+.30,CF+.56,CT+.253,bev=.001,grp='glass')
for x,y,z in((-.16,-.03,.062),(.10,-.04,.062),(-.12,-.02,.255),(.14,-.03,.255)): put_snack('nachos',(NX+x,CF+.36+y,CT+z),random.gauss(0,.15))
put_snack('nachos',(NX-.02,CF+.05,CT+.001),.12)
# hot dogs, turning on their rollers
RX=-.52; box('steel',RX-.29,CF+.14,CT,RX+.29,CF+.58,CT+.10,bev=.012,seg=3,grp='counter'); box('blackgloss',RX-.27,CF+.13,CT+.02,RX+.27,CF+.142,CT+.075,bev=.002,grp='counter')
for i in range(8): tube('steel',[(RX-.26,CF+.19+i*.05,CT+.112),(RX+.26,CF+.19+i*.05,CT+.112)],.016,grp='counter',n=12)
for i in range(7):
    for c in(-.13,.13):
        s=Snk(); s.tube([(-.095+.19*k/16,0,0) for k in range(17)],lambda t:.0128*max(.15,(1-abs(2*t-1)**12))**.5,'dog',14); s.obj('snack','prop',Matrix.Translation((RX+c+random.gauss(0,.006),CF+.215+i*.05,CT+.137)))
glassp([(RX-.29,CF+.10,CT+.16),(RX+.29,CF+.10,CT+.16),(RX+.29,CF+.24,CT+.40),(RX-.29,CF+.24,CT+.40)])
for a in(-1,1): tube('steel',[(RX+a*.295,CF+.12,CT+.09),(RX+a*.295,CF+.10,CT+.16),(RX+a*.295,CF+.24,CT+.40),(RX+a*.295,CF+.40,CT+.41)],.006,grp='counter',n=8)
box('bulb',RX-.24,CF+.29,CT+.395,RX+.24,CF+.31,CT+.402,bev=0,grp='sign'); box('steel',RX-.30,CF+.24,CT+.402,RX+.30,CF+.42,CT+.416,bev=.004,grp='counter'); lamp('AREA',(RX,CF+.32,CT+.38),8,(1,.66,.34),size=.5,sy=.1)
box('steel',RX-.12,CF+.0,CT,RX+.12,CF+.085,CT+.030,bev=.004,grp='counter')
for i in(-1,0,1): put_snack('hotdog',(RX+i*.075,CF+.042,CT+.012),random.gauss(0,.1)+math.pi*0)
# the till: a tablet for them, a screen for you
TX_=.42; box('blackgloss',TX_-.09,CF+.16,CT,TX_+.09,CF+.34,CT+.012,bev=.004,seg=3,grp='counter'); tube('steel',[(TX_,CF+.26,CT+.01),(TX_,CF+.26,CT+.20)],.013,grp='counter',n=14)
def slab(c,w,h,tilt,face,mt,t=.013):
    """a tablet: middle, size, leaning back, facing -y (face=1) or +y"""
    M=Matrix.Translation(c)@Matrix.Rotation(0 if face>0 else math.pi,4,'Z')@Matrix.Rotation(-tilt,4,'X'); box('blackgloss',-w/2-.009,0,-h/2-.009,w/2+.009,t,h/2+.009,bev=.005,seg=3,grp='counter',M=M); P=lambda x,z:tuple(M@Vector((x,-.0008,z))); quad(mt,[P(-w/2,-h/2),P(w/2,-h/2),P(w/2,h/2),P(-w/2,h/2)],grp='sign')
slab((TX_,CF+.235,CT+.285),.32,.204,.24,1,'s_pos'); slab((TX_,CF+.285,CT+.30),.32,.204,.24,-1,'s_pos')
# slush: two tanks going round
LX=1.32; box('blackgloss',LX-.31,CF+.12,CT,LX+.31,CF+.58,CT+.20,bev=.014,seg=3,grp='counter'); box('steel',LX-.29,CF+.02,CT,LX+.29,CF+.14,CT+.018,bev=.004,grp='counter')
for i,m in((-1,'slushb'),(1,'slushr')):
    x=LX+i*.15; bm=bmesh.new(); bmesh.ops.create_cube(bm,size=1); bmesh.ops.transform(bm,matrix=Matrix.Translation((x,CF+.33,CT+.335))@Matrix.Diagonal((.225,.36,.25,1)),verts=bm.verts); bmesh.ops.bevel(bm,geom=bm.edges[:],offset=.05,segments=5,affect='EDGES'); bm.normal_update(); cube_uv(bm,1); obj(m,bm,m,'counter')
    box('glass',x-.125,CF+.135,CT+.20,x+.125,CF+.525,CT+.50,bev=.03,seg=4,grp='glass'); box('blackgloss',x-.13,CF+.13,CT+.485,x+.13,CF+.53,CT+.515,bev=.01,grp='counter'); tube('steel',[(x,CF+.14,CT+.24),(x,CF+.085,CT+.24),(x,CF+.085,CT+.19)],.013,grp='counter',n=12); box('steel',x-.03,CF+.070,CT+.25,x+.03,CF+.082,CT+.33,bev=.006,seg=3,grp='counter')
    box('ledcool',x-.10,CF+.20,CT+.478,x+.10,CF+.215,CT+.484,bev=0,grp='sign')
put_snack('slush',(LX+.40,CF+.10,CT),.6)
# soda: one screen, one spout, everything
DX_=2.40; box('blackgloss',DX_-.24,CF+.20,CT,DX_+.24,CF+.60,CT+.70,bev=.022,seg=4,grp='counter'); box('enamel',DX_-.245,CF+.24,CT+.52,DX_+.245,CF+.60,CT+.705,bev=.02,seg=4,grp='counter'); F_=Fr((DX_-.24,CF+.20,0),(1,0,0),(0,-1,0)); F_.pic('s_soda',.055,.425,CT+.285,CT+.68,.0015,grp='sign'); F_.box('brass',.045,.435,-.002,.0012,CT+.275,CT+.69,bev=0,grp='counter')
box('steel',DX_-.18,CF+.02,CT,DX_+.18,CF+.22,CT+.020,bev=.005,grp='counter'); box('blackgloss',DX_-.05,CF+.09,CT+.235,DX_+.05,CF+.22,CT+.275,bev=.012,seg=3,grp='counter'); tube('steel',[(DX_,CF+.12,CT+.24),(DX_,CF+.12,CT+.215)],.010,grp='counter',n=12); lamp('AREA',(DX_,CF+.12,CT+.22),1.2,(1,.93,.84),size=.08)
put_snack('soda',(DX_+.33,CF+.09,CT),.9); 
for i in range(3): put_snack('soda',(DX_+.33+.10*(i%2),CF+.20+.09*i,CT),random.random()*6)
# choc ices: a chest with a glass lid at the end of the counter
ZX,ZY=4.25,9.78; box('porcelain',ZX-.42,ZY,.06,ZX+.42,ZY+.62,.68,bev=.05,seg=5,grp='counter'); box('black',ZX-.38,ZY+.04,0,ZX+.38,ZY+.58,.07,bev=0,grp='counter'); box('brass',ZX-.425,ZY-.005,.58,ZX+.425,ZY+.625,.595,bev=.003,grp='counter')
box('blackgloss',ZX-.36,ZY+.05,.675,ZX+.36,ZY+.57,.686,bev=.002,grp='counter'); 
for i in range(5):
    for j in range(3): put_snack('choc',(ZX-.27+i*.135+random.gauss(0,.006),ZY+.12+j*.145,.702+random.random()*.006),random.gauss(0,.12)+(.0),1.0,rx=-math.pi/2*0,ry=math.pi/2)
for a,b,c,d in((-.40,-.36,.01,.61),(.36,.40,.01,.61),(-.40,.40,.01,.05),(-.40,.40,.57,.61)): box('steel',ZX+a,ZY+c,.675,ZX+b,ZY+d,.752,bev=.004,grp='counter')
glassp([(ZX-.36,ZY+.05,.746),(ZX+.36,ZY+.05,.746),(ZX+.36,ZY+.57,.746),(ZX-.36,ZY+.57,.746)]); lamp('AREA',(ZX,ZY+.31,.78),3,(1,.93,.84),size=.6,sy=.4)
# ── back bar, and the menu on three screens
BY=YB-.62; box('rosewood',-3.4,BY,.0,3.4,YB,.86,bev=.004,grp='counter',grain=1)
for i in range(8): box('blackgloss',-3.36+i*.843,BY-.02,.10,-3.36+i*.843+.80,BY+.01,.82,bev=.006,grp='counter'); FCb=Fr((-3.36+i*.843,BY-.02,0),(1,0,0),(0,-1,0)); FCb.box('brass',.10,.70,.0,.014,.765,.780,bev=.004,grp='counter',grain=1)
box('blackmarble',-3.45,BY-.03,.86,3.45,YB,.895,bev=.008,seg=3,grp='counter')
FBk=Fr((-3.3,YB-.07,0),(1,0,0),(0,-1,0)); FBk.pic('mirror',.06,6.54,.98,1.86,.0,grp='prop'); FBk.box('brass',0,6.6,-.02,.03,1.86,1.90,bev=.006,grp='counter',grain=1); FBk.box('led',.1,6.5,.02,.03,1.845,1.855,bev=0,grp='sign'); lamp('AREA',FBk.P(3.3,.12,1.83),22,(1,.84,.60),size=6,sy=.06)
for z in(1.30,): 
    FBk.box('glass',.06,6.54,.01,.24,z,z+.012,bev=.001,grp='glass')
    for u in(.6,2.4,4.2,6.0): FBk.box('brass',u,u+.012,.0,.22,z-.02,z,bev=.002,grp='counter',lm=.3)
exec(cutsrc(S2,"cup=lambda","for i in range(9): cup("))
for i in range(12): cup(-3.05+i*.115,YB-.19,1.315,1,5+random.randint(0,7))
for i in range(7): cup(-1.45+i*.17,YB-.20,1.315,1.5,3+random.randint(0,3))
for i in range(22): candybox((i*5)%8,(.10+i*.128,YB-.18,1.315),random.gauss(0,.08))
for i in range(5): put_snack('soda',(-.62+i*.10,YB-.18,1.315),i)
model('wine_bottles_01',(3.02,YB-.17,1.315),lm=.4)
FMn=Fr((-3.24,YB-.20,0),(1,0,0),(0,-1,0)); FMn.box('blackgloss',-.03,6.51,-.10,.0,2.08,3.02,bev=.012,seg=3,grp='counter'); FMn.box('brass',-.045,6.525,-.10,.006,2.06,2.08,bev=.004,grp='counter',grain=1); FMn.box('brass',-.045,6.525,-.10,.006,3.02,3.04,bev=.004,grp='counter',grain=1)
for i in range(3): FMn.pic(f'menu{i}',.01+i*2.165,2.14+i*2.165,2.10,3.00,.0015,grp='sign')
lamp('AREA',(0,YB-.32,2.55),30,(1,.90,.78),size=6.3,sy=.8,rot=Vector((0,-1,0)).to_track_quat('-Z','Y').to_euler())
# light over the counter: three brass shades
exec(cutsrc(S2,"for x in(-1.9,0,1.9):","# ═════════ the chalkboard").replace("120,W30","105,W30"))
# ═════════ now showing: one big screen
FBd=Fr((XL,4.475,0),(0,1,0),(1,0,0)); bw,bh=3.05,1.76; bz=1.20
FBd.box('blackgloss',-.05,bw+.05,0,.070,bz-.05,bz+bh+.05,bev=.010,seg=3,grp='counter'); FBd.pic('board',0,bw,bz,bz+bh,.0715,grp='sign')
for (a,b,c,d,g) in((-.066,-.05,bz-.066,bz+bh+.066,0),(bw+.05,bw+.066,bz-.066,bz+bh+.066,0),(-.05,bw+.05,bz-.066,bz-.05,1),(-.05,bw+.05,bz+bh+.05,bz+bh+.066,1)): FBd.box('brass',a,b,.0,.080,c,d,bev=.004,grp='counter',grain=g)
lamp('AREA',FBd.P(bw/2,.14,bz+bh/2),16,(1,.90,.78),size=3,sy=1.7,rot=Vector((1,0,0)).to_track_quat('-Z','Y').to_euler())
# ═════════ ticket machines: a slab of black glass on a fluted foot, a touch screen as tall as you
def kiosk(y):
    F=Fr((XL+.12,y-.36,0),(0,1,0),(1,0,0)); w=.72
    F.box('blackgloss',0,w,.20,.3765,.10,1.99,bev=.020,seg=4,grp='counter'); F.box('black',.04,w-.04,.16,.34,0,.10,bev=0,grp='counter')
    for a,b in((-.012,.002),(w-.002,w+.012)): F.box('brass',a,b,.215,.362,.08,2.00,bev=.004,grp='counter')
    F.box('brass',-.012,w+.012,.215,.362,1.99,2.004,bev=.004,grp='counter',grain=1); F.box('brass',-.012,w+.012,.215,.362,.08,.10,bev=.004,grp='counter',grain=1)
    for i in range(10): u=.05+i*(w-.10)/9; tube('rosewood',[F.P(u,.372,.13),F.P(u,.372,.56)],.030,grp='counter',n=8)
    F.pic('kiosk',.05,w-.05,.925,1.8893,.3775,grp='sign')
    F.box('brass',.21,w-.21,.36,.380,.70,.83,bev=.006,grp='counter'); F.box('black',.24,w-.24,.37,.3815,.757,.773,bev=.001,grp='counter'); F.box('led',.24,w-.24,.3805,.382,.800,.806,bev=0,grp='sign')
    F.box('steel',.21,w-.21,.35,.44,.60,.612,bev=.003,grp='counter'); F.box('steel',.21,w-.21,.43,.442,.60,.64,bev=.003,grp='counter')
    F.box('black',.10,w-.10,.12,.21,.6,1.7,bev=0,grp='counter'); lamp('AREA',F.P(w/2,.45,1.40),3.2,(1,.90,.78),size=.6,sy=.95,rot=Vector((1,0,0)).to_track_quat('-Z','Y').to_euler())
kiosk(.70); kiosk(1.62)
FT=Fr((XL,.0,0),(0,1,0),(1,0,0)); FT.box('blackgloss',.72,1.62,.0,.06,2.30,2.47,bev=.008,grp='counter'); FT.pic('s_tick',.74,1.60,2.306,2.464,.0615,grp='sign')
# ═════════ somewhere to sit
model('sofa_02',(XR-.52,2.50,0),rz=-math.pi/2,lm=1.6); FS=Fr((XR,0,0),(0,-1,0),(-1,0,0)); FS.box('blackgloss',-3.62,-1.38,0,.055,1.38,2.68,bev=.010,seg=3,grp='counter'); FS.pic('ad0',-3.59,-1.41,1.41,2.636,.0565,grp='sign')
for a,b,c,d,g in((-3.634,-3.62,1.366,2.694,0),(-1.38,-1.366,1.366,2.694,0),(-3.62,-1.38,1.366,1.38,1),(-3.62,-1.38,2.68,2.694,1)): FS.box('brass',a,b,0,.062,c,d,bev=.003,grp='counter',grain=g)
lamp('AREA',FS.P(-2.5,.12,2.02),9,(1,.90,.78),size=2.1,sy=1.2,rot=Vector((-1,0,0)).to_track_quat('-Z','Y').to_euler())
dpost(FS,'poster0',-4.62); dpost(FS,'poster8',-.66); FBw=FB; dpost(FB,'poster7',1.0,1.62); dpost(FB,'poster1',9.98,1.62); dpost(FL,'poster3',3.35)
FRu=Fr((XR,YB,0),(0,-1,0),(-1,0,0)); dpost(FRu,'poster4',2.10)
# a round velvet seat under the chandelier
def settee(x,y):
    lathe('rosewood',[(0,0),(.90,0),(.92,.03),(.90,.09),(.86,.11)],(x,y,0),grp='counter',n=64); lathe('brass',[(.905,.085),(.925,.09),(.925,.105),(.90,.11)],(x,y,0),grp='counter',n=64)
    lathe('velvet',[(.86,.11),(.955,.13),(.985,.22),(.985,.33),(.965,.40),(.91,.435),(.70,.445),(.42,.435)],(x,y,0),grp='counter',n=96); lathe('velvet',[(.46,.42),(.40,.46),(.345,.60),(.315,.76),(.30,.86),(.26,.905),(.16,.92),(0,.925)],(x,y,0),grp='counter',n=96)
    for i in range(16): a=2*math.pi*i/16; lathe('brass',[(.012,0),(.008,.007),(0,.009)],(x+.985*math.cos(a),y+.985*math.sin(a),.275),n=8,grp='counter',M=Vector((math.cos(a),math.sin(a),0)).to_track_quat('Z','Y').to_matrix().to_4x4(),lm=.15)
settee(0,4.9); model('potted_plant_01',(0,4.9,.915),sc=.62,lm=.5)
model('potted_plant_02',(XR-.42,.62,0),sc=1.5,lm=.8); model('potted_plant_02',(XL+.45,3.95,0),sc=1.4,lm=.8,rz=1.0) if 0 else None
model('korean_fire_extinguisher_01',(XR-.22,11.55,0),rz=2.2,lm=.5)
# ═════════ cutouts: put your face in them
import cv2,numpy as np
def standee(k,x,y,yaw,sc):
    im=cv2.imread(AR+f'cut_{k}.png',cv2.IMREAD_UNCHANGED); h,w=im.shape[:2]; al=cv2.GaussianBlur(im[...,3],(0,0),2); cs,hi=cv2.findContours((al>128).astype('u1'),cv2.RETR_CCOMP,cv2.CHAIN_APPROX_NONE)
    cu=bpy.data.curves.new('c','CURVE'); cu.dimensions='2D'; cu.fill_mode='BOTH'; cu.extrude=.006
    for c in cs:
        if cv2.contourArea(c)<900: continue
        q=cv2.approxPolyDP(c,1.0,True)[:,0]; sp=cu.splines.new('POLY'); sp.points.add(len(q)-1); sp.use_cyclic_u=True
        for p,(a,b) in zip(sp.points,q): p.co=((a-w/2)*sc,(h-b)*sc,0,1)
    o=bpy.data.objects.new('t',cu); COL.objects.link(o); me=bpy.data.meshes.new_from_object(o.evaluated_get(bpy.context.evaluated_depsgraph_get())); bpy.data.objects.remove(o)
    M=Matrix.Translation((x,y,.004))@Matrix.Rotation(yaw,4,'Z')@Matrix.Rotation(math.radians(90-3),4,'X')
    bm=bmesh.new(); bm.from_mesh(me); bmesh.ops.remove_doubles(bm,verts=bm.verts,dist=1e-6); bm.normal_update(); u=bm.loops.layers.uv.verify(); back=[]
    for f in bm.faces:
        for lp in f.loops: lp[u].uv=(lp.vert.co.x/sc/w+.5,lp.vert.co.y/sc/h)
        if f.normal.z<.5: back.append(f)
    b2=bm.copy(); bmesh.ops.delete(bm,geom=back,context='FACES'); fr=[f for f in b2.faces if f.normal.z>=.5]; bmesh.ops.delete(b2,geom=fr,context='FACES')
    for b_,mt in((bm,'cut_'+k),(b2,'card')): bmesh.ops.transform(b_,matrix=M,verts=b_.verts); obj('cut',b_,mt,'counter',False)
    R=Matrix.Translation((x,y,0))@Matrix.Rotation(yaw,4,'Z')
    for a in(-.22,.22): box('card',a-.012,.0,0,a+.012,.30,.02,bev=0,grp='counter',M=R); box('card',a-.006,.012,0,a+.006,.05,.62,bev=0,grp='counter',M=R)
standee('deep',-4.35,8.55,math.radians(52),.00117); standee('lamp',13.35,CY0+.62,math.pi,.00107)
# ═════════ through to the hall
exec(cutsrc(S2,"def drape(","drape(XR+.10")); drape(XR+.10,CY0+.02,CY0+.80,.02,2.74,-1); drape(XR+.10,CY1-.80,CY1-.02,.02,2.74,1); tube('brass',[(XR+.10,CY0,2.76),(XR+.10,CY1,2.76)],.02,n=16)
FO=Fr((XR,CY1,0),(0,-1,0),(-1,0,0)); cw=CY1-CY0
for u in(-.0,cw-.10): FO.box('rosewood',u,u+.10,-.14,.05,0,2.80,bev=.008)
FO.box('rosewood',0,cw,-.14,.05,2.74,2.83,bev=.008,grain=1); FO.box('blackgloss',cw/2-1.05,cw/2+1.05,.0,.10,2.86,3.24,bev=.010,seg=3,grp='counter'); FO.pic('s_all',cw/2-1.02,cw/2+1.02,2.873,3.227,.1015,grp='sign')
for a in((2.845,2.86),(3.24,3.255)): FO.box('brass',cw/2-1.06,cw/2+1.06,.0,.106,a[0],a[1],bev=.004,grp='counter',grain=1)
# ── the hall: long, low lit, doors on both sides, something on every wall
cL=HX1-XR; flat('carpet',[(XR,CY0,0),(HX1,CY0,0),(HX1,CY1,0),(XR,CY1,0)]); WCX0,WCX1=6.85,8.05
sl=.62                                                          # two slots of light run the whole way down
for y0,y1 in((CY0,CY0+.75),(CY0+.75+.16,CY1-.75-.16),(CY1-.75,CY1)): flat('plaster',[(XR,y1,HZ),(HX1,y1,HZ),(HX1,y0,HZ),(XR,y0,HZ)])
for y0 in(CY0+.75,CY1-.91):
    flat('plaster',[(XR,y0+.16,HZ+.10),(HX1,y0+.16,HZ+.10),(HX1,y0,HZ+.10),(XR,y0,HZ+.10)]); flat('plaster',[(XR,y0,HZ),(HX1,y0,HZ),(HX1,y0,HZ+.10),(XR,y0,HZ+.10)]); flat('plaster',[(HX1,y0+.16,HZ),(XR,y0+.16,HZ),(XR,y0+.16,HZ+.10),(HX1,y0+.16,HZ+.10)])
    box('cove',XR+.1,y0+.06,HZ+.085,HX1-.1,y0+.10,HZ+.095,bev=0); lamp('AREA',((XR+HX1)/2,y0+.08,HZ+.02),150,(1,.76,.50),size=cL-.4,sy=.10)
for y,s in((CY0,1),(CY1,-1)):                                     # and a line of it along the floor
    for a,b in(((XR+.15,HX1-.1),) if s>0 else ((XR+.15,WCX0-.15),(WCX1+.15,HX1-.1))): box('led',a,y+s*.050,.012,b,y+s*.056,.020,bev=0,grp='sign'); lamp('AREA',((a+b)/2,y+s*.10,.03),5.0*(b-a)/14,(1,.76,.48),size=b-a,sy=.03,rot=Vector((0,s*.5,-.2)).to_track_quat('-Z','X').to_euler())
DN=[1,2,3,4]
def hwall(F,L,doors,gap=None):
    e=[0]
    for d in sorted(doors+([gap] if gap else []),key=lambda v:v if isinstance(v,float) else v[0]): e+=[d-.98,d+.98] if isinstance(d,float) else [d[0],d[1]]
    e.append(L)
    for i in range(0,len(e),2):
        a,b=e[i],e[i+1]
        if b-a<.1: continue
        F.box('jacquard',a,b,-.02,0,1.0,HZ,bev=0,grp='flat',jit=False); F.run('rosewood',[(.0,0),(.045,0),(.045,.13),(.03,.17),(0,.19)],a,b,0); F.run('rosewood',[(0,0),(.034,0),(.058,.034),(.066,.066),(0,.08)],a,b,.92); k=max(1,round((b-a)/.75)); w=(b-a)/k
        for j in range(k): panel(F,a+j*w,a+(j+1)*w,.19,.92)
    F.run('plaster',[(0,0),(.03,0)]+[(.03+d,.01+h) for d,h in OGEE(.07,.09)]+[(.11,.11)],0,L,HZ-.11,grp='flat',grain=0)
def door(F,u,k):
    for a,b in((u-.98,u-.84),(u+.84,u+.98)): F.box('rosewood',a,b,-.10,.05,0,2.36,bev=.008); F.box('led',(a+b)/2-.004,(a+b)/2+.004,.050,.0515,.10,2.26,bev=0,grp='sign')
    F.box('rosewood',u-.98,u+.98,-.10,.05,2.24,2.36,bev=.008,grain=1); F.box('jacquard',u-.98,u+.98,-.02,0,2.36,HZ,bev=0,grp='flat',jit=False)
    M=(Vector(F.n)).to_track_quat('Z','Y').to_matrix().to_4x4()
    for s in(-1,1):
        a,b=(u-.835,u-.004) if s<0 else (u+.004,u+.835); F.box('leather',a,b,-.07,-.03,.01,2.235,bev=.010,seg=3,grp='counter')
        for i in range(4):
            for j in range(11): lathe('brass',[(.012,0),(.008,.007),(0,.009)],F.P(a+.10+i*(.83-.2)/3,-.031,.42+j*.165),n=7,grp='counter',M=M,lm=.15)
        F.box('brass',a+.03,b-.03,-.032,-.024,.03,.28,bev=.003,grp='counter',grain=1); h=u+s*.10; tube('brass',[F.P(h,-.03,.82),F.P(h,.03,.84),F.P(h,.03,1.46),F.P(h,-.03,1.48)],.014,n=14)
        lathe('brass',[(.17,-.01),(.17,.012),(.155,.018),(.14,.010),(.14,-.01)],F.P((a+b)/2,-.03,1.55),n=40,M=M); lathe('blackgloss',[(0,.0),(.145,.0)][::-1],F.P((a+b)/2,-.026,1.55),n=40,M=M)
    F.box('blackgloss',u-.86,u+.86,.0,.075,2.43,2.91,bev=.010,seg=3,grp='counter'); F.pic(f'door{k}',u-.84,u+.84,2.445,2.895,.0765,grp='sign')
    for a in((2.418,2.43),(2.91,2.922)): F.box('brass',u-.87,u+.87,.0,.081,a[0],a[1],bev=.003,grp='counter',grain=1)
    n=F.n; lamp('AREA',F.P(u,.20,2.62),13,(1,.88,.72),size=1.5,sy=.35,rot=(Vector((0,0,-.8))+n).to_track_quat('-Z','Y').to_euler())
HS=Fr((HX1,CY0,0),(-1,0,0),(0,1,0)); HN=Fr((XR,CY1,0),(1,0,0),(0,-1,0)); HE=Fr((HX1,CY1,0),(0,-1,0),(-1,0,0)); sx=lambda x:HX1-x; nx=lambda x:x-XR
DOORX=[(9.6,0),(12.2,1),(15.4,0),(17.7,1)]                         # screens 1 to 4: south, north, south, north
hwall(HS,cL,[sx(9.6),sx(15.4)]); hwall(HN,cL,[nx(12.2),nx(17.7)],(nx(WCX0)-.02,nx(WCX1)+.02)); hwall(HE,cw,[])
for (x,s),k in zip(DOORX,(1,2,3,4)): door(HN if s else HS,(nx if s else sx)(x),k)
for mt,x,s in(('poster2',11.35,0),('poster5',13.95,0) if 0 else ('poster5',17.15,0),('poster9',19.45,0),('poster10',9.05,1),('poster11',10.35,1),('poster12',19.45,1),('poster13',6.0,1) if 0 else ('poster13',14.0,1)): dpost(HN if s else HS,mt,(nx if s else sx)(x),1.72,.86,1.29)
def wide(F,mt,u,z,w,h,gl=6):
    F.box('blackgloss',u-w/2-.03,u+w/2+.03,0,.055,z-h/2-.03,z+h/2+.03,bev=.010,seg=3,grp='counter'); F.pic(mt,u-w/2,u+w/2,z-h/2,z+h/2,.0565,grp='sign')
    for a,b,c,d,g in((u-w/2-.043,u-w/2-.03,z-h/2-.043,z+h/2+.043,0),(u+w/2+.03,u+w/2+.043,z-h/2-.043,z+h/2+.043,0),(u-w/2-.03,u+w/2+.03,z-h/2-.043,z-h/2-.03,1),(u-w/2-.03,u+w/2+.03,z+h/2+.03,z+h/2+.043,1)): F.box('brass',a,b,0,.062,c,d,bev=.003,grp='counter',grain=g)
    lamp('AREA',F.P(u,.12,z),gl*w*h,(1,.90,.78),size=w,sy=h,rot=(F.n).to_track_quat('-Z','Y').to_euler())
wide(HS,'ad1',sx(7.35),1.95,2.0,1.125); wide(HN,'ad2',nx(15.2) if 0 else nx(15.35),1.95,1.6,.90); wide(HE,'ad3',cw/2,1.72,2.55,1.434,7)
def bench(F,u,L=1.8):
    F.box('rosewood',u-L/2,u+L/2,.06,.44,0,.10,bev=.01,grp='counter',grain=1); F.box('brass',u-L/2-.004,u+L/2+.004,.055,.446,.10,.115,bev=.003,grp='counter',grain=1); F.box('velvet',u-L/2,u+L/2,.055,.47,.115,.44,bev=.055,seg=5,grp='counter')
    for i in range(int(L/.45)): a=u-L/2+.02+i*(L-.04)/int(L/.45); F.box('velvet',a+.006,a+(L-.04)/int(L/.45)-.006,.025,.13,.46,.92,bev=.045,seg=5,grp='counter')
BEN=[(HS,sx(7.35),7.35,0),(HN,nx(15.35),15.35,1)]
for F,u,_,_ in BEN: bench(F,u,1.9)
model('potted_plant_02',(HX1-.40,CY0+.42,0),sc=1.35,lm=.6); model('potted_plant_02',(HX1-.40,CY1-.42,0),sc=1.35,lm=.6,rz=2.0)
# ═════════ restrooms
BX0,BX1,BY0,BY1,BZ=5.95,10.35,CY1+.16,13.05,2.72
for a,b in((WCX0-.10,WCX0),(WCX1,WCX1+.10)): box('rosewood',a,CY1-.05,0,b,BY0+.02,2.30,bev=.008)
box('rosewood',WCX0-.10,CY1-.05,2.20,WCX1+.10,BY0+.02,2.32,bev=.008,grain=1); HN.box('jacquard',nx(WCX0)-.03,nx(WCX1)+.03,-.02,0,2.32,HZ,bev=0,grp='flat',jit=False); u=nx((WCX0+WCX1)/2); HN.box('blackgloss',u-.62,u+.62,0,.075,2.42,2.79,bev=.01,seg=3,grp='counter'); HN.pic('s_wc',u-.60,u+.60,2.432,2.779,.0765,grp='sign')
for a in((2.408,2.42),(2.79,2.802)): HN.box('brass',u-.63,u+.63,0,.081,a[0],a[1],bev=.003,grp='counter',grain=1)
flat('checker',[(BX0,CY1-.05,0.001),(BX1,CY1-.05,0.001),(BX1,BY1,0.001),(BX0,BY1,0.001)]) if 0 else flat('checker',[(BX0,BY0,0),(BX1,BY0,0),(BX1,BY1,0),(BX0,BY1,0)]); flat('checker',[(WCX0,CY1-.0,0),(WCX1,CY1-.0,0),(WCX1,BY0,0),(WCX0,BY0,0)])
flat('plaster',[(BX0,BY1,BZ),(BX1,BY1,BZ),(BX1,BY0,BZ),(BX0,BY0,BZ)])
Tn=Fr((BX0,BY1,0),(1,0,0),(0,-1,0)); Tw=Fr((BX0,BY0,0),(0,1,0),(1,0,0)); Te=Fr((BX1,BY1,0),(0,-1,0),(-1,0,0)); Ts=Fr((BX1,BY0,0),(-1,0,0),(0,1,0)); bw_,bd=BX1-BX0,BY1-BY0
def tw(F,a,b,z0=0,z1=BZ): F.box('tile',a,b,-.02,0,z0,z1,bev=0,grp='flat',jit=False)
tw(Tn,0,bw_); tw(Tw,0,bd); tw(Te,0,bd); tw(Ts,0,BX1-WCX1); tw(Ts,BX1-WCX0,bw_); tw(Ts,BX1-WCX1,BX1-WCX0,2.22,BZ)
for F,L in((Tn,bw_),(Tw,bd),(Te,bd)): F.box('brass',0,L,0,.012,.0,.09,bev=.002,grp='counter',grain=1)
# the counter, three basins, one long mirror with light all round it
KY=BY1; K0,K1=.18,3.02; Tn.box('blackmarble',K0,K1,.0,.56,.76,.82,bev=.010,seg=3,grp='counter'); Tn.box('rosewood',K0+.04,K1-.04,.0,.50,.50,.76,bev=.006,grp='counter',grain=1); Tn.box('led',K0+.06,K1-.06,.44,.45,.494,.499,bev=0,grp='sign'); lamp('AREA',Tn.P((K0+K1)/2,.40,.48),8,(1,.80,.55),size=2.7,sy=.05)
SNK=[]
for i in range(3):
    c=Tn.P(K0+.47+i*.95,.30,.82); SNK.append(c); lathe('porcelain',[(.0,.012),(.10,.014),(.165,.040),(.190,.085),(.196,.092),(.205,.088),(.200,.070),(.175,.022),(.13,.0)],c,grp='counter',n=48); lathe('steel',[(0,.016),(.018,.016),(.020,.014)],c,grp='counter',n=16)
    p=Tn.P(K0+.47+i*.95,.0,0); tube('brass',[Tn.P(K0+.47+i*.95,.0,1.06),Tn.P(K0+.47+i*.95,.10,1.06),Tn.P(K0+.47+i*.95,.17,1.055),Tn.P(K0+.47+i*.95,.18,1.02)],.011,grp='counter',n=12); lathe('brass',[(.028,0),(.028,.008),(0,.009)],Tn.P(K0+.47+i*.95,.0,1.06),grp='counter',n=20,M=Matrix.Rotation(math.pi/2,4,'X'))
    s=Tn.P(K0+.47+i*.95+.27,.16,.82); lathe('blackgloss',[(.030,0),(.032,.01),(.032,.10),(.012,.115),(.010,.14),(0,.142)],s,grp='counter',n=20); tube('brass',[s+Vector((0,0,.14)),s+Vector((0,-.03,.145)),s+Vector((0,-.055,.138))],.005,grp='counter',n=8)
MZ0,MZ1=1.14,2.24; Tn.box('blackgloss',K0,K1,.0,.030,MZ0,MZ1,bev=.004,grp='counter'); Tn.pic('mirror',K0+.02,K1-.02,MZ0+.02,MZ1-.02,.0315,grp='sign')
for a,b,c,d in((K0-.012,K1+.012,MZ0-.014,MZ0-.004),(K0-.012,K1+.012,MZ1+.004,MZ1+.014),(K0-.014,K0-.004,MZ0-.012,MZ1+.012),(K1+.004,K1+.014,MZ0-.012,MZ1+.012)): Tn.box('ledcool',a,b,.004,.016,c,d,bev=0,grp='sign')
lamp('AREA',Tn.P((K0+K1)/2,.10,1.69),46,(1,.93,.84),size=2.9,sy=1.1,rot=Vector((0,-1,0)).to_track_quat('-Z','Y').to_euler())
# three stalls down the right-hand side
SX=BX1-1.32
for i in range(4): y=BY0+.10+i*1.24; box('rosewood',SX,y-.018,.14,BX1,y+.018,2.06,bev=.004,grp='counter',grain=0); box('steel',SX+.02,y-.012,0,SX+.045,y+.012,.14,bev=.002,grp='counter')
for i in range(3):
    y0=BY0+.10+i*1.24; y1=y0+1.24; op=i==1
    box('rosewood',SX-.018,y0,.14,SX+.018,y0+.20,2.06,bev=.004,grp='counter'); box('rosewood',SX-.018,y1-.20,.14,SX+.018,y1,2.06,bev=.004,grp='counter'); hinge=Vector((SX,y0+.205,0)); M=Matrix.Translation(hinge)@Matrix.Rotation(math.radians(-68 if op else 0),4,'Z')
    box('rosewood',-.016,.0,.16,.016,.83,2.03,bev=.004,grp='counter',M=M); box('brass',-.030,.72,1.0,-.016,.78,1.10,bev=.004,grp='counter',M=M)
    T_=Vector((BX1-.33,(y0+y1)/2,0)); bm=bmesh.new(); prof=[(.10,0),(.11,.10),(.12,.22),(.165,.33),(.19,.385),(.195,.40),(.17,.405),(.14,.38),(.10,.30),(0,.27)]; n=36; rows=[[bm.verts.new((T_.x-.08+r*1.18*math.cos(2*math.pi*k/n),T_.y+r*math.sin(2*math.pi*k/n),z)) for k in range(n)] for r,z in prof]
    for a_,b_ in zip(rows,rows[1:]):
        for k in range(n): bm.faces.new((a_[k],a_[(k+1)%n],b_[(k+1)%n],b_[k]))
    bm.normal_update(); cube_uv(bm,1); obj('porcelain',bm,'porcelain','counter'); box('porcelain',BX1-.20,T_.y-.19,.40,BX1-.01,T_.y+.19,.78,bev=.03,seg=4,grp='counter'); box('brass',BX1-.13,T_.y-.03,.785,BX1-.07,T_.y+.03,.80,bev=.006,grp='counter')
    lathe('blackgloss',[(.20,.405),(.215,.41),(.215,.425),(.14,.428),(.135,.41)],(T_.x-.085,T_.y,0),grp='counter',n=36)
# hand dryers, a bin, light
for y in(10.35,11.25): Tw.box('steel',y-BY0-.13,y-BY0+.13,.0,.15,1.02,1.32,bev=.035,seg=5,grp='counter'); Tw.box('black',y-BY0-.05,y-BY0+.05,.05,.12,1.012,1.022,bev=0,grp='counter'); Tw.box('led',y-BY0-.03,y-BY0+.03,.150,.1515,1.27,1.276,bev=0,grp='sign')
lathe('steel',[(.13,0),(.14,.01),(.14,.55),(.13,.57),(.10,.572),(.10,.50)],(BX0+.24,9.55,0),grp='counter',n=32)
for x in(7.0,9.2): lathe('blackgloss',[(.10,0),(.10,-.012),(.085,-.014)],(x,11.0,BZ),grp='counter',n=28); lathe('ledcool',[(.084,-.010),(0,-.010)],(x,11.0,BZ),grp='sign',n=28); lamp('AREA',(x,11.0,BZ-.03),70,(1,.86,.68),size=.5)
model('potted_plant_01',(BX0+.30,BY1-.32,0) if 0 else Tn.P(3.30,.24,.0),sc=1.0,lm=.6)
# ═════════ what makes it somewhere you'd stay: a fire, armchairs, a rug, lamps with pleated shades
R5=open(A4+'room5.py').read(); exec(cutsrc(R5,"def sconce(","PYL=").replace("grp='wood'","grp='counter'").replace("grp='bulb'","grp='sign'")); exec(cutsrc(R5,"def tablelamp(","tablelamp(-1.45").replace("grp='wood'","grp='counter'").replace("grp='bulb'","grp='sign'"))
WL=Fr((XL,0,0),(0,1,0),(1,0,0)); WR=Fr((XR,0,0),(0,1,0),(-1,0,0)); WB=Fr((XL,YB,0),(1,0,0),(0,-1,0)); WF=Fr((XR,0,0),(-1,0,0),(0,1,0))
for y in(2.62,4.18,7.82,9.2): sconce(WL,y,2.02)
for y in(1.36,3.98): sconce(WR,y,2.02)
sconce(WB,XR+3.72 if 0 else .62,2.05) if 0 else None
for x in(8.50,12.06,14.28,18.30): sconce(HS,sx(x),1.98,17)
for x in(8.50,9.70,11.06,13.36,16.46,18.80): sconce(HN,nx(x),1.98,17)
# the fireplace, under the board
FY=6.0; F=Fr((XL,FY-1.0,0),(0,1,0),(1,0,0))
F.box('stone',.0,.46,.0,.24,0,.94,bev=.012,grp='counter'); F.box('stone',1.54,2.0,.0,.24,0,.94,bev=.012,grp='counter'); F.box('stone',.46,1.54,.0,.24,.72,.94,bev=.012,grp='counter',grain=1); F.box('stone',-.10,2.10,.0,.46,0,.06,bev=.012,grp='counter',grain=1)
F.box('rosewood',-.06,2.06,.0,.34,.94,.995,bev=.010,seg=3,grp='counter',grain=1); F.box('rosewood',-.02,2.02,.0,.29,.90,.94,bev=.008,grp='counter',grain=1); F.box('brass',.44,1.56,.238,.250,.06,.735,bev=.004,grp='counter') if 0 else None
F.box('soot',.46,1.54,.0,.012,.06,.72,bev=0,grp='counter'); F.box('soot',.46,.47,.0,.23,.06,.72,bev=0,grp='counter'); F.box('soot',1.53,1.54,.0,.23,.06,.72,bev=0,grp='counter'); F.box('soot',.46,1.54,.0,.23,.71,.72,bev=0,grp='counter')
for a,b,c,d in((.44,.46,.06,.74),(1.54,1.56,.06,.74),(.44,1.56,.72,.74)): F.box('brass',a,b,.236,.250,c,d,bev=.003,grp='counter')
F.pic('fire',.60,1.40,.10,.62,.085,grp='sign'); F.pic('fire',.70,1.30,.10,.50,.150,grp='sign')
for (u0,z0,u1,z1,dd,rr) in((.62,.115,1.36,.135,.12,.050),(.66,.13,1.30,.115,.19,.045),(.74,.20,1.24,.215,.155,.040)): tube('log',[F.P(u0+(u1-u0)*k/6,dd+.008*math.sin(k*1.7),z0+(z1-z0)*k/6+.004*math.sin(k*2.3)) for k in range(7)],rr,grp='counter',n=12)
F.box('ember',.70,1.28,.10,.22,.062,.070,bev=0,grp='sign'); LH.append(lamp('AREA',F.P(1.0,.20,.36),70,(1,.42,.13),size=.85,sy=.45,rot=Vector((1,0,.05)).to_track_quat('-Z','Y').to_euler())); LH.append(lamp('POINT',F.P(1.0,.42,.42),16,(1,.42,.13),.18))
bm_=quad('rug',[(XL+.52,FY-1.25,.012),(XL+.52+1.95,FY-1.25,.012),(XL+.52+1.95,FY+1.25,.012),(XL+.52,FY+1.25,.012)],grp='flat',uv=((0,0),(0,1),(1,1),(1,0)))
for y,rz in((FY-1.12,-math.pi/2-.62),(FY+1.12,-math.pi/2+.62)): model('ArmChair_01',(XL+1.80,y,.012),rz=rz if CHAIRFIX==0 else rz+math.pi,grp='counter',lm=1.0)
model('side_table_01',(XL+1.02,FY+1.92,0),rz=math.pi/2,sc=.92,grp='counter',lm=.7); tablelamp(XL+1.02,FY+1.92,.506,.92,15)
model('Ottoman_01',(XL+1.10,FY-.02,.012),rz=.2,sc=.62,grp='counter',lm=.7) if 0 else None
# a lamp by the sofa, cushions on it, two little ones on the counter
def floorlamp(x,y,h=1.52,w=24):
    lathe('brass',[(0,0),(.150,0),(.152,.012),(.10,.024),(.02,.034),(.012,.05),(.011,h-.30),(.016,h-.29),(.010,h-.20)],(x,y,0),grp='counter',n=32); lathe('shade',[(.215,h-.27),(.150,h)],(x,y,0),grp='sign',n=56,uvr=1); lathe('brass',[(.2165,h-.273),(.219,h-.266),(.215,h-.26)],(x,y,0),grp='counter',n=56); LH.append(lamp('POINT',(x,y,h-.13),w,WARM,.04)); LH.append(lamp('POINT',(x,y,h-.42),w*.25,WARM,.12))
floorlamp(XR-.34,3.72); model('throw_pillows_01',(XR-.42,2.62,.36),rz=-math.pi/2,sc=.92,grp='counter',lm=.6)
def dome(x,y,z,s=1.35,w=5):
    lathe('brass',[(.044*s,0),(.045*s,.007*s),(.026*s,.014*s),(.007*s,.022*s),(.0065*s,.110*s),(.012*s,.118*s),(0,.120*s)],(x,y,z),grp='counter',n=24); lathe('dome',[(.064*s,.082*s),(.062*s,.104*s),(.050*s,.126*s),(.028*s,.140*s),(0,.145*s)],(x,y,z),grp='sign',n=32,uvr=1); LH.append(lamp('POINT',(x,y,z+.075*s),w,DIMW,.025)); LH.append(lamp('POINT',(x,y,z+.24*s),w*.4,DIMW,.05))
for x in(-3.32,-.93,.92,3.30): dome(x,CF+.10,CT)
# ═════════ street doors and the street, the lights: as they were
exec(cutsrc(S2,"# ═════════ street doors","# chandelier light"))
for i in range(6): a=math.pi/3*i+CHA; lamp('POINT',(CHR*math.cos(a),4.9+CHR*math.sin(a),CHZ),62,W30,.045)
lamp('AREA',(0,4.9,3.62),250,(1,.76,.50),size=5.4,sy=5.0); lamp('AREA',(0,10.0,3.6),80,(1,.80,.56),size=7,sy=1.6); lamp('AREA',(3.9,3.0,3.55),40,(1,.76,.50),size=1.6,sy=3)
# ═════════ a machine to play on while you wait
for k,e in(('arcade',1.9),('arc_top',2.3)): mat(k,(AR+k+'.jpg',None,None),1,rough=.3,emit=e,emap=AR+k+'.jpg')
mat('ballred',tint=(.62,.035,.03),rough=.18,coat=.6); mat('ballcream',tint=(.80,.70,.50),rough=.22,coat=.6)
def arcade(xc,w=.70):
    A=Fr((xc+w/2,.02,0),(-1,0,0),(0,1,0)); P=lambda u,p:A.P(u,p[0],p[1])
    # its outline from the side: out from the wall, up from the floor
    S=[(.0,.0),(.50,.0),(.50,.09),(.575,.11),(.575,.70),(.655,.775),(.700,.800),(.690,.845),(.468,.925),(.330,1.505),(.480,1.560),(.520,1.600),(.500,1.835),(.470,1.860),(.0,1.860)]
    for u0,u1 in((0,.034),(w-.034,w)):
        bm=bmesh.new(); a=[bm.verts.new(P(u0,p)) for p in S]; b=[bm.verts.new(P(u1,p)) for p in S]; bm.faces.new(a); bm.faces.new(b[::-1])
        for i in range(len(S)): j=(i+1)%len(S); bm.faces.new((a[j],a[i],b[i],b[j]))
        bmesh.ops.recalc_face_normals(bm,faces=bm.faces); cube_uv(bm,MI['rosewood']['size']); o=obj('arcside',bm,'rosewood','counter'); m=o.modifiers.new('b','BEVEL'); m.width=.004; m.segments=2; m.limit_method='ANGLE'; m2=o.modifiers.new('e','EDGE_SPLIT'); m2.split_angle=math.radians(35)
        um=(u0+u1)/2; tube('brass',[P(um,(p[0]+n_[0]*.002,p[1]+n_[1]*.002)) for p,n_ in zip(S[1:14],[(1,0)]*13)],.0075,grp='counter',n=8)
    def slab(mt,p,q,th,u0=.034,u1=w-.034,grp='counter',bev=0):
        """a board across it from p to q (side view), this thick, behind that line"""
        d=Vector((q[0]-p[0],q[1]-p[1])); n=Vector((d.y,-d.x)).normalized()*-th; R=[p,q,(q[0]+n.x,q[1]+n.y),(p[0]+n.x,p[1]+n.y)]; bm=bmesh.new(); a=[bm.verts.new(P(u0,r)) for r in R]; b=[bm.verts.new(P(u1,r)) for r in R]; bm.faces.new(a); bm.faces.new(b[::-1])
        for i in range(4): j=(i+1)%4; bm.faces.new((a[j],a[i],b[i],b[j]))
        bmesh.ops.recalc_face_normals(bm,faces=bm.faces); cube_uv(bm,MI[mt]['size']); return obj('arcslab',bm,mt,grp)
    # front, foot, the shelf with the stick, the screen leaning back, the sign
    slab('rosewood',(.550,.11),(.550,.70),.02); slab('black',(.47,.0),(.47,.10),.02); slab('rosewood',(.548,.698),(.655,.782),.02); slab('blackgloss',(.678,.838),(.452,.918),.02); slab('blackgloss',(.655,.782),(.685,.838),.02)
    slab('blackgloss',(.440,.925),(.302,1.505),.03); slab('black',(.302,1.500),(.462,1.560),.02); slab('rosewood',(.0,1.850),(.470,1.850),.02); slab('black',(.462,1.560),(.500,1.602),.02)
    e=lambda k,off=.0035:(.440+(.302-.440)*k+off*.973,.925+(1.505-.925)*k+off*.231)
    q0,q1=e(.045),e(.955); quad('arcade',[P(.105,q0),P(w-.105,q0),P(w-.105,q1),P(.105,q1)],grp='sign')
    slab('blackgloss',(.494,1.604),(.476,1.835),.02); quad('arc_top',[P(.045,(.4965,1.612)),P(w-.045,(.4965,1.612)),P(w-.045,(.4795,1.826)),P(.045,(.4795,1.826))],grp='sign')
    # a stick and two buttons
    on=lambda t,h=0:(.678+(.452-.678)*t-h*-.334,.838+(.918-.838)*t+h*.943)
    c=on(.52); tube('steel',[P(.20,on(.52,-.004)),P(.196,on(.50,.078))],.0055,grp='counter',n=10); 
    def ball(mt,at,r,sq=1.0):
        bm=bmesh.new(); bmesh.ops.create_uvsphere(bm,u_segments=22,v_segments=14,radius=r); bmesh.ops.scale(bm,vec=(1,1,sq),verts=bm.verts); bmesh.ops.translate(bm,vec=at,verts=bm.verts); cube_uv(bm,1); o=obj('arcball',bm,mt,'counter')
        for f in o.data.polygons: f.use_smooth=True
    ball('ballred',P(.195,on(.495,.090)),.0225); ball('black',P(.20,on(.52,.001)),.030,.22)
    for u,mt in((.44,'ballred'),(.53,'ballcream')): ball('brass',P(u,on(.52,.0)),.0275,.20); ball(mt,P(u,on(.52,.004)),.0205,.55)
    # reeds down the front, and where the coins would go
    for i in range(9):
        u=.075+i*(w-.15)/8
        if .24<u<w-.24: continue
        tube('rosewood',[P(u,(.553,.14)),P(u,(.553,.66))],.024,grp='counter',n=8)
    A.box('steel',w/2-.095,w/2+.095,.545,.562,.30,.56,bev=.005,seg=2,grp='counter')
    for s in(-1,1): A.box('black',w/2+s*.042-.022,w/2+s*.042+.022,.560,.5655,.43,.51,bev=.002,grp='counter'); A.box('led',w/2+s*.042-.004,w/2+s*.042+.004,.565,.5665,.455,.490,bev=0,grp='sign')
    A.box('black',w/2-.05,w/2+.05,.560,.564,.335,.375,bev=.002,grp='counter')
    lamp('AREA',P(w/2,e(.5,.06)),6.5,(1,.62,.44),size=.44,sy=.5,rot=Vector((0,.973,.231)).to_track_quat('-Z','Y').to_euler()); lamp('AREA',P(w/2,(.53,1.72)),4.5,(1,.72,.52),size=.58,sy=.18,rot=Vector((0,1,.05)).to_track_quat('-Z','Y').to_euler())
arcade(3.36); sconce(WF_:=Fr((XR,0,0),(-1,0,0),(0,1,0)),1.13,2.02) if 'sconce' in globals() else None
# ═════════ the stubs from every film you've seen here, pinned up
mat('stubs',(AR+'stubs.jpg',None,None),1,rough=.9,emit=.42,emap=AR+'stubs.jpg')
FC_=Fr((XR,0,0),(-1,0,0),(0,1,0)); su,sz,sw_,sh_=9.13,1.73,1.62,.96
FC_.box('cardback' if 'cardback' in MI else 'black',su-sw_/2,su+sw_/2,0,.040,sz-sh_/2,sz+sh_/2,bev=0,grp='counter'); FC_.pic('stubs',su-sw_/2,su+sw_/2,sz-sh_/2,sz+sh_/2,.0415,grp='sign')
for a,b,c,d,g in((-.055,.004,-.055,.055,0),(sw_-.004,sw_+.055,-.055,.055,0)): FC_.box('rosewood',su-sw_/2+a,su-sw_/2+b,0,.062,sz-sh_/2+c,sz+sh_/2+d,bev=.006,seg=3,grp='counter',grain=g)
for c,d in((-.055,.004),(sh_-.004,sh_+.055)): FC_.box('rosewood',su-sw_/2,su+sw_/2,0,.062,sz-sh_/2+c,sz-sh_/2+d,bev=.006,seg=3,grp='counter',grain=1)
# a brass picture light over it
for s in(-1,1): tube('brass',[FC_.P(su+s*.30,.0,sz+sh_/2+.075),FC_.P(su+s*.30,.10,sz+sh_/2+.115),FC_.P(su+s*.30,.185,sz+sh_/2+.095)],.006,grp='counter',n=8)
tube('brass',[FC_.P(su-.42,.19,sz+sh_/2+.09),FC_.P(su+.42,.19,sz+sh_/2+.09)],.021,grp='counter',n=14); FC_.box('bulb',su-.39,su+.39,.180,.196,sz+sh_/2+.066,sz+sh_/2+.072,bev=0,grp='sign')
lamp('AREA',FC_.P(su,.185,sz+sh_/2+.062),20,(1,.72,.44),size=.80,sy=.03,rot=Vector((0,-.42,-.91)).to_track_quat('-Z','Y').to_euler())
# ═════════ and the big lights turned right down
own=set(l.name for l in LH)
for l in LAMPS:
    if l.name in own: continue
    x,y,z=l.location; k=.11 if z>3.3 and x<5.4 else .10 if z>2.95 and x>5.4 else .50 if(y>8.95 and x>5.9) else .42 if(y>9.2 and x<5.2) else .36; d=l.data; d.energy*=k; c=d.color; d.color=(1,c[1]*.84,c[2]*.64)
for i in range(6): a=math.pi/3*i+CHA; lamp('POINT',(CHR*math.cos(a),4.9+CHR*math.sin(a),CHZ-.02),13,(1,.62,.32),.045)
W_=bpy.data.worlds.new('w'); S.world=W_; W_.use_nodes=True; bg=W_.node_tree.nodes.get('Background') or W_.node_tree.nodes.new('ShaderNodeBackground'); bg.inputs[0].default_value=(.06,.045,.036,1); bg.inputs[1].default_value=.12
S.render.engine='CYCLES'; S.cycles.device='CPU'; S.cycles.use_denoising=True; S.cycles.denoiser='OPENIMAGEDENOISE'; S.cycles.max_bounces=7; S.cycles.diffuse_bounces=4; S.cycles.glossy_bounces=4; S.cycles.transmission_bounces=6; S.cycles.caustics_reflective=False; S.cycles.caustics_refractive=False; S.cycles.sample_clamp_indirect=6; S.render.threads_mode='AUTO'
S.view_settings.view_transform='AgX'; S.view_settings.look='AgX - Medium High Contrast'; S.view_settings.exposure=float(os.environ.get('EXP','0'))
def cam(loc,to,fov=70):
    c=bpy.data.cameras.new('c'); c.lens_unit='FOV'; c.angle=math.radians(fov); o=bpy.data.objects.new('c',c); COL.objects.link(o); o.location=loc; o.rotation_euler=(Vector(to)-Vector(loc)).to_track_quat('-Z','Y').to_euler(); S.camera=o
print('objects',len(OBJ),'tris',sum(sum(len(p.vertices)-2 for p in o.data.polygons) for o in OBJ),'kernels',len(KI))
E_=1.30
V={'in':((-.2,.9,E_),(.4,9.5,1.35),84),'left':((1.6,6.6,E_),(-5.2,4.6,1.45),84),'snack':((-.2,8.1,E_),(-.1,11,1.25),88),'right':((-3.4,3.2,E_),(5.4,5.2,1.5),84),'stub':((-2.3,2.5,E_),(-3.7,.0,1.45),66),'arc':((2.9,1.9,E_),(3.36,.2,1.05),62),'arc2':((1.2,2.6,E_),(3.6,.2,1.0),70),'hall':((5.0,7.1,E_),(20,7.1,1.4),76),'hall2':((14.6,7.5,E_),(9.5,6.0,1.35),84),'wc':((7.5,9.3,E_),(8.0,13,1.35),92),'kiosk':((-3.7,2.6,E_),(-5.0,1.2,1.3),66),'cut':((12.6,8.3,E_),(13.6,5.4,1.0),72)}
if os.environ.get('SHOT'):
    w,h=map(int,os.environ.get('RES','800x450').split('x')); S.render.resolution_x=w; S.render.resolution_y=h; S.cycles.samples=int(os.environ.get('SPP','24')); import time
    for k in os.environ['SHOT'].split(','): cam(*V[k]); S.render.filepath=A4+f'out/{k}.png'; t=time.time(); bpy.ops.render.render(write_still=True); print('shot',k,round(time.time()-t,1),flush=True)
