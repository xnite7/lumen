exec(open('/home/claude/cine2/kit.py').read())
import numpy as np
# ═════════ screen one. x across, y back from the screen, z up
HW,DEP=6.3,15.3; ROW0,PITCH,RISE,ROWS=5.15,1.05,.17,8; SLOPE=RISE/PITCH
SWD,SHT,SZ0,SY=8.7,8.7/2.353,1.04,.32
STZ,STY=.74,2.15          # stage height, stage lip
def flo(y): return 0 if y<ROW0-.35 else RISE*min(ROWS,math.floor((y-(ROW0-.35))/PITCH)+1) if y<ROW0-.35+ROWS*PITCH else RISE*ROWS
def shear(o,y0=ROW0-.35,y1=ROW0-.35+ROWS*PITCH):
    for v in o.data.vertices: v.co.z+=max(0,min(ROWS*RISE,(v.co.y-y0)*SLOPE))
mat('night',ph('plastered_wall_04'),2.4,(.055,.125,.46),rough=.95,nstr=.7)
mat('cream',ph('plastered_wall_04'),2.2,(1.12,.90,.62),rough=.8,nstr=.6)
mat('concrete',ph('plastered_wall_04'),1.6,(.10,.085,.075),rough=.6)
mat('blackcloth',(None,None,None),1,(.006,.006,.007),rough=1)
mat('carpet2',(ART+'carpet_d.jpg',ART+'carpet_n.jpg',None),1.25,(1.0,.92,.98),rough=.96)
mat('star',tint=(1,.90,.74),emit=6); em_c=1; mat('cove2',tint=(1,.66,.38),emit=95); mat('shell',(None,None,None),1,(.9,.74,.5),rough=.35,emit=0); mat('stepglow',tint=(1,.62,.30),emit=6); mat('footbulb',tint=(1,.66,.34),emit=14)
for i in range(8): mat(f'row{i}',(ART+f'row{i}.jpg',None,None),1,rough=.5,emit=.8,emap=ART+f'row{i}.jpg')
mat('silver',(None,None,None),1,(.80,.80,.79),rough=.9)
FLm=Fr((-HW,0,0),(0,1,0),(1,0,0)); FRm=Fr((HW,DEP,0),(0,-1,0),(-1,0,0)); FBm=Fr((-HW,DEP,0),(1,0,0),(0,-1,0))
AX=.72                                             # half the middle aisle
# floor: flat at the front, a step per row, flat at the back
flat('carpet2',[(-HW,0,0),(HW,0,0),(HW,ROW0-.35,0),(-HW,ROW0-.35,0)])
for r in range(ROWS+1):
    y0=ROW0-.35+(r)*PITCH-(0); z=RISE*(r+1) if r<ROWS else RISE*ROWS
    if r==ROWS: y1=DEP; z=RISE*ROWS
    else: y1=y0+PITCH
    if r<ROWS:
        for a,b,m in((-HW,-AX-3.95,'carpet2'),(-AX-3.95,-AX,'concrete'),(-AX,AX,'carpet2'),(AX,AX+3.95,'concrete'),(AX+3.95,HW,'carpet2')): flat(m,[(a,y0,z),(b,y0,z),(b,y1,z),(a,y1,z)])
        flat('carpet2',[(-HW,y0,z-RISE),(HW,y0,z-RISE),(HW,y0,z),(-HW,y0,z)])
        for a,b in((-HW+.1,-AX-4.0),(-AX+.02,AX-.02),(AX+4.0,HW-.1)): box('brass',a,y0-.012,z-.022,b,y0+.03,z+.004,bev=.003,grp='wood',grain=1); box('stepglow',a+.06,y0-.006,z-.036,b-.06,y0-.002,z-.028,bev=0,grp='glow')
    else: flat('carpet2',[(-HW,y0,z),(HW,y0,z),(HW,y1,z),(-HW,y1,z)])
ZB=RISE*ROWS
# side walls: panelling that climbs with the floor, velvet above it, plaster piers with lamps
VZ=5.15
def sheared(fn):
    n=len(OBJ); fn(); 
    for o in OBJ[n:]:
        bm=bmesh.new(); bm.from_mesh(o.data)
        for _ in range(4):
            L=[e for e in bm.edges if abs(e.verts[0].co.y-e.verts[1].co.y)>.6]
            if not L: break
            bmesh.ops.subdivide_edges(bm,edges=L,cuts=1,use_grid_fill=True)
        bm.to_mesh(o.data); bm.free(); shear(o)
PY=[2.75,5.95,9.15,12.35]
def side(F,flip):
    U=lambda y:(DEP-y) if flip else y
    def low():
        F.run('rosewood',[(.0,0),(.045,0),(.045,.13),(.03,.17),(0,.19)],0,DEP,0); F.run('rosewood',[(0,0),(.034,0),(.058,.034),(.066,.066),(0,.08)],0,DEP,1.12); n=18; w=(DEP-.1)/n
        for i in range(n): panel(F,.05+i*w,.05+(i+1)*w,.19,1.12)
        F.box('rosewood',0,DEP,-.05,-.005,0,1.2,bev=0)
    sheared(low)
    # velvet, hung in deep folds
    def cloth(a,b):
        n=int((b-a)*46); m=16; bm=bmesh.new(); g=[]; ph_=random.random()*6
        for j in range(m+1):
            row=[]
            for i in range(n+1):
                u=a+(b-a)*i/n; yy=(DEP-u) if flip else u; zb=1.18+max(0,min(ROWS*RISE,(yy-(ROW0-.35))*SLOPE)); z=VZ+.1+(zb-VZ-.1)*j/m; t=u*2*math.pi/.235; d=.075+.052*math.sin(t+.35*math.sin(u*2.1+ph_))+.012*math.sin(t*2+j*.12)+.006*math.sin(u*9+j*.5); row.append(bm.verts.new(F.P(u,d,z)))
            g.append(row)
        uv=bm.loops.layers.uv.verify(); s=MI['velvet']['size']
        for j in range(m):
            for i in range(n):
                f=bm.faces.new((g[j][i],g[j+1][i],g[j+1][i+1],g[j][i+1]))
                for lp in f.loops: c=lp.vert.co; lp[uv].uv=(c.y*1.55/s,c.z/s)
        bm.normal_update(); 
        if sum((f.normal.dot(F.n) for f in bm.faces))<0: bmesh.ops.reverse_faces(bm,faces=bm.faces)
        obj('velvet',bm,'velvet','cloth')
    e=[.0]+PY+[DEP]
    for a,b in zip(e,e[1:]):
        a2,b2=(a+.24 if a else 0),(b-.24 if b<DEP else DEP); cloth(*((U(b2),U(a2)) if flip else (a2,b2)))
    for y in PY:
        u=U(y); zf=max(0,min(ROWS*RISE,(y-(ROW0-.35))*SLOPE)); w=.26
        F.box('cream',u-w,u+w,0,.13,0,VZ+.1,bev=.006,grp='wood'); F.box('cream',u-w-.04,u+w+.04,0,.19,0,.32+zf,bev=.012,grp='wood'); F.box('cream',u-w-.03,u+w+.03,0,.17,.32+zf,.38+zf,bev=.012,grp='wood')
        for i in range(5): c=u-w+.075+i*(2*w-.15)/4; tube('cream',[F.P(c,.128,.55+zf),F.P(c,.128,VZ-.62)],.034,grp='wood',n=14)
        for k,(o,z0,z1,m) in enumerate(((.02,VZ-.56,VZ-.52,'gilt'),(.03,VZ-.50,VZ-.12,'cream'),(.05,VZ-.12,VZ-.06,'gilt'),(.07,VZ-.06,VZ+.08,'cream'))): F.box(m,u-w-o,u+w+o,0,.14+o,z0,z1,bev=.012,seg=3,grp='wood')
        for q in(-1,0,1): lathe('gilt',[(0,-.05),(.07,-.03),(.085,0),(.05,.05),(.02,.075),(0,.08)],F.P(u+q*.17,.165,VZ-.31),n=14,grp='wood')
        # a glass shell throwing light up the plaster and down
        zl=2.75+zf*.55; M=Matrix.Rotation(math.pi/2 if F.n.x>0 else -math.pi/2,4,'Z')
        bm=bmesh.new(); n=22; m=8; g=[]
        for j in range(m+1):
            h=j/m; row=[]
            for i in range(n+1): a=math.pi*i/n; rr=(.035+.175*math.sin(h*math.pi*.5)**.8)*(1+.05*abs(math.cos(a*7))*h); row.append(bm.verts.new((rr*math.cos(a),rr*math.sin(a)*.78,h*.27+.035*abs(math.sin(a*7))**.6*h*h)))
            g.append(row)
        uv=bm.loops.layers.uv.verify()
        for j in range(m):
            for i in range(n): bm.faces.new((g[j][i],g[j][i+1],g[j+1][i+1],g[j+1][i]))
        bm.normal_update(); T=Matrix.Translation(F.P(u,.135,zl))@Matrix.Rotation(math.atan2(F.n.y,F.n.x)-math.pi/2,4,'Z'); bmesh.ops.transform(bm,matrix=T,verts=bm.verts); obj('shell',bm,'shell','shell')
        lathe('brass',[(0,-.12),(.02,-.11),(.03,-.07),(.045,-.03),(.05,0),(.036,.02)],F.P(u,.165,zl),n=20,grp='wood'); F.box('brass',u-.05,u+.05,.12,.15,zl-.16,zl+.30,bev=.008,grp='wood'); lathe('bulb',[(0,0),(.03,.02),(.035,.05),(.02,.09),(0,.1)],F.P(u,.20,zl+.06),n=12,grp='bulb')
        LH.append(lamp('SPOT',F.P(u,.27,zl+.16),430,W30,.05,rot=(Vector((0,0,1))-F.n*.10).to_track_quat('-Z','Y').to_euler(),spot=150,blend=.8)); LH.append(lamp('POINT',F.P(u,.34,zl+.02),24,W30,.08))
LH,LB,LD=[],[],[]
side(FLm,False); side(FRm,True)
# cornice with light hidden behind it, and the night sky above
def vault(x): return VZ+.28+1.20*math.cos(x/HW*math.pi/2)**.72
bm=bmesh.new(); N=44; K=30; g=[[bm.verts.new((-HW+2*HW*i/N,1.95+(DEP-1.95)*k/K,vault(-HW+2*HW*i/N))) for i in range(N+1)] for k in range(K+1)]
for k in range(K):
    for i in range(N): bm.faces.new((g[k][i],g[k+1][i],g[k+1][i+1],g[k][i+1]))
bm.normal_update()
if sum(f.normal.z for f in bm.faces)>0: bmesh.ops.reverse_faces(bm,faces=bm.faces)
cube_uv(bm,2.4,0,False); obj('night',bm,'night','flat')
cor=[(.0,-.02),(.10,-.02),(.10,.03),(.16,.05)]+[(.16+.17*(1-math.cos(i*math.pi/12)),.05+.17*math.sin(i*math.pi/12)) for i in range(1,7)]+[(.36,.22),(.36,.30),(.33,.30)]
for F in(FLm,FRm): F.run('cream',cor,0,DEP,VZ,grp='wood',grain=0); F.run('gilt',[(.10,.028),(.118,.034),(.118,.05),(.105,.055)],0,DEP,VZ,grp='wood'); F.box('cove2',.4,DEP-.4,.10,.14,VZ+.20,VZ+.215,bev=0,grp='bulb')
FBm.run('cream',cor,0,2*HW,VZ,grp='wood',grain=0); FBm.box('cream',0,2*HW,-.02,0,VZ,VZ+1.6,bev=0,grp='flat')
rs=random.Random(21); STAR=[]
for i in range(240):
    x=rs.uniform(-HW+.7,HW-.7); y=rs.uniform(2.6,DEP-.4); z=vault(x)-.012; s=rs.choice([.006,.006,.008,.008,.011,.016]); bm=bmesh.new(); bmesh.ops.create_circle(bm,cap_ends=True,radius=s,segments=8,matrix=Matrix.Translation((x,y,z))); bm.normal_update()
    if bm.faces and list(bm.faces)[0].normal.z>0: bmesh.ops.reverse_faces(bm,faces=bm.faces)
    bm.loops.layers.uv.verify(); obj('star',bm,'star','star')
# a thin moon in the sky, near the screen
bm=bmesh.new(); o_=[]; 
for i in range(33): a=-math.pi*.5+math.pi*i/32; o_.append((.30*math.cos(a),.30*math.sin(a)))
for i in range(33): a=math.pi*.5-math.pi*i/32; o_.append((.17*math.cos(a),.30*math.sin(a)))
R_=lambda x,y:(x*math.cos(.5)-y*math.sin(.5)-1.9,x*math.sin(.5)+y*math.cos(.5)+4.7)
vs=[bm.verts.new((*R_(x,y),vault(R_(x,y)[0])-.03)) for x,y in o_]
for i in range(32): bm.faces.new((vs[i],vs[i+1],vs[65-i-1],vs[65-i]))
bm.normal_update(); 
if sum(f.normal.z for f in bm.faces)>0: bmesh.ops.reverse_faces(bm,faces=bm.faces)
bm.loops.layers.uv.verify(); obj('star',bm,'star','star')
# ── proscenium
PX,PZ=5.02,5.42; yF=1.95
for q in([(-HW,0),(-PX,0),(-PX,PZ),(-HW,PZ)],[(PX,0),(HW,0),(HW,PZ),(PX,PZ)]): flat('cream',[(x,yF,z) for x,z in q])
bm=bmesh.new(); top=[(-HW+2*HW*i/40) for i in range(41)]; a=[bm.verts.new((x,yF,PZ)) for x in top]; b=[bm.verts.new((x,yF,vault(x)+.02)) for x in top]
for i in range(40): bm.faces.new((a[i],a[i+1],b[i+1],b[i]))
bm.normal_update(); 
if sum(f.normal.y for f in bm.faces)<0: bmesh.ops.reverse_faces(bm,faces=bm.faces)
cube_uv(bm,2.2,0,False); obj('cream',bm,'cream','flat')
# the frame: stepped plaster and gilt, turning the corners
def frame(mt,prof,grp='wood'):
    """prof: (in towards the opening, out towards you)"""
    pts=[(-PX,0),(-PX,PZ),(PX,PZ),(PX,0)]; ins=[(1,0),(1,-1),(-1,-1),(-1,0)]; bm=bmesh.new(); rows=[]
    for (x,z),(ix,iz) in zip(pts,ins): rows.append([bm.verts.new((x+ix*a,yF+d,z+iz*a)) for a,d in prof])
    for r in range(3):
        for i in range(len(prof)-1): bm.faces.new((rows[r][i],rows[r+1][i],rows[r+1][i+1],rows[r][i+1]))
    bm.normal_update()
    if sum(f.normal.y*f.calc_area() for f in bm.faces)<0: bmesh.ops.reverse_faces(bm,faces=bm.faces)
    cube_uv(bm,MI[mt]['size']); o=obj(mt,bm,mt,grp); m=o.modifiers.new('e','EDGE_SPLIT'); m.split_angle=math.radians(35)
frame('cream',[(-.62,0),(-.62,.05),(-.57,.07),(-.50,.07),(-.47,.04),(-.40,.04)]+[(-.40+.16*(1-math.cos(i*math.pi/10)),.04+.16*math.sin(i*math.pi/10)) for i in range(1,6)]+[(-.24,.24),(-.17,.24),(-.14,.19),(-.08,.19)]+[(-.08+.10*math.sin(i*math.pi/10),.09+.10*math.cos(i*math.pi/10)) for i in range(1,6)]+[(.02,-.25)])
frame('gilt',[(-.47,.045),(-.455,.062),(-.43,.066),(-.41,.05)]); frame('gilt',[(-.235,.245),(-.22,.262),(-.19,.262),(-.175,.245)]); frame('gilt',[(-.13,.195),(-.12,.207),(-.10,.207),(-.09,.195)])
for i in range(int(2*(PZ-1)/.26)//2):
    for s in(-1,1): lathe('gilt',[(0,0),(.045,.004),(.05,.02),(.028,.035),(.03,.045),(0,.055)],(s*(PX+.30),yF+.155,1.0+i*.26),n=12,grp='wood',M=Matrix.Rotation(-math.pi/2,4,'X'))
for i in range(int(2*PX/.26)+1): lathe('gilt',[(0,0),(.045,.004),(.05,.02),(.028,.035),(.03,.045),(0,.055)],(-PX+.02+i*.26,yF+.155,PZ+.30),n=12,grp='wood',M=Matrix.Rotation(-math.pi/2,4,'X'))
# ── stage with a curved front, and footlights along it
def lip(x): return STY+.42*math.cos(x/PX*math.pi/2)
nx=60; XS=[-PX-.55+(2*PX+1.1)*i/nx for i in range(nx+1)]
lp_=lambda x: lip(max(-PX,min(PX,x)))
bm=bmesh.new(); a=[bm.verts.new((x,.0,STZ)) for x in XS]; b=[bm.verts.new((x,lp_(x),STZ)) for x in XS]
for i in range(nx): bm.faces.new((a[i],a[i+1],b[i+1],b[i]))
bm.normal_update(); cube_uv(bm,1.0,1,False); obj('cherry',bm,'cherry','flat')
def lipstrip(mt,prof,grp='wood',grain=1):
    bm=bmesh.new(); rows=[]
    for x in XS: rows.append([bm.verts.new((x,lp_(x)+d,z)) for d,z in prof])
    for i in range(nx):
        for k in range(len(prof)-1): bm.faces.new((rows[i][k],rows[i+1][k],rows[i+1][k+1],rows[i][k+1]))
    bm.normal_update()
    if sum(f.normal.y*f.calc_area() for f in bm.faces)<0: bmesh.ops.reverse_faces(bm,faces=bm.faces)
    cube_uv(bm,MI[mt]['size'],grain); o=obj(mt,bm,mt,grp); m=o.modifiers.new('e','EDGE_SPLIT'); m.split_angle=math.radians(38)
lipstrip('rosewood',[(0,0),(.05,0),(.05,.12),(.02,.16),(.0,.18),(0,STZ-.16),(.03,STZ-.13),(.05,STZ-.08),(.05,STZ+.012),(0,STZ+.012)]); lipstrip('brass',[(.051,STZ-.05),(.058,STZ-.045),(.058,STZ-.02),(.051,STZ-.015)])
for i in range(23): x=-PX+.2+i*(2*PX-.4)/22; y=lip(x); box('rosewood',x-.016,y-.005,.18,x+.016,y+.02,STZ-.15,bev=.004)
FTL=[]
for i in range(17):
    x=-PX+.32+i*(2*PX-.64)/16; y=lip(x)-.10
    lathe('brass',[(.0,.0),(.075,.0),(.08,.01),(.08,.03),(.07,.035)],(x,y,STZ),n=20,grp='wood'); lathe('footbulb',[(0,.03),(.022,.04),(.028,.065),(.016,.095),(0,.1)],(x,y,STZ),n=12,grp='foot')
    bm=bmesh.new(); n=14; m=7; g=[[bm.verts.new((x+(.095*math.sin(math.pi*(.12+.88*h/m)*.5)*math.cos(math.pi*i_/n))*1.0,y+.02+.075*math.sin(math.pi*i_/n)*math.sin(math.pi*(.12+.88*h/m)*.5),STZ+.01+.15*h/m)) for i_ in range(n+1)] for h in range(m+1)]
    for h in range(m):
        for i_ in range(n): bm.faces.new((g[h][i_],g[h][i_+1],g[h+1][i_+1],g[h+1][i_]))
    bm.normal_update(); bm.loops.layers.uv.verify(); o=obj('gilt',bm,'gilt','wood'); so=o.modifiers.new('s','SOLIDIFY'); so.thickness=.004
    LB.append(lamp('SPOT',(x,y-.03,STZ+.085),46,(1,.60,.30),.03,rot=Vector((0,-.80,1)).to_track_quat('-Z','Y').to_euler(),spot=140,blend=.9)); FTL.append((x,y))
# ── screen, its black surround, valance
flat('blackcloth',[(-HW,.02,0),(HW,.02,0),(HW,.02,6.8),(-HW,.02,6.8)]); 
for q in([(-HW,SY+.02),(-SWD/2,SY+.02),(SZ0-.8,6.0)],[(SWD/2,SY+.02),(HW,SY+.02),(SZ0-.8,6.0)]): flat('blackcloth',[(q[0][0],q[0][1],q[2][0]),(q[1][0],q[1][1],q[2][0]),(q[1][0],q[1][1],q[2][1]),(q[0][0],q[0][1],q[2][1])])
flat('blackcloth',[(-SWD/2,SY+.02,SZ0-.8),(SWD/2,SY+.02,SZ0-.8),(SWD/2,SY+.02,SZ0),(-SWD/2,SY+.02,SZ0)]); flat('blackcloth',[(-SWD/2,SY+.02,SZ0+SHT),(SWD/2,SY+.02,SZ0+SHT),(SWD/2,SY+.02,6.2),(-SWD/2,SY+.02,6.2)])
for s in(-1,1): flat('blackcloth',[(s*(PX+.02),0,0),(s*(PX+.02),yF,0),(s*(PX+.02),yF,6),(s*(PX+.02),0,6)][::-s])
def valance():
    n=560; m=22; bm=bmesh.new(); g=[]; w=PX+.02
    for j in range(m+1):
        row=[]
        for i in range(n+1):
            u=i/n; x=-w+2*w*u; sw=(u*7)%1; bot=PZ-.50-.22*math.sin(math.pi*sw)**.8; z=PZ+.02+(bot-PZ-.02)*j/m; row.append(bm.verts.new((x,yF-.20+.045*math.sin(u*2*math.pi*62+.4*math.sin(u*31))*(.6+.4*j/m)+.03*math.sin(math.pi*sw),z)))
        g.append(row)
    uv=bm.loops.layers.uv.verify()
    for j in range(m):
        for i in range(n):
            f=bm.faces.new((g[j][i],g[j+1][i],g[j+1][i+1],g[j][i+1]))
            for lp in f.loops: c=lp.vert.co; lp[uv].uv=(c.x*1.7/.8,c.z/.8)
    bm.normal_update()
    if sum(f.normal.y for f in bm.faces)<0: bmesh.ops.reverse_faces(bm,faces=bm.faces)
    obj('velvet',bm,'velvet','cloth')
    # gold fringe
    bm=bmesh.new(); a=[];b=[]
    for i in range(n+1):
        u=i/n; x=-w+2*w*u; sw=(u*7)%1; bot=PZ-.50-.22*math.sin(math.pi*sw)**.8; y=yF-.195+.045*math.sin(u*2*math.pi*62+.4*math.sin(u*31))+.03*math.sin(math.pi*sw); a.append(bm.verts.new((x,y+.004,bot+.035))); b.append(bm.verts.new((x,y+.006,bot-.085-.008*(i%2))))
    for i in range(n): bm.faces.new((a[i],b[i],b[i+1],a[i+1]))
    bm.normal_update(); 
    if sum(f.normal.y for f in bm.faces)<0: bmesh.ops.reverse_faces(bm,faces=bm.faces)
    cube_uv(bm,.5); obj('fringe',bm,'fringe','cloth')
mat('fringe',(None,None,None),1,(.62,.36,.10),rough=.55,ds=True); valance()
exec(open(A+'room2.py').read())
