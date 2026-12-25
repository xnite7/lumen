# The bauble as couch's logo for Christmas: hanging from the top of the window on its thread, drawn at every angle it swings
# through (the light stays where it is as it turns, so it's glass and not a picture being rotated).
# python hang.py OUT SCALE SAMPLES ANGLE…   ANGLE in degrees. One unit of SCALE is one point in the app (a ball 46 points across).
import sys, os
argv = sys.argv; OUT, K, SPP, ANGLES = argv[1], float(argv[2]), argv[3], [float(x) for x in argv[4:]]
here = os.path.dirname(os.path.abspath(__file__))
src = open(here + '/scene.py').read().split('# ---- the floor, the lights')[0].replace('PW = 1.50 ', 'PW = 1.74 ')
sys.argv = [argv[0], OUT, '100', SPP]
exec(src)
for o in BASE + LID + TIS: o.hide_render = True
PT = 2 * BR / 46                                            # one point, in here
WIDE, HIGH, DOWN = 84, 72, 41                               # the picture (from the window's edge down), and how far down the ball's middle is
def area(name, loc, size, power, col, sy=None):
    l = bpy.data.lights.new(name, 'AREA'); l.shape = 'RECTANGLE'; l.size = size; l.size_y = sy or size; l.energy = power; l.color = col
    o = bpy.data.objects.new(name, l); COL.objects.link(o); o.location = loc; o.rotation_euler = (-Vector(loc)).to_track_quat('-Z', 'Y').to_euler(); o.visible_camera = False
area('k', (-2.6, 2.8, 4.2), 2.2, 150, (1, .96, .90)); area('f', (3, -1.5, 4), 3, 40, (.88, .92, 1)); area('r', (2.6, 2.4, -1.6), 1.6, 90, (1, .80, .60))
w = bpy.data.worlds.new('w'); sc.world = w; w.use_nodes = True; w.node_tree.nodes['Background'].inputs[0].default_value = (.02, .02, .022, 1)
_g = bpy.data.materials['glass'].node_tree.nodes['Principled BSDF']; _g.inputs['Base Color'].default_value = (.80, .010, .022, 1); _g.inputs['Metallic'].default_value = .42; _g.inputs['Roughness'].default_value = .16   # (brighter than the big one: it's small, and mostly on black)
for s_ in LIT: s_.default_value = 1.0
for s_ in INK: s_.default_value = .22
THREAD.default_value = 1; mr.inputs[1].default_value = 90; mr.inputs[2].default_value = 91   # (no fading: it's tied to the window)
sp.points[0].co = (0, 1.35 * BR, 0, 1); sp.points[1].co = (0, DOWN * PT + .2, 0, 1); cu.bevel_depth = .55 * PT
cam_d = bpy.data.cameras.new('cam'); cam_d.type = 'ORTHO'; cam_d.ortho_scale = WIDE * PT; cam = bpy.data.objects.new('cam', cam_d); COL.objects.link(cam); sc.camera = cam
cam.location = (0, (DOWN - HIGH / 2) * PT, 8)
r = sc.render; r.engine = 'CYCLES'; c = sc.cycles; c.samples = int(SPP); c.use_adaptive_sampling = True; c.adaptive_threshold = .02; c.use_denoising = True; c.max_bounces = 6
r.film_transparent = True; r.image_settings.file_format = 'PNG'; r.image_settings.color_mode = 'RGBA'
r.resolution_x, r.resolution_y = round(WIDE * K), round(HIGH * K); r.use_persistent_data = True
sc.view_settings.view_transform = 'AgX'; sc.view_settings.look = 'AgX - Medium High Contrast'; sc.view_settings.exposure = .45
rig.rotation_mode = 'QUATERNION'
for i, a in enumerate(ANGLES):
    t = math.radians(a); up = DOWN * PT
    # (it hangs from a point at the window's edge)
    rig.location = (math.sin(t) * up, up - math.cos(t) * up, 0)
    rig.rotation_quaternion = Euler((0, 0, t)).to_quaternion() @ Euler((0, math.radians(1.5 * a), 0)).to_quaternion()
    r.filepath = f'{OUT}/{i:03d}.png'; bpy.ops.render.render(write_still=True); print('HANG', i, a, flush=True)
