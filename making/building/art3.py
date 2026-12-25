# pictures for the screens: what's on the counter (three menus), and the adverts on the walls
import sys; exec(open('/home/claude/cine2/kit.py').read()); A4='/home/claude/cine4/'; AR=A4+'art/'; exec(open(A4+'snacks.py').read())
S2=open('/home/claude/cine2/scene2.py').read(); import time
S.render.engine='CYCLES'; S.cycles.device='CPU'; S.cycles.use_denoising=True; S.cycles.denoiser='OPENIMAGEDENOISE'; S.cycles.samples=int(os.environ.get('SPP','40')); S.view_settings.view_transform='AgX'; S.view_settings.look='AgX - Punchy'
S.render.film_transparent=True; S.render.image_settings.file_format='PNG'; S.render.image_settings.color_mode='RGBA'
W_=bpy.data.worlds.new('w'); S.world=W_; W_.use_nodes=True; bg=W_.node_tree.nodes.get('Background') or W_.node_tree.nodes.new('ShaderNodeBackground'); bg.inputs[0].default_value=(.50,.40,.30,1); bg.inputs[1].default_value=.55
def cam(loc,to,fov): c=bpy.data.cameras.new('c'); c.lens_unit='FOV'; c.angle=math.radians(fov); o=bpy.data.objects.new('c',c); COL.objects.link(o); o.location=loc; o.rotation_euler=(Vector(to)-Vector(loc)).to_track_quat('-Z','Y').to_euler(); S.camera=o
lamp('AREA',(-.5,-.5,.7),9,(1,.86,.66),size=.35,rot=(Vector((.5,.5,-.6))).to_track_quat('-Z','Y').to_euler()); lamp('AREA',(.55,.25,.45),11,(1,.72,.45),size=.25,rot=(Vector((-.55,-.25,-.35))).to_track_quat('-Z','Y').to_euler()); lamp('AREA',(0,-.7,.1),2.0,(1,.94,.86),size=.5,rot=(Vector((0,.7,.0))).to_track_quat('-Z','Y').to_euler())
P={'nachos':((0,0,0),.55,.055,24,(.55,.75)),'hotdog':((0,0,0),.35,.10,24,(.15,.9)),'soda':((0,0,0),.35,.125,28,(.2,.75)),'slush':((0,0,0),.35,.125,28,(.2,.75)),'sweets':((0,0,0),.4,.07,22,(.45,.75)),'choc':((0,0,0),.4,.075,22,(.35,.8))}
S.render.resolution_x=S.render.resolution_y=640
for k,(at,dist,h,fov,(up,_)) in P.items():
    for o in list(OBJ): bpy.data.objects.remove(o)
    OBJ.clear(); put_snack(k,(0,0,0),.35 if k!='sweets' else .45); cam((0,-.62,h+up*.55),(0,0,h),fov); S.render.filepath=A4+f'out/m_{k}.png'; t=time.time(); bpy.ops.render.render(write_still=True); print(k,round(time.time()-t,1),flush=True)
