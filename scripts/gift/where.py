import sys; sys.argv=['x','/tmp','1080','1']
exec(open('scripts/gift/scene.py').read().split('import time\n')[0].replace('__file__','"scripts/gift/scene.py"'))
from bpy_extras.object_utils import world_to_camera_view as wv
sc.frame_set(143); bpy.context.view_layer.update()
k=PW*BR/800; pts=[]
for px in (0,180,360,540,720):
    for py in (1,120,230,340,462):
        x=(px-360)*k; y=-(py-241)*k; z=math.sqrt(BR**2-x*x-y*y); c=wv(sc,cam,rig.matrix_world@Vector((x,y,z))); pts.append((c.x,1-c.y))
print('PRINT', min(p[0] for p in pts), min(p[1] for p in pts), max(p[0] for p in pts), max(p[1] for p in pts))
