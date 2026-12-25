# A gift that opens, and couch pops out of it. Run: python scene.py OUT W SAMPLES frames…  (or "all")
import bpy, bmesh, math, os, sys, re, random
from mathutils import Vector, Matrix, Euler, noise

FPS = 60
random.seed(7)
bpy.ops.wm.read_factory_settings(use_empty=True)
sc = bpy.context.scene
COL = sc.collection

# ------------------------------------------------------------------ materials
def mat(name, **k):
    m = bpy.data.materials.new(name); m.use_nodes = True
    n = m.node_tree.nodes; l = m.node_tree.links
    p = n['Principled BSDF']
    for a, v in k.items():
        p.inputs[a.replace('_', ' ')].default_value = v
    return m, n, l, p

def bump(n, l, p, fac, strength, dist):
    b = n.new('ShaderNodeBump'); b.inputs['Strength'].default_value = strength; b.inputs['Distance'].default_value = dist
    l.new(fac, b.inputs['Height']); l.new(b.outputs['Normal'], p.inputs['Normal'])
    return b

# the wrapping: thick red paper, faintly mottled, a little gloss where it's been pressed
def paper():
    m, n, l, p = mat('paper', Roughness=0.42, Coat_Weight=0.35, Coat_Roughness=0.28)
    tc = n.new('ShaderNodeTexCoord')
    big = n.new('ShaderNodeTexNoise'); big.inputs['Scale'].default_value = 1.3; big.inputs['Detail'].default_value = 3
    fine = n.new('ShaderNodeTexNoise'); fine.inputs['Scale'].default_value = 160; fine.inputs['Detail'].default_value = 4
    l.new(tc.outputs['Object'], big.inputs['Vector']); l.new(tc.outputs['Object'], fine.inputs['Vector'])
    r = n.new('ShaderNodeValToRGB'); r.color_ramp.elements[0].position = 0.3; r.color_ramp.elements[1].position = 0.75
    r.color_ramp.elements[0].color = (0.30, 0.004, 0.010, 1); r.color_ramp.elements[1].color = (0.43, 0.010, 0.017, 1)
    l.new(big.outputs['Fac'], r.inputs['Fac']); l.new(r.outputs['Color'], p.inputs['Base Color'])
    b1 = bump(n, l, p, fine.outputs['Fac'], 0.10, 0.004)
    b2 = n.new('ShaderNodeBump'); b2.inputs['Strength'].default_value = 0.22; b2.inputs['Distance'].default_value = 0.03
    l.new(big.outputs['Fac'], b2.inputs['Height']); l.new(b2.outputs['Normal'], b1.inputs['Normal'])
    return m

# the ribbon: ivory satin, woven across its width
def satin():
    m, n, l, p = mat('satin', Base_Color=(0.80, 0.755, 0.68, 1), Metallic=0.18, Roughness=0.30, Anisotropic=0.85, Sheen_Weight=0.25, Sheen_Roughness=0.35, Specular_IOR_Level=0.75)
    uv = n.new('ShaderNodeUVMap')
    mp = n.new('ShaderNodeMapping'); mp.inputs['Scale'].default_value = (6, 900, 1)
    w = n.new('ShaderNodeTexNoise'); w.inputs['Scale'].default_value = 1; w.inputs['Detail'].default_value = 2
    l.new(uv.outputs['UV'], mp.inputs['Vector']); l.new(mp.outputs['Vector'], w.inputs['Vector'])
    bump(n, l, p, w.outputs['Fac'], 0.10, 0.006)
    tg = n.new('ShaderNodeTangent'); tg.direction_type = 'UV_MAP'
    l.new(tg.outputs['Tangent'], p.inputs['Tangent'])
    return m

PAPER, SATIN = paper(), satin()
INSIDE, *_ = mat('inside', Base_Color=(0.80, 0.74, 0.64, 1), Roughness=0.8)
TISSUE, n_, l_, p_ = mat('tissue', Base_Color=(0.93, 0.90, 0.84, 1), Roughness=0.7, Transmission_Weight=0.0)
p_.inputs['Subsurface Weight'].default_value = 0.5; p_.inputs['Subsurface Radius'].default_value = (0.12, 0.08, 0.05)
COUCH, n_, l_, p_ = mat('couch', Base_Color=(0.93, 0.93, 0.93, 1), Roughness=0.32, Coat_Weight=0.5, Coat_Roughness=0.12)
p_.inputs['Subsurface Weight'].default_value = 0.12; p_.inputs['Subsurface Radius'].default_value = (0.05, 0.05, 0.05)
BACK, *_ = mat('back', Base_Color=(0.006, 0.006, 0.007, 1), Roughness=0.35, Coat_Weight=0.3)
FLOOR, *_ = mat('floor', Base_Color=(0.0015, 0.0015, 0.0018, 1), Roughness=0.24, Specular_IOR_Level=0.35)

# ------------------------------------------------------------------ shapes
def obj(name, me, m, smooth=True):
    o = bpy.data.objects.new(name, me); COL.objects.link(o)
    if m: me.materials.append(m)
    if smooth:
        for f in me.polygons: f.use_smooth = True
    return o

def shell(name, x, y, z0, z1, t, open_top, m, bev=0.022):
    """a box with real walls: open at the top (the base) or at the foot (the lid)"""
    bm = bmesh.new()
    bmesh.ops.create_cube(bm, size=1)
    for v in bm.verts:
        v.co = Vector((v.co.x * 2 * x, v.co.y * 2 * y, z0 + (v.co.z + .5) * (z1 - z0)))
    bm.normal_update()
    lid = [f for f in bm.faces if abs(f.normal.z) > .9 and ((f.normal.z > 0) == open_top)]
    r = bmesh.ops.inset_region(bm, faces=lid, thickness=t)
    f = lid[0]
    e = bmesh.ops.extrude_face_region(bm, geom=[f])
    vs = [v for v in e['geom'] if isinstance(v, bmesh.types.BMVert)]
    bmesh.ops.translate(bm, verts=vs, vec=(0, 0, -(z1 - z0 - t) if open_top else (z1 - z0 - t)))
    bmesh.ops.delete(bm, geom=[f], context='FACES_ONLY') if f.is_valid else None
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    me = bpy.data.meshes.new(name); bm.to_mesh(me); bm.free()
    o = obj(name, me, m)
    b = o.modifiers.new('b', 'BEVEL'); b.width = bev; b.segments = 4; b.limit_method = 'ANGLE'
    w = o.modifiers.new('n', 'WEIGHTED_NORMAL'); w.keep_sharp = True
    return o

def sheet(name, rows, m, thick=0.007, sub=1):
    """a strip from rows of points (along, across), with its own UVs along it, a real thickness and soft edges"""
    nu, nv = len(rows), len(rows[0])
    bm = bmesh.new(); uvl = bm.loops.layers.uv.new('UVMap')
    vs = [[bm.verts.new(p) for p in r] for r in rows]
    for i in range(nu - 1):
        for j in range(nv - 1):
            f = bm.faces.new((vs[i][j], vs[i + 1][j], vs[i + 1][j + 1], vs[i][j + 1]))
            for lp, (a, b) in zip(f.loops, ((i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1))):
                lp[uvl].uv = (a / (nu - 1), b / (nv - 1))
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    me = bpy.data.meshes.new(name); bm.to_mesh(me); bm.free()
    o = obj(name, me, m)
    s = o.modifiers.new('s', 'SOLIDIFY'); s.thickness = thick; s.offset = 0
    if sub:
        d = o.modifiers.new('d', 'SUBSURF'); d.levels = d.render_levels = sub
    return o

B, H, LH, OV = 1.0, 1.36, 0.40, 0.045           # half the box, its height, the lid's height, how far the lid stands out
RW = 0.19                                        # half the ribbon's width
base = shell('base', B, B, 0.0, H, 0.035, True, PAPER)
base.data.materials.append(INSIDE)
lid = shell('lid', B + OV, B + OV, H - LH + 0.02, H + 0.035, 0.03, False, PAPER)
LID = [lid]; BASE = [base]

def strip(name, path, axis, m=SATIN, w=RW, n=7):
    rows = []
    for (a, z) in path:
        rows.append([Vector((a, w * (2 * j / (n - 1) - 1), z)) if axis == 'x' else Vector((-w * (2 * j / (n - 1) - 1), a, z)) for j in range(n)])
    return sheet(name, rows, m)

def bend(pts, r=0.03, k=5):
    """a path of corners, each rounded"""
    out = [pts[0]]
    for a, b, c in zip(pts, pts[1:], pts[2:]):
        A, Bv, C = Vector(a), Vector(b), Vector(c)
        p, q = Bv + (A - Bv).normalized() * r, Bv + (C - Bv).normalized() * r
        for i in range(k + 1):
            t = i / k
            v = (1 - t) ** 2 * p + 2 * t * (1 - t) * Bv + t * t * q
            out.append((v.x, v.y))
    out.append(pts[-1])
    # more points on the long runs, so it can wave a little
    res = []
    for a, b in zip(out, out[1:]):
        d = math.dist(a, b); s = max(1, int(d / 0.12))
        res += [(a[0] + (b[0] - a[0]) * i / s, a[1] + (b[1] - a[1]) * i / s) for i in range(s)]
    return res + [out[-1]]

g = 0.009
L = B + OV + g; T = H + 0.035 + g; F = H - LH + 0.02
for ax in 'xy':
    up = 0.004 if ax == 'y' else 0
    LID.append(strip('lid-' + ax, bend([(-L, F + .004), (-L, T + up), (L, T + up), (L, F + .004)]), ax))
    for s in (-1, 1):
        BASE.append(strip(f'base-{ax}{s}', bend([(s * (B - .035 - g), H - .5), (s * (B - .035 - g), H + g), (s * (B + g), H + g), (s * (B + g), 0.004)], .012, 4), ax))

# ---- the bow: four loops and two tails, gathered into a knot
def loop(name, ang, size, h, w, tilt=0.0, n=56, nv=15, seed=0, twist=0.0):
    """a teardrop: out of the knot over the top, round, and back along the foot"""
    rows = []
    for i in range(n):
        t = i / (n - 1); a = t * math.tau
        out = math.sin(a / 2)                              # 0 at the knot, 1 at the far end
        x = size * (1 - math.cos(a)) / 2
        z = h * math.sin(a) * out ** 0.75 * (1.0 if a < math.pi else 0.72)
        # which way is out of the ribbon here
        a2 = a + 1e-3; o2 = math.sin(a2 / 2)
        dx = size * (1 - math.cos(a2)) / 2 - x; dz = h * math.sin(a2) * max(o2, 0) ** 0.75 * (1.0 if a2 < math.pi else 0.72) - z
        L_ = math.hypot(dx, dz) or 1; nx, nz = -dz / L_, dx / L_
        pinch = 0.34 + 0.66 * out ** 0.8
        near = (1 - out) ** 1.6
        row = []
        for j in range(nv):
            v = 2 * j / (nv - 1) - 1
            f = 0.055 * near * math.cos(v * 7.5 + seed) + 0.016 * math.sin(v * 2.6 + t * 7 + seed) * out - 0.045 * v * v * out
            y = v * w * pinch + twist * out * x * .3
            row.append(Vector((x + nx * f, y, z + nz * f)))
        rows.append(row)
    o = sheet(name, rows, SATIN, 0.009, 1)
    o.matrix_world = Matrix.Translation((0, 0, T + 0.12)) @ Matrix.Rotation(ang, 4, 'Z') @ Matrix.Rotation(-tilt, 4, 'Y') @ Matrix.Rotation(twist, 4, 'X')
    return o

def tail(name, ang, seed, reach=1.16, side=.18):
    """an end of the ribbon: down off the knot, along the lid in one soft wave, over its edge"""
    # its line, seen from the side: (out, up)
    pts = [(0.04, .115), (0.22, .15), (0.42, .075), (0.62, .022), (0.80, .050), (0.95, .035), (L + .012, .004), (L + .045, -.09), (L + .035, -.22), (L + .06, -.32)]
    pts = [p for p in pts if p[0] <= reach + .1]
    def at(t):
        x = t * (len(pts) - 1); i = min(int(x), len(pts) - 2); f = x - i
        g = lambda k: Vector(pts[max(0, min(len(pts) - 1, k))])
        a_, b_, c_, d_ = g(i - 1), g(i), g(i + 1), g(i + 2)
        return .5 * ((2 * b_) + (c_ - a_) * f + (2 * a_ - 5 * b_ + 4 * c_ - d_) * f * f + (3 * b_ - a_ - 3 * c_ + d_) * f ** 3)
    rows = []; n, nv = 60, 13
    for i in range(n):
        t = i / (n - 1); p = at(t); q = at(min(1, t + .01)) - at(max(0, t - .01)); q.normalize()
        pinch = 0.42 + 0.58 * min(1, t * 2.6) ** 0.7
        row = []
        for j in range(nv):
            v = 2 * j / (nv - 1) - 1
            e = at(t - .055 * (1 - abs(v)) * max(0, (t - .9) / .1)) if t > .9 else p      # the notch in its end
            f = 0.030 * (1 - min(1, t * 2.6)) * (1 + math.cos(v * 7 + seed)) + 0.006 * (1 + math.sin(v * 2.4 + t * 5 + seed))
            row.append(Vector((e.x - q.y * f, v * RW * 0.80 * pinch + side * math.sin(t * 2.2) * t, T + .008 + e.y + q.x * f)))
        rows.append(row)
    o = sheet(name, rows, SATIN, 0.009, 1)
    o.matrix_world = Matrix.Rotation(ang, 4, 'Z')
    return o

LID += [
    loop('l1', math.radians(-31), 0.86, 0.30, 0.235, 0.36, seed=.3, twist=.10),
    loop('l2', math.radians(149), 0.86, 0.30, 0.235, 0.36, seed=1.4, twist=-.10),
    loop('l3', math.radians(36), 0.66, 0.26, 0.20, 0.72, seed=2.2, twist=.2),
    loop('l4', math.radians(216), 0.62, 0.25, 0.20, 0.72, seed=3.1, twist=-.2),
    tail('t1', math.radians(-90), .6, side=.42), tail('t2', math.radians(0), 2.0, side=-.42),
]
# the knot: a short band round the middle
rows = []
for i in range(29):
    a = math.tau * i / 28
    rows.append([Vector((0.135 * math.cos(a) * (1 + .1 * abs(v)), v * 0.115 + 0.012 * math.sin(a * 3), 0.095 * math.sin(a) * (1 - .12 * v * v) + 0.006 * math.cos(v * 9 + a * 2))) for v in [2 * j / 8 - 1 for j in range(9)]])
k = sheet('knot', rows, SATIN, 0.014, 1)
k.matrix_world = Matrix.Translation((0, 0, T + 0.135)) @ Matrix.Rotation(math.radians(66), 4, 'Z')
LID.append(k)

# ---- tissue paper, standing up round the inside
def tissue(ang, seed, h=0.40, wide=.86, out=.90):
    n, m = 40, 26; rows = []
    for i in range(n):
        u = i / (n - 1) * 2 - 1; r = []
        for j in range(m):
            v = j / (m - 1)
            p = Vector((u * 1.7 + seed * 5, v * 1.9, seed))
            c = noise.fractal(p * 1.5, 1.0, 2.1, 4) * 0.13 + abs(noise.noise(p * 3.1)) * 0.10
            top = h * (0.72 + 0.4 * noise.noise(Vector((u * 2.1, seed * 9, 0))))
            r.append(Vector((u * (wide - .05 * v), out - 0.16 * (1 - v) + c * 0.55 - 0.02 - 0.18 * max(0, v - .7), H - 0.55 + v * (0.55 + top) - c * .4)))
        rows.append(r)
    o = sheet(f'tissue{seed}', rows, TISSUE, 0.004, 1); o.matrix_world = Matrix.Rotation(ang, 4, 'Z')
    return o
TIS = [tissue(math.radians(a), s, h, w_, o_) for a, s, h, w_, o_ in ((0, .1, .34, .84, .86), (90, .5, .26, .84, .86), (180, .9, .10, .84, .86), (270, 1.3, .24, .84, .86), (45, 1.9, .22, .50, .78), (225, 2.4, .08, .50, .78), (12, 3.3, .20, .60, .62))]

# ---- couch itself: the mark's own outline, as soft pieces on a dark back
d = re.search(r' d="([^"]+)"', open(os.environ.get('COUCH_SVG', '/home/claude/lumen/ios/Couch/AppIcon.icon/Assets/couch.svg')).read()).group(1)
tok = re.findall(r'[MCZ]|-?[\d.]+', d)
subs = []; i = 0
while i < len(tok):
    c = tok[i]
    if c == 'M': subs.append([[(float(tok[i + 1]), float(tok[i + 2])), None, None]]); i += 3; mode = 'C'
    elif c == 'Z': i += 1
    else:
        if c == 'C': i += 1
        x = list(map(float, tok[i:i + 6])); i += 6
        subs[-1][-1][2] = (x[0], x[1]); subs[-1].append([(x[4], x[5]), (x[2], x[3]), None])
SC = 1.52 / 640
cx, cy = 512, 504
P = lambda p: Vector(((p[0] - cx) * SC, -(p[1] - cy) * SC, 0))
def outline(name, m, ext, bev, off):
    cu = bpy.data.curves.new(name, 'CURVE'); cu.dimensions = '2D'; cu.fill_mode = 'BOTH'
    for s in subs:
        if math.dist(s[0][0], s[-1][0]) < 1e-3 and len(s) > 2:
            s[0][1] = s[-1][1]; s = s[:-1]
        sp = cu.splines.new('BEZIER'); sp.bezier_points.add(len(s) - 1); sp.use_cyclic_u = True
        for b, (p, a, z) in zip(sp.bezier_points, s):
            b.co = P(p); b.handle_left = P(a or p); b.handle_right = P(z or p)
    cu.resolution_u = 3; cu.extrude = ext; cu.bevel_depth = bev; cu.bevel_resolution = 5; cu.offset = off
    cu.materials.append(m)
    o = bpy.data.objects.new(name, cu); COL.objects.link(o); return o
# ---- the bauble: red glass, couch printed on the front of it in white, a gold cap, a thread it's pulled up by
BR = 0.66
def bauble():
    m, n, l, p = mat('glass', Base_Color=(.40, .004, .012, 1), Metallic=.80, Roughness=.09, Coat_Weight=1, Coat_Roughness=.02)
    # (the room round it, for it to mirror: only it sees that, the box and the floor stay in the dark)
    tc = n.new('ShaderNodeTexCoord'); env = n.new('ShaderNodeTexEnvironment'); env.image = bpy.data.images.load(os.path.join(STUDIO, 'studio.exr'))
    l.new(tc.outputs['Reflection'], env.inputs['Vector'])
    tint = n.new('ShaderNodeMix'); tint.data_type = 'RGBA'; tint.blend_type = 'MULTIPLY'; tint.inputs[0].default_value = 1
    fr = n.new('ShaderNodeLayerWeight'); fr.inputs['Blend'].default_value = .30
    ramp = n.new('ShaderNodeValToRGB'); ramp.color_ramp.elements[0].color = (.30, .012, .020, 1); ramp.color_ramp.elements[1].color = (.90, .55, .52, 1); ramp.color_ramp.elements[0].position = .15
    l.new(fr.outputs['Facing'], ramp.inputs['Fac']); l.new(env.outputs['Color'], tint.inputs[6]); l.new(ramp.outputs['Color'], tint.inputs[7]); l.new(tint.outputs[2], p.inputs['Emission Color'])
    LIT.append(p.inputs['Emission Strength'])
    # the print
    im = bpy.data.images.load(PRINT); tx = n.new('ShaderNodeTexImage'); tx.image = im; tx.extension = 'CLIP'
    mp = n.new('ShaderNodeMapping'); l.new(tc.outputs['Object'], mp.inputs['Vector'])
    k = 1 / (PW * BR); mp.inputs['Scale'].default_value = (k, k, k); mp.inputs['Location'].default_value = (.5, .5, 0)
    l.new(mp.outputs['Vector'], tx.inputs['Vector'])
    ink = n.new('ShaderNodeBsdfPrincipled'); ink.inputs['Base Color'].default_value = (.95, .95, .95, 1); ink.inputs['Roughness'].default_value = .4; ink.inputs['Coat Weight'].default_value = .7; ink.inputs['Coat Roughness'].default_value = .05
    ink.inputs['Emission Color'].default_value = (1, 1, 1, 1); INK.append(ink.inputs['Emission Strength'])
    sx = n.new('ShaderNodeSeparateXYZ'); l.new(tc.outputs['Object'], sx.inputs[0]); lt = n.new('ShaderNodeMath'); lt.operation = 'GREATER_THAN'; lt.inputs[1].default_value = 0; l.new(sx.outputs['Z'], lt.inputs[0])
    mu = n.new('ShaderNodeMath'); mu.operation = 'MULTIPLY'; l.new(tx.outputs['Alpha'], mu.inputs[0]); l.new(lt.outputs[0], mu.inputs[1])
    ms = n.new('ShaderNodeMixShader'); l.new(mu.outputs[0], ms.inputs[0]); l.new(p.outputs[0], ms.inputs[1]); l.new(ink.outputs[0], ms.inputs[2]); l.new(ms.outputs[0], n['Material Output'].inputs[0])
    return m
STUDIO = os.path.join(bpy.utils.resource_path('LOCAL'), 'datafiles/studiolights/world')
PRINT = os.environ.get('COUCH_PRINT', '/home/claude/lumen/scripts/gift/print.png')
PW = 1.50                                                  # the print's picture, across, in radii
LIT, INK = [], []
# (made facing +Z, up +Y, like the couch before it, so it can be turned to the camera the same way)
rig = bpy.data.objects.new('rig', None); COL.objects.link(rig)
bpy.ops.mesh.primitive_uv_sphere_add(segments=160, ring_count=80, radius=BR); ball = bpy.context.object; ball.data.materials.append(bauble())
for f in ball.data.polygons: f.use_smooth = True
GOLD, *_ = mat('goldcap', Base_Color=(.92, .60, .22, 1), Metallic=1, Roughness=.20); LITG = GOLD.node_tree.nodes['Principled BSDF']
_n, _l = GOLD.node_tree.nodes, GOLD.node_tree.links
_t = _n.new('ShaderNodeTexCoord'); _e = _n.new('ShaderNodeTexEnvironment'); _e.image = bpy.data.images['studio.exr']; _l.new(_t.outputs['Reflection'], _e.inputs['Vector'])
_x = _n.new('ShaderNodeMix'); _x.data_type = 'RGBA'; _x.blend_type = 'MULTIPLY'; _x.inputs[0].default_value = 1; _x.inputs[7].default_value = (.95, .60, .22, 1); _l.new(_e.outputs['Color'], _x.inputs[6]); _l.new(_x.outputs[2], LITG.inputs['Emission Color']); LIT.append(LITG.inputs['Emission Strength'])
prof = [(0, 1.20), (.10, 1.20), (.155, 1.17), (.165, 1.10), (.165, .985), (.19, .975), (.19, .95)]
rows = []
for rad, h_ in prof:
    row = []
    for j in range(145):
        a = math.tau * j / 144; w_ = rad * (1 + (.03 * math.cos(a * 18) if .98 < h_ < 1.12 else 0)) * BR
        row.append(Vector((w_ * math.cos(a), h_ * BR, w_ * math.sin(a))))
    rows.append(row)
cap = sheet('cap', rows, GOLD, .008, 1)
bpy.ops.mesh.primitive_torus_add(major_radius=.085 * BR, minor_radius=.014 * BR, location=(0, 1.27 * BR, 0)); ring = bpy.context.object; ring.data.materials.append(GOLD)
# the thread: gold, going up into the dark
TH, n, l, p = mat('thread', Base_Color=(.95, .70, .34, 1), Metallic=.6, Roughness=.35)
tc = n.new('ShaderNodeTexCoord'); sx = n.new('ShaderNodeSeparateXYZ'); l.new(tc.outputs['Object'], sx.inputs[0])
mr = n.new('ShaderNodeMapRange'); mr.inputs[1].default_value = 1.35 * BR + .25; mr.inputs[2].default_value = 1.35 * BR + 1.05; mr.inputs[3].default_value = 1; mr.inputs[4].default_value = 0; l.new(sx.outputs['Y'], mr.inputs[0])
thr = n.new('ShaderNodeMath'); thr.operation = 'MULTIPLY'; thr.inputs[1].default_value = 1; l.new(mr.outputs[0], thr.inputs[0]); l.new(thr.outputs[0], p.inputs['Alpha']); THREAD = thr.inputs[1]
cu = bpy.data.curves.new('thread', 'CURVE'); cu.dimensions = '3D'; sp = cu.splines.new('POLY'); sp.points.add(1); sp.points[0].co = (0, 1.35 * BR, 0, 1); sp.points[1].co = (0, 1.35 * BR + 1.2, 0, 1); cu.bevel_depth = .0055; cu.materials.append(TH)
thread = bpy.data.objects.new('thread', cu); COL.objects.link(thread)
PULLED = [ball, cap, ring, thread]
for o in PULLED: o.parent = rig

# ---- the floor, the lights
bpy.ops.mesh.primitive_plane_add(size=60); floor = bpy.context.object; floor.data.materials.append(FLOOR)
def area(name, loc, at, size, power, col, sy=None):
    l = bpy.data.lights.new(name, 'AREA'); l.shape = 'RECTANGLE'; l.size = size; l.size_y = sy or size; l.energy = power; l.color = col
    o = bpy.data.objects.new(name, l); COL.objects.link(o); o.location = loc
    o.rotation_euler = (Vector(at) - Vector(loc)).to_track_quat('-Z', 'Y').to_euler()
    return o
key = area('key', (-3.6, -3.2, 5.2), (0, 0, .8), 2.6, 330, (1, .95, .88))
rimr = area('rim', (3.8, 3.0, 3.4), (0, 0, .9), 1.6, 260, (.80, .88, 1), 2.6)
riml = area('riml', (-3.6, 3.2, 2.2), (0, 0, .9), 1.0, 90, (1, .82, .62), 2.4)
fill = area('fill', (3.4, -4.6, 1.6), (0, 0, .8), 3.0, 95, (.86, .90, 1))
for o in (key, rimr, riml, fill):
    o.visible_camera = False
# (the floor mirrors the gift, not the lamps)
lk = bpy.data.collections.new('nofloor')
lk.objects.link(floor); lk.collection_objects[0].light_linking.link_state = 'EXCLUDE'
for o in (key, rimr, riml, fill): o.light_linking.receiver_collection = lk
glow = bpy.data.lights.new('glow', 'POINT'); glow.color = (1, .74, .42); glow.shadow_soft_size = .32; glow.energy = 0
gl = bpy.data.objects.new('glow', glow); COL.objects.link(gl); gl.location = (0, 0, .62)
w = bpy.data.worlds.new('w'); sc.world = w; w.use_nodes = True; w.node_tree.nodes['Background'].inputs[0].default_value = (0, 0, 0, 1)
import os
HERE = os.path.dirname(os.path.abspath(__file__))
exec(open(HERE + '/move.py').read())

# ------------------------------------------------------------------ picture
r = sc.render; W = int(sys.argv[2])
r.engine = 'CYCLES'; c = sc.cycles
c.samples = int(sys.argv[3]); c.use_adaptive_sampling = True; c.adaptive_threshold = 0.03
c.use_denoising = True; c.denoiser = 'OPENIMAGEDENOISE'; c.max_bounces = 6; c.diffuse_bounces = 3; c.glossy_bounces = 3; c.transmission_bounces = 2
c.sample_clamp_indirect = 4; c.caustics_reflective = False; c.caustics_refractive = False
r.resolution_x = r.resolution_y = W; r.resolution_percentage = 100; r.use_persistent_data = True
r.image_settings.file_format = 'PNG'; r.fps = FPS
sc.view_settings.view_transform = 'AgX'; sc.view_settings.look = 'AgX - Medium High Contrast'; sc.view_settings.exposure = 0.35
import time
fr = range(0, END + 1) if sys.argv[4] == 'all' else [int(x) for x in sys.argv[4:]]
for f in fr:
    p = f'{sys.argv[1]}/{f:04d}.png'
    import os
    if sys.argv[4] == 'all' and os.path.exists(p): continue
    t = time.time(); sc.frame_set(f); r.filepath = p
    bpy.ops.render.render(write_still=True)
    print('FRAME', f, round(time.time() - t, 1), flush=True)
