# somebody's dressing table: he stands on a cotton reel in front of a flattened popcorn box, with everything he could wear hung, pinned and boxed round him
import sys,os,math; sys.path.insert(0,'/home/claude/cine3/doll'); os.chdir('/home/claude/cine3/doll')
import options as O; from options import *; from m1 import *; from show import *; from rig import STAND; import rig,extras,bpy,bmesh; from mathutils import Vector,Matrix,Euler
C='/home/claude/cine3/craft/'; extras.WOOL[:]=[1.05,9]; R=np.random.default_rng(6)
def newmat(n): 
    m=bpy.data.materials.new(n); m.use_nodes=True; return m,m.node_tree.nodes,m.node_tree.links,m.node_tree.nodes['Principled BSDF']
def plain(n,col,rough=.7,metal=0,sheen=0,coat=0,sss=0):
    m,N,L,b=newmat(n); b.inputs['Base Color'].default_value=hx(col); b.inputs['Roughness'].default_value=rough; b.inputs['Metallic'].default_value=metal; b.inputs['Sheen Weight'].default_value=sheen; b.inputs['Coat Weight'].default_value=coat; b.inputs['Subsurface Weight'].default_value=sss; b.inputs['Subsurface Radius'].default_value=(.02,.012,.008); return m
def rough_(n,col,scale=40,amt=.25,bump=.3,rough=.9,sheen=.2,dist=.004):
    """paper pulp, sponge, cheap wood: the same colour, never twice the same"""
    m,N,L,b=newmat(n); t=N.new('ShaderNodeTexNoise'); t.inputs['Scale'].default_value=scale; t.inputs['Detail'].default_value=8; tc=N.new('ShaderNodeTexCoord'); L.new(tc.outputs['Object'],t.inputs['Vector']); r=N.new('ShaderNodeMapRange'); r.inputs[1].default_value=.25; r.inputs[2].default_value=.75; r.inputs[3].default_value=1-amt; r.inputs[4].default_value=1+amt*.6; L.new(t.outputs[0],r.inputs[0]); x=N.new('ShaderNodeMix'); x.data_type='RGBA'; x.blend_type='MULTIPLY'; x.inputs[0].default_value=1; x.inputs[6].default_value=hx(col); L.new(r.outputs[0],x.inputs[7]); L.new(x.outputs[2],b.inputs['Base Color']); p=N.new('ShaderNodeBump'); p.inputs[0].default_value=bump; p.inputs[1].default_value=dist; L.new(t.outputs[0],p.inputs[2]); L.new(p.outputs[0],b.inputs['Normal']); b.inputs['Roughness'].default_value=rough; b.inputs['Sheen Weight'].default_value=sheen; return m
def wood(n,col,sc=(3,40,40),amt=.35):
    m=rough_(n,col,1,amt,.35,.62,0,.0015); N,L=m.node_tree.nodes,m.node_tree.links; t=[x for x in N if x.type=='TEX_NOISE'][0]; tc=[x for x in N if x.type=='TEX_COORD'][0]; mp=N.new('ShaderNodeMapping'); mp.inputs['Scale'].default_value=sc; L.new(tc.outputs['Object'],mp.inputs[0]); L.new(mp.outputs[0],t.inputs['Vector']); return m
def pic(n,col,bump=None,rough=.9,strength=.5,dist=.01,alpha=False,uvscale=None):
    m,N,L,b=newmat(n); t=N.new('ShaderNodeTexImage'); t.image=bpy.data.images.load(col,check_existing=True); L.new(t.outputs[0],b.inputs['Base Color'])
    if alpha: L.new(t.outputs[1],b.inputs['Alpha'])
    if bump: q=N.new('ShaderNodeTexImage'); q.image=bpy.data.images.load(bump,check_existing=True); q.image.colorspace_settings.name='Non-Color'; p=N.new('ShaderNodeBump'); p.inputs[0].default_value=strength; p.inputs[1].default_value=dist; L.new(q.outputs[0],p.inputs[2]); L.new(p.outputs[0],b.inputs['Normal'])
    if uvscale:
        c=N.new('ShaderNodeTexCoord'); mp=N.new('ShaderNodeMapping'); mp.inputs['Scale'].default_value=(*uvscale,1); L.new(c.outputs['UV'],mp.inputs[0]); [L.new(mp.outputs[0],x.inputs[0]) for x in N if x.type=='TEX_IMAGE']
    b.inputs['Roughness'].default_value=rough; return m
def mesh(n,V,F,mat,loc=(0,0,0),rot=(0,0,0),uv=None,smooth=True,bevel=0,sub=0,solid_=0):
    me=bpy.data.meshes.new(n); me.from_pydata([tuple(map(float,v)) for v in V],[],F)
    if uv is not None: u=me.uv_layers.new(name='UVMap'); [u.data[l].uv.__setattr__('xy',uv[me.loops[l].vertex_index]) for l in range(len(me.loops))]
    if smooth: me.shade_smooth()
    o=bpy.data.objects.new(n,me); bpy.context.collection.objects.link(o); o.location=loc; o.rotation_euler=rot; me.materials.append(mat)
    if solid_: s=o.modifiers.new('s','SOLIDIFY'); s.thickness=solid_
    if bevel: b=o.modifiers.new('b','BEVEL'); b.width=bevel; b.segments=3
    if sub: s=o.modifiers.new('u','SUBSURF'); s.levels=s.render_levels=sub
    return o
def boxm(n,x,y,z,mat,loc,rot=(0,0,0),bevel=.006): V=[(sx*x/2,sy*y/2,sz*z/2) for sx in(-1,1) for sy in(-1,1) for sz in(-1,1)]; return mesh(n,V,[(0,1,3,2),(4,6,7,5),(0,4,5,1),(2,3,7,6),(0,2,6,4),(1,5,7,3)],mat,loc,rot,None,False,bevel)
def sheet(n,x0,x1,z0,z1,y,mat,f=lambda x,z:0,nx=60,nz_=40,edge=0,rot=(0,0,0),uv=(0,0,1,1),seed=0,cen=None):
    """something flat that isn't quite"""
    g=np.random.default_rng(seed); cx,cz=((x0+x1)/2,(z0+z1)/2) if cen is None else cen; ph=g.uniform(0,6,6); V=[];U=[]
    for j in range(nz_+1):
        for i in range(nx+1):
            u,v=i/nx,j/nz_; x=x0+(x1-x0)*u; z=z0+(z1-z0)*v
            if edge: x+=edge*(math.sin(v*9+ph[0])+.6*math.sin(v*23+ph[1]))*((u<.001)*-1+(u>.999)*1)*.5; z+=edge*(math.sin(u*11+ph[2])+.6*math.sin(u*31+ph[3]))*((v<.001)*-1+(v>.999)*1)*.5
            V.append((x-cx,f(x,z),z-cz)); U.append((uv[0]+(uv[2]-uv[0])*u,uv[1]+(uv[3]-uv[1])*v))
    k=lambda i,j:j*(nx+1)+i; return mesh(n,V,[(k(i,j),k(i+1,j),k(i+1,j+1),k(i,j+1)) for j in range(nz_) for i in range(nx)],mat,(cx,y,cz),rot,U)
def tubeo(n,P,r,mat,m=10,closed=False):
    P=np.asarray(P,float); cu=bpy.data.curves.new(n,'CURVE'); cu.dimensions='3D'; cu.bevel_depth=r; cu.bevel_resolution=3; s=cu.splines.new('POLY'); s.points.add(len(P)-1); s.points.foreach_set('co',np.c_[P,np.ones(len(P))].ravel()); s.use_cyclic_u=closed; o=bpy.data.objects.new(n,cu); bpy.context.collection.objects.link(o); cu.materials.append(mat); return o
def lathem(n,prof,mat,loc,rot=(0,0,0),m=48):
    V=[];F=[]; 
    for r,z in prof: V+=[(r*math.cos(a),r*math.sin(a),z) for a in np.linspace(0,TAU,m,endpoint=False)]
    for i in range(len(prof)-1): F+=[(i*m+j,i*m+(j+1)%m,(i+1)*m+(j+1)%m,(i+1)*m+j) for j in range(m)]
    F+=[tuple(range(m))[::-1],tuple(range((len(prof)-1)*m,len(prof)*m))]; return mesh(n,V,F,mat,loc,rot)
def peg(x,z,y,tilt=0):
    r=(0,tilt,0); a=bpy.data.objects.new('peg',None); bpy.context.collection.objects.link(a); a.location=(x,y,z); a.rotation_euler=(0,tilt,0); 
    for s in(-1,1): o=boxm('p',.052,.026,.235,M['peg'],(0,s*.017,-.035),(s*.085,0,0),.007); o.parent=a
    o=lathem('sp',[(.017,-.034),(.019,-.034),(.019,.034),(.017,.034)],M['steel'],(0,0,.0),(0,math.pi/2,0),20); o.parent=a
    for k in range(5): t=tubeo('w',[(-.030+k*.015,.021*math.cos(q),.021*math.sin(q)) for q in np.linspace(0,TAU,20)],.0045,M['steel']); t.parent=a
    return a
def pin(x,z,y,col,a=.3): 
    n=Vector((R.uniform(-.35,.35),-1,R.uniform(.1,.5))).normalized(); p=Vector((x,y,z)); tubeo('pn',[p,p+n*.085],.0032,M['steel']); bpy.ops.mesh.primitive_uv_sphere_add(radius=.0205,location=p+n*.092,segments=28,ring_count=16); o=bpy.context.object; o.data.shade_smooth(); o.data.materials.append(plain('ph',col,.16,0,0,.6))
def ball(c,r,col,seed,mats={}):
    """a ball of wool: round and round, then turned, then round again"""
    g=np.random.default_rng(seed); key=col; mt=mats.get(key) or cloth('wool'+col,'yarn',col); mats[key]=mt; P=[]
    for k in range(15):
        n=g.normal(size=3); n/=np.linalg.norm(n); u=np.cross(n,[.3,.5,.8]); u/=np.linalg.norm(u); v=np.cross(n,u)
        for w in range(3): off=(w-1)*.030*r/.1; rr=math.sqrt(max(r*r-off*off,1e-5)); a=np.linspace(0,TAU,46)+g.uniform(0,6); P.append(tubeline(np.array(c)+n*off+(np.cos(a)[:,None]*u+np.sin(a)[:,None]*v)*(rr+g.uniform(-.004,.007)),.0128*r/.1,9,'yarn','x',False))
    bpy.ops.mesh.primitive_uv_sphere_add(radius=r*.96,location=c); bpy.context.object.data.materials.append(mt); e=put(P,{'yarn':mt},(0,0,0)); return e
def scrap(fab,col,cx,cz,w,h,rot,y,seed,pc,hole=False):
    """a bit of cloth cut out with bad scissors"""
    g=np.random.default_rng(seed); mt=cloth('scrap%d'%seed,fab,col); n=26; ph=g.uniform(0,6,8); V=[];U=[]
    for j in range(n+1):
        for i in range(n+1):
            u,v=i/n*2-1,j/n*2-1; ex=1+.05*math.sin(v*4+ph[0])+.03*math.sin(v*11+ph[1])+.10*(u*v)*math.sin(ph[2]); ez=1+.05*math.sin(u*4+ph[3])+.03*math.sin(u*13+ph[4]); x,z=u*w/2*ex,v*h/2*ez; d=max(0,-(z-h*.30))/h; yy=-.004-.050*d**1.7*(1+.5*math.sin(u*2+ph[5]))-.010*math.sin(u*3+ph[6])*d*2-.012*abs(u)**3; V.append((x,yy,z)); U.append((x,z))
    if hole:
        N,L=mt.node_tree.nodes,mt.node_tree.links; c=N.new('ShaderNodeUVMap'); mp=N.new('ShaderNodeMapping'); mp.inputs['Scale'].default_value=(1/w,1/w*600/450,1); mp.inputs['Location'].default_value=(.5,.44,0); t=N.new('ShaderNodeTexImage'); t.image=bpy.data.images.load(C+f'tex/{hole}.png',check_existing=True); t.extension='EXTEND'; L.new(c.outputs[0],mp.inputs[0]); L.new(mp.outputs[0],t.inputs[0]); L.new(t.outputs[1],N['Principled BSDF'].inputs['Alpha'])
    k=lambda i,j:j*(n+1)+i; o=mesh('scrap',V,[(k(i,j),k(i+1,j),k(i+1,j+1),k(i,j+1)) for j in range(n) for i in range(n)],mt,(cx,y,cz),(0,rot,0),U,True,0,1,.006)
    # threads coming off the cut
    T=[]
    for _ in range(16): s=g.integers(4); q=g.uniform(-1,1); a=np.array([(q*w/2,-.01,-h/2),(q*w/2,-.01,h/2),(-w/2,-.01,q*h/2),(w/2,-.01,q*h/2)][s]); dd=np.array([(g.normal(0,.4),-.3,-1),(g.normal(0,.4),-.2,1),(-1,-.3,g.normal(0,.4)),(1,-.3,g.normal(0,.4))][s]); t=np.linspace(0,1,8)[:,None]; T.append(a+dd*t*g.uniform(.012,.040)+g.normal(0,.010,3)*t**2)
    for t in T: c=tubeo('th',t,.0016,mt); c.location=(cx,y,cz); c.rotation_euler=(0,rot,0)
    pin(cx+math.sin(rot)*h*.36+R.uniform(-.02,.02),cz+math.cos(rot)*h*(.36 if not hole else .43),y-.004,pc); return o
def tape(cx,cz,l,w,rot,y,seed):
    g=np.random.default_rng(seed); ph=g.uniform(0,6,4); n=40; V=[];U=[]
    for j in range(9):
        for i in range(n+1):
            u,v=i/n*2-1,j/8*2-1; jag=(.010*g.normal() if i in(0,n) else 0); V.append((u*l/2+jag,-.003-.0018*math.sin(u*22+v*3+ph[0])*math.sin(u*5+ph[1])-.002*abs(math.sin(u*37+v*9)),v*w/2)); U.append((u*l/2,v*w/2))
    k=lambda i,j:j*(n+1)+i; return mesh('tape',V,[(k(i,j),k(i+1,j),k(i+1,j+1),k(i,j+1)) for j in range(8) for i in range(n)],M['tape'],(cx,y,cz),(0,rot,0),U)
def carton(cx,cz,y,w,h,nx,ny,tilt):
    """half an egg box"""
    n=22; X,Z=nx*n,ny*n; V=[]; sx,sz=w/nx,h/ny; g=np.random.default_rng(3); no=g.normal(0,1,(Z+1,X+1)); from scipy.ndimage import gaussian_filter as gf; no=gf(no,1.6)*.012+gf(no,5)*.03
    for j in range(Z+1):
        for i in range(X+1):
            u,v=i/n,j/n; a,b=u%1-.5,v%1-.5; r=max(abs(a),abs(b))*.55+math.hypot(a,b)*.62; cup=1/(1+math.exp((r-.42)*20)); c=math.hypot(((u+.5)%1)-.5,((v+.5)%1)-.5); inside=0<i<X and 0<j<Z; pk=(.5+.5*math.cos(math.pi*min(1,c/.34)))*(1 if (.4<u<nx-.4 and .4<v<ny-.4) else 0); d=-.150*cup*(1-.22*max(0,1-r/.3))+.070*pk+no[j,i]*.35; 
            V.append((u*sx-w/2,v*sz-h/2,d))
    k=lambda i,j:j*(X+1)+i; F=[(k(i,j),k(i+1,j),k(i+1,j+1),k(i,j+1)) for j in range(Z) for i in range(X)]; o=mesh('carton',V,F,M['pulp'],(cx,y,cz),(tilt,0,0),None,True,0,1,0)
    # its rim
    b=.034; pts=[(-w/2-b,-h/2-b,-.02),(w/2+b,-h/2-b,-.02),(w/2+b,h/2+b,-.02),(-w/2-b,h/2+b,-.02)]; q=[(-w/2,-h/2,0),(w/2,-h/2,0),(w/2,h/2,0),(-w/2,h/2,0)]; mesh('rim',pts+q,[(0,1,5,4),(1,2,6,5),(2,3,7,6),(3,0,4,7)],M['pulp'],(cx,y,cz),(tilt,0,0),None,False,0,0,-.012)
    mt=Matrix.Translation((cx,y,cz))@Euler((tilt,0,0)).to_matrix().to_4x4(); return[[mt@Vector(((i+.5)*sx-w/2,(j+.5)*sz-h/2,-.052)) for i in range(nx)] for j in range(ny)]
M={}
def mats():
    M.update(peg=wood('peg','d9b07a',(30,30,4),.30),steel=plain('steel','b9b4aa',.28,1),pulp=rough_('pulp','9aa394',70,.20,.55,.96,.35,.004),reel=wood('reel','c99a62',(6,6,30),.30),string=cloth('string','yarn','e6d8b8'),felt=cloth('fl','felt','5b2a2a'),fluff=plain('fluff','f3efe6',1,0,1.,0,.6),table=pic('table',ART+'assets/tex/dark_wood_d.jpg',None,.42,uvscale=(2.2,1.2)),brassz=plain('bz','c08a35',.32,1))
    m,N,L,b=newmat('tape'); b.inputs['Base Color'].default_value=hx('e8d6a4'); b.inputs['Roughness'].default_value=.55; b.inputs['Alpha'].default_value=.90; M['tape']=m; M['tape2']=m
