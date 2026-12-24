# ═════════ the curtain as it hangs closed (the game has its own moving one, same folds)
def fold(u): 
    p=2*math.pi*(u*24+.14*math.sin(u*15+.7)); return .072*math.sin(p)+.016*math.sin(2*p+1.1)+.012*math.sin(u*9)
def curtain_half(s):
    n=700; m=14; W_=PX+.30; bm=bmesh.new(); g=[]
    for j in range(m+1): g.append([bm.verts.new((s*(PX+.12-W_*i/n),yF-.46+fold(i/n)*(1+.18*j/m),PZ+.05+(STZ+.015-PZ-.05)*j/m)) for i in range(n+1)])
    uv=bm.loops.layers.uv.verify()
    for j in range(m):
        for i in range(n):
            f=bm.faces.new((g[j][i],g[j+1][i],g[j+1][i+1],g[j][i+1]))
            for lp in f.loops: c=lp.vert.co; lp[uv].uv=(c.x*1.8/.8,c.z/.8)
    bm.normal_update()
    if sum(f.normal.y for f in bm.faces)<0: bmesh.ops.reverse_faces(bm,faces=bm.faces)
    return obj('velvet',bm,'velvet','curtain')
CURT=[curtain_half(-1),curtain_half(1)]
# ═════════ back wall, doors, the projection booth
FBm.run('rosewood',[(.0,ZB),(.045,ZB),(.045,ZB+.13),(.03,ZB+.17),(0,ZB+.19)],0,2*HW,0); DX=[-3.35,3.35]
edges=[0]+[v for d in DX for v in(d+HW-.98,d+HW+.98)]+[2*HW]
for i in range(0,len(edges),2):
    a,b=edges[i],edges[i+1]; k=max(1,round((b-a)/.95)); w=(b-a)/k
    for j in range(k): panel(FBm,a+j*w,a+(j+1)*w,ZB+.19,ZB+1.12); panel(FBm,a+j*w,a+(j+1)*w,ZB+1.20,ZB+2.42)
    FBm.run('rosewood',[(0,0),(.034,0),(.058,.034),(.066,.066),(0,.08)],a,b,ZB+1.12)
FBm.box('rosewood',0,2*HW,-.02,.0,ZB+2.4,ZB+2.62,bev=0,grain=1); FBm.run('rosewood',[(0,0),(.075,0),(.075,.02),(.06,.03),(.06,.16),(.08,.175),(0,.175)],0,2*HW,ZB+2.42)
FBm.box('jacq2',0,2*HW,-.02,.002,ZB+2.6,VZ,bev=0,grp='flat',jit=False) if 'jacq2' in MI else flat('cream',[FBm.P(0,.002,ZB+2.55),FBm.P(2*HW,.002,ZB+2.55),FBm.P(2*HW,.002,VZ),FBm.P(0,.002,VZ)])
def leaf(F,a,b,z0,h,hinge,port=True):
    F.box('leather',a,b,.0,.045,z0+.01,z0+h,bev=.010,seg=3,grp='wood'); M=(Vector(F.n)).to_track_quat('Z','Y').to_matrix().to_4x4()
    for i in range(4):
        for j in range(10): lathe('brass',[(.012,0),(.008,.007),(0,.009)],F.P(a+.10+i*(b-a-.2)/3,.044,z0+.42+j*.17),n=7,grp='wood',M=M)
    F.box('brass',a+.03,b-.03,.043,.051,z0+.03,z0+.28,bev=.003,grp='wood',grain=1); u=b-.10 if hinge<0 else a+.10; tube('brass',[F.P(u,.045,z0+.92),F.P(u,.105,z0+.94),F.P(u,.105,z0+1.36),F.P(u,.045,z0+1.38)],.014,n=14,grp='wood')
    if port: lathe('brass',[(.17,-.01),(.17,.012),(.155,.018),(.14,.010),(.14,-.01)],F.P((a+b)/2,.045,z0+1.62),n=36,M=M,grp='wood'); lathe('blackgloss',[(.145,0),(0,0)],F.P((a+b)/2,.047,z0+1.62),n=36,M=M,grp='wood')
def exitbox(F,u,z):
    F.box('black',u-.23,u+.23,.10,.19,z,z+.21,bev=.005,grp='wood'); F.box('brass',u-.02,u+.02,0,.11,z+.08,z+.13,bev=.003,grp='wood'); F.pic('s_exit',u-.215,u+.215,z+.015,z+.195,.1915,grp='sign'); LD.append(lamp('AREA',F.P(u,.24,z+.08),1.6,(.35,1,.6),size=.4,sy=.15,rot=(Vector(F.n)-Vector((0,0,.8))).to_track_quat('-Z','Y').to_euler()))
for d in DX:
    u=d+HW
    for a,b in((u-.98,u-.84),(u+.84,u+.98)): FBm.box('rosewood',a,b,-.02,.10,ZB,ZB+2.36,bev=.010)
    FBm.box('rosewood',u-.98,u+.98,-.02,.10,ZB+2.25,ZB+2.42,bev=.010,grain=1); leaf(FBm,u-.835,u-.004,ZB,2.24,-1); leaf(FBm,u+.004,u+.835,ZB,2.24,1); exitbox(FBm,u,ZB+2.60)
bz=4.42
for u,w,h in((HW,.62,.34),(HW+1.0,.30,.26),(HW-1.0,.30,.26)):
    FBm.box('black',u-w/2,u+w/2,-.05,.012,bz-h/2,bz+h/2,bev=0,grp='wood')
    for a,b,c,d in((u-w/2-.05,u-w/2,bz-h/2-.05,bz+h/2+.05),(u+w/2,u+w/2+.05,bz-h/2-.05,bz+h/2+.05),(u-w/2,u+w/2,bz-h/2-.05,bz-h/2),(u-w/2,u+w/2,bz+h/2,bz+h/2+.05)): FBm.box('brass',a,b,0,.05,c,d,bev=.006,grp='wood')
# side doors down by the screen
for F,u in((FLm,4.15),(FRm,DEP-4.15)):
    F.box('rosewood',u-.60,u-.47,-.02,.21,0,2.25,bev=.010); F.box('rosewood',u+.47,u+.60,-.02,.21,0,2.25,bev=.010); F.box('rosewood',u-.60,u+.60,-.02,.21,2.12,2.30,bev=.010,grain=1); F.box('black',u-.47,u+.47,.0,.15,0,2.12,bev=0)
    G=Fr(F.P(0,.15,0),F.t,F.n); leaf(G,u-.465,u+.465,0,2.11,-1,False); G2=Fr(F.P(0,.06,0),F.t,F.n); exitbox(G2,u,2.40)
# ═════════ one seat, made properly, then ninety-six of them. It faces the screen (-y)
SEAT={}
def keep(name,fn):
    global OBJ
    n=len(OBJ); fn(); new=OBJ[n:]; del OBJ[n:]; dg=bpy.context.evaluated_depsgraph_get()
    for o in new:
        if o.modifiers: me=bpy.data.meshes.new_from_object(o.evaluated_get(dg),depsgraph=dg); o.modifiers.clear(); o.data=me
        for u in list(o.data.uv_layers): u.name='UV'
        for a in list(o.data.color_attributes): o.data.color_attributes.remove(a)
    bpy.ops.object.select_all(action='DESELECT')
    for o in new: o.select_set(True)
    bpy.context.view_layer.objects.active=new[0]; bpy.ops.object.join(); o=bpy.context.view_layer.objects.active; o.name=name; SEAT[name]=o; return o
sgn=lambda v:(v>0)-(v<0)
def pad(mt,fn,nu,nv,grp='seat',flip=False):
    bm=bmesh.new(); g=[[bm.verts.new(fn(i/nu,j/nv)) for i in range(nu+1)] for j in range(nv+1)]; uv=bm.loops.layers.uv.verify()
    for j in range(nv):
        for i in range(nu): bm.faces.new((g[j][i],g[j][i+1],g[j+1][i+1],g[j+1][i]))
    bm.normal_update()
    if flip: bmesh.ops.reverse_faces(bm,faces=bm.faces)
    cube_uv(bm,MI[mt]['size'],0,False); return obj(mt,bm,mt,grp)
BW,BZ0,BZ1,TL=.268,.40,1.02,math.radians(14)
def backpt(u,v,puff):
    """u -1..1 across, v 0..1 up"""
    tp=1-.045*v**3; r=1-.10*max(0,v-.86)/.14*abs(u)**4; x=BW*u*tp; h=(BZ1-BZ0)*v*r+.018*v*(1-u*u); y=.155+math.sin(TL)*h-.030*u*u+.022*math.sin(math.pi*v)*-1
    e=(1-abs(u)**10)*(1-abs(2*v-1)**14); ch=abs(math.sin(math.pi*(u+1)/2*5))**.42; y-=puff*max(0,e)**.5*(.52+.48*ch)*(1+.25*math.exp(-((v-.28)/.16)**2)); return (x,y,BZ0+math.cos(TL)*h)
def seat_back():
    pad('seatvelvet',lambda a,b:backpt(2*a-1,b,.074),60,22,flip=False)
    def shell_(a,b):
        u=(2*a-1)*1.035; x,y,z=backpt(max(-1,min(1,u)),b*1.03-.02,0); return (x+(.009*sgn(u) if abs(u)>1 else 0),y+.016+.012*(1-u*u),z)
    pad('rosewood',shell_,24,14,flip=True)
    rim=[backpt(-1,t,0) for t in [i/10 for i in range(11)]]+[backpt(-1+2*i/16,1,0) for i in range(1,17)]+[backpt(1,1-t,0) for t in [i/10 for i in range(1,11)]]; tube('seatvelvet',[(x*1.012,y+.004,z+.002) for x,y,z in rim],.0095,grp='seat',n=8)
    x,y,z=backpt(0,.90,0); M=Matrix.Rotation(-TL,4,'X'); lathe('brass',[(.022,-.002),(.022,.002),(.020,.004),(0,.004)],(0,y+.031,z),n=20,grp='seat',M=Matrix.Rotation(-math.pi/2-TL,4,'X'))
def seat_pan():
    # drawn folded down, turning about the back edge at (y=.115, z=.44)
    def top(a,b):
        u=2*a-1; v=b; e=(1-abs(u)**9)*(1-abs(2*v-1)**9); x=.250*u*(1-.03*(1-v)); y=.115-.475*v; fr=max(0,(v-.80)/.20); z=.415+.088*max(0,e)**.42+.012*(1-u*u)-.030*fr**2+.012*v; ch=abs(math.sin(math.pi*a*5))**.5; z+=.007*(ch-1)*max(0,e); return (x,y,z)
    pad('seatvelvet',top,50,26,flip=True)
    def bot(a,b): u=2*a-1; e=(1-abs(u)**10)*(1-abs(2*b-1)**10); return (.250*u*(1-.03*(1-b)),.115-.475*b,.415+.012*b-.030*max(0,(b-.80)/.20)**2*0-.034*max(0,e)**.4)
    pad('rosewood',bot,14,12,flip=False)
    P_=[(.250*u*(1-.03*(1-v)),.115-.475*v,.418+.012*v) for u,v in [(-1,i/8) for i in range(9)]+[(-1+2*i/12,1) for i in range(1,13)]+[(1,1-i/8) for i in range(1,9)]]; tube('seatvelvet',P_,.0085,grp='seat',n=8)
def seat_side():
    out=[(.17,0),(.17,.022),(.075,.045),(.045,.12),(.055,.30),(.10,.44),(.155,.585),(.165,.625),(-.205,.625),(-.215,.585),(-.15,.50),(-.085,.36),(-.06,.20),(-.055,.10),(-.09,.045),(-.19,.022),(-.19,0)]
    bm=bmesh.new(); f=bm.faces.new([bm.verts.new((-.013,y,z)) for y,z in out]); r=bmesh.ops.extrude_face_region(bm,geom=[f]); bmesh.ops.translate(bm,vec=(.026,0,0),verts=[v for v in r['geom'] if isinstance(v,bmesh.types.BMVert)]); bmesh.ops.recalc_face_normals(bm,faces=bm.faces); bmesh.ops.bevel(bm,geom=[e for e in bm.edges if abs((e.verts[0].co-e.verts[1].co).x)<1e-4],offset=.0045,segments=2,affect='EDGES'); bm.normal_update(); cube_uv(bm,1); wn(obj('iron',bm,'iron','seat'))
    for s in(-1,1):
        M=Matrix.Rotation(s*math.pi/2,4,'Y'); lathe('iron',[(.062,0),(.062,.004),(.056,.007),(.050,.004),(.050,0)],(s*.0125,-.005,.515),n=28,grp='seat',M=M)
        bm=bmesh.new(); o_=[(.036*math.cos(-math.pi/2+math.pi*i/14),.036*math.sin(-math.pi/2+math.pi*i/14)) for i in range(15)]+[(.018*math.cos(math.pi/2-math.pi*i/14),.036*math.sin(math.pi/2-math.pi*i/14)) for i in range(1,14)]; vs=[bm.verts.new((s*.0175,-.012+a,.515+b)) for a,b in o_]; f=bm.faces.new(vs); bm.normal_update()
        if f.normal.x*s<0: bmesh.ops.reverse_faces(bm,faces=bm.faces)
        cube_uv(bm,.6); obj('brass',bm,'brass','seat')
    box('rosewood',-.036,-.225,.625,.036,.175,.660,bev=.014,seg=4,grp='seat',grain=0,jit=False)
mat('seatvelvet',ph('velour_velvet'),.55,(.62,.36,.38),sheen=.8); mat('iron',(None,None,TX+'Smear001/Smear001_1K-JPG_Roughness.jpg'),.8,(.018,.017,.017),metal=0,rough=.75,coat=.2)
keep('SBACK',seat_back); keep('SPAN',seat_pan); keep('SSIDE',seat_side)
PIV=Vector((0,.115,.435)); UP=math.radians(-68)
def panM(up): return Matrix.Translation(PIV)@Matrix.Rotation(UP*up,4,'X')@Matrix.Translation(-PIV)
SP=3.95/6; SPOTS=[]; SIDES=[]
for r in range(ROWS):
    y=ROW0+r*PITCH+.16; z=RISE*(r+1)
    for b in(-1,1):
        for k in range(6): c=k if b<0 else 6+k; x=-AX-3.95+SP*(k+.5) if b<0 else AX+SP*(k+.5); SPOTS.append((x,y,z,r,c))
        for k in range(7): SIDES.append(((-AX-3.95 if b<0 else AX)+SP*k,y,z,r,b,k))
INST=[]
def place(o,M): i=bpy.data.objects.new('i',o.data); i.matrix_world=M; COL.objects.link(i); INST.append(i); return i
for x,y,z,r,c in SPOTS: T=Matrix.Translation((x,y,z)); place(SEAT['SBACK'],T); place(SEAT['SPAN'],T@panM(1))
for x,y,z,r,b,k in SIDES: place(SEAT['SSIDE'],Matrix.Translation((x,y,z)))
for o in SEAT.values(): o.location=(0,0,-60)
# a little lamp and a letter on the aisle end of every row
for r in range(ROWS):
    for b in(-1,1):
        x=b*(AX+.0)-b*.018; y=ROW0+r*PITCH+.16-.02; z=RISE*(r+1)
        s=-b; box('brass',x-.004,y-.075,z+.30,x+.004,y+.075,z+.455,bev=.003,grp='wood'); xx=x+s*.0055; pts=[(xx,y+s*-.062,z+.315),(xx,y+s*.062,z+.315),(xx,y+s*.062,z+.44),(xx,y+s*-.062,z+.44)]; quad(f'row{r}',pts,grp='sign') if f'row{r}' in MI else None
        tube('brass',[(x+s*.006,y-.055,z+.468),(x+s*.030,y-.055,z+.475),(x+s*.030,y+.055,z+.475),(x+s*.006,y+.055,z+.468)],.007,grp='wood',n=8); box('stepglow',x+s*.012,y-.05,z+.460,x+s*.026,y+.05,z+.464,bev=0,grp='glow'); LD.append(lamp('AREA',(x+s*.035,y,z+.455),.55,(1,.62,.32),size=.10,sy=.03,rot=Vector((s*.25,0,-1)).to_track_quat('-Z','Y').to_euler()))
# light for the seats, from behind the cornice
for y in(4.6,7.6,10.6,13.4):
    for s in(-1,1): LH.append(lamp('SPOT',(s*(HW-.42),y,VZ+.36),430,(1,.74,.48),.10,rot=Vector((-s*1.0,-.12,-.78)).to_track_quat('-Z','Y').to_euler(),spot=92,blend=1))
for s in(-1,1):
    LB.append(lamp('SPOT',(s*(HW-.5),5.8,VZ+.30),700,(1,.62,.34),.12,rot=(Vector((-s*1.2,yF-.4,2.9))-Vector((s*(HW-.5),5.8,VZ+.3))).to_track_quat('-Z','Y').to_euler(),spot=70,blend=1))
# the screen itself
mat('screen',(None,None,None),1,(.8,.8,.8),rough=.9); SCR=quad('screen',[(SWD/2,SY,SZ0),(-SWD/2,SY,SZ0),(-SWD/2,SY,SZ0+SHT),(SWD/2,SY,SZ0+SHT)],grp='screen')
W_=bpy.data.worlds.new('w'); S.world=W_; W_.use_nodes=True; bg=W_.node_tree.nodes.get('Background') or W_.node_tree.nodes.new('ShaderNodeBackground'); bg.inputs[0].default_value=(0,0,0,1)
S.render.engine='CYCLES'; S.cycles.device='CPU'; S.cycles.use_denoising=True; S.cycles.denoiser='OPENIMAGEDENOISE'; S.cycles.max_bounces=7; S.cycles.diffuse_bounces=4; S.cycles.glossy_bounces=3; S.cycles.caustics_reflective=False; S.cycles.caustics_refractive=False; S.cycles.sample_clamp_indirect=6
S.view_settings.view_transform='AgX'; S.view_settings.look='AgX - Medium High Contrast'; S.view_settings.exposure=float(os.environ.get('EXP','0'))
EM={k:MI[k]['emit'] for k in MI}
def em(k,v): 
    b=next(n for n in bpy.data.materials[k].node_tree.nodes if n.type=='BSDF_PRINCIPLED'); b.inputs['Emission Strength'].default_value=v
def lights(H=0,B=0,D=0,Sc=None):
    for L,v in((LH,H),(LB,B),(LD,D)):
        for l in L: l.hide_render=not v; l.data['w']=l.data.get('w',l.data.energy); l.data.energy=l.data['w']*max(v,1e-6)
    for k in('bulb','cove2'): em(k,EM[k]*H)
    em('footbulb',EM['footbulb']*B); em('stepglow',EM['stepglow']*D); em('s_exit',EM['s_exit']*D); em('star',EM['star'])
    for k in MI:
        if k.startswith('row'): em(k,EM[k]*D)
    m=bpy.data.materials['screen']; nt=m.node_tree; b=next(n for n in nt.nodes if n.type=='BSDF_PRINCIPLED')
    for l in list(b.inputs['Emission Color'].links): nt.links.remove(l)
    if Sc is None: b.inputs['Emission Strength'].default_value=0
    elif isinstance(Sc,str): t=nt.nodes.new('ShaderNodeTexImage'); t.image=img(Sc); nt.links.new(t.outputs[0],b.inputs['Emission Color']); b.inputs['Emission Strength'].default_value=2.4
    else: t=nt.nodes.new('ShaderNodeTexImage'); t.image=Sc; t.interpolation='Closest'; nt.links.new(t.outputs[0],b.inputs['Emission Color']); b.inputs['Emission Strength'].default_value=1
def cam(loc,to,fov=70):
    c=bpy.data.cameras.new('c'); c.lens_unit='FOV'; c.angle=math.radians(fov); o=bpy.data.objects.new('c',c); COL.objects.link(o); o.location=loc; o.rotation_euler=(Vector(to)-Vector(loc)).to_track_quat('-Z','Y').to_euler(); S.camera=o
print('objects',len(OBJ),'tris',sum(sum(len(p.vertices)-2 for p in o.data.polygons) for o in OBJ),'seat',[sum(len(p.vertices)-2 for p in o.data.polygons) for o in SEAT.values()])
V={'back':((2.6,14.3,ZB+1.62),(-.6,2,2.5),82),'aisle':((0.1,11.2,flo(11.2)+1.62),(0,2,2.6),78),'seat':((-1.05,ROW0+4*PITCH+.10,RISE*5+1.17),(0,0,3.1),76),'rear':((-1.4,3.3,1.7),(1.2,14,2.6),84),'one':((0.35,ROW0+2*PITCH-.75,RISE*2+1.25),(1.6,ROW0+2*PITCH+.45,RISE*3+.55),58),'up':((.5,12.5,ZB+1.5),(-1,4,6.2),80)}
if os.environ.get('SHOT'):
    w,h=map(int,os.environ.get('RES','960x540').split('x')); S.render.resolution_x=w; S.render.resolution_y=h; S.cycles.samples=int(os.environ.get('SPP','32')); import time
    for k in os.environ['SHOT'].split(','):
        k,mode=(k.split(':')+['house'])[:2]
        if mode=='house': lights(1,1,1); [setattr(c,'hide_render',False) for c in CURT]
        else: lights(0,0,1,A+'film/fire.jpg'); [setattr(c,'hide_render',True) for c in CURT]
        cam(*V[k]); S.render.filepath=A+f'out/r_{k}_{mode}.png'; t=time.time(); bpy.ops.render.render(write_still=True); print('shot',k,mode,round(time.time()-t,1))
