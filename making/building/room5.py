exec(open('/home/claude/cine2/kit.py').read()); import numpy as np
R1=open('/home/claude/cine2/room.py').read(); R2=open('/home/claude/cine2/room2.py').read(); R4=open('/home/claude/cine4/room4.py').read(); A4='/home/claude/cine4/'; AR=A4+'art/'
def cutsrc(s,a,b): i=s.index(a); return s[i:s.index(b,i)]
# ═════════ screen one: a small one. Five armchairs across, four rows. In at floor level, a wall on your right, up the stairs on either side
WARM=(1,.60,.30); DIMW=(1,.52,.23)
HL,HR=3.62,5.02; HW=HR; DEP=10.9; ROWS=4; PITCH,RISE=1.46,.36; Y0=3.50; ROW0=Y0+.35; Y1=Y0+ROWS*PITCH; ZT=RISE*ROWS; SITY=.86
SB,BAR,BW_=2.72,3.62,.14; PEND=9.55
SWD=6.3; SHT=SWD/2.353; SZ0,SY=.68,.50; STZ,yF=.30,1.30; PX,PZ=3.30,3.54; VZ=4.32; ZB=ZT; AX=SB; ZW=VZ-.40      # ZW: where the walls stop
exec(cutsrc(R1,"mat('night'","FLm=Fr((-HW"))
def redo(n,*a,**k): bpy.data.materials.remove(bpy.data.materials[n]) if n in bpy.data.materials else None; mat(n,*a,**k)
redo('rosewood',ph('rosewood_veneer1'),1.3,(.60,.40,.30),rough=.80,coat=.35); redo('velvet',ph('velour_velvet'),.8,(.62,.225,.215),sheen=.6,ds=True); redo('cream',ph('plastered_wall_04'),2.2,(.30,.215,.15),rough=.9,nstr=.6)
mat('cloth3',ph('wool_boucle'),.55,(.22,.40,.29),sheen=.3); mat('sky',tint=(.004,.006,.016),rough=.95); mat('seatleather',ac('Leather037'),.7,(.17,.075,.055),rough=.75); mat('seatvelvet',ph('ribbed_corduroy'),.42,(.74,.27,.17),sheen=.5)
redo('footbulb',tint=(1,.52,.22),emit=5); redo('stepglow',tint=(1,.50,.20),emit=3.2); mat('shade',(AR+'shade.jpg',None,None),1,rough=.8,emit=2.6,emap=AR+'shade.jpg'); mat('dome',(AR+'dome.jpg',None,None),1,rough=.35,emit=3.4,emap=AR+'dome.jpg'); mat('iron',(None,None,TX+'Smear001/Smear001_1K-JPG_Roughness.jpg'),.8,(.018,.017,.017),rough=.75,coat=.2)
mat('wool1',ph('wool_boucle'),.34,(1.05,.93,.72),sheen=.4,ds=True); mat('wool2',ph('wool_boucle'),.34,(.80,.42,.12),sheen=.4,ds=True); mat('wool3',ph('wool_boucle'),.34,(.16,.27,.20),sheen=.4,ds=True)
FLm=Fr((-HL,0,0),(0,1,0),(1,0,0)); FRm=Fr((HR,DEP,0),(0,-1,0),(-1,0,0)); FBm=Fr((-HL,DEP,0),(1,0,0),(0,-1,0)); LH,LB,LD=[],[],[]
def stair(y): return max(0,min(2*ROWS,math.floor((y-Y0+PITCH/2)/(PITCH/2)+1e-6)))*RISE/2
P2=PITCH/2
# floors
flat('carpet2',[(-HL,0,0),(HR,0,0),(HR,Y0-P2,0),(-HL,Y0-P2,0)]); flat('carpet2',[(-SB,Y0-P2,0),(SB,Y0-P2,0),(SB,Y0,0),(-SB,Y0,0)]); flat('carpet2',[(BAR+BW_,Y0-P2,0),(HR,Y0-P2,0),(HR,PEND,0),(BAR+BW_,PEND,0)])
for r in range(ROWS):
    y0=Y0+r*PITCH; z=RISE*(r+1); flat('carpet2',[(-SB,y0,z),(SB,y0,z),(SB,y0+PITCH,z),(-SB,y0+PITCH,z)]); flat('carpet2',[(-SB,y0,z-RISE),(SB,y0,z-RISE),(SB,y0,z),(-SB,y0,z)]); box('rosewood',-SB,y0-.014,z-.045,SB,y0+.03,z+.003,bev=.004,grp='wood',grain=1)
flat('carpet2',[(-HL,Y1,ZT),(BAR,Y1,ZT),(BAR,DEP,ZT),(-HL,DEP,ZT)])
for k in range(1,2*ROWS+1):
    y0=Y0-P2+(k-1)*P2; z=k*RISE/2; y1=y0+P2 if k<2*ROWS else Y1
    for s in(-1,1):
        a,b=sorted((s*SB,s*BAR)); flat('carpet2',[(a,y0,z),(b,y0,z),(b,y1,z),(a,y1,z)]); flat('carpet2',[(a,y0,z-RISE/2),(b,y0,z-RISE/2),(b,y0,z),(a,y0,z)]); box('brass',a+.02,y0-.012,z-.020,b-.02,y0+.03,z+.004,bev=.003,grp='wood',grain=1); box('stepglow',a+.12,y0-.006,z-.034,b-.12,y0-.002,z-.028,bev=0,grp='glow'); LD.append(lamp('AREA',((a+b)/2,y0-.03,z-.03),.36,DIMW,size=.7,sy=.02,rot=Vector((0,-.5,-1)).to_track_quat('-Z','Y').to_euler()))
        zt=RISE*math.floor((y0-Y0)/PITCH+1+1e-6) if y0>=Y0-1e-6 else 0
        if abs(zt-z)>.01 and k<2*ROWS: q=[(s*SB,y0,min(z,zt)),(s*SB,y1,min(z,zt)),(s*SB,y1,max(z,zt)),(s*SB,y0,max(z,zt))]; flat('carpet2',q if (zt>z)==(s>0) else q[::-1])
# ═════════ the walls beside the stairs: panelled, climbing with them, a cap to run your hand along
SL=RISE/PITCH; rail=lambda y,h=.96:max(0,min(ZT,(y-Y0+P2)*SL))+h
def cap(xm,T,s,railing=True):
    bm=bmesh.new(); prof=[(-.09,-.03),(-.09,.018),(-.075,.030),(.075,.030),(.09,.018),(.09,-.03)]; rows=[[bm.verts.new((xm+d,y,z+h)) for d,h in prof] for y,z in T]
    for a_,b_ in zip(rows,rows[1:]):
        for i in range(len(prof)-1): bm.faces.new((a_[i],b_[i],b_[i+1],a_[i+1]))
    bm.normal_update()
    if sum(f.normal.z for f in bm.faces)<0: bmesh.ops.reverse_faces(bm,faces=bm.faces)
    cube_uv(bm,1.3,1); obj('rosewood',bm,'rosewood','wood')
    if railing:
        tube('brass',[(xm-s*.13,y,z-.02) for y,z in T],.017,grp='wood',n=12)
        for i in range(0,len(T),3): y,z=T[i]; tube('brass',[(xm-s*.06,y,z-.06),(xm-s*.13,y,z-.05),(xm-s*.13,y,z-.02)],.007,grp='wood',n=8)
ys=[Y0-P2-.10,Y0-P2]+[Y0-P2+i*(PEND-Y0+P2)/14 for i in range(1,15)]; T=[(y,rail(y)) for y in ys]; x0,x1=BAR,BAR+BW_
def raked(x,out,mt,T,z0=lambda y:0):
    for (a,za),(b,zb) in zip(T,T[1:]): q=[(x,a,z0(a)),(x,b,z0(b)),(x,b,zb),(x,a,za)]; flat(mt,q if out>0 else q[::-1])
raked(x0,-1,'cloth3',T); raked(x1,1,'cloth3',T); flat('rosewood',[(x0,ys[0],0),(x1,ys[0],0),(x1,ys[0],T[0][1]),(x0,ys[0],T[0][1])]); cap((x0+x1)/2,T,1)
# the way in's side of it: panels low down
W=Fr((x1,ys[1],0),(0,1,0),(1,0,0)); Lw=PEND-ys[1]; n_=6
for i in range(n_): panel(W,i*Lw/n_,(i+1)*Lw/n_,.12,.84)
W.run('rosewood',[(.0,0),(.03,0),(.03,.09),(0,.12)],0,Lw,0); W.run('rosewood',[(0,0),(.026,0),(.044,.026),(.05,.05),(0,.06)],0,Lw,.84)
box('stepglow',x1+.006,ys[0]+.1,.030,x1+.011,PEND-.1,.040,bev=0,grp='glow'); LD.append(lamp('AREA',(x1+.05,(ys[0]+PEND)/2,.05),4.5,DIMW,size=.03,sy=PEND-ys[0]-.3,rot=Vector((.7,0,-.35)).to_track_quat('-Z','Y').to_euler()))
box('stepglow',HR-.011,1.9,.030,HR-.006,PEND-.1,.040,bev=0,grp='glow'); LD.append(lamp('AREA',(HR-.06,(1.9+PEND)/2,.05),3.5,DIMW,size=.03,sy=PEND-2.1,rot=Vector((-.7,0,-.35)).to_track_quat('-Z','Y').to_euler()))
# the left wall's dado climbs too
ysl=[1.35]+ys+[Y1+.1,DEP]; Tl=[(y,rail(y,1.0)) for y in ysl]; raked(-HL+.055,1,'rosewood',Tl); cap(-HL+.045,Tl,-1,False)
for i in range(26):
    y=1.6+i*.36
    if y<DEP-.1: box('rosewood',-HL+.05,y-.03,stair(y)+.02,-HL+.075,y+.03,rail(y,1.0)-.04,bev=.006,grp='wood')
# ═════════ velvet and wood above, and lamps with pleated shades
exec(cutsrc(R4,"def channel(","PY=["))
def sconce(F,u,z,w=21):
    n=Vector(F.n); M=n.to_track_quat('Z','Y').to_matrix().to_4x4(); lathe('brass',[(.055,0),(.058,.006),(.045,.014),(.020,.020),(0,.022)],F.P(u,.045,z-.03),grp='wood',n=28,M=M); tube('brass',[F.P(u,.05,z-.03),F.P(u,.11,z-.055),F.P(u,.155,z-.035),F.P(u,.155,z+.02)],.008,grp='wood',n=10); lathe('brass',[(.012,0),(.016,.01),(.010,.03)],F.P(u,.155,z+.0),grp='wood',n=14)
    lathe('shade',[(.094,0),(.074,.165)],F.P(u,.155,z-.02),grp='bulb',n=40,uvr=1); lathe('brass',[(.0955,0),(.0965,.005),(.094,.009)],F.P(u,.155,z-.024),grp='wood',n=40); LH.append(lamp('POINT',F.P(u,.155,z+.065),w,WARM,.028)); LH.append(lamp('POINT',F.P(u,.36,z+.05),w*.30,WARM,.12))
PYL=[3.05,5.75,8.45]; PYR=[2.55,4.85,7.15,9.45]; g=.24
def side(F,U,ys_,e0,e1,zbf,sz):
    e=[e0]+ys_+[e1]
    for i,(a,b) in enumerate(zip(e,e[1:])):
        a2=a+(g if i else 0); b2=b-(g if i<len(e)-2 else 0)
        if b2-a2<.25: continue
        q=sorted((U(a2),U(b2))); channel(F,*q,zbf(a2,b2),ZW,w=.19); F.box('rosewood',*q,-.02,.035,ZW-.02,ZW+.12,bev=.01,grp='wood',grain=1)
    for y in ys_:
        u=U(y); flutes(F,u-g,u+g,zbf(y,y)-.1,ZW+.10); F.box('brass',u-g-.004,u-g+.006,.0,.05,zbf(y,y),ZW+.1,bev=.002,grp='wood'); F.box('brass',u+g-.006,u+g+.004,.0,.05,zbf(y,y),ZW+.1,bev=.002,grp='wood'); sconce(F,u,sz(y))
side(FLm,lambda y:y,PYL,1.36,DEP,lambda a,b:.60,lambda y:1.72+.72*max(0,min(ZT,(y-Y0+P2)*SL)))
side(FRm,lambda y:DEP-y,PYR,1.36,DEP,lambda a,b:1.02,lambda y:1.95)
for a,b in zip([1.36]+[1.36+i*.95 for i in range(1,9)],[1.36+i*.95 for i in range(1,9)]+[PEND]): p=sorted((DEP-a,DEP-b)); panel(FRm,*p,.12,.92)
FRm.run('rosewood',[(.0,0),(.045,0),(.045,.09),(0,.12)],DEP-PEND,DEP-1.36,0); FRm.run('rosewood',[(0,0),(.034,0),(.058,.034),(.066,.066),(0,.08)],DEP-PEND,DEP-1.36,.92)
# ═════════ a low night sky, and the last of the light round its edge
sf=.62; sk=VZ+.20; q=[(-HL,1.2,sk),(-HL,DEP,sk),(HR,DEP,sk),(HR,1.2,sk)]; flat('sky',q); o=OBJ[-1]
if o.data.polygons[0].normal.z>0: o.data.flip_normals()
E0,E1,F0,F1=-HL+sf,HR-sf,1.95,DEP-sf; zc=VZ-.28
for q in([(-HL,1.2),(E0,1.2),(E0,DEP),(-HL,DEP)],[(E1,1.2),(HR,1.2),(HR,DEP),(E1,DEP)],[(E0,F1),(E1,F1),(E1,DEP),(E0,DEP)],[(E0,1.2),(E1,1.2),(E1,F0),(E0,F0)]): flat('cream',[(x,y,zc) for x,y in q][::-1])
for a,b in(((E0,F0),(E1,F0)),((E1,F0),(E1,F1)),((E1,F1),(E0,F1)),((E0,F1),(E0,F0))): flat('rosewood',[(*a,zc-.03),(*b,zc-.03),(*b,zc+.16),(*a,zc+.16)])
for x0_,y0_,x1_,y1_ in((E0-.05,F0-.05,E1+.05,F0),(E0-.05,F1,E1+.05,F1+.05),(E0-.05,F0,E0,F1),(E1,F0,E1+.05,F1)): box('rosewood',x0_,y0_,zc-.045,x1_,y1_,zc+.005,bev=.006,grp='wood',grain=1)
for x,y,sx_,sy_ in(((E0+E1)/2,F0-.05,E1-E0,.1),((E0+E1)/2,F1+.05,E1-E0,.1),(E0-.05,(F0+F1)/2,.1,F1-F0),(E1+.05,(F0+F1)/2,.1,F1-F0)): LH.append(lamp('AREA',(x,y,zc+.14),46*max(sx_,sy_)/6,DIMW,size=sx_,sy=sy_,rot=(math.pi,0,0)))
rs=random.Random(21)
for i in range(300):
    x=rs.uniform(E0+.08,E1-.08); y=rs.uniform(F0+.08,F1-.08); s_=rs.choice([.003,.003,.004,.004,.005,.006,.008]); bm=bmesh.new(); bmesh.ops.create_circle(bm,cap_ends=True,radius=s_,segments=7,matrix=Matrix.Translation((x,y,sk-.012))); bm.normal_update()
    if bm.faces and list(bm.faces)[0].normal.z>0: bmesh.ops.reverse_faces(bm,faces=bm.faces)
    bm.loops.layers.uv.verify(); obj('star',bm,'star','star')
# ═════════ the front: velvet to the walls, a wooden frame with a thin brass line, a low stage
FF=Fr((-HL,yF,0),(1,0,0),(0,1,0)); top=VZ-.27
for q in([(-HL,0),(-PX,0),(-PX,PZ),(-HL,PZ)],[(PX,0),(HR,0),(HR,PZ),(PX,PZ)],[(-HL,PZ),(HR,PZ),(HR,VZ+.2),(-HL,VZ+.2)]):
    flat('blackcloth',[(x,yF,z) for x,z in q]); o=OBJ[-1]
    if o.data.polygons[0].normal.y<0: o.data.flip_normals()
def fr(d0,d1,o0,o1,mt,g='wood'):
    for a,b,c,d in((-PX-o1,STZ,-PX-o0,PZ+o1),(PX+o0,STZ,PX+o1,PZ+o1),(-PX-o0,PZ+o0,PX+o0,PZ+o1)): box(mt,a,yF+d0,b,c,yF+d1,d,bev=.006,grp=g,grain=1 if c-a>1 else 0)
fr(0,.15,-.02,.15,'rosewood'); fr(.0,.17,.15,.168,'brass'); fr(0,.09,.168,.30,'rosewood')
channel(FF,HL+PX+.32,HL+HR-.02,.98,ZW,w=.19); panel(FF,HL+PX+.32,HL+HR-.02,.12,.90); FF.run('rosewood',[(0,0),(.034,0),(.058,.034),(.066,.066),(0,.08)],HL+PX+.30,HL+HR,.90); FF.box('rosewood',0,HL+HR,-.02,.035,ZW-.02,ZW+.12,bev=.01,grp='wood',grain=1)
LIP=1.86
box('rosewood',-HL+.02,.05,0,PX+.46,LIP,STZ-.03,bev=.01,grp='wood',grain=1); flat('cherry',[(-HL,.0,STZ),(PX+.48,.0,STZ),(PX+.48,LIP+.02,STZ),(-HL,LIP+.02,STZ)]); box('brass',-HL,LIP,STZ-.034,PX+.485,LIP+.024,STZ+.002,bev=.004,grp='wood',grain=1); box('brass',PX+.46,yF,STZ-.034,PX+.485,LIP+.02,STZ+.002,bev=.004,grp='wood')
for i in range(44): u=-HL+.09+i*(PX+.40+HL-.12)/43; tube('rosewood',[(u,LIP,.03),(u,LIP,STZ-.04)],.042,grp='wood',n=8)
box('footbulb',-PX+.1,1.56,STZ-.004,PX-.1,1.575,STZ+.003,bev=0,grp='foot'); box('brass',-PX+.08,1.54,STZ,PX-.08,1.555,STZ+.006,bev=.001,grp='wood',grain=1); box('brass',-PX+.08,1.58,STZ,PX-.08,1.595,STZ+.006,bev=.001,grp='wood',grain=1)
LB.append(lamp('AREA',(0,1.57,STZ+.02),105,DIMW,size=2*PX-.3,sy=.03,rot=Vector((0,-.33,1)).to_track_quat('-Z','X').to_euler()))
flat('blackcloth',[(-HL,.02,0),(HR,.02,0),(HR,.02,4.7),(-HL,.02,4.7)])
for a,b,c,d in((-PX-.02,-SWD/2,.1,PZ+.4),(SWD/2,PX+.02,.1,PZ+.4),(-SWD/2,SWD/2,.1,SZ0),(-SWD/2,SWD/2,SZ0+SHT,PZ+.4)): flat('blackcloth',[(a,SY+.02,c),(b,SY+.02,c),(b,SY+.02,d),(a,SY+.02,d)][::-1])
for s in(-1,1): flat('blackcloth',[(s*(PX+.02),0,0),(s*(PX+.02),yF,0),(s*(PX+.02),yF,PZ+.4),(s*(PX+.02),0,PZ+.4)][::-s])
flat('blackcloth',[(-PX,yF-.02,PZ),(PX,yF-.02,PZ),(PX,yF-.02,VZ),(-PX,yF-.02,VZ)][::-1])
n=300; bm=bmesh.new(); gg=[[bm.verts.new((-PX+2*PX*i/n,yF-.13+.028*math.sin(i/n*2*math.pi*44),PZ+.03-.36*j/4)) for i in range(n+1)] for j in range(5)]; uv=bm.loops.layers.uv.verify()
for j in range(4):
    for i in range(n):
        f=bm.faces.new((gg[j][i],gg[j+1][i],gg[j+1][i+1],gg[j][i+1]))
        for lp in f.loops: c=lp.vert.co; lp[uv].uv=(c.x*1.7/.8,c.z/.8)
bm.normal_update()
if sum(f.normal.y for f in bm.faces)<0: bmesh.ops.reverse_faces(bm,faces=bm.faces)
obj('velvet',bm,'velvet','cloth'); box('brass',-PX,yF-.105,PZ-.345,PX,yF-.092,PZ-.320,bev=.004,grp='wood',grain=1)
def fold(u): p=2*math.pi*(u*16+.14*math.sin(u*15+.7)); return .072*math.sin(p)+.016*math.sin(2*p+1.1)+.012*math.sin(u*9)
exec(cutsrc(R2,"def curtain_half(s):","CURT=[").replace("n=700","n=520")); CURT=[curtain_half(-1),curtain_half(1)]
# ═════════ the back: a long low cupboard with books, a clock, a lamp; the booth's window over it
BL=HL+BAR
for i in range(5): a=i*BL/5; b=a+BL/5; panel(FBm,a+.02,b-.02,ZT+.12,ZT+.92)
for a,b,z1 in((0,2.62,ZW),(2.62,4.62,ZT+1.72),(4.62,HL+HR,ZW)): channel(FBm,a+.02,b-.02,ZT+1.02,z1,w=.19)
FBm.run('rosewood',[(.0,0),(.045,0),(.045,.09),(0,.12)],0,BL,ZT); FBm.run('rosewood',[(0,0),(.034,0),(.058,.034),(.066,.066),(0,.08)],0,BL,ZT+.92); FBm.box('rosewood',2.60,4.64,-.02,.05,ZT+1.72,ZW,bev=.01,grp='wood',grain=1); FBm.box('rosewood',0,HL+HR,-.02,.035,ZW-.02,ZW+.12,bev=.01,grp='wood',grain=1)
FBm.box('cream',0,HL+HR,-.02,0,ZW+.1,VZ+.1,bev=0,grp='flat'); FLm.box('cream',0,DEP,-.02,0,ZW+.1,VZ+.1,bev=0,grp='flat'); FRm.box('cream',0,DEP,-.02,0,ZW+.1,VZ+.1,bev=0,grp='flat')
bz=ZT+2.06
for u,w,h in((HL,.56,.28),(HL+.78,.24,.20),(HL-.78,.24,.20)):
    FBm.box('black',u-w/2,u+w/2,.03,.056,bz-h/2,bz+h/2,bev=0,grp='wood')
    for a,b,c,d in((u-w/2-.03,u-w/2,bz-h/2-.03,bz+h/2+.03),(u+w/2,u+w/2+.03,bz-h/2-.03,bz+h/2+.03),(u-w/2,u+w/2,bz-h/2-.03,bz-h/2),(u-w/2,u+w/2,bz+h/2,bz+h/2+.03)): FBm.box('brass',a,b,.03,.070,c,d,bev=.004,grp='wood')
sconce(FBm,1.30,ZT+1.62); sconce(FBm,5.94,ZT+1.62)
CB0,CB1=-1.9,1.9; box('rosewood',CB0,DEP-.44,ZT+.06,CB1,DEP-.05,ZT+.74,bev=.006,grp='wood'); box('rosewood',CB0-.03,DEP-.47,ZT+.74,CB1+.03,DEP-.04,ZT+.775,bev=.008,grp='wood',grain=1); box('black',CB0+.03,DEP-.41,ZT,CB1-.03,DEP-.08,ZT+.06,bev=0,grp='wood')
for i in range(4):
    a=CB0+.03+i*(CB1-CB0-.06)/4; b=a+(CB1-CB0-.06)/4; box('rosewood',a+.012,DEP-.456,ZT+.085,b-.012,DEP-.438,ZT+.72,bev=.004,grp='wood'); lathe('brass',[(.011,0),(.013,.012),(0,.018)],((b-.05 if i%2==0 else a+.05),DEP-.456,ZT+.45),grp='wood',n=14,M=Vector((0,-1,0)).to_track_quat('Z','Y').to_matrix().to_4x4())
TOP=ZT+.775
def tablelamp(x,y,z,sc=1.,w=20):
    lathe('brass',[(0,0),(.075*sc,0),(.078*sc,.008*sc),(.05*sc,.02*sc),(.018*sc,.04*sc),(.014*sc,.10*sc),(.030*sc,.15*sc),(.034*sc,.19*sc),(.016*sc,.24*sc),(.010*sc,.30*sc)],(x,y,z),grp='wood',n=28); lathe('shade',[(.155*sc,.27*sc),(.105*sc,.47*sc)],(x,y,z),grp='bulb',n=48,uvr=1); lathe('brass',[(.156*sc,.268*sc),(.158*sc,.274*sc),(.155*sc,.28*sc)],(x,y,z),grp='wood',n=48); LH.append(lamp('POINT',(x,y,z+.36*sc),w,WARM,.03)); LH.append(lamp('POINT',(x,y-.24*sc,z+.34*sc),w*.28,WARM,.14))
tablelamp(-1.45,DEP-.25,TOP); tablelamp(1.45,DEP-.25,TOP)
model('book_encyclopedia_set_01',(-.98,DEP-.20,TOP),rz=0,sc=.95,grp='wood',lm=.5); model('mantel_clock_01',(.0,DEP-.22,TOP),rz=math.pi*0,sc=1.35,grp='wood',lm=.5); model('potted_plant_01',(.72,DEP-.24,TOP),sc=.42,grp='wood',lm=.4)
# the corner by the way in: a big plant and a tall lamp
model('potted_plant_02',(HR-.42,1.95,0),sc=1.25,grp='wood',lm=.6)
# ═════════ the door you came in by
exec(cutsrc(R2,"def leaf(","for d in DX:"))
G=Fr((BAR+BW_,PEND,0),(1,0,0),(0,-1,0)); L=HR-BAR-BW_; G.box('rosewood',0,L,-.10,.0,2.24,ZT+1.0,bev=0,grp='wood',grain=1); G.box('rosewood',0,L,-.10,.0,ZT+1.0,ZW+.1,bev=0,grp='wood',grain=1)
G.box('rosewood',0,.07,-.10,.06,0,2.30,bev=.008); G.box('rosewood',L-.07,L,-.10,.06,0,2.30,bev=.008); G.box('rosewood',0,L,-.10,.06,2.18,2.34,bev=.008,grain=1); leaf(G,.075,L/2-.003,0,2.17,-1); leaf(G,L/2+.003,L-.075,0,2.17,1); exitbox(G,L/2,2.42)
flat('concrete',[(BAR+BW_,PEND,ZW),(HR,PEND,ZW),(HR,DEP,ZW),(BAR+BW_,DEP,ZW)])
q=[(BAR,PEND,ZT),(BAR,DEP,ZT),(BAR,DEP,ZW+.1),(BAR,PEND,ZW+.1)]; flat('cloth3',q[::-1]); box('rosewood',BAR-.02,PEND-.02,ZT,BAR+BW_+.01,PEND+.12,ZW+.1,bev=.006,grp='wood')
# two old posters on the way in, each under its own little lamp
for y,p in((8.75,'poster2'),(7.65,'poster5')):
    u=y-ys[1]; w,h=.52,.74; z=1.44; W.box('rosewood',u-w/2-.045,u+w/2+.045,.0,.030,z-h/2-.045,z+h/2+.045,bev=.006,grp='wood'); W.box('brass',u-w/2-.012,u+w/2+.012,.02,.034,z-h/2-.012,z+h/2+.012,bev=.003,grp='wood'); W.pic(p,u-w/2,u+w/2,z-h/2,z+h/2,.0352,grp='cloth')
    zt=z+h/2+.10; tube('brass',[W.P(u,.02,zt-.02),W.P(u,.09,zt+.035),W.P(u,.16,zt+.030)],.006,grp='wood',n=8); tube('brass',[W.P(u-.16,.165,zt+.026),W.P(u+.16,.165,zt+.026)],.017,grp='wood',n=14); LH.append(lamp('AREA',W.P(u,.165,zt+.004),6.5,WARM,size=.30,sy=.02,rot=(Vector((-.55,0,-1))).to_track_quat('-Z','Y').to_euler()))
# the faintest light from above, so it's never black
LH.append(lamp('AREA',(.7,6.2,VZ-.30),30,(1,.58,.30),size=5,sy=6,rot=(0,0,0)))
# ═════════ one armchair: deep, winged, corduroy. Then twenty of them, a little table between
exec(cutsrc(R2,"SEAT={}","BW,BZ0,BZ1,TL"))
BW,TL=.325,math.radians(17); SP=1.04; BR=Matrix.Rotation(-TL,4,'X')
def backpt(u,v):
    h=.76*v; x=BW*u*(1-.03*v**2)*(1-.08*max(0,v-.86)/.14*abs(u)**3); y=.190+math.sin(TL)*h-.034*u*u; k=0 if v<.52 else 1; a,b=((0,.52),(.52,1.0))[k]; w=(v-a)/(b-a); e=(1-abs(2*w-1)**4)**.5*(1-abs(u)**7)**.5; y-=(.150,.145)[k]*max(0,e); return (x,y,.42+math.cos(TL)*h)
def seat_back():
    pad('seatvelvet',lambda a,b:backpt(2*a-1,b),34,44)
    def sh(a,b): u=(2*a-1)*1.05; h=.79*b-.03; return (BW*u*(1-.03*b*b),.190+math.sin(TL)*h+.060*(1-u*u*.7)+.012,.42+math.cos(TL)*h)
    pad('seatvelvet',sh,20,12,flip=True); rim=[backpt(-1,t/14) for t in range(15)]+[backpt(-1+2*i/16,1) for i in range(1,17)]+[backpt(1,1-t/14) for t in range(1,15)]; tube('seatvelvet',[(x*1.02,y+.022,z+.004) for x,y,z in rim],.030,grp='seat',n=9)
    for s in(-1,1):                                           # wings to lean your head on
        def wg(a,b,s=s):
            t=2*math.pi*a; k=b*2-1; r=(1-abs(k)**4)**.5; h=.40+.36*b; d=.085*math.cos(t)*r-.055; w=.030*math.sin(t)*r; return (s*(BW+.012+w),.190+math.sin(TL)*h+d-.02,.42+math.cos(TL)*h)
        pad('seatvelvet',wg,18,12,flip=s<0)
def seat_pan():
    def top(a,b): u=2*a-1; v=b; x=.318*u; y=.150-.585*v; e=((1-abs(u)**7)*(1-abs(2*v-1)**7))**.5; return (x,y,.315+.165*max(0,e)*(1-.10*u*u)+.018*v)
    pad('seatvelvet',top,32,30,flip=True)
    def front(a,b): u=2*a-1; x=.312*u; e=(1-abs(u)**8)**.5*(1-abs(2*b-1)**6)**.5; return (x,-.415-.045*max(0,e),.355-.235*b)
    pad('seatvelvet',front,28,12,flip=False); box('rosewood',-.30,-.38,.05,.30,.22,.32,bev=.01,grp='seat',jit=False)
    for s in(-1,1):
        def arm(a,b,s=s):                                     # a rolled arm
            t=2*math.pi*a; k=2*b-1; r=(1-abs(k)**10)**.5; X=.052*math.cos(t); Z=.250*math.sin(t); Z=max(-.22,Z) if Z<0 else Z; sq=(abs(math.cos(t))**.6*(1 if math.cos(t)>0 else -1),abs(math.sin(t))**.55*(1 if math.sin(t)>0 else -1)); q=max(.02,(1-abs(k)**7)**.5); return (s*.388+.056*sq[0]*q,-.10+.345*k,.345+.265*sq[1]*(q if q<.7 else .86+.14*q))
        pad('seatvelvet',arm,26,22,flip=False)
    for sx in(-1,1):
        for y in(-.36,.18): lathe('rosewood',[(.018,0),(.026,.05)],(sx*.30,y,0),grp='seat',n=12)
def seat_side():
    box('rosewood',-.074,-.36,.08,.074,.24,.50,bev=.006,seg=2,grp='seat',jit=False); box('rosewood',-.080,-.40,.50,.080,.27,.530,bev=.010,seg=3,grp='seat',grain=0,jit=False); box('black',-.066,-.34,0,.066,.22,.08,bev=0,grp='seat',jit=False)
    lathe('brass',[(.046,.530),(.047,.535),(.041,.536),(.039,.530),(.039,.485),(0,.485)],(0,-.30,0),grp='seat',n=28); lathe('iron',[(.0385,.488),(0,.488)],(0,-.30,0),grp='seat',n=20)
    lathe('brass',[(.044,.530),(.045,.537),(.026,.544),(.007,.552),(.0065,.640),(.012,.648),(0,.650)],(0,.10,0),grp='seat',n=24)
keep('SBACK',seat_back); keep('SPAN',seat_pan); keep('SSIDE',seat_side)
PIV=Vector((0,.115,.435)); UP=0.0
def panM(up): return Matrix()
SPOTS=[]; SIDES=[]
for r in range(ROWS):
    y=Y0+r*PITCH+SITY; z=RISE*(r+1)
    for c in range(5): SPOTS.append(((c-2)*SP,y,z,r,c))
    for k in range(6): SIDES.append(((k-2.5)*SP,y,z,r,-1 if k<=2 else 1,min(4,k)))
exec(cutsrc(R2,"INST=[]","# a little lamp"))
for x,y,z,r,b,k in SIDES:                                     # and a lamp on it, no bigger than a mushroom
    lathe('dome',[(.064,.612),(.062,.634),(.050,.656),(.028,.670),(0,.675)],(x,y+.10,z),grp='bulb',n=32,uvr=1); LH.append(lamp('POINT',(x,y+.10,z+.605),2.0,DIMW,.022)); LH.append(lamp('POINT',(x,y+.10,z+.76),1.0,DIMW,.06))
# somebody's left a blanket on some of them
rk=random.Random(8)
def throw(x,y,z,mt,off,w):
    pts=[]; bm=bmesh.new(); nu,nv=16,40; path=[(backpt(0,t)[1]-.022,backpt(0,t)[2]) for t in np.linspace(rk.uniform(.45,.62),.985,16)]; e=backpt(0,1); path+=[(e[1]+.02,e[2]+.030),(e[1]+.070,e[2]+.022)]+[(e[1]+.105-.012*math.sin(i*.3)-i*.0125,e[2]-.02-i*.034) for i in range(rk.randint(10,17))]; P=np.array(path); d=np.concatenate([[0],np.cumsum(np.hypot(*np.diff(P,axis=0).T))]); s=np.linspace(0,d[-1],nv+1); yy=np.interp(s,d,P[:,0]); zz=np.interp(s,d,P[:,1]); ph0=rk.random()*6; sk_=rk.uniform(-.10,.10); g_=[]
    for j in range(nv+1):
        row=[]
        for i in range(nu+1):
            u=i/nu*2-1; X=off+u*w+sk_*(s[j]/d[-1]-.5)+.008*math.sin(j*.4+ph0); lim=BW*.93; X=max(-lim,min(lim,X)); fall=.010*math.sin(u*7+ph0+j*.10)*min(1,j/10); row.append(bm.verts.new((x+X,y+yy[j]-.034*((X/BW)**2)*(1 if j<17 else -.6)+(fall if j>=17 else -abs(fall)*.6),z+zz[j]-(.006*abs(math.sin(i*2.1+ph0)) if j in(0,nv) else 0))))
        g_.append(row)
    uv=bm.loops.layers.uv.verify()
    for j in range(nv):
        for i in range(nu):
            f=bm.faces.new((g_[j][i],g_[j][i+1],g_[j+1][i+1],g_[j+1][i]))
            for lp,(a,b) in zip(f.loops,((i,j),(i+1,j),(i+1,j+1),(i,j+1))): lp[uv].uv=(a/nu*2*w/.34,s[b]/.34)
    bm.normal_update()
    if sum(f.normal.y for f in list(bm.faces)[:nu*8])>0: bmesh.ops.reverse_faces(bm,faces=bm.faces)
    o=obj(mt,bm,mt,'cloth'); m=o.modifiers.new('s','SOLIDIFY'); m.thickness=.010; m.offset=1
for i,mt in((1,'wool1'),(4,'wool3'),(7,'wool2'),(10,'wool1'),(13,'wool3'),(16,'wool2'),(18,'wool1')): x,y,z,r,c=SPOTS[i]; throw(x,y,z,mt,rk.uniform(-.09,.09),rk.uniform(.15,.21))
for r in range(ROWS):
    for b in(-1,1):
        x=b*(2.5*SP+.081); y=Y0+r*PITCH+SITY-.06; z=RISE*(r+1); s=b; box('brass',min(x,x+s*.004),y-.06,z+.28,max(x,x+s*.004),y+.06,z+.40,bev=.0015,grp='wood'); xx=x+s*.0055; quad(f'row{r}',[(xx,y+s*-.050,z+.290),(xx,y+s*.050,z+.290),(xx,y+s*.050,z+.390),(xx,y+s*-.050,z+.390)],grp='sign'); LD.append(lamp('AREA',(x+s*.05,y,z+.27),.3,DIMW,size=.10,sy=.04,rot=Vector((s*.35,0,-1)).to_track_quat('-Z','Y').to_euler()))
exec(cutsrc(R2,"# the screen itself","print('objects'").replace("for k in('bulb','cove2'): em(k,EM[k]*H)","for k in('bulb','cove2','shade','dome'): em(k,EM[k]*H)"))
print('objects',len(OBJ),'tris',sum(sum(len(p.vertices)-2 for p in o.data.polygons) for o in OBJ),'seat',[sum(len(p.vertices)-2 for p in o.data.polygons) for o in SEAT.values()])
E_=1.24
V={'in':((4.38,9.0,E_),(4.3,2.5,1.25),86),'corner':((4.35,2.75,E_),(-1.0,1.9,1.9),92),'stairs':((3.15,2.2,E_),(1.2,8,2.0),86),'up':((3.1,Y1-.2,ZT-.18+E_),(-1.4,1.5,1.7),90),'seat':((0,Y0+2*PITCH+SITY-.05,RISE*3+1.13),(0,0,2.0),76),'rear':((-.3,2.3,E_),(.6,9,1.8),92),'back':((1.9,5.6,2.6),(-.6,10.9,2.4),80)}
if os.environ.get('SHOT'):
    w,h=map(int,os.environ.get('RES','720x405').split('x')); S.render.resolution_x=w; S.render.resolution_y=h; S.cycles.samples=int(os.environ.get('SPP','16')); import time
    for k in os.environ['SHOT'].split(','):
        k,mode=(k.split(':')+['house'])[:2]
        if mode=='house': lights(1,1,1); [setattr(c,'hide_render',False) for c in CURT]
        else: lights(0,0,1,A+'film/fire.jpg'); [setattr(c,'hide_render',True) for c in CURT]
        cam(*V[k]); S.render.filepath=A4+f'out/s_{k}_{mode}.png'; t=time.time(); bpy.ops.render.render(write_still=True); print('shot',k,mode,round(time.time()-t,1),flush=True)
