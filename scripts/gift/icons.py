# three Christmas icons for couch. python icons.py OUT SIZE SAMPLES a|b|c…
import sys, os
argv = sys.argv; which = argv[4:]; sys.argv = [argv[0], argv[1], argv[2], argv[3]]
src = open('/home/claude/gift/scene.py').read().split("# ---- the floor, the lights")[0]
exec(src)
def area(name, loc, at, size, power, col, sy=None):
    l = bpy.data.lights.new(name, 'AREA'); l.shape = 'RECTANGLE'; l.size = size; l.size_y = sy or size; l.energy = power; l.color = col
    o = bpy.data.objects.new(name, l); COL.objects.link(o); o.location = loc
    o.rotation_euler = (Vector(at) - Vector(loc)).to_track_quat('-Z', 'Y').to_euler(); return o
w = bpy.data.worlds.new('w'); sc.world = w; w.use_nodes = True
cam_d = bpy.data.cameras.new('cam'); cam_d.type = 'ORTHO'; cam = bpy.data.objects.new('cam', cam_d); COL.objects.link(cam); sc.camera = cam
r = sc.render; r.engine = 'CYCLES'; c = sc.cycles
c.samples = int(argv[3]); c.use_adaptive_sampling = True; c.adaptive_threshold = .02; c.use_denoising = True; c.max_bounces = 8
r.resolution_x = r.resolution_y = int(argv[2]); r.image_settings.file_format = 'PNG'
sc.view_settings.view_transform = 'AgX'; sc.view_settings.look = 'AgX - Medium High Contrast'; sc.view_settings.exposure = .35
def hide(*os_):
    for o in os_: o.hide_render = True
def bg(col, s=1): w.node_tree.nodes['Background'].inputs[0].default_value = (*col, 1); w.node_tree.nodes['Background'].inputs[1].default_value = s
def shot(n): r.filepath = f'{argv[1]}/{n}.png'; bpy.ops.render.render(write_still=True); print('ICON', n, flush=True)

lids = LID[1:]
hide(*BASE, *TIS, lid)
wh = which[0]
if wh == 'a':
    # a present seen from above: the paper, its ribbon, and couch pinned on the front of it
    bpy.ops.mesh.primitive_plane_add(size=8, location=(0, 0, T - .008)); bpy.context.object.data.materials.append(PAPER)
    hide(*[o for o in lids if o.name.startswith('lid-')])
    def rib(n, ax, at):
        rows = [[Vector((a, at + .15 * (2 * j / 6 - 1), T + .001 + .003 * math.sin(a * 2))) if ax == 'x' else Vector((at - .15 * (2 * j / 6 - 1), a, T + .007)) for j in range(7)] for a in [i / 40 * 6 - 3 for i in range(41)]]
        return sheet(n, rows, SATIN, .006, 1)
    X, Y = .56, .60
    rib('rx', 'x', Y); rib('ry', 'y', X)
    for o in lids:
        if not o.name.startswith('lid-'): o.matrix_world = Matrix.Translation((X, Y, 0)) @ Matrix.Diagonal((.62, .62, .62, 1)) @ Matrix.Translation((0, 0, T / .62 - T)) @ o.matrix_world
    rig.location = (-.13, -.20, T + .13); rig.rotation_euler = (0, 0, math.radians(5)); rig.scale = (.90,) * 3
    cam.location = (0, 0, 6); cam_d.ortho_scale = 2.2
    area('k', (-3.0, 2.6, 5.0), (0, 0, T), 1.7, 260, (1, .95, .88)); area('f', (3, -3, 5), (0, 0, T), 3, 70, (.85, .9, 1)); area('r', (2.6, 3.2, 2.2), (0, 0, T), 1.2, 70, (1, .8, .6))
    shot('a')
if wh == 'b':
    # couch out in the snow at night, under a cap of it, in a Santa hat
    hide(*lids); bg((.004, .006, .012))
    SNOW, n, l, p = mat('snow', Base_Color=(.92, .95, 1, 1), Roughness=.55); p.inputs['Subsurface Weight'].default_value = .6; p.inputs['Subsurface Radius'].default_value = (.05, .06, .08)
    nt = n.new('ShaderNodeTexNoise'); nt.inputs['Scale'].default_value = 60; nt.inputs['Detail'].default_value = 5
    bump(n, l, p, nt.outputs['Fac'], .35, .012)
    rig.location = (0, 0, 0); rig.rotation_euler = (math.radians(90), 0, 0); rig.scale = (1.0,) * 3
    # snow lying along the tops of its back, its arms and its seat: found by dropping flakes on the outline
    dg = bpy.context.evaluated_depsgraph_get(); sc.view_layers[0].update()
    mb = bpy.data.metaballs.new('sn'); mb.resolution = .012; mb.render_resolution = .010; mb.threshold = .25; mb.materials.append(SNOW)
    mo = bpy.data.objects.new('sn', mb); COL.objects.link(mo)
    rr = random.Random(4)
    pts = [P(b[0]) for s_ in subs for b in s_]
    top = {}
    N = 230; hits = []
    ev = back.evaluated_get(dg)
    M_ = back.matrix_world; Mi = M_.inverted()
    for i in range(N):
        x = -.80 + 1.60 * i / (N - 1)
        o_, d_ = Mi @ Vector((x, .055, 3)), (Mi.to_3x3() @ Vector((0, 0, -1))).normalized()
        ok, hit, nn, _ = ev.ray_cast(o_, d_)
        hits.append((M_ @ hit) if ok else None)
    # runs without a step in them: each a drift of its own, thick in the middle and thin at its ends
    runs = [[]]
    for q in hits:
        if q is None or (runs[-1] and abs(q.z - runs[-1][-1].z) > .035): runs.append([])
        if q is not None: runs[-1].append(q)
    for run in runs:
        if len(run) < 5: continue
        n_ = len(run)
        for i, q in enumerate(run):
            u = i / (n_ - 1); end = min(1, min(u, 1 - u) * n_ / 16) ** .5
            k_ = (.62 + .38 * noise.noise(Vector((q.x * 4.2, 3.7, 1))) + .10 * noise.noise(Vector((q.x * 13, 1, 5)))) * (.45 + .55 * end)
            for y_ in (-.045, .0, .045):
                e = mb.elements.new(); e.co = (q.x, y_, q.z - .004 + .034 * k_); e.radius = .070 + .058 * k_
    # the hat
    RED, n, l, p = mat('hat', Base_Color=(.40, .004, .010, 1), Roughness=.9, Sheen_Weight=.35, Sheen_Roughness=.5, Sheen_Tint=(1, .12, .12, 1))
    nt = n.new('ShaderNodeTexNoise'); nt.inputs['Scale'].default_value = 90; bump(n, l, p, nt.outputs['Fac'], .35, .01)
    rows = []
    for i in range(46):
        t = i / 45; rad = .315 * (1 - t) ** .85 * (1 + .10 * math.sin(t * 9)) + .030
        ctr = Vector((.02 - .62 * max(0, t - .30) ** 1.5, 0, .60 * math.sin(min(1, t * 1.02) * 2.05)))
        rows.append([ctr + Vector((math.cos(a) * rad * (1 + .045 * math.sin(a * 5 + t * 8)), math.sin(a) * rad * .72, .10 * math.cos(a) * t)) for a in [math.tau * j / 40 for j in range(41)]])
    hat = sheet('hat', rows, RED, .012, 1)
    FUR, *_ = mat('fur', Base_Color=(.93, .92, .90, 1), Roughness=.9, Sheen_Weight=.6)
    def fluff(n_, rows_, count, long):
        o = sheet(n_, rows_, FUR, 0.0001, 0); o.modifiers.clear()
        o.modifiers.new('h', 'PARTICLE_SYSTEM'); ps = o.particle_systems[0]; st = ps.settings
        st.type = 'HAIR'; st.count = count; st.hair_length = long; st.hair_step = 4; st.child_type = 'INTERPOLATED'; st.rendered_child_count = 14; st.child_length = 1
        st.roughness_2 = .03; st.roughness_endpoint = .05; st.clump_factor = .25; st.root_radius = .22; st.tip_radius = .03; st.radius_scale = .01; st.factor_random = .02; return o
    ring = [[Vector((math.cos(a) * (.335 + .062 * math.cos(b)), math.sin(a) * (.25 + .062 * math.cos(b)), .062 * math.sin(b))) for b in [-math.tau * k_ / 14 for k_ in range(15)]] for a in [math.tau * j / 60 for j in range(61)]]
    trim = fluff('trim', ring, 5200, .055)
    tip = rows[-1][0] * .5 + rows[-1][20] * .5
    ball = [[tip + Vector((math.sin(v) * math.cos(u), math.sin(v) * math.sin(u), math.cos(v))) * .085 + Vector((-.03, 0, -.05)) for v in [math.pi * k_ / 12 for k_ in range(13)]] for u in [math.tau * j / 24 for j in range(25)]]
    pom = fluff('pom', ball, 2600, .055)
    hr = bpy.data.objects.new('hr', None); COL.objects.link(hr)
    for o in (hat, trim, pom): o.parent = hr
    hr.location = (-.27, -.01, .56); hr.rotation_euler = (0, math.radians(-13), 0); hr.scale = (.86,) * 3
    CLEAR = 'clear' in which
    # snow in the air, out of focus
    for i in range(0 if CLEAR else 46):
        bpy.ops.mesh.primitive_uv_sphere_add(segments=10, ring_count=8, radius=rr.uniform(.008, .022), location=(rr.uniform(-1.3, 1.3), rr.uniform(-3.4, 2.6), rr.uniform(-1.2, 1.4))); bpy.context.object.data.materials.append(SNOW)
    cam_d.type = 'PERSP'; cam_d.lens = 75; cam.location = (0, -4.75, .17); cam.rotation_euler = (math.radians(90), 0, 0)
    cam_d.dof.use_dof = True; cam_d.dof.focus_distance = 4.70; cam_d.dof.aperture_fstop = .22
    area('k', (-2.2, -3.4, 2.6), (0, 0, 0), 1.8, 270, (1, .96, .92)); area('f', (1.8, -4.4, .4), (0, 0, 0), 2.4, 45, (.9, .94, 1)); area('r', (2.6, 1.8, 2.4), (0, 0, .1), 1.4, 170, (.62, .76, 1)); area('l', (-2.6, 1.6, .6), (0, 0, 0), 1, 60, (.7, .82, 1))
    # the night behind: deep blue, lighter low down
    BGM, n, l, p = mat('sky'); p.inputs['Base Color'].default_value = (0, 0, 0, 1); p.inputs['Specular IOR Level'].default_value = 0
    g_ = n.new('ShaderNodeTexGradient'); tc = n.new('ShaderNodeTexCoord'); mp = n.new('ShaderNodeMapping'); mp.inputs['Rotation'].default_value = (0, 0, math.radians(90)); l.new(tc.outputs['UV'], mp.inputs['Vector']); l.new(mp.outputs['Vector'], g_.inputs['Vector'])
    rp = n.new('ShaderNodeValToRGB'); rp.color_ramp.elements[0].color = (.004, .010, .032, 1); rp.color_ramp.elements[1].color = (.040, .100, .250, 1); l.new(g_.outputs['Color'], rp.inputs['Fac']); l.new(rp.outputs['Color'], p.inputs['Emission Color']); p.inputs['Emission Strength'].default_value = 1
    bpy.ops.mesh.primitive_plane_add(size=7.5, location=(0, 4, 0), rotation=(math.radians(90), 0, 0)); bpy.context.object.data.materials.append(BGM)
    if CLEAR: bpy.context.object.hide_render = True; r.film_transparent = True; r.image_settings.color_mode = 'RGBA'; cam_d.dof.use_dof = False
    shot('b-clear' if CLEAR else 'b')
if wh == 'c':
    # a glass bauble with couch on it, fairy lights far behind
    hide(*lids, soft, back); bg((.002, .002, .003))
    env = n = w.node_tree.nodes.new('ShaderNodeTexEnvironment')
    env.image = bpy.data.images.load('/home/claude/bl/lib/python3.13/site-packages/bpy/5.3/datafiles/studiolights/world/studio.exr')
    lp = w.node_tree.nodes.new('ShaderNodeLightPath'); mx = w.node_tree.nodes.new('ShaderNodeMixShader'); b2 = w.node_tree.nodes.new('ShaderNodeBackground'); b2.inputs[1].default_value = .55
    lk_ = w.node_tree.links; lk_.new(env.outputs[0], b2.inputs[0]); lk_.new(lp.outputs['Is Camera Ray'], mx.inputs[0]); lk_.new(b2.outputs[0], mx.inputs[1]); lk_.new(w.node_tree.nodes['Background'].outputs[0], mx.inputs[2]); lk_.new(mx.outputs[0], w.node_tree.nodes['World Output'].inputs[0])
    GLASS, n, l, p = mat('glass', Base_Color=(.42, .004, .012, 1), Metallic=.75, Roughness=.10, Coat_Weight=1, Coat_Roughness=.02)
    # couch, printed on it in white
    im = bpy.data.images.load('/home/claude/gift/print.png'); tx = n.new('ShaderNodeTexImage'); tx.image = im; tx.extension = 'CLIP'
    tc = n.new('ShaderNodeTexCoord'); mp = n.new('ShaderNodeMapping'); l.new(tc.outputs['Object'], mp.inputs['Vector'])
    mp.inputs['Rotation'].default_value = (math.radians(-90), 0, 0); mp.inputs['Scale'].default_value = (.66, .66, .66); mp.inputs['Location'].default_value = (.5, .5, 0)
    l.new(mp.outputs['Vector'], tx.inputs['Vector'])
    ink = n.new('ShaderNodeBsdfPrincipled'); ink.inputs['Base Color'].default_value = (.93, .92, .9, 1); ink.inputs['Roughness'].default_value = .35; ink.inputs['Coat Weight'].default_value = .8; ink.inputs['Coat Roughness'].default_value = .05
    front = n.new('ShaderNodeSeparateXYZ'); l.new(tc.outputs['Object'], front.inputs[0]); lt = n.new('ShaderNodeMath'); lt.operation = 'LESS_THAN'; lt.inputs[1].default_value = 0; l.new(front.outputs['Y'], lt.inputs[0])
    mu = n.new('ShaderNodeMath'); mu.operation = 'MULTIPLY'; l.new(tx.outputs['Alpha'], mu.inputs[0]); l.new(lt.outputs[0], mu.inputs[1])
    ms = n.new('ShaderNodeMixShader'); l.new(mu.outputs[0], ms.inputs[0]); l.new(p.outputs[0], ms.inputs[1]); l.new(ink.outputs[0], ms.inputs[2]); l.new(ms.outputs[0], n['Material Output'].inputs[0])
    bpy.ops.mesh.primitive_uv_sphere_add(segments=128, ring_count=64, radius=1); s_ = bpy.context.object; s_.data.materials.append(GLASS)
    for f in s_.data.polygons: f.use_smooth = True
    GOLD, *_ = mat('goldcap', Base_Color=(.90, .60, .24, 1), Metallic=1, Roughness=.22)
    prof = [(0, 1.20), (.10, 1.20), (.155, 1.17), (.165, 1.10), (.165, .985), (.19, .975), (.19, .95)]
    rows = [[Vector((rad * (1 + (.03 * math.cos(a * 18) if .98 < z < 1.12 else 0)) * math.cos(a), rad * (1 + (.03 * math.cos(a * 18) if .98 < z < 1.12 else 0)) * math.sin(a), z)) for a in [math.tau * j / 144 for j in range(145)]] for rad, z in prof]
    sheet('cap', rows, GOLD, .012, 1)
    bpy.ops.mesh.primitive_torus_add(major_radius=.085, minor_radius=.014, location=(0, 0, 1.27), rotation=(math.radians(90), 0, 0)); bpy.context.object.data.materials.append(GOLD)
    rr = random.Random(9)
    for i in range(30):
        col = rr.choice([(1, .62, .25), (1, .55, .2), (1, .7, .4), (1, .25, .12), (.3, .9, .35)]); m, n, l, p = mat('fl', Base_Color=(0, 0, 0, 1)); p.inputs['Emission Color'].default_value = (*col, 1); p.inputs['Emission Strength'].default_value = rr.uniform(20, 60)
        bpy.ops.mesh.primitive_uv_sphere_add(segments=12, ring_count=8, radius=.035, location=(rr.uniform(-4, 4), rr.uniform(6, 11), rr.uniform(-4, 4))); bpy.context.object.data.materials.append(m)
    cam_d.type = 'PERSP'; cam_d.lens = 98; cam.location = (0, -7.4, .10); cam.rotation_euler = (math.radians(90), 0, 0)
    cam_d.dof.use_dof = True; cam_d.dof.focus_distance = 6.5; cam_d.dof.aperture_fstop = .30
    area('k', (-3.2, -4.2, 4.2), (0, 0, 0), 2.0, 420, (1, .97, .92), 2.6); area('r', (3.8, 1.2, 1.6), (0, 0, 0), 1.2, 260, (1, .72, .45), 3)
    shot('c')
