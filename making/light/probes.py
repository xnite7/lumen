# what light arrives at every spot you can stand in the lobby, from every side: small white balls on a grid, fitted to 9 numbers a colour
import bpy,numpy as np,time,json,sys,math
t0=time.time(); bpy.ops.wm.open_mainfile(filepath='/home/claude/cine2/out/baked.blend'); S=bpy.context.scene
import os
for q in bpy.data.images:
    p=bpy.path.abspath(q.filepath)
    if q.filepath and not os.path.exists(p):
        p2=p.replace('/cine2/out/','/cine2/')
        if os.path.exists(p2): q.filepath=p2; q.reload()
        else: print('lost',q.name,p)
print('objects',len(bpy.data.objects),'lights',len(bpy.data.lights),S.render.engine,round(time.time()-t0),flush=True)
X=np.arange(-4.9,11.0,1.05); Y=np.arange(-.2,12.1,1.05); Z=np.array([.22,.80,1.5]); G=np.array([(x,y,z) for z in Z for y in Y for x in X]); print(len(X),len(Y),len(G))
# fibonacci ball
n=40; i=np.arange(n)+.5; ph=np.arccos(1-2*i/n); th=np.pi*(1+5**.5)*i; D=np.stack([np.cos(th)*np.sin(ph),np.sin(th)*np.sin(ph),np.cos(ph)],1); r=.03; h=.006
V=[];F=[]
for g in G:
    for d in D:   # a tiny tile facing each way
        t=np.cross(d,[0,0,1.] if abs(d[2])<.8 else [1.,0,0]); t/=np.linalg.norm(t); b=np.cross(d,t); c=g+d*r; k=len(V); V+=[c-t*h-b*h,c+t*h-b*h,c+b*h]; F.append((k,k+1,k+2))
me=bpy.data.meshes.new('PRB'); me.from_pydata(np.array(V).tolist(),[],F); o=bpy.data.objects.new('PRB',me); S.collection.objects.link(o); N=np.empty(len(F)*3); me.polygons.foreach_get('normal',N); N=N.reshape(-1,3); fl=(N*np.tile(D,(len(G),1))).sum(1); print('facing',fl.min(),fl.max())
m=bpy.data.materials.new('w'); m.use_nodes=True; m.node_tree.nodes['Principled BSDF'].inputs['Base Color'].default_value=(.8,.8,.8,1); me.materials.append(m); a=me.color_attributes.new(name='L',type='FLOAT_COLOR',domain='POINT'); me.color_attributes.active_color=a
c=S.cycles; S.render.engine='CYCLES'; c.samples=int(sys.argv[1]) if len(sys.argv)>1 else 96; c.max_bounces=5; c.diffuse_bounces=4; c.glossy_bounces=1; c.use_denoising=False; c.sample_clamp_indirect=4; b=S.render.bake; b.use_pass_direct=b.use_pass_indirect=True; b.use_pass_color=False
o.visible_shadow=False; o.visible_diffuse=False; o.visible_glossy=False
bpy.ops.object.select_all(action='DESELECT'); o.select_set(True); bpy.context.view_layer.objects.active=o; bpy.ops.object.bake(type='DIFFUSE',target='VERTEX_COLORS'); print('baked',round(time.time()-t0),flush=True)
C=np.empty(len(V)*4,'f4'); a.data.foreach_get('color',C); C=C.reshape(-1,3,4)[...,:3].mean(1).reshape(len(G),n,3)
np.savez('probes.npz',C=C,D=D,G=G,X=X,Y=Y,Z=Z); print(C.mean((1,2)).reshape(len(Z),len(Y),len(X))[1].round(2))
