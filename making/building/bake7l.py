import sys
exec(open('/home/claude/cine4/lobby7.py').read())
import numpy as np, time
OUTD=A4+('lq7/' if '--quick' in sys.argv else 'lf7/'); os.makedirs(OUTD,exist_ok=True)
t0=time.time(); log=lambda *a:print(f'[{time.time()-t0:6.0f}s]',*a,flush=True)
BM='--quick' in sys.argv
# lighter props
DEC={'book_encyclopedia_set_01':.12,'ArmChair_01':.8,'throw_pillows_01':.7,'potted_plant_01':.30,'potted_plant_02':.45,'korean_public_payphone_01':.35,'brass_vase_01':.18,'brass_vase_03':.6,'filmstrip_projector_8mm':.6,'wine_bottles_01':.25,'Chandelier_02':.8}
dg=bpy.context.evaluated_depsgraph_get()
for o in OBJ:
    k=o.name.split('.')[0]
    if k in DEC: m=o.modifiers.new('d','DECIMATE'); m.ratio=DEC[k]
bpy.context.view_layer.update(); dg=bpy.context.evaluated_depsgraph_get()
for o in OBJ:
    if o.modifiers:
        me=bpy.data.meshes.new_from_object(o.evaluated_get(dg),depsgraph=dg); o.modifiers.clear(); o.data=me
log('modifiers done')
MET=('brass','steel','gilt','mirror')
def slot(o): return o.data.materials[0].name.split('.')[0] if o.data.materials else ''
LMG=[o for o in OBJ if o['grp']=='flat' and slot(o)!='velvet' ]
SKIP=[o for o in OBJ if o['grp'] in('glass','sign') or slot(o) in('bulb','cove','tube','mirror','led','ledcool','shade','dome','fire','ember')]
VTX=[o for o in OBJ if o not in LMG and o not in SKIP]
log('lightmap',len(LMG),'vertex',len(VTX),'plain',len(SKIP))
# long pieces get more corners to hold light
for o in VTX:
    if '_0' in o.name: continue
    bm=bmesh.new(); bm.from_mesh(o.data)
    for _ in range(5):
        L=[e for e in bm.edges if e.calc_length()>.30]
        if not L: break
        bmesh.ops.subdivide_edges(bm,edges=L,cuts=1,use_grid_fill=True)
    bm.to_mesh(o.data); bm.free()
def join(L,name):
    ms=[]
    for o in L:
        for u in list(o.data.uv_layers)[1:]: o.data.uv_layers.remove(u)
        if o.data.uv_layers: o.data.uv_layers[0].name='UV'
        else: o.data.uv_layers.new(name='UV')
        for a in list(o.data.color_attributes): o.data.color_attributes.remove(a)
        o.data.name='x'
    bpy.ops.object.select_all(action='DESELECT')
    for o in L: o.select_set(True)
    bpy.context.view_layer.objects.active=L[0]; bpy.ops.object.join(); o=bpy.context.view_layer.objects.active; o.name=name; return o
fl=join(LMG,'FLAT'); vt=join(VTX,'VTX'); pl=join(SKIP,'PLAIN'); log('joined',len(fl.data.polygons),len(vt.data.vertices),len(vt.data.materials))
# the big flat things: one shared light picture
RES=1024 if BM else 2560
lmv=fl.data.uv_layers.new(name='LM'); fl.data.uv_layers.active=lmv; bpy.ops.object.select_all(action='DESELECT'); fl.select_set(True); bpy.context.view_layer.objects.active=fl
bpy.ops.object.mode_set(mode='EDIT'); bpy.ops.mesh.select_all(action='SELECT'); bpy.ops.uv.smart_project(angle_limit=math.radians(60),island_margin=0,area_weight=0,correct_aspect=True,scale_to_bounds=False); bpy.ops.uv.select_all(action='SELECT'); bpy.ops.uv.average_islands_scale(); bpy.ops.uv.pack_islands(rotate=True,margin_method='FRACTION',margin=3.0/RES); bpy.ops.object.mode_set(mode='OBJECT'); log('unwrapped')
LMI=bpy.data.images.new('LMI',RES,RES,float_buffer=True,alpha=False)
for m in fl.data.materials:
    n=m.node_tree.nodes.new('ShaderNodeTexImage'); n.image=LMI; m.node_tree.nodes.active=n; n.select=True
for m in vt.data.materials:                     # metals: how much light falls on them, for their shine
    k=m.name.split('.')[0]
    b=next((n for n in m.node_tree.nodes if n.type=='BSDF_PRINCIPLED'),None)
    if b and k in MET: b.inputs['Metallic'].default_value=0
    if b:
        for i in('Coat Weight','Sheen Weight'): b.inputs[i].default_value=0
c=S.cycles; c.max_bounces=5; c.diffuse_bounces=4; c.glossy_bounces=1; c.transmission_bounces=4; c.transparent_max_bounces=4; S.render.bake.use_pass_direct=True; S.render.bake.use_pass_indirect=True; S.render.bake.use_pass_color=False; S.render.bake.margin=6; c.use_denoising=False; c.sample_clamp_indirect=4
# glass shouldn't cast shade in the bake
for m in pl.data.materials:
    if m.name.startswith('glass'): 
        pass
pl.visible_shadow=True
gl=bpy.data.materials['glass']; nt=gl.node_tree; out=[n for n in nt.nodes if n.type=='OUTPUT_MATERIAL'][0]; tr=nt.nodes.new('ShaderNodeBsdfTransparent'); nt.links.new(tr.outputs[0],out.inputs[0])
# corners
ca=vt.data.color_attributes.new(name='L',type='FLOAT_COLOR',domain='POINT'); vt.data.color_attributes.active_color=ca
bpy.ops.object.select_all(action='DESELECT'); vt.select_set(True); bpy.context.view_layer.objects.active=vt
c.samples=6 if BM else 80; S.render.bake.target='VERTEX_COLORS'; bpy.ops.object.bake(type='DIFFUSE',target='VERTEX_COLORS'); log('corners lit')
bpy.ops.wm.save_as_mainfile(filepath=OUTD+'b1.blend')
bpy.ops.object.select_all(action='DESELECT'); fl.select_set(True); bpy.context.view_layer.objects.active=fl
c.samples=4 if BM else 44; S.render.bake.target='IMAGE_TEXTURES'; bpy.ops.object.bake(type='DIFFUSE',target='IMAGE_TEXTURES'); log('flat lit')
a=np.empty(RES*RES*4,'f4'); LMI.pixels.foreach_get(a); np.save(OUTD+'lm.npy',a.reshape(RES,RES,4)[...,:3])
import pickle; pickle.dump(MI,open(OUTD+'mi.pkl','wb'))
json.dump([[*[round(v,4) for v in o.matrix_world.translation],*[round(v,3) for v in o.matrix_world.to_euler()],round(o.matrix_world.to_scale().x,5),o['k']] for o in KI],open(OUTD+'kern.json','w'))
bpy.ops.wm.save_as_mainfile(filepath=OUTD+'baked.blend'); log('saved')
