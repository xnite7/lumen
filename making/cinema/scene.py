import bpy, bmesh, math, random, os, sys, json, glob
from mathutils import Vector, Matrix, Euler
random.seed(3); A='/home/claude/cine2/'; TX=A+'assets/tex/'; ART=A+'art/'
bpy.ops.wm.read_factory_settings(use_empty=True); S=bpy.context.scene; COL=S.collection
IM={}
def img(p,data=False):
    if p not in IM: IM[p]=bpy.data.images.load(p); 
    if data: IM[p].colorspace_settings.name='Non-Color'
    return IM[p]
ph=lambda n:(TX+n+'_d.jpg',TX+n+'_n.jpg',TX+n+'_r.jpg')
def ac(n):
    b=glob.glob(TX+n+'/*_Color.jpg')[0][:-9]; return (b+'Color.jpg',b+'NormalGL.jpg',b+'Roughness.jpg')
MI={}  # what the game needs to know about each material
def mat(name,maps=(None,None,None),size=1.0,tint=(1,1,1),metal=0,rough=1.0,nstr=1.0,emit=0,emap=None,rmin=None,coat=0,trans=0,sheen=0,alpha=1,ds=False):
    m=bpy.data.materials.new(name); m.use_nodes=True; n=m.node_tree.nodes; l=m.node_tree.links; b=n.get('Principled BSDF') or n.new('ShaderNodeBsdfPrincipled')
    MI[name]=dict(d=maps[0],n=maps[1],r=maps[2],size=size,tint=tint,metal=metal,rough=rough,nstr=nstr,emit=emit,emap=emap,coat=coat,trans=trans,alpha=alpha,ds=ds)
    def tex(p,data): t=n.new('ShaderNodeTexImage'); t.image=img(p,data); return t
    if maps[0]:
        t=tex(maps[0],False); mx=n.new('ShaderNodeMix'); mx.data_type='RGBA'; mx.blend_type='MULTIPLY'; mx.inputs[0].default_value=1; mx.inputs[7].default_value=(*tint,1); l.new(t.outputs[0],mx.inputs[6]); l.new(mx.outputs[2],b.inputs['Base Color'])
    else: b.inputs['Base Color'].default_value=(*tint,1)
    if maps[1]: t=tex(maps[1],True); nm=n.new('ShaderNodeNormalMap'); nm.inputs[0].default_value=nstr; l.new(t.outputs[0],nm.inputs[1]); l.new(nm.outputs[0],b.inputs['Normal'])
    if maps[2]: t=tex(maps[2],True); k=n.new('ShaderNodeMath'); k.operation='MULTIPLY'; k.inputs[1].default_value=rough; l.new(t.outputs[0],k.inputs[0]); l.new(k.outputs[0],b.inputs['Roughness'])
    else: b.inputs['Roughness'].default_value=rough
    b.inputs['Metallic'].default_value=metal; b.inputs['Coat Weight'].default_value=coat; b.inputs['Coat Roughness'].default_value=.08; b.inputs['Sheen Weight'].default_value=sheen; b.inputs['Transmission Weight'].default_value=trans; b.inputs['Alpha'].default_value=alpha
    if emit:
        if emap: t=tex(emap,False); l.new(t.outputs[0],b.inputs['Emission Color'])
        else: b.inputs['Emission Color'].default_value=(*tint,1)
        b.inputs['Emission Strength'].default_value=emit
    return m
W30=(1,.72,.44)
mat('rosewood',ph('rosewood_veneer1'),1.3,(1.0,.80,.70),rough=.85,coat=.35)
mat('cherry',ph('lacquered_cherry_wood'),1.0,(1.1,.92,.8),coat=.25)
mat('jacquard',(ART+'jacq_d.jpg',)+ph('quatrefoil_jacquard_fabric')[1:],.62,(1.35,1.35,1.3),sheen=.3)
mat('velvet',ph('velour_velvet'),.8,(.85,.50,.52),sheen=.8,ds=True)
mat('plaster',ph('plastered_wall_04'),2.6,(1.25,1.08,.84),nstr=.8)
mat('carpet',(ART+'carpet_d.jpg',ART+'carpet_n.jpg',None),1.25,(1.45,1.42,1.45),rough=.96,sheen=.15)
mat('checker',ac('Tiles074'),1.6,(.80,.74,.68),rough=.9,nstr=.5)
mat('blackmarble',ac('Marble006'),1.4,(.9,.95,.92),rough=.8,nstr=.3)
mat('brass',ac('Metal048C'),.6,(.86,.80,.70),metal=1,rough=1.0,nstr=.6)
mat('steel',ac('Metal055A'),.6,(.95,.92,.88),metal=1,rough=.9,nstr=.5)
mat('leather',ac('Leather037'),.7,(.62,.55,.55),rough=.9)
mat('enamel',(None,None,TX+'Smear001/Smear001_1K-JPG_Roughness.jpg'),.8,(.34,.012,.014),rough=.5,coat=.6)
mat('black',(None,None,None),1,(.014,.012,.011),rough=.42)
mat('blackgloss',(None,None,None),1,(.008,.007,.007),rough=.08)
mat('gilt',ac('Metal048C'),.5,(.72,.60,.42),metal=1,rough=1.5,nstr=1)
mat('ivory',(None,None,None),1,(.72,.62,.44),rough=.35)
mat('glass',(None,None,None),1,(1,1,1),rough=.02,trans=1)
mat('mirror',(None,None,TX+'Smear001/Smear001_1K-JPG_Roughness.jpg'),1.5,(.80,.78,.72),metal=1,rough=.05)
mat('candy',(ART+'candy.jpg',None,None),1,rough=.38); mat('bucket',(ART+'bucket.jpg',None,None),1,rough=.55,ds=True)
mat('pop1',(None,None,None),1,(.86,.74,.47),rough=.85); mat('pop2',(None,None,None),1,(.90,.62,.20),rough=.7)
for k in('board','menu','kiosk'): mat(k,(ART+k+'.jpg',None,None),1,rough=.75 if k=='board' else .3,emit={'board':0,'menu':3.2,'kiosk':1.4}[k],emap=ART+k+'.jpg')
for i in range(9): mat(f'poster{i}',(ART+f'poster{i}.jpg',None,None),1,(.86,.86,.86),rough=.7)
for k,e in(('s_screens',4),('s_exit',2.2),('s_tix',4),('s_pop',0),('s_1',3),('s_2',3),('s_3',3),('s_4',3)): mat(k,(ART+k+'.jpg',None,None),1,rough=.4,emit=e,emap=ART+k+'.jpg' if e else None)
mat('bulb',tint=(1,.70,.38),emit=26); mat('cove',tint=(1,.66,.36),emit=34); mat('tube',tint=(1,.84,.62),emit=16)
OBJ=[]
def obj(name,bm,mt,grp,smooth=True,uvscale=True,lm=1.0):
    me=bpy.data.meshes.new(name); bm.to_mesh(me); bm.free(); o=bpy.data.objects.new(name,me); COL.objects.link(o); me.materials.append(bpy.data.materials[mt]); 
    for p in me.polygons: p.use_smooth=smooth
    o['grp']=grp; o['lm']=lm; OBJ.append(o); return o
def cube_uv(bm,size,grain=0,jit=True):
    uv=bm.loops.layers.uv.verify(); jx,jy=(random.random()*3,random.random()*3) if jit else (0,0)
    for f in bm.faces:
        n=f.normal; a=max(range(3),key=lambda i:abs(n[i]))
        for lp in f.loops:
            c=lp.vert.co; u,v=(c.y,c.z) if a==0 else (c.x,c.z) if a==1 else (c.x,c.y)
            if grain: u,v=v,u
            lp[uv].uv=((u+jx)/size,(v+jy)/size)
def box(mt,x0,y0,z0,x1,y1,z1,bev=.003,grp='wood',grain=0,seg=2,M=None,lm=1.0,jit=True):
    x0,x1=min(x0,x1),max(x0,x1); y0,y1=min(y0,y1),max(y0,y1); z0,z1=min(z0,z1),max(z0,z1)
    bm=bmesh.new(); bmesh.ops.create_cube(bm,size=1); bmesh.ops.transform(bm,matrix=Matrix.Translation(((x0+x1)/2,(y0+y1)/2,(z0+z1)/2))@Matrix.Diagonal((x1-x0,y1-y0,z1-z0,1)),verts=bm.verts)
    b=min(bev,(x1-x0)/2.2,(y1-y0)/2.2,(z1-z0)/2.2)
    if b>0: bmesh.ops.bevel(bm,geom=bm.edges[:],offset=b,segments=seg,profile=.5,affect='EDGES')
    bm.normal_update(); cube_uv(bm,MI[mt]['size'],grain,jit)
    if M is not None: bmesh.ops.transform(bm,matrix=M,verts=bm.verts)
    o=obj(mt,bm,mt,grp,lm=lm); return wn(o)
def wn(o):
    for p in o.data.polygons: p.use_smooth=True
    m=o.modifiers.new('w','WEIGHTED_NORMAL'); m.keep_sharp=True; return o
def quad(mt,pts,grp='flat',uv=((0,0),(1,0),(1,1),(0,1)),lm=1.0,name=None,sub=0):
    bm=bmesh.new(); vs=[bm.verts.new(p) for p in pts]; f=bm.faces.new(vs); u=bm.loops.layers.uv.verify()
    for lp,t in zip(f.loops,uv or uv): lp[u].uv=t
    if uv=='world': pass
    return obj(name or mt,bm,mt,grp,False,lm=lm)
def flat(mt,pts,grp='flat',lm=1.0):
    bm=bmesh.new(); bm.faces.new([bm.verts.new(p) for p in pts]); bm.normal_update(); cube_uv(bm,MI[mt]['size'],0,False); return obj(mt,bm,mt,grp,False,lm=lm)
def lathe(mt,prof,loc,grp='prop',n=36,M=None,uvr=None,cap=False,lm=1.0,rz=0):
    """prof: (radius, height) from the bottom up"""
    bm=bmesh.new(); rows=[]
    for r,z in prof: rows.append([bm.verts.new((r*math.cos(2*math.pi*i/n+rz),r*math.sin(2*math.pi*i/n+rz),z)) for i in range(n)])
    u=bm.loops.layers.uv.verify(); L=[0]
    for a,b in zip(prof,prof[1:]): L.append(L[-1]+math.hypot(b[0]-a[0],b[1]-a[1]))
    rm=max(p[0] for p in prof); sz=MI[mt]['size']
    for k in range(len(prof)-1):
        for i in range(n):
            j=(i+1)%n; f=bm.faces.new((rows[k][i],rows[k][j],rows[k+1][j],rows[k+1][i]))
            for lp,(a,b) in zip(f.loops,((i,k),(i+1,k),(i+1,k+1),(i,k+1))): lp[u].uv=(a/n,L[b]/L[-1]) if uvr else (a/n*2*math.pi*rm/sz,L[b]/sz)
    bmesh.ops.remove_doubles(bm,verts=bm.verts,dist=1e-5); bm.normal_update(); T=Matrix.Translation(loc)@(M or Matrix()); bmesh.ops.transform(bm,matrix=T,verts=bm.verts)
    o=obj(mt,bm,mt,grp,lm=lm); 
    m=o.modifiers.new('e','EDGE_SPLIT'); m.split_angle=math.radians(42); return o
def tube(mt,pts,r,grp='prop',n=10,lm=1.0,close=False):
    cu=bpy.data.curves.new('c','CURVE'); cu.dimensions='3D'; sp=cu.splines.new('POLY'); sp.points.add(len(pts)-1)
    for p,q in zip(sp.points,pts): p.co=(*q,1)
    sp.use_cyclic_u=close; cu.bevel_depth=r; cu.bevel_resolution=max(1,n//4); cu.use_fill_caps=True; o=bpy.data.objects.new('t',cu); COL.objects.link(o); dg=bpy.context.evaluated_depsgraph_get(); me=bpy.data.meshes.new_from_object(o.evaluated_get(dg)); bpy.data.objects.remove(o)
    bm=bmesh.new(); bm.from_mesh(me); bm.normal_update(); cube_uv(bm,MI[mt]['size']); return obj(mt,bm,mt,grp,lm=lm)
def prof_run(mt,prof,p0,p1,n,grp='wood',lm=1.0,grain=1):
    """a moulding: (out from the wall, height) run from p0 to p1, facing n"""
    p0,p1,n=Vector(p0),Vector(p1),Vector(n); bm=bmesh.new(); u=bm.loops.layers.uv.verify(); a=[bm.verts.new(p0+n*d+Vector((0,0,z))) for d,z in prof]; b=[bm.verts.new(p1+n*d+Vector((0,0,z))) for d,z in prof]; L=(p1-p0).length; s=MI[mt]['size']; acc=0; j=random.random()*3
    for i in range(len(prof)-1):
        st=math.hypot(prof[i+1][0]-prof[i][0],prof[i+1][1]-prof[i][1]); f=bm.faces.new((a[i],b[i],b[i+1],a[i+1])); c=((0,acc),(L,acc),(L,acc+st),(0,acc+st)); acc+=st
        for lp,(x,y) in zip(f.loops,c): lp[u].uv=((y+j)/s,(x+j)/s) if grain else ((x+j)/s,(y+j)/s)
    bm.normal_update(); t=(p1-p0).normalized()
    if (t.cross(Vector((0,0,1)))).dot(n)<0: bmesh.ops.reverse_faces(bm,faces=bm.faces)
    o=obj(mt,bm,mt,grp,lm=lm); m=o.modifiers.new('e','EDGE_SPLIT'); m.split_angle=math.radians(35); return o
OGEE=lambda w,h,n=8:[(w*(1-math.cos(math.pi*i/n))/2,h*(i/n+.09*math.sin(2*math.pi*i/n))) for i in range(n+1)]
LAMPS=[]
def lamp(kind,loc,watts,col=W30,size=.05,rot=None,spot=None,sy=None,blend=.5):
    d=bpy.data.lights.new('L',kind); d.energy=watts; d.color=col
    if kind=='AREA': d.size=size; 
    if kind=='AREA' and sy: d.shape='RECTANGLE'; d.size_y=sy
    if kind in('POINT','SPOT'): d.shadow_soft_size=size
    if kind=='SPOT': d.spot_size=math.radians(spot or 90); d.spot_blend=blend
    o=bpy.data.objects.new('L',d); o.location=loc; o.rotation_euler=rot or (0,0,0); COL.objects.link(o); LAMPS.append(o); return o
def model(n,loc,rz=0,sc=1,grp='prop',rx=0,ry=0,lm=1.0,drop=()):
    b=set(bpy.data.objects); bpy.ops.import_scene.gltf(filepath=f'{A}assets/mdl/{n}/{n}.gltf'); new=[o for o in bpy.data.objects if o not in b]; T=Matrix.Translation(loc)@Euler((rx,ry,rz)).to_matrix().to_4x4()@Matrix.Scale(sc,4); out=[]
    bpy.context.view_layer.update()
    for o in new:
        if o.type=='MESH' and not any(k in o.name for k in drop):
            w=T@o.matrix_world; me=o.data.copy(); me.transform(w); 
            if w.determinant()<0: me.flip_normals()
            q=bpy.data.objects.new(n,me); COL.objects.link(q); q['grp']=grp; q['lm']=lm; OBJ.append(q); out.append(q)
    for o in new: bpy.data.objects.remove(o)
    return out
# ═════════ the room. x across, y in from the street, z up
XL,XR,YB,ZC=-5.4,5.4,12.0,3.72
class Fr:
    """a stretch of wall seen from the room: u along it, d out of it"""
    def __init__(s,o,t,n): s.o,s.t,s.n=Vector(o),Vector(t),Vector(n)
    def P(s,u,d,z): return s.o+s.t*u+s.n*d+Vector((0,0,z))
    def box(s,mt,u0,u1,d0,d1,z0,z1,**k): a,b=s.P(u0,d0,z0),s.P(u1,d1,z1); return box(mt,a.x,a.y,a.z,b.x,b.y,b.z,**k)
    def run(s,mt,prof,u0,u1,z,**k): return prof_run(mt,[(d,z+h) for d,h in prof],s.P(u0,0,0),s.P(u1,0,0),s.n,**k)
    def pic(s,mt,u0,u1,z0,z1,d,**k): return quad(mt,[s.P(u0,d,z0),s.P(u1,d,z0),s.P(u1,d,z1),s.P(u0,d,z1)],**k)
def panel(F,u0,u1,z0,z1):
    """one raised-and-fielded panel"""
    w=.075; F.box('rosewood',u0,u0+w,0,.034,z0,z1,bev=.004); F.box('rosewood',u1-w,u1,0,.034,z0,z1,bev=.004); F.box('rosewood',u0+w,u1-w,0,.034,z0,z0+w,bev=.004,grain=1); F.box('rosewood',u0+w,u1-w,0,.034,z1-w,z1,bev=.004,grain=1); 
    A,B,C,D=u0+w+.003,u1-w-.003,z0+w+.003,z1-w-.003
    for q in((A,A+.049,C,D,0),(B-.049,B,C,D,0),(A+.049,B-.049,C,C+.049,1),(A+.049,B-.049,D-.049,D,1)): F.box('rosewood',q[0],q[1],.002,.010,q[2],q[3],bev=0,grain=q[4])
    F.box('rosewood',u0+w+.055,u1-w-.055,0,.026,z0+w+.055,z1-w-.055,bev=.016,seg=1)
def wall(F,u0,u1,bays,pil=True,ztop=3.05,ends=(True,True)):
    L=(u1-u0)/bays
    F.run('rosewood',[(.0,0),(.045,0),(.045,.13)]+[(.045-.03*(1-math.cos(i*math.pi/8)),.13+.045*math.sin(i*math.pi/8)) for i in range(1,5)]+[(0,.19)],u0,u1,0)
    for b in range(bays):
        a=u0+b*L; e=a+L; k=max(1,round((L-.2)/.78)); w=(L-.2)/k
        for i in range(k): panel(F,a+.1+i*w,a+.1+(i+1)*w,.19,1.12)
        F.box('jacquard',a+.1,e-.1,-.01,.006,1.2,ztop,bev=0,grp='flat',jit=False)
        for (p,q,r,s) in((a+.135,e-.135,1.27,1.28),(a+.135,e-.135,ztop-.08,ztop-.07)): F.box('brass',p,q,.004,.014,r,s,bev=.002,lm=.4)
        for p in(a+.135,e-.145): F.box('brass',p,p+.01,.004,.014,1.27,ztop-.07,bev=.002,lm=.4)
    F.run('rosewood',[(0,0),(.034,0),(.040,.02),(.058,.034),(.066,.05),(.066,.066),(.05,.076),(0,.08)],u0,u1,1.12)
    if pil:
        for b in range(bays+1):
            c=u0+b*L
            if (b==0 and not ends[0]) or (b==bays and not ends[1]): continue
            F.box('rosewood',c-.1,c+.1,0,.055,.0,ztop,bev=.004); F.box('rosewood',c-.115,c+.115,0,.075,0,.21,bev=.006); F.box('rosewood',c-.115,c+.115,0,.075,ztop-.10,ztop-.07,bev=.006); 
            for i in range(4): F.box('rosewood',c-.071+i*.04,c-.051+i*.04,.05,.063,.30,ztop-.2,bev=.006,lm=.6)
    F.run('rosewood',[(0,0),(.075,0),(.075,.02),(.06,.03),(.06,.16),(.08,.175),(0,.175)],u0,u1,ztop)
    F.run('plaster',[(.0,0),(.05,0)]+[(.05+d,.01+h) for d,h in OGEE(.13,.16)]+[(.20,.18),(.20,.21)]+[(.20+.10*math.sin(i*math.pi/12),.21+.16*(1-math.cos(i*math.pi/12))) for i in range(1,7)]+[(.32,.42),(.32,.5)],u0,u1,ztop+.175,grp='flat',grain=0)
    F.run('gilt',[(.05,.0),(.062,.008),(.062,.02),(.05,.028)],u0,u1,ztop+.176,lm=.3)
def picframe(F,mt,u,z,w,h,lamp_=True,depth=.05,W=11):
    b=.05; F.box('black',u-w/2-.01,u+w/2+.01,0,.012,z-h/2-.01,z+h/2+.01,bev=0); F.pic(mt,u-w/2,u+w/2,z-h/2,z+h/2,.016,grp='prop')
    for (a,c,d,e,g) in((u-w/2-b,u-w/2,z-h/2-b,z+h/2+b,0),(u+w/2,u+w/2+b,z-h/2-b,z+h/2+b,0),(u-w/2,u+w/2,z-h/2-b,z-h/2,1),(u-w/2,u+w/2,z+h/2,z+h/2+b,1)): F.box('brass',a,c,0,depth,d,e,bev=.008,seg=3,grain=g)
    if lamp_:
        zt=z+h/2+.16; p=[F.P(u,.02,zt),F.P(u,.10,zt+.05),F.P(u,.19,zt+.04),F.P(u,.22,zt)]; tube('brass',p,.007); tube('brass',[F.P(u-w*.3,.22,zt),F.P(u+w*.3,.22,zt)],.022,n=16); F.box('bulb',u-w*.27,u+w*.27,.212,.228,zt-.024,zt-.018,bev=0)
        n=F.n; lamp('AREA',F.P(u,.24,zt-.03),W,size=w*.55,sy=.03,rot=(Vector((0,0,-1))-n*.55).to_track_quat('-Z','X' if abs(n.y)>.5 else 'Y').to_euler())
# floor
flat('carpet',[(XL,0,0),(XR,0,0),(XR,8.35,0),(XL,8.35,0)]); flat('checker',[(XL,8.35,0),(XR,8.35,0),(XR,YB,0),(XL,YB,0)]); box('brass',XL,8.335,-.01,XR,8.365,.006,bev=.002)
flat('blackmarble',[(-2.6,.0,.004),(2.6,.0,.004),(2.6,1.25,.004),(-2.6,1.25,.004)]); 
for a in((-2.62,0,2.62,1.25),): 
    box('brass',-2.62,1.24,-.01,2.62,1.265,.008,bev=.002); box('brass',-2.62,0,-.01,-2.595,1.25,.008,bev=.002); box('brass',2.595,0,-.01,2.62,1.25,.008,bev=.002)
# walls
FL=Fr((XL,0,0),(0,1,0),(1,0,0)); FRt=Fr((XR,YB,0),(0,-1,0),(-1,0,0)); FB=Fr((XL,YB,0),(1,0,0),(0,-1,0)); FF=Fr((XR,0,0),(-1,0,0),(0,1,0))
wall(FL,0,YB,5); CY0,CY1=6.05,8.15
wall(FRt,0,YB-CY1,2,ends=(True,True)); wall(FRt,YB-CY0,YB,3)
wall(FB,0,2*5.4,4); 
wall(FF,0,2.72,1); wall(FF,2*5.4-2.72,2*5.4,1)
# over the opening on the right, and over the street doors
def head(F,u0,u1,z):
    F.box('rosewood',u0,u1,-.12,.02,z,3.05,bev=.002,grain=1); F.run('rosewood',[(0,0),(.075,0),(.075,.02),(.06,.03),(.06,.16),(.08,.175),(0,.175)],u0,u1,3.05); F.run('plaster',[(.0,0),(.05,0)]+[(.05+d,.01+h) for d,h in OGEE(.13,.16)]+[(.20,.18),(.20,.21)]+[(.20+.10*math.sin(i*math.pi/12),.21+.16*(1-math.cos(i*math.pi/12))) for i in range(1,7)]+[(.32,.42),(.32,.5)],u0,u1,3.225,grp='flat',grain=0); F.run('gilt',[(.05,.0),(.062,.008),(.062,.02),(.05,.028)],u0,u1,3.226,lm=.3)
head(FRt,YB-CY1,YB-CY0,2.62); head(FF,2.72,8.08,2.72)
# ceiling with a lit tray
tx,ty0,ty1,zt=3.3,1.9,7.9,4.06
for q in([(XL,0),(XR,0),(XR,ty0),(XL,ty0)],[(XL,ty1),(XR,ty1),(XR,YB),(XL,YB)],[(XL,ty0),(-tx,ty0),(-tx,ty1),(XL,ty1)],[(tx,ty0),(XR,ty0),(XR,ty1),(tx,ty1)]): flat('plaster',[(x,y,ZC) for x,y in reversed(q)])
flat('plaster',[(x,y,zt) for x,y in reversed([(-tx-.3,ty0-.3),(tx+.3,ty0-.3),(tx+.3,ty1+.3),(-tx-.3,ty1+.3)])])
for a,b in(((-tx-.3,ty0-.3),(tx+.3,ty0-.3)),((tx+.3,ty0-.3),(tx+.3,ty1+.3)),((tx+.3,ty1+.3),(-tx-.3,ty1+.3)),((-tx-.3,ty1+.3),(-tx-.3,ty0-.3))): flat('plaster',[(*a,ZC),(*a,zt),(*b,zt),(*b,ZC)])
lip=[(0,-.07),(.03,-.07),(.05,-.05),(.05,-.02),(.075,0),(.075,.05),(-.06,.05)]
for a,b,n in(((-tx,ty0),(tx,ty0),(0,1,0)),((tx,ty0),(tx,ty1),(-1,0,0)),((tx,ty1),(-tx,ty1),(0,-1,0)),((-tx,ty1),(-tx,ty0),(1,0,0))):
    prof_run('plaster',[(-.12,0),(-.10,-.03)]+[(d-.02,z) for d,z in lip],(*a,ZC),(*b,ZC),n,grp='flat',grain=0); prof_run('gilt',[(.032,-.056),(.04,-.06),(.044,-.046),(.036,-.04)],(*a,ZC),(*b,ZC),n,lm=.3)
for x0,y0,x1,y1 in((-tx-.2,ty0-.2,tx+.2,ty0-.17),(-tx-.2,ty1+.17,tx+.2,ty1+.2),(-tx-.2,ty0-.2,-tx-.17,ty1+.2),(tx+.17,ty0-.2,tx+.2,ty1+.2)): box('cove',x0,y0,ZC+.012,x1,y1,ZC+.03,bev=0)
# the chandelier, on a plaster rose
lathe('plaster',[(0,-.05),(.10,-.05),(.14,-.035),(.24,-.03),(.27,-.012),(.36,-.01),(.38,0)][::-1] and [(0,-.05),(.10,-.05),(.14,-.035),(.24,-.03),(.27,-.012),(.36,-.01),(.38,0)],(0,4.9,zt),grp='flat',n=48)
ch=model('Chandelier_02',(0,4.9,0),sc=1.75,lm=.5)
zs=[ (o.matrix_world@Vector(c)).z for o in ch for c in o.bound_box]; dz=zt-max(zs)
for o in ch: o.data.transform(Matrix.Translation((0,0,dz)))
print('chandelier',min(zs)+dz,max(zs)+dz,[round(v,2) for v in ch[0].dimensions])
CH=(min(zs)+dz,max(zs)+dz)
CHR,CHZ,CHA=.44,CH[0]+.52,0
exec(open(A+'scene2.py').read())
