exec(open('/home/claude/cine4/room5.py').read())
import time,pickle
for o in OBJ:                                              # (nobody looks at a book from a millimetre away)
    for k,v in {'book_ency':.10,'mantel_clock':.18,'potted_plant_01_l':.30,'potted_plant_01_p':.08,'potted_plant_02':.25}.items():
        if o.data.materials and o.data.materials[0] and o.data.materials[0].name.startswith(k): m=o.modifiers.new('d','DECIMATE'); m.ratio=v
QK='--quick' in sys.argv; OUTD=A4+('rq5/' if QK else 'rf5/'); os.makedirs(OUTD,exist_ok=True); t0=time.time(); log=lambda *a:print(f'[{time.time()-t0:6.0f}s]',*a,flush=True)
dg=bpy.context.evaluated_depsgraph_get()
for o in OBJ:
    if o.modifiers: me=bpy.data.meshes.new_from_object(o.evaluated_get(dg),depsgraph=dg); o.modifiers.clear(); o.data=me
G=lambda *k:[o for o in OBJ if o['grp'] in k]
LMG=G('flat'); VTX=G('wood','cloth','shell'); PL=G('glow','bulb','foot','star','sign','screen','glass','prop'); left=[o for o in OBJ if o not in LMG+VTX+PL+CURT]; print('unsorted',set(o['grp'] for o in left)); VTX+=left
for o in VTX:
    if o['grp']!='wood': continue
    bm=bmesh.new(); bm.from_mesh(o.data)
    for _ in range(5):
        L=[e for e in bm.edges if e.calc_length()>.32]
        if not L: break
        bmesh.ops.subdivide_edges(bm,edges=L,cuts=1,use_grid_fill=True)
    bm.to_mesh(o.data); bm.free()
def join(L,name):
    for o in L:
        for u in list(o.data.uv_layers)[1:]: o.data.uv_layers.remove(u)
        if o.data.uv_layers: o.data.uv_layers[0].name='UV'
        else: o.data.uv_layers.new(name='UV')
        for a in list(o.data.color_attributes): o.data.color_attributes.remove(a)
    bpy.ops.object.select_all(action='DESELECT')
    for o in L: o.select_set(True)
    bpy.context.view_layer.objects.active=L[0]; bpy.ops.object.join(); o=bpy.context.view_layer.objects.active; o.name=name; return o
for c in CURT: c.data.materials.clear(); c.data.materials.append(bpy.data.materials['velvet'])
fl=join(LMG,'FLAT'); vt=join(VTX,'VTX'); 
SC=[o for o in PL if o['grp']=='screen'][0]; pl=join([o for o in PL if o is not SC],'PLAIN'); SC.name='SCREEN'; log('joined',len(fl.data.polygons),len(vt.data.vertices))
RES=768 if QK else 1152
fl.data.uv_layers.new(name='LM'); fl.data.uv_layers.active=fl.data.uv_layers['LM']; bpy.ops.object.select_all(action='DESELECT'); fl.select_set(True); bpy.context.view_layer.objects.active=fl
bpy.ops.object.mode_set(mode='EDIT'); bpy.ops.mesh.select_all(action='SELECT'); bpy.ops.uv.smart_project(angle_limit=math.radians(50),island_margin=0,area_weight=0,correct_aspect=True,scale_to_bounds=False); bpy.ops.uv.select_all(action='SELECT'); bpy.ops.uv.average_islands_scale(); bpy.ops.uv.pack_islands(rotate=True,margin_method='FRACTION',margin=3.0/RES); bpy.ops.object.mode_set(mode='OBJECT')
LMI={k:bpy.data.images.new('LM_'+k,RES,RES,float_buffer=True,alpha=False) for k in 'HBDS'}; ND=[]
for m in fl.data.materials: n=m.node_tree.nodes.new('ShaderNodeTexImage'); m.node_tree.nodes.active=n; n.select=True; ND.append(n)
# a small six-sided light meter in front of every seat
bm=bmesh.new(); h=.02; FC=[((1,0,0)),((-1,0,0)),((0,1,0)),((0,-1,0)),((0,0,1)),((0,0,-1))]
for x,y,z,r,c in SPOTS:
    p=Vector((x,y-.20,z+.76))
    for n in FC:
        n=Vector(n); t=Vector((0,0,1)) if abs(n.z)<.5 else Vector((0,1,0)); b=n.cross(t); q=[bm.verts.new(p+n*h+(t*i+b*j)*h) for i,j in((-1,-1),(-1,1),(1,1),(1,-1))]; f=bm.faces.new(q); bm.normal_update()
        if f.normal.dot(n)<0: f.normal_flip()
pr=obj('white',bm,'white','probe',False) if 'white' in MI else None
if pr is None: mat('white',(None,None,None),1,(.8,.8,.8)); pr=obj('white',bm,'white','probe',False)
pr.name='PROBE'
for m in bpy.data.materials:
    if not m.node_tree: continue
    b=next((n for n in m.node_tree.nodes if n.type=='BSDF_PRINCIPLED'),None)
    if b:
        if m.name in('brass','steel','gilt'): b.inputs['Metallic'].default_value=0
        for i in('Coat Weight','Sheen Weight'): b.inputs[i].default_value=0
c=S.cycles; c.max_bounces=5; c.diffuse_bounces=4; c.glossy_bounces=1; c.use_denoising=False; c.sample_clamp_indirect=4; S.render.bake.use_pass_direct=True; S.render.bake.use_pass_indirect=True; S.render.bake.use_pass_color=False; S.render.bake.margin=6
TH=bpy.data.images.new('thirds',3,1,float_buffer=True); TH.colorspace_settings.name='Non-Color'; TH.pixels=[1,0,0,1, 0,1,0,1, 0,0,1,1]
def only(o): bpy.ops.object.select_all(action='DESELECT'); o.select_set(True); bpy.context.view_layer.objects.active=o
for k in 'HBDS':
    lights(*{'H':(1,0,0),'B':(0,1,0),'D':(0,0,1),'S':(0,0,0)}[k],Sc=TH if k=='S' else None)
    for x in CURT: x.hide_render=k=='S'
    for o,sp in((vt,64),(pr,500)):
        a=o.data.color_attributes.new(name='L'+k,type='FLOAT_COLOR',domain='POINT'); o.data.color_attributes.active_color=a; only(o); c.samples=8 if QK else sp; bpy.ops.object.bake(type='DIFFUSE',target='VERTEX_COLORS')
    log(k,'corners')
    for n in ND: n.image=LMI[k]
    only(fl); c.samples=6 if QK else 56; bpy.ops.object.bake(type='DIFFUSE',target='IMAGE_TEXTURES'); a=np.empty(RES*RES*4,'f4'); LMI[k].pixels.foreach_get(a); np.save(OUTD+f'lm_{k}.npy',a.reshape(RES,RES,4)[...,:3]); log(k,'flat')
# how snug each part of a seat is, measured where it sits among the others
S.world.light_settings.distance=.55; r_=2; T=Matrix.Translation(SPOTS[r_*5+2][:3])
for n,M in(('SBACK',T),('SPAN',T@panM(1)),('SSIDE',Matrix.Translation(SIDES[r_*6+2][:3]))):
    o=SEAT[n]; o.matrix_world=M; bpy.context.view_layer.update()
    for i in INST:
        if (i.matrix_world.translation-M.translation).length<.01 and i.data==o.data: i.hide_render=True
    o.data=o.data.copy(); a=o.data.color_attributes.new(name='AO',type='FLOAT_COLOR',domain='POINT'); o.data.color_attributes.active_color=a; only(o); c.samples=32 if QK else 200; bpy.ops.object.bake(type='AO',target='VERTEX_COLORS')
log('seats')
pickle.dump(MI,open(OUTD+'mi.pkl','wb')); json.dump(dict(spots=SPOTS,sides=SIDES,piv=list(PIV),up=UP,screen=[SWD,SHT,SZ0,SY],stage=[PX,PZ,STZ,yF],booth=[0,DEP-.05,bz],sb=SB,bar=BAR,bw=BW_,pend=PEND,y0=Y0,y1=Y1,zt=ZT,dep=DEP,hw=HR,left=HL,lip=LIP,row0=ROW0,pitch=PITCH,rise=RISE,rows=ROWS,ax=AX),open(OUTD+'info.json','w'))
bpy.ops.wm.save_as_mainfile(filepath=OUTD+'baked.blend'); log('saved')
