exec(open('/home/claude/cine2/kit.py').read()); import numpy as np
R1=open('/home/claude/cine2/room.py').read(); R2=open('/home/claude/cine2/room2.py').read(); A4='/home/claude/cine4/'; AR=A4+'art/'
def cutsrc(s,a,b): i=s.index(a); return s[i:s.index(b,i)]
# ═════════ screen one, the way they build them now: in at floor level beside the seats, a wall on your right, out by the screen, and stairs up both sides
HW,DEP=7.35,15.9; ROW0,PITCH,RISE,ROWS=5.0,1.22,.34,8; Y0=ROW0-.35; Y1=Y0+ROWS*PITCH; ZT=RISE*ROWS
SB,BAR,BW_=4.62,5.76,.14; PEND=13.0                      # half the seats, the wall beside the stairs, where the way in begins
SWD=11.2; SHT=SWD/2.353; SZ0,SY=.86,1.16; STZ,yF=.36,1.95; PX,PZ=5.95,5.86; VZ=6.95; ZB=ZT; AX=SB
exec(cutsrc(R1,"mat('night'","FLm=Fr((-HW")); bpy.data.materials['stepglow']; mat('cloth3',(ART+'jacq_d.jpg',)+ph('quatrefoil_jacquard_fabric')[1:],.62,(1.15,1.15,1.1),sheen=.3); mat('sky',tint=(.004,.006,.016),rough=.95); mat('seatleather',ac('Leather037'),.7,(.20,.055,.055),rough=.8); mat('s_scr',(AR+'s_scr.jpg',None,None),1,rough=.3,emit=1.6,emap=AR+'s_scr.jpg')
FLm=Fr((-HW,0,0),(0,1,0),(1,0,0)); FRm=Fr((HW,DEP,0),(0,-1,0),(-1,0,0)); FBm=Fr((-HW,DEP,0),(1,0,0),(0,-1,0)); LH,LB,LD=[],[],[]
VX=lambda v,g='wood',m='rosewood':None
def stair(y): return max(0,min(2*ROWS,math.floor((y-Y0+PITCH/2)/(PITCH/2)+1e-6)))*RISE/2
# floors
flat('carpet2',[(-HW,0,0),(HW,0,0),(HW,Y0-PITCH/2,0),(-HW,Y0-PITCH/2,0)])
flat('carpet2',[(-SB,Y0-PITCH/2,0),(SB,Y0-PITCH/2,0),(SB,Y0,0),(-SB,Y0,0)])
for s in(-1,1): a,b=sorted((s*(BAR+BW_),s*HW)); flat('carpet2',[(a,Y0-PITCH/2,0),(b,Y0-PITCH/2,0),(b,PEND,0),(a,PEND,0)])
for r in range(ROWS):
    y0=Y0+r*PITCH; z=RISE*(r+1); flat('concrete',[(-SB,y0,z),(SB,y0,z),(SB,y0+PITCH,z),(-SB,y0+PITCH,z)]); flat('carpet2',[(-SB,y0,z-RISE),(SB,y0,z-RISE),(SB,y0,z),(-SB,y0,z)])
flat('carpet2',[(-BAR,Y1,ZT),(BAR,Y1,ZT),(BAR,DEP,ZT),(-BAR,DEP,ZT)])
for k in range(1,2*ROWS+1):
    y0=Y0-PITCH/2+(k-1)*PITCH/2; z=k*RISE/2; y1=y0+PITCH/2 if k<2*ROWS else Y1
    for s in(-1,1):
        a,b=sorted((s*SB,s*BAR)); flat('carpet2',[(a,y0,z),(b,y0,z),(b,y1,z),(a,y1,z)]); flat('carpet2',[(a,y0,z-RISE/2),(b,y0,z-RISE/2),(b,y0,z),(a,y0,z)]); box('brass',a+.02,y0-.012,z-.020,b-.02,y0+.03,z+.004,bev=.003,grp='wood',grain=1); box('stepglow',a+.05,y0-.006,z-.036,b-.05,y0-.002,z-.027,bev=0,grp='glow')
        if k%2==0: LD.append(lamp('AREA',((a+b)/2,y0-.03,z-.03),.65,(1,.64,.34),size=1.0,sy=.02,rot=Vector((0,-.5,-1)).to_track_quat('-Z','Y').to_euler()))
    for s in(-1,1):                                           # the side of the seats' steps, where the stairs are lower
        zt=RISE*math.floor((y0-Y0)/PITCH+1+1e-6) if y0>=Y0-1e-6 else 0
        if abs(zt-z)>.01 and k<2*ROWS: q=[(s*SB,y0,min(z,zt)),(s*SB,y1,min(z,zt)),(s*SB,y1,max(z,zt)),(s*SB,y0,max(z,zt))]; flat('carpet2',q if (zt>z)==(s>0) else q[::-1])
# the wall beside the stairs: on your right all the way in, coming down as you get to the front
SL=RISE/PITCH; rail=lambda y:max(0,min(ZT,(y-Y0+PITCH/2)*SL))+.98
ys=[Y0-PITCH/2-.10,Y0-PITCH/2]+[Y0-PITCH/2+i*(PEND-Y0+PITCH/2)/18 for i in range(1,19)]
for s in(-1,1):
    x0,x1=s*BAR,s*(BAR+BW_); T=[(y,rail(y)) for y in ys]
    for x,mt,out in((x0,'cloth3',-s),(x1,'cloth3',s)):
        for (a,za),(b,zb) in zip(T,T[1:]):
            q=[(x,a,0),(x,b,0),(x,b,zb),(x,a,za)]; fl_=q if out>0 else q[::-1]; flat('cloth3',fl_)
    flat('rosewood',[(min(x0,x1),ys[0],0),(max(x0,x1),ys[0],0),(max(x0,x1),ys[0],T[0][1]),(min(x0,x1),ys[0],T[0][1])])

    W=Fr((x1,ys[1],0),(0,1,0),(s,0,0)) if s>0 else Fr((x1,PEND,0),(0,-1,0),(s,0,0)); Lw=PEND-ys[1]; n_=8
    for i in range(n_): panel(W,i*Lw/n_+.0,(i+1)*Lw/n_,.12,.86)
    W.run('rosewood',[(.0,0),(.03,0),(.03,.09),(0,.12)],0,Lw,0); W.run('rosewood',[(0,0),(.026,0),(.044,.026),(.05,.05),(0,.06)],0,Lw,.86)
    for i in range(1,n_*2):
        yy=ys[1]+i*Lw/(n_*2); box('brass',min(x1,x1+s*.008),yy-.006,.92,max(x1,x1+s*.008),yy+.006,rail(yy)-.05,bev=0,grp='wood')
    zc=1.62; yc=11.55; q=[(x1+s*.012,yc-s*-.95,zc-.32),(x1+s*.012,yc-s*.95,zc-.32),(x1+s*.012,yc-s*.95,zc+.32),(x1+s*.012,yc-s*-.95,zc+.32)]
    cap=[]                                                    # a wooden cap with a brass rail on it, and a line of light under
    xm=(x0+x1)/2
    for off,r_,mt in((.012,.085,'rosewood'),):
        bm=bmesh.new(); prof=[(-.09,-.03),(-.09,.018),(-.075,.030),(.075,.030),(.09,.018),(.09,-.03)]; rows=[[bm.verts.new((xm+d,y,z+h)) for d,h in prof] for y,z in T]
        for a_,b_ in zip(rows,rows[1:]):
            for i in range(len(prof)-1): bm.faces.new((a_[i],b_[i],b_[i+1],a_[i+1]))
        bm.normal_update()
        if sum(f.normal.z for f in bm.faces)<0: bmesh.ops.reverse_faces(bm,faces=bm.faces)
        cube_uv(bm,1.3,1); obj('rosewood',bm,'rosewood','wood')
    tube('brass',[(xm-s*.13,y,z-.02) for y,z in T],.018,grp='wood',n=12)
    for i in range(0,len(T),3): y,z=T[i]; tube('brass',[(xm-s*.06,y,z-.06),(xm-s*.13,y,z-.05),(xm-s*.13,y,z-.02)],.007,grp='wood',n=8)
    for xx,d in((x1+s*.006,s),): 
        box('stepglow',min(xx,xx+s*.006),ys[0]+.1,.030,max(xx,xx+s*.006),PEND-.1,.042,bev=0,grp='glow'); LD.append(lamp('AREA',(xx+s*.05,(ys[0]+PEND)/2,.05),9,(1,.64,.34),size=.03,sy=PEND-ys[0]-.3,rot=Vector((s*.7,0,-.35)).to_track_quat('-Z','Y').to_euler()))
    box('stepglow',min(s*(HW-.012),s*(HW-.006)),3.0,.030,max(s*(HW-.012),s*(HW-.006)),PEND-.1,.042,bev=0,grp='glow'); LD.append(lamp('AREA',(s*(HW-.06),(3+PEND)/2,.05),7,(1,.64,.34),size=.03,sy=PEND-3.2,rot=Vector((-s*.7,0,-.35)).to_track_quat('-Z','Y').to_euler()))
# ═════════ the walls. Fluted wood with a line of light down it, channelled velvet between
def channel(F,a,b,z0,z1,mt='velvet',w=.21,dp=.055):
    n=int((b-a)/w*10); m=3; bm=bmesh.new(); g=[]
    for j in range(m+1):
        t=j/m; z=z0+(z1-z0)*t; g.append([bm.verts.new(F.P(a+(b-a)*i/n,.012+dp*abs(math.sin(math.pi*i/10*1.0))**.55*(1 if 0<j<m else .35),z if 0<j<m else z)) for i in range(n+1)])
    # (rounded off top and bottom)
    for j,z in((0,z0),(1,z0+.05),(2,z1-.05),(3,z1)):
        for v in g[j]: v.co.z=z
    uv=bm.loops.layers.uv.verify(); s=MI[mt]['size']
    for j in range(m):
        for i in range(n):
            f=bm.faces.new((g[j][i],g[j][i+1],g[j+1][i+1],g[j+1][i]))
            for lp in f.loops: c=lp.vert.co; lp[uv].uv=((c.x+c.y)/s,c.z/s)
    bm.normal_update()
    if sum(f.normal.dot(F.n) for f in bm.faces)<0: bmesh.ops.reverse_faces(bm,faces=bm.faces)
    for _ in range(3):
        L=[e for e in bm.edges if e.calc_length()>.6]
        if L: bmesh.ops.subdivide_edges(bm,edges=L,cuts=2,use_grid_fill=True)
    obj(mt,bm,mt,'cloth')
def flutes(F,a,b,z0,z1,w=.075,mt='rosewood'):
    n=max(1,int((b-a)/w)); F.box(mt,a,b,-.02,.012,z0,z1,bev=0,grp='wood')
    for i in range(n): u=a+(i+.5)*(b-a)/n; tube(mt,[F.P(u,.012,z0+(z1-z0)*k/6) for k in range(7)],w*.44,grp='wood',n=8)
PY=[3.55,5.95,8.35,10.75,13.15]
def side(F,flip,s):
    U=lambda y:(DEP-y) if flip else y; g=.30
    def span(a,b): return (U(b),U(a)) if flip else (a,b)
    e=[1.98]+PY+[DEP]
    for i,(a,b) in enumerate(zip(e,e[1:])):
        a2=a+(g if i else .0); b2=b-(g if i<len(e)-2 else 0); q=span(a2,b2); zb=1.10 if b<=PEND+1 else ZT+1.0
        if a>=PEND-.5: zb=ZT+1.0
        channel(F,*q,1.22,5.95) if b<=PEND+1.2 and a<PEND-.5 else channel(F,*q,ZT+1.10,5.95); F.box('rosewood',*q,-.02,.03,5.95,6.12,bev=.01,grp='wood',grain=1)
        if a<PEND:
            k=max(1,round((b2-a2)/.8)); w=(min(b2,PEND)-a2)/k; 
            for j in range(k): p=span(a2+j*w,a2+(j+1)*w); panel(F,*p,.12,1.10)
            p=span(a2,min(b2,PEND)); F.run('rosewood',[(.0,0),(.045,0),(.045,.09),(0,.12)],*p,0); F.run('rosewood',[(0,0),(.034,0),(.058,.034),(.066,.066),(0,.08)],*p,1.10)
    for y in PY:
        u=U(y); z0=0 if y<PEND-.2 else ZT; flutes(F,u-g,u-.045,z0,6.12); flutes(F,u+.045,u+g,z0,6.12); F.box('blackcloth',u-.045,u+.045,-.02,.006,z0,6.12,bev=0,grp='wood'); F.box('brass',u-.050,u-.040,.0,.055,z0,6.12,bev=.002,grp='wood'); F.box('brass',u+.040,u+.050,.0,.055,z0,6.12,bev=.002,grp='wood')
        F.box('cove2',u-.014,u+.014,.012,.020,max(1.30,z0+1.2),6.0,bev=0,grp='bulb'); zz=max(1.30,z0+1.2); LH.append(lamp('AREA',F.P(u,.07,(zz+6)/2),150,(1,.74,.48),size=.05,sy=6-zz,rot=(Vector(F.n)).to_track_quat('-Z','Y').to_euler())); LH[-1].rotation_euler=(Matrix((F.t,Vector((0,0,1)),-Vector(F.n))).transposed()).to_euler() if 0 else LH[-1].rotation_euler
mv=bpy.data.materials['velvet']
side(FLm,False,-1); side(FRm,True,1)
# ═════════ a night sky for a ceiling, with a warm edge of light all the way round
sf=1.15; flat('sky',[(-HW,1.9,VZ+.35),(-HW,DEP,VZ+.35),(HW,DEP,VZ+.35),(HW,1.9,VZ+.35)][::1])
o=OBJ[-1]; 
if o.data.polygons[0].normal.z>0: o.data.flip_normals()
for q in([(-HW,1.9),(-HW+sf,1.9),(-HW+sf,DEP),(-HW,DEP)],[(HW-sf,1.9),(HW,1.9),(HW,DEP),(HW-sf,DEP)],[(-HW+sf,DEP-sf),(HW-sf,DEP-sf),(HW-sf,DEP),(-HW+sf,DEP)],[(-HW+sf,1.9),(HW-sf,1.9),(HW-sf,2.6),(-HW+sf,2.6)]): flat('cream',[(x,y,VZ-.45) for x,y in q][::-1])
E0,E1,F0,F1=-HW+sf,HW-sf,2.6,DEP-sf
for a,b in(((E0,F0),(E1,F0)),((E1,F0),(E1,F1)),((E1,F1),(E0,F1)),((E0,F1),(E0,F0))): flat('cream',[(*a,VZ-.45),(*b,VZ-.45),(*b,VZ-.22),(*a,VZ-.22)]); 
for x0,y0,x1,y1 in((E0+.02,F0-.10,E1-.02,F0-.06),(E0+.02,F1+.06,E1-.02,F1+.10),(E0-.10,F0,E0-.06,F1),(E1+.06,F0,E1+.10,F1)): box('cove2',x0,y0,VZ-.20,x1,y1,VZ-.185,bev=0,grp='bulb')
for x,y,sx_,sy_ in((0,F0-.05,E1-E0,.1),(0,F1+.05,E1-E0,.1),(E0-.05,(F0+F1)/2,.1,F1-F0),(E1+.05,(F0+F1)/2,.1,F1-F0)): LH.append(lamp('AREA',(x,y,VZ-.17),260,(1,.72,.46),size=sx_,sy=sy_,rot=(math.pi,0,0)))
for x in(-3.2,3.2):
    for y in(5.2,8.4,11.6): lathe('blackcloth',[(.085,0),(.085,-.02),(.07,-.022)],(x,y,VZ+.34),n=20,grp='wood'); lathe('cove2',[(.05,-.012),(0,-.012)],(x,y,VZ+.34),n=16,grp='bulb'); LH.append(lamp('SPOT',(x,y,VZ+.28),330,(1,.76,.52),.06,rot=(0,0,0),spot=95,blend=.8))
rs=random.Random(21)
for i in range(420):
    x=rs.uniform(E0+.1,E1-.1); y=rs.uniform(F0+.1,F1-.1); s_=rs.choice([.004,.005,.005,.006,.007,.009,.012]); bm=bmesh.new(); bmesh.ops.create_circle(bm,cap_ends=True,radius=s_,segments=7,matrix=Matrix.Translation((x,y,VZ+.338))); bm.normal_update()
    if bm.faces and list(bm.faces)[0].normal.z>0: bmesh.ops.reverse_faces(bm,faces=bm.faces)
    bm.loops.layers.uv.verify(); obj('star',bm,'star','star')
# ═════════ the front: a black frame, a thin line of brass and light round it, a low stage
for q in([(-HW,0),(-PX,0),(-PX,PZ),(-HW,PZ)],[(PX,0),(HW,0),(HW,PZ),(PX,PZ)],[(-HW,PZ),(HW,PZ),(HW,VZ+.36),(-HW,VZ+.36)]): flat('blackcloth',[(x,yF,z) for x,z in q])
o3=OBJ[-3:]; 
for o in o3:
    if o.data.polygons[0].normal.y<0: o.data.flip_normals()
def fr(d0,d1,o0,o1,mt,g='wood'):
    for a,b,c,d in((-PX-o1,-PX-o0,STZ,PZ+o1),(PX+o0,PX+o1,STZ,PZ+o1),(-PX-o0,PX+o0,PZ+o0,PZ+o1)): box(mt,a,yF+d0,c,b,yF+d1,d,bev=.006 if g=='wood' else 0,grp=g,grain=1 if b-a>1 else 0)
fr(0,.16,-.02,.16,'rosewood'); fr(.0,.19,.16,.185,'brass'); fr(.0,.13,.185,.56,'cream'); fr(.0,.165,.56,.585,'brass'); fr(.132,.140,.33,.36,'cove2','bulb')
def lip(x): return 2.62+.0*x
box('rosewood',-HW+.02,.05,0,HW-.02,lip(0),STZ-.03,bev=.01,grp='wood',grain=1); flat('cherry',[(-HW,.0,STZ),(HW,.0,STZ),(HW,lip(0)+.02,STZ),(-HW,lip(0)+.02,STZ)]); box('brass',-HW,lip(0)-.0,STZ-.034,HW,lip(0)+.024,STZ+.002,bev=.004,grp='wood',grain=1)
for i in range(74): u=-HW+.10+i*(2*HW-.2)/73; tube('rosewood',[(u,lip(0),.03),(u,lip(0),STZ-.04)],.05,grp='wood',n=8)
# light up the curtain from a slot in the stage
box('footbulb',-PX+.1,2.20,STZ-.004,PX-.1,2.225,STZ+.003,bev=0,grp='foot'); box('brass',-PX+.08,2.17,STZ,PX-.08,2.19,STZ+.006,bev=.001,grp='wood',grain=1); box('brass',-PX+.08,2.235,STZ,PX-.08,2.255,STZ+.006,bev=.001,grp='wood',grain=1)
LB.append(lamp('AREA',(0,2.21,STZ+.02),420,(1,.62,.36),size=2*PX-.3,sy=.03,rot=Vector((0,-.33,1)).to_track_quat('-Z','X').to_euler())); LB.append(lamp('AREA',(0,2.6,PZ+.3),160,(1,.64,.38),size=2*PX-1,sy=.1,rot=Vector((0,-.55,-1)).to_track_quat('-Z','X').to_euler()))
# behind it all
flat('blackcloth',[(-HW,.02,0),(HW,.02,0),(HW,.02,7.2),(-HW,.02,7.2)]); 
for q in([(-HW,-SWD/2)],[(SWD/2,HW)]): a,b=q[0]; flat('blackcloth',[(a,SY+.02,.2),(b,SY+.02,.2),(b,SY+.02,6.6),(a,SY+.02,6.6)])
flat('blackcloth',[(-SWD/2,SY+.02,.2),(SWD/2,SY+.02,.2),(SWD/2,SY+.02,SZ0),(-SWD/2,SY+.02,SZ0)]); flat('blackcloth',[(-SWD/2,SY+.02,SZ0+SHT),(SWD/2,SY+.02,SZ0+SHT),(SWD/2,SY+.02,6.8),(-SWD/2,SY+.02,6.8)])
for s in(-1,1): flat('blackcloth',[(s*(PX+.02),0,0),(s*(PX+.02),yF,0),(s*(PX+.02),yF,6.6),(s*(PX+.02),0,6.6)][::-s])
flat('blackcloth',[(-PX,yF-.02,PZ),(PX,yF-.02,PZ),(PX,yF-.02,VZ+.36),(-PX,yF-.02,VZ+.36)][::-1])
# a straight pelmet of velvet over the curtain
n=460; bm=bmesh.new(); g=[]
for j in range(5):
    g.append([bm.verts.new((-PX+2*PX*i/n,yF-.16+.035*math.sin(i/n*2*math.pi*74),PZ+.03-.50*j/4)) for i in range(n+1)])
uv=bm.loops.layers.uv.verify()
for j in range(4):
    for i in range(n):
        f=bm.faces.new((g[j][i],g[j+1][i],g[j+1][i+1],g[j][i+1]))
        for lp in f.loops: c=lp.vert.co; lp[uv].uv=(c.x*1.7/.8,c.z/.8)
bm.normal_update()
if sum(f.normal.y for f in bm.faces)<0: bmesh.ops.reverse_faces(bm,faces=bm.faces)
obj('velvet',bm,'velvet','cloth'); box('brass',-PX,yF-.13,PZ-.485,PX,yF-.115,PZ-.455,bev=.004,grp='wood',grain=1)
# ═════════ the curtain, shut (the game hangs its own, same folds)
def fold(u): p=2*math.pi*(u*28+.14*math.sin(u*15+.7)); return .072*math.sin(p)+.016*math.sin(2*p+1.1)+.012*math.sin(u*9)
exec(cutsrc(R2,"def curtain_half(s):","CURT=[").replace("n=700","n=820")); CURT=[curtain_half(-1),curtain_half(1)]
# ═════════ the back: wood, the booth's window
for i in range(6):
    a=HW-BAR+i*(2*BAR)/6; b=a+(2*BAR)/6; panel(FBm,a+.02,b-.02,ZT+.12,ZT+1.0); channel(FBm,a+.02,b-.02,ZT+1.12,5.95) if i not in(2,3) else channel(FBm,a+.02,b-.02,ZT+1.12,4.9)
for a,b in((0,HW-BAR),(HW+BAR,2*HW)): channel(FBm,a+.02,b-.02,ZT+1.12,5.95)
FBm.run('rosewood',[(.0,0),(.045,0),(.045,.09),(0,.12)],HW-BAR,HW+BAR,ZT); FBm.run('rosewood',[(0,0),(.034,0),(.058,.034),(.066,.066),(0,.08)],HW-BAR,HW+BAR,ZT+1.0); FBm.box('rosewood',HW-1.92,HW+1.92,-.02,.05,4.90,5.95,bev=.01,grp='wood',grain=1); FBm.box('rosewood',0,2*HW,-.02,.03,5.95,6.12,bev=.01,grp='wood',grain=1)
FBm.box('cream',0,2*HW,-.02,0,6.12,VZ+.4,bev=0,grp='flat')
for F,L in((FLm,DEP),(FRm,DEP)): F.box('cream',0,L,-.02,0,6.12,VZ-.44,bev=0,grp='flat')
bz=5.45
for u,w,h in((HW,.70,.34),(HW+1.05,.30,.26),(HW-1.05,.30,.26)):
    FBm.box('black',u-w/2,u+w/2,.03,.056,bz-h/2,bz+h/2,bev=0,grp='wood')
    for a,b,c,d in((u-w/2-.03,u-w/2,bz-h/2-.03,bz+h/2+.03),(u+w/2,u+w/2+.03,bz-h/2-.03,bz+h/2+.03),(u-w/2,u+w/2,bz-h/2-.03,bz-h/2),(u-w/2,u+w/2,bz+h/2,bz+h/2+.03)): FBm.box('brass',a,b,.03,.075,c,d,bev=.004,grp='wood')
# ═════════ the ends of the two ways in: doors, a green sign, wall above
exec(cutsrc(R2,"def leaf(","for d in DX:"))
for s in(-1,1):
    G=Fr((min(s*(BAR+BW_),s*HW),PEND,0),(1,0,0),(0,-1,0)); L=HW-BAR-BW_; G.box('rosewood',0,L,-.10,.0,2.30,ZT+1.0,bev=0,grp='wood',grain=1); flutes(G,0,L,2.42,ZT+1.0)
    G.box('rosewood',0,.07,-.10,.06,0,2.36,bev=.008); G.box('rosewood',L-.07,L,-.10,.06,0,2.36,bev=.008); G.box('rosewood',0,L,-.10,.06,2.24,2.40,bev=.008,grain=1); leaf(G,.075,L/2-.003,0,2.23,-1); leaf(G,L/2+.003,L-.075,0,2.23,1); exitbox(G,L/2,2.62)
    flat('concrete',[(min(s*(BAR+BW_),s*HW),PEND,ZT+1.0),(max(s*(BAR+BW_),s*HW),PEND,ZT+1.0),(max(s*(BAR+BW_),s*HW),DEP,ZT+1.0),(min(s*(BAR+BW_),s*HW),DEP,ZT+1.0)])
    # the back corner, from the seats' side
    x=s*BAR; q=[(x,PEND,ZT),(x,DEP,ZT),(x,DEP,ZT+1.0),(x,PEND,ZT+1.0)]; flat('cloth3',q if s<0 else q[::-1]); 
    y=PEND; 
GN=Fr((HW,6.4,0),(0,-1,0),(-1,0,0)) if 0 else None
# ═════════ one seat, made properly, then ninety-six of them. It faces the screen (-y)
exec(cutsrc(R2,"SEAT={}","BW,BZ0,BZ1,TL"))
BW,TL=.292,math.radians(16)
def backpt(u,v):
    """three deep cushions, one over the other: the small of your back, your shoulders, your head"""
    h=.70*v; x=BW*u*(1-.05*v**2)*(1-.06*max(0,v-.88)/.12*abs(u)**3); y=.170+math.sin(TL)*h-.030*u*u
    cuts=(0,.34,.70,1.0); k=0 if v<.34 else 1 if v<.70 else 2; w=(v-cuts[k])/(cuts[k+1]-cuts[k]); e=(1-abs(2*w-1)**5)**.5*(1-abs(u)**9)**.5; y-=(.115,.095,.120)[k]*max(0,e)*(1+.04*math.cos(u*2)); return (x,y,.43+math.cos(TL)*h)
def seat_back():
    pad('seatvelvet',lambda a,b:backpt(2*a-1,b),36,48)
    def sh(a,b): u=(2*a-1)*1.03; h=.72*b-.01; return (BW*u*(1-.05*b*b),.170+math.sin(TL)*h+.035*(1-u*u*.8)+.012,.41+math.cos(TL)*h)
    pad('seatleather',sh,20,12,flip=True)
    rim=[backpt(-1,t/14) for t in range(15)]+[backpt(-1+2*i/16,1) for i in range(1,17)]+[backpt(1,1-t/14) for t in range(1,15)]; tube('seatleather',[(x*1.01,y+.016,z+.002) for x,y,z in rim],.018,grp='seat',n=8)
def seat_pan():
    def top(a,b):
        u=2*a-1; v=b; x=.290*u; y=.150-.560*v; e=((1-abs(u)**8)*(1-abs(2*v-1)**8))**.5; ch=abs(math.sin(math.pi*v*2.0))**.35; z=.335+.135*max(0,e)*(.80+.20*ch)+.02*v; return (x,y,z)
    pad('seatvelvet',top,34,34,flip=True)
    # the front comes down round the edge to the footrest
    def front(a,b): u=2*a-1; x=.285*u; e=(1-abs(u)**8)**.5*(1-abs(2*b-1)**6)**.5; return (x,-.395-.050*max(0,e),.375-.255*b)
    pad('seatvelvet',front,30,14,flip=False)
    box('black',-.27,-.36,.02,.27,.20,.34,bev=.01,grp='seat',jit=False)
def seat_side():
    box('seatleather',-.078,-.44,.03,.078,.27,.585,bev=.030,seg=4,grp='seat',jit=False); box('rosewood',-.074,-.425,.585,.074,.255,.612,bev=.010,seg=3,grp='seat',grain=0,jit=False); lathe('brass',[(.050,.612),(.051,.617),(.044,.618),(.042,.612),(.042,.560),(0,.560)],(0,-.315,0),grp='seat',n=28); lathe('iron',[(.0415,.565),(0,.565)],(0,-.315,0),grp='seat',n=20)
mat('seatvelvet',ph('velour_velvet'),.55,(.62,.27,.29),sheen=.45); mat('iron',(None,None,TX+'Smear001/Smear001_1K-JPG_Roughness.jpg'),.8,(.018,.017,.017),metal=0,rough=.75,coat=.2)
keep('SBACK',seat_back); keep('SPAN',seat_pan); keep('SSIDE',seat_side)
PIV=Vector((0,.115,.435)); UP=0.0
def panM(up): return Matrix()
SP=2*SB/12; SPOTS=[]; SIDES=[]
for r in range(ROWS):
    y=ROW0+r*PITCH+.30; z=RISE*(r+1)
    for c in range(12): SPOTS.append((-SB+SP*(c+.5),y,z,r,c))
    for k in range(13): SIDES.append((-SB+SP*k,y,z,r,-1 if k<=6 else 1,k if k<=6 else k-6))
exec(cutsrc(R2,"INST=[]","# a little lamp"))
for r in range(ROWS):                                          # the row's letter, lit, on the end of it
    for b in(-1,1):
        x=b*(SB+.083); y=ROW0+r*PITCH+.30-.10; z=RISE*(r+1); s=b; box('brass',x-.003,y-.075,z+.36,x+.003,y+.075,z+.51,bev=.002,grp='wood'); xx=x+s*.0045; quad(f'row{r}',[(xx,y+s*-.062,z+.373),(xx,y+s*.062,z+.373),(xx,y+s*.062,z+.497),(xx,y+s*-.062,z+.497)],grp='sign'); LD.append(lamp('AREA',(x+s*.05,y,z+.36),.5,(1,.66,.38),size=.12,sy=.04,rot=Vector((s*.35,0,-1)).to_track_quat('-Z','Y').to_euler()))
exec(cutsrc(R2,"# the screen itself","print('objects'").replace("for k in('bulb','cove2'): em(k,EM[k]*H)","for k in('bulb','cove2'): em(k,EM[k]*H)"))
print('objects',len(OBJ),'tris',sum(sum(len(p.vertices)-2 for p in o.data.polygons) for o in OBJ),'seat',[sum(len(p.vertices)-2 for p in o.data.polygons) for o in SEAT.values()])
E_=1.30
V={'in':((6.62,12.7,E_),(6.5,4,1.35),88),'corner':((6.55,4.4,E_),(-1.5,0.6,2.6),92),'stairs':((5.9,3.0,E_),(4.6,10,2.3),84),'up':((5.2,Y1-.2,ZT-.2+E_),(-2,1,2.4),88),'seat':((-1.15,ROW0+4*PITCH+.15,RISE*5+1.22),(0,0,3.2),84),'rear':((-.6,3.0,E_),(1.2,14,2.9),92)}
if os.environ.get('SHOT'):
    w,h=map(int,os.environ.get('RES','720x405').split('x')); S.render.resolution_x=w; S.render.resolution_y=h; S.cycles.samples=int(os.environ.get('SPP','16')); import time
    for k in os.environ['SHOT'].split(','):
        k,mode=(k.split(':')+['house'])[:2]
        if mode=='house': lights(1,1,1); [setattr(c,'hide_render',False) for c in CURT]
        else: lights(0,0,1,A+'film/fire.jpg'); [setattr(c,'hide_render',True) for c in CURT]
        cam(*V[k]); S.render.filepath=A4+f'out/r_{k}_{mode}.png'; t=time.time(); bpy.ops.render.render(write_still=True); print('shot',k,mode,round(time.time()-t,1),flush=True)
