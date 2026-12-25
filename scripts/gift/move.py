# how it all moves (60 a second)
POP, T1, END = 80, 144, 172
cam_d = bpy.data.cameras.new('cam'); cam_d.lens = 66; cam = bpy.data.objects.new('cam', cam_d); COL.objects.link(cam); sc.camera = cam
cam.location = (0, -8.8, 3.1); cam.rotation_euler = (Vector((0, 0, 1.52)) - cam.location).to_track_quat('-Z', 'Y').to_euler()
world_box = bpy.data.objects.new('box', None); COL.objects.link(world_box)
lid_rig = bpy.data.objects.new('lidrig', None); COL.objects.link(lid_rig)
lid_mid = Vector((0, 0, H - LH / 2))
lid_in = bpy.data.objects.new('lidin', None); COL.objects.link(lid_in); lid_in.parent = lid_rig; lid_in.location = -lid_mid
tis_rig = bpy.data.objects.new('tisrig', None); COL.objects.link(tis_rig); tis_rig.parent = world_box; tis_rig.location = (0, 0, H - .55)
for o in BASE: o.parent = world_box
for o in LID: o.parent = lid_in
for o in TIS: o.parent = tis_rig; o.matrix_world = Matrix.Translation((0, 0, -(H - .55))) @ o.matrix_world
TURN = math.radians(31)

def spring(t, resp, damp):
    """0 to 1, a spring let go at t = 0"""
    if t <= 0: return 0.
    w = math.tau / resp
    if damp >= 1: return 1 - math.exp(-w * t) * (1 + w * t)
    wd = w * math.sqrt(1 - damp * damp)
    return 1 - math.exp(-damp * w * t) * (math.cos(wd * t) + damp * w / wd * math.sin(wd * t))
sm = lambda a, b, x: (lambda u: u * u * (3 - 2 * u))(max(0, min(1, (x - a) / (b - a))))
def knock(f, at, long):
    """something inside bumps it: 0, then a few quick shakes dying away"""
    u = (f - at) / long
    return 0. if u <= 0 or u >= 1 else math.sin(u * math.pi) ** .7 * (1 - u) ** .4

def key(o, f, loc=None, rot=None, scale=None):
    if loc is not None: o.location = loc; o.keyframe_insert('location', frame=f)
    if rot is not None: o.rotation_euler = rot; o.keyframe_insert('rotation_euler', frame=f)
    if scale is not None: o.scale = scale; o.keyframe_insert('scale', frame=f)

LAMPS = [(key_l, key_l.data.energy) for key_l in (bpy.data.objects['key'], bpy.data.objects['rim'], bpy.data.objects['riml'], bpy.data.objects['fill'])]
face = cam.rotation_euler.copy()
# the bits that fly out with it: small squares of white and gold paper
WHITEBIT, *_ = mat('bit', Base_Color=(.9, .88, .84, 1), Roughness=.6)
GOLDBIT, *_ = mat('gold', Base_Color=(.95, .62, .22, 1), Metallic=1, Roughness=.28)
bits = []
rnd = random.Random(12)
for i in range(74):
    s_ = rnd.uniform(.012, .030)
    me = bpy.data.meshes.new('bit'); me.from_pydata([(-s_, -s_ * .7, 0), (s_, -s_ * .7, .004), (s_, s_ * .7, 0), (-s_, s_ * .7, -.004)], [], [(0, 1, 2, 3)])
    o = obj('bit', me, GOLDBIT if rnd.random() < .45 else WHITEBIT, False)
    a = rnd.uniform(0, math.tau); r_ = rnd.uniform(.1, .7)
    bits.append((o, Vector((math.cos(a) * r_, math.sin(a) * r_, H - .25)), Vector((math.cos(a) * rnd.uniform(.4, 2.3), math.sin(a) * rnd.uniform(.4, 1.9), rnd.uniform(3.2, 8.6))), rnd.uniform(2.6, 4.2), Vector([rnd.uniform(-14, 14) for _ in range(3)]), rnd.uniform(0, .05)))

for f in range(-1, END + 2):
    t = (f - POP) / 60
    k1, k2 = knock(f, 24, 20), knock(f, 52, 24)
    sh = math.sin(f * 1.02) * (k1 * .55 + k2)
    push = spring(t, .5, .55) - spring(t, .5, 1.)                # (the box gives a little when it goes)
    # the box
    z = .012 * (k1 * .5 + k2) * abs(math.sin(f * .51))
    key(world_box, f, (0, 0, z), (math.radians(1.1) * sh * .5, math.radians(1.3) * sh, TURN + math.radians(1.4) * math.sin(f * .7) * (k1 * .5 + k2)))
    # the lid: rattles, lifts a crack, then goes up and over the back
    if t <= 0:
        lift = .012 * k1 * max(0, math.sin(f * 1.1)) + .050 * k2 * max(0, math.sin(f * .85 - .4))
        lift += .035 * sm(POP - 5, POP, f)
        key(lid_rig, f, lid_mid + Vector((0, 0, z + lift)), (math.radians(1.6) * sh + math.radians(2.6) * k2 * max(0, math.sin(f * .85)), math.radians(1.9) * sh, TURN + math.radians(2) * math.sin(f * .7) * k2))
    else:
        p = lid_mid + Vector((2.05 * t, 4.4 * t, .035 + 5.0 * t - 6.6 * t * t))
        rot = Vector((-4.4 * t, 1.5 * t, 0))
        floor_z = .62
        if p.z < floor_z:                                       # (landed: it stays, tipped against the dark)
            tl = (5.0 + math.sqrt(5.0 ** 2 + 4 * 6.6 * (lid_mid.z + .035 - floor_z))) / 13.2
            p = lid_mid + Vector((2.05 * tl, 4.4 * tl, 0)); p.z = floor_z - .10 * spring(t - tl, .3, .7); rot = Vector((-4.4 * tl, 1.5 * tl, 0))
        key(lid_rig, f, p, (rot.x, rot.y, TURN + .5 * t if p.z > floor_z else TURN + .5 * .8))
    # the tissue comes up after it
    ti = spring(t - .01, .42, .5)
    key(tis_rig, f, scale=(.97 + .03 * ti, .97 + .03 * ti, .60 + .42 * ti))
    # the bauble: pulled up by its thread, turning to show couch, swinging a little from where it's held
    up = spring(t - .03, .86, .72); turn = spring(t - .02, .92, .80)
    sw = math.radians(8.5) * math.exp(-3.6 * max(0, t - .05)) * math.sin(math.tau * max(0, t - .05) / .62) if t > .05 else 0
    hang = 1.32 * BR
    lift_ = spring(t - .005, .40, .86)                           # (it lay on its side in there: the thread stands it up)
    c_ = Vector((0, -.05 * up, .675 + 1.735 * up))
    # (it swings about its ring, not its middle)
    c_ += Vector((math.sin(sw) * hang, 0, (1 - math.cos(sw)) * hang * -1))
    q = face.to_quaternion() @ Euler((0, 0, sw + math.radians(82) * (1 - lift_))).to_quaternion() @ Euler((0, math.radians(-105) * (1 - turn), 0)).to_quaternion()
    rig.rotation_mode = 'QUATERNION'; rig.rotation_quaternion = q; rig.keyframe_insert('rotation_quaternion', frame=f); key(rig, f, c_)
    THREAD.default_value = sm(.05, .28, t) * (1 - sm(T1 - 9, T1 - 1, f)); THREAD.keyframe_insert('default_value', frame=f)
    # the bits
    for o, p0, v0, drag, spin, wait in bits:
        u = max(0, t - wait); e = (1 - math.exp(-drag * u)) / drag
        fall = 1.5 * (u / drag - e / drag * 1) * 2.2
        q = p0 + Vector((v0.x * e, v0.y * e, v0.z * e - fall))
        show = 0.0001 if t <= wait else (1 - sm(.62, 1.15, u))
        key(o, f, q, spin * u, (max(show, .0001),) * 3)
    # light: comes up from black at the start, warm light out of the box, all of it down at the end
    on = sm(-2, 26, f); off = 1 - sm(T1, END - 2, f)
    for o, e in LAMPS: o.data.energy = e * on * off; o.data.keyframe_insert('energy', frame=f)
    for s_ in LIT: s_.default_value = .62 * sm(-.02, .25, t) * off; s_.keyframe_insert('default_value', frame=f)
    for s_ in INK: s_.default_value = .10 * sm(-.02, .25, t) * off; s_.keyframe_insert('default_value', frame=f)
    glow.energy = (6 * k1 + 26 * k2 + 14 * sm(POP - 8, POP, f)) * (t <= 0) + (t > 0) * (95 + 330 * math.exp(-5.5 * max(t, 0))) * off
    glow.keyframe_insert('energy', frame=f)
for o in PULLED:
    for f, h_ in ((0, False), (T1, True)): o.hide_render = h_; o.keyframe_insert('hide_render', frame=f)
sc.render.use_motion_blur = True; sc.render.motion_blur_shutter = .45
if os.environ.get('ALONE'):                                      # couch by itself, see-through round it: what the app flies to its corner
    sc.render.film_transparent = True; sc.render.image_settings.color_mode = 'RGBA'
    for o in BASE + LID + TIS + [floor] + [b[0] for b in bits]: o.visible_camera = False
