import bpy,sys,os,math,numpy as np
sys.path.insert(0,'/home/claude/cine3/doll'); from extras import *
TX='/home/claude/cine3/doll/tex/'; ART='/home/claude/cine2/'
TILE=dict(knit=.19,felt=.24,cord=.17,denim=.15,cotton=.13,rib=.15,ply=1)
def hx(h): h=h.lstrip('#'); return tuple((int(h[i:i+2],16)/255)**2.2 for i in(0,2,4))+(1,)
def cloth(name,fab,col,decal=None,sheen=.5,bump=1.0):
    m=bpy.data.materials.new(name); m.use_nodes=True; N,L=m.node_tree.nodes,m.node_tree.links; b=N['Principled BSDF']; b.inputs['Base Color'].default_value=hx(col)
    if fab=='yarn': fab='ply'
    if fab in TILE:
        uv=N.new('ShaderNodeUVMap'); mp=N.new('ShaderNodeMapping'); mp.inputs['Scale'].default_value=(1/TILE[fab],)*3 if fab!='ply' else (1,.22,1); L.new(uv.outputs[0],mp.inputs[0]); a=N.new('ShaderNodeTexImage'); a.image=bpy.data.images.load(TX+fab+'_a.png',check_existing=True); a.image.colorspace_settings.name='Non-Color'; n=N.new('ShaderNodeTexImage'); n.image=bpy.data.images.load(TX+fab+'_n.png',check_existing=True); n.image.colorspace_settings.name='Non-Color'; L.new(mp.outputs[0],a.inputs[0]); L.new(mp.outputs[0],n.inputs[0]); s=N.new('ShaderNodeSeparateColor'); L.new(a.outputs[0],s.inputs[0]); mx=N.new('ShaderNodeMix'); mx.data_type='RGBA'; mx.blend_type='MULTIPLY'; mx.inputs[0].default_value=1; mx.inputs[6].default_value=hx(col); cr=N.new('ShaderNodeCombineColor'); [L.new(s.outputs[0],cr.inputs[i]) for i in range(3)]; L.new(cr.outputs[0],mx.inputs[7]); out=mx.outputs[2]
        if decal:
            f,cx,cz,wd=decal; tc=N.new('ShaderNodeTexCoord'); mm=N.new('ShaderNodeMapping'); im=bpy.data.images.load(f,check_existing=True); asp=im.size[0]/im.size[1]; mm.inputs['Location'].default_value=(.5-cx/wd,.5-cz/wd*asp,0); mm.inputs['Scale'].default_value=(1/wd,asp/wd,0); sx=N.new('ShaderNodeSeparateXYZ'); L.new(tc.outputs['Object'],sx.inputs[0]); cb=N.new('ShaderNodeCombineXYZ'); L.new(sx.outputs[0],cb.inputs[0]); L.new(sx.outputs[2],cb.inputs[1]); L.new(cb.outputs[0],mm.inputs[0]); dt=N.new('ShaderNodeTexImage'); dt.image=im; dt.extension='CLIP'; L.new(mm.outputs[0],dt.inputs[0]); fr=N.new('ShaderNodeMath'); fr.operation='LESS_THAN'; fr.inputs[1].default_value=0; L.new(sx.outputs[1],fr.inputs[0]); ml=N.new('ShaderNodeMath'); ml.operation='MULTIPLY'; L.new(dt.outputs[1],ml.inputs[0]); L.new(fr.outputs[0],ml.inputs[1]); ink=N.new('ShaderNodeMix'); ink.data_type='RGBA'; ink.blend_type='MULTIPLY'; ink.inputs[0].default_value=1; L.new(dt.outputs[0],ink.inputs[6]); L.new(cr.outputs[0],ink.inputs[7]); m2=N.new('ShaderNodeMix'); m2.data_type='RGBA'; L.new(ml.outputs[0],m2.inputs[0]); L.new(out,m2.inputs[6]); L.new(ink.outputs[2],m2.inputs[7]); out=m2.outputs[2]
        L.new(out,b.inputs['Base Color']); nm=N.new('ShaderNodeNormalMap'); nm.inputs[0].default_value=bump; L.new(n.outputs[0],nm.inputs[1]); L.new(nm.outputs[0],b.inputs['Normal']); b.inputs['Roughness'].default_value=.92; b.inputs['Sheen Weight'].default_value=sheen; b.inputs['Sheen Roughness'].default_value=.45; b.inputs['Sheen Tint'].default_value=tuple(min(1,.35+.65*c) for c in hx(col)[:3])+(1,)
    elif fab=='yarn':
        uv=N.new('ShaderNodeUVMap'); w=N.new('ShaderNodeTexWave'); mp=N.new('ShaderNodeMapping'); mp.inputs['Scale'].default_value=(3,.62,1); L.new(uv.outputs[0],mp.inputs[0]); w.wave_type='BANDS'; w.bands_direction='DIAGONAL'; w.inputs['Scale'].default_value=.62; w.inputs['Distortion'].default_value=.4; L.new(mp.outputs[0],w.inputs[0]); r=N.new('ShaderNodeMapRange'); r.inputs[3].default_value=.42; r.inputs[4].default_value=1.05; L.new(w.outputs[1],r.inputs[0]); mx=N.new('ShaderNodeMix'); mx.data_type='RGBA'; mx.blend_type='MULTIPLY'; mx.inputs[0].default_value=1; mx.inputs[6].default_value=hx(col); L.new(r.outputs[0],mx.inputs[7]); L.new(mx.outputs[2],b.inputs['Base Color']); bp=N.new('ShaderNodeBump'); bp.inputs[0].default_value=.8; bp.inputs[1].default_value=.004; L.new(w.outputs[1],bp.inputs[2]); L.new(bp.outputs[0],b.inputs['Normal']); b.inputs['Roughness'].default_value=.95; b.inputs['Sheen Weight'].default_value=.6
    elif fab=='gloss': b.inputs['Roughness'].default_value=.18; b.inputs['Coat Weight'].default_value=.5
    elif fab=='matte': b.inputs['Roughness'].default_value=.8
    elif fab=='metal': b.inputs['Metallic'].default_value=1; b.inputs['Roughness'].default_value=.28
    return m
def put(pieces,mats,loc,rot=0,name='d'):
    by={}
    for p in pieces: by.setdefault(p.cloth,[]).append(p)
    e=bpy.data.objects.new(name,None); bpy.context.collection.objects.link(e); e.location=loc; e.rotation_euler[2]=rot
    for c,L in by.items():
        V=np.concatenate([p.V for p in L]); UV=np.concatenate([p.UV for p in L]); F=[]; k=0
        for p in L: F+=[tuple(i+k for i in f) for f in p.F]; k+=len(p.V)
        me=bpy.data.meshes.new(c); me.from_pydata(V.tolist(),[],F); u=me.uv_layers.new(name='UVMap'); li=np.empty(len(me.loops),'i4'); me.loops.foreach_get('vertex_index',li); u.uv.foreach_set('vector',UV[li].astype('f4').ravel()); me.shade_smooth(); o=bpy.data.objects.new(c,me); bpy.context.collection.objects.link(o); o.parent=e; me.materials.append(mats[c])
    return e
def look(o,t): 
    from mathutils import Vector; o.rotation_euler=(Vector(t)-o.location).to_track_quat('-Z','Y').to_euler()
def light(loc,to,size,power,col):
    l=bpy.data.lights.new('l','AREA'); l.size=size; l.energy=power; l.color=col; o=bpy.data.objects.new('l',l); bpy.context.collection.objects.link(o); o.location=loc; look(o,to)
def stage():
    bpy.ops.wm.read_factory_settings(use_empty=True); S=bpy.context.scene; S.render.engine='CYCLES'; S.cycles.samples=int(os.environ.get('SPP','48')); S.cycles.use_denoising=True; S.cycles.max_bounces=5; S.view_settings.view_transform='AgX'; S.view_settings.look='AgX - Medium High Contrast'; w=bpy.data.worlds.new('w'); S.world=w; w.use_nodes=True; w.node_tree.nodes['Background'].inputs[0].default_value=(.05,.035,.022,1); w.node_tree.nodes['Background'].inputs[1].default_value=1
    def pl(name,tex,sz,rep,rot,loc,tint=(1,1,1),rough=.8,nrm=None):
        bpy.ops.mesh.primitive_plane_add(size=1,location=loc,rotation=rot); o=bpy.context.object; o.scale=(sz[0],sz[1],1); m=bpy.data.materials.new(name); m.use_nodes=True; N,L=m.node_tree.nodes,m.node_tree.links; t=N.new('ShaderNodeTexImage'); t.image=bpy.data.images.load(tex); c=N.new('ShaderNodeTexCoord'); mp=N.new('ShaderNodeMapping'); mp.inputs['Scale'].default_value=(*rep,1); L.new(c.outputs['UV'],mp.inputs[0]); L.new(mp.outputs[0],t.inputs[0]); mx=N.new('ShaderNodeMix'); mx.data_type='RGBA'; mx.blend_type='MULTIPLY'; mx.inputs[0].default_value=1; mx.inputs[7].default_value=(*tint,1); L.new(t.outputs[0],mx.inputs[6]); L.new(mx.outputs[2],N['Principled BSDF'].inputs['Base Color']); N['Principled BSDF'].inputs['Roughness'].default_value=rough; o.data.materials.append(m)
    pl('floor',ART+'art/carpet_d.jpg',(9,6),(5.6,3.7),(0,0,0),(0,1,0)); pl('wall',ART+'assets/tex/floral_jacquard_d.jpg',(9,3),(9,3),(math.pi/2,0,0),(0,1.5,2.4),(.10,.24,.14)); pl('wood',ART+'assets/tex/dark_wood_d.jpg',(9,.95),(6,.7),(math.pi/2,0,0),(0,1.44,.475),(1.5,.62,.36),.45)
    light((-1.9,-2.6,2.9),(0,0,1.1),1.3,150,(1,.88,.72)); light((2.6,-1.6,1.9),(0,0,1.0),1.6,52,(.80,.88,1)); light((1.6,1.1,2.7),(0,0,1.25),.7,60,(1,.72,.45)); light((-1.8,1.0,2.4),(0,0,1.2),.6,34,(1,.76,.5)); return S
def shot(S,path,loc,to,lens,w,h):
    c=bpy.data.cameras.new('c'); o=bpy.data.objects.new('c',c); bpy.context.collection.objects.link(o); o.location=loc; look(o,to); c.lens=lens; c.dof.use_dof=False; S.camera=o; S.render.resolution_x=w; S.render.resolution_y=h; S.render.filepath=path; bpy.ops.render.render(write_still=True)
BASE=dict(skin=('felt','#c99a6b'),thread=('matte','#efe3c8'),sew=('matte','#efe3c8'),button=('gloss','#2a1a14'),hole=('matte','#080504'),bead=('gloss','#0c0a0a'),mouth=('yarn','#6b2018'),nose=('felt','#b06a48'),brow=('yarn','#3a2216'),yarn=('yarn','#5a2f1a'),shirt=('cotton','#efe6d2'),trim=('rib','#b3402c'),trousers=('denim','#2f4a78'),shoe=('felt','#b8372a'),sole=('matte','#efe4cc'),beanie=('knit','#d79a2b'),beaniecuff=('rib','#d79a2b'),lid=('felt','#a8734a'),thread2=('matte','#b3402c'),brass=('metal','#d9a441'),collar=('felt','#1c1614'),frame=('gloss','#1a1210'))
def dress(**k): d={**BASE,**k}; return{n:cloth(n,*v) for n,v in d.items()}
