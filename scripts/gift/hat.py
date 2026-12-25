# The Christmas icon, painted flat: couch's own mark in plain white on a night sky, in a Santa hat drawn like the old
# iPhone icons (felt with a nap, stitching, a fur trim made of thousands of hairs, light from the top left).
# python hat.py OUT.png [clear|bare] : clear = no sky (for Windows), bare = the hat alone
import cairocffi as cairo, numpy as np, cv2, math, re, sys
S = 2048; K = S / 1024
rng = np.random.default_rng(11)
DARK = 'dark' in sys.argv                                   # (couch in black: for a light taskbar)
def surf(): s = cairo.ImageSurface(cairo.FORMAT_ARGB32, S, S); return s, cairo.Context(s)
def arr(s): s.flush(); return np.frombuffer(s.get_data(), np.uint8).reshape(S, S, 4).astype(np.float32) / 255      # BGRA, premultiplied
def over(a, b): return b + a * (1 - b[..., 3:])
def blur(a, r): return cv2.GaussianBlur(a, (0, 0), r)
def tint(mask, rgb, k=1.): m = mask * k; return np.dstack([m * rgb[2], m * rgb[1], m * rgb[0], m])
# ---- couch's mark
d = re.search(r' d="([^"]+)"', open('/home/claude/lumen/ios/Couch/AppIcon.icon/Assets/couch.svg').read()).group(1)
tok = re.findall(r'[MCZ]|-?[\d.]+', d)
def couch(c):
    i = 0
    while i < len(tok):
        t = tok[i]
        if t == 'M': c.move_to(float(tok[i + 1]), float(tok[i + 2])); i += 3
        elif t == 'Z': c.close_path(); i += 1
        else:
            if t == 'C': i += 1
            c.curve_to(*map(float, tok[i:i + 6])); i += 6
CK, CX, CY = 1.05, 560, 636
def on_couch(c): c.scale(K, K); c.translate(CX, CY); c.scale(CK, CK); c.translate(-505.6, -504.3)
def mark():
    s, c = surf(); on_couch(c); couch(c); c.set_fill_rule(cairo.FILL_RULE_EVEN_ODD)
    g = cairo.LinearGradient(0, 299, 0, 710); g.add_color_stop_rgb(0, 1, 1, 1); g.add_color_stop_rgb(1, .905, .925, .955)
    if DARK: g = cairo.LinearGradient(0, 299, 0, 710); g.add_color_stop_rgb(0, .10, .105, .125); g.add_color_stop_rgb(1, .055, .06, .08)
    c.set_source(g); c.fill(); return arr(s)
# ---- the hat, in its own measure: the middle of its trim at 0,0
HX, HY, HR, HK = 433, 412, math.radians(-13), 1.16
def on_hat(c): c.scale(K, K); c.translate(HX, HY); c.rotate(HR); c.scale(HK, HK)
def felt_path(c):
    c.move_to(-136, 6); c.curve_to(-142, -58, -134, -118, -106, -164)
    c.curve_to(-122, -178, -146, -176, -170, -150); c.curve_to(-186, -132, -200, -120, -214, -118)
    c.curve_to(-226, -166, -176, -262, -84, -270); c.curve_to(34, -276, 118, -140, 136, 6); c.close_path()
def clip_felt(c): on_hat(c); felt_path(c); c.clip()
def felt():
    s, c = surf(); on_hat(c); felt_path(c)
    g = cairo.RadialGradient(-58, -196, 10, -20, -110, 235)
    for at, col in ((0, (.93, .20, .19)), (.28, (.85, .10, .11)), (.62, (.70, .045, .07)), (1, (.44, .015, .04))): g.add_color_stop_rgb(at, *col)
    c.set_source(g); c.fill(); base = arr(s); mask = base[..., 3]
    # the nap: short fibres lying every way, light and dark
    s, c = surf(); clip_felt(c); c.set_line_cap(cairo.LINE_CAP_ROUND)
    for _ in range(26000):
        x, y = rng.uniform(-228, 142), rng.uniform(-278, 12); a = rng.normal(-1.1, .75); n = rng.uniform(2, 7)
        lite = rng.random() < .5; c.set_source_rgba(*((1, .62, .55) if lite else (.22, 0, .02)), rng.uniform(.03, .115)); c.set_line_width(rng.uniform(.5, 1.15))
        c.move_to(x, y); c.rel_line_to(math.cos(a) * n, math.sin(a) * n); c.stroke()
    out = over(base, arr(s))
    # creases: a dark side and a lit side to each
    def crease(pts, wide, dark, lite):
        nonlocal out
        for off, col, k in ((0, (.20, 0, .02), dark), (-wide * .72, (1, .50, .44), lite)):
            s, c = surf(); on_hat(c); c.set_line_width(wide); c.set_line_cap(cairo.LINE_CAP_ROUND); c.translate(off, off * .5)
            c.move_to(*pts[0]); c.curve_to(*pts[1], *pts[2], *pts[3]); c.set_source_rgba(1, 1, 1, 1); c.stroke()
            m = blur(arr(s)[..., 3], wide * K * .62) * mask; out = over(out, tint(m, col, k) )
    crease(((-104, -166), (-70, -196), (-20, -206), (30, -178)), 15, .80, .42)
    crease(((-112, -150), (-78, -132), (-40, -140), (-8, -116)), 12, .55, .30)
    crease(((62, -140), (74, -96), (72, -60), (60, -22)), 17, .42, .26)
    crease(((-70, -98), (-78, -66), (-76, -44), (-66, -20)), 13, .34, .22)
    crease(((-206, -128), (-192, -168), (-160, -206), (-122, -224)), 11, .30, .26)
    # round its edge: it turns away from you
    e = blur(mask, 13 * K); out = over(out, tint(np.clip((1 - e) * 1.5, 0, 1) * mask, (.16, 0, .02), .85))
    up = np.roll(mask, (int(3.2 * K), int(3.2 * K)), (0, 1)); rim = blur(np.clip(mask - up, 0, 1), 1.5 * K) * mask; out = over(out, tint(rim, (1, .62, .58), .62))
    # the shade the trim throws up on it
    s, c = surf(); on_hat(c); c.save(); c.scale(1, .34); c.arc(0, -60, 158, 0, math.tau); c.restore(); c.set_source_rgba(1, 1, 1, 1); c.fill(); out = over(out, tint(blur(arr(s)[..., 3], 11 * K) * mask, (.14, 0, .02), .62))
    # a seam, stitched, down from the fold
    for off, col, a in ((1.1, (.14, 0, .01), .55), (0, (1, .74, .68), .70)):
        s, c = surf(); clip_felt(c); c.translate(off, off); c.set_line_width(2.1); c.set_line_cap(cairo.LINE_CAP_ROUND); c.set_dash([7, 6.5])
        c.move_to(104, -4); c.curve_to(92, -118, 24, -232, -74, -246); c.set_source_rgba(*col, a); c.stroke(); out = over(out, arr(s))
    return out, mask
def fur(where, n, long, wide, ragged):
    """hairs over a soft body: `where(i)` gives a root, which way it lies, how lit it is, and how far back it is"""
    s, c = surf(); on_hat(c); c.set_line_cap(cairo.LINE_CAP_ROUND)
    h = [where() for _ in range(n)]; h.sort(key=lambda q: q[4])
    for x, y, a, lit, _ in h:
        a += rng.normal(0, ragged); l = long * rng.uniform(.55, 1.15); b = rng.normal(0, .55)
        lit = min(1, max(0, lit + rng.normal(0, .10)))
        col = np.array((.55, .60, .72)) * (1 - lit) + np.array((1, 1, 1)) * lit
        c.set_source_rgba(*np.clip(col, 0, 1), rng.uniform(.45, .85)); c.set_line_width(wide * rng.uniform(.6, 1.2))
        c.move_to(x, y); c.curve_to(x + math.cos(a) * l * .4, y + math.sin(a) * l * .4, x + math.cos(a + b * .5) * l * .75, y + math.sin(a + b * .5) * l * .75, x + math.cos(a + b) * l, y + math.sin(a + b) * l); c.stroke()
    return arr(s)
def trim():
    # a fat roll, bowed a little: round it the hairs stand out, along it they lie over one another
    L_, R_ = 150, 33
    def one():
        u = rng.uniform(-1, 1); v = rng.uniform(-1, 1); end = (1 - abs(u) ** 7) ** .5
        x = u * L_; y = v * R_ * end + 11 * (1 - u * u) - 4
        up = -v; lit = .60 + .42 * up - .16 * u; a = math.atan2(v * .95 + .10, u * .8 + rng.normal(0, .55)); return x, y, a, lit, rng.random() + .25 * v
    return fur(one, 15000, 17, 1.35, .30)
def pom():
    px, py, r = -222, -98, 40
    def one():
        q = math.sqrt(rng.random()); t = rng.uniform(0, math.tau); x, y = math.cos(t) * q, math.sin(t) * q
        lit = .66 + .40 * (-x * .55 - y * .80); return px + x * r, py + y * r, t + rng.normal(0, .25), lit, 1 - q + rng.random() * .5
    return fur(one, 7000, 17, 1.3, .32)
def paint(sky=True, body=True):
    f, _ = felt(); t = trim(); p = pom(); hat = over(over(f, t), p); ha = hat[..., 3]
    # the shade under the trim on the felt is in; the pom throws one too
    if sky:
        y = np.linspace(0, 1, S, dtype=np.float32)[:, None]; x = np.linspace(-1, 1, S, dtype=np.float32)[None, :]
        k = np.clip(y * 1.05 - .15 * x * x, 0, 1); top, foot = np.array((9, 18, 46)) / 255, np.array((36, 74, 138)) / 255
        out = np.dstack([top[i] + (foot[i] - top[i]) * k for i in (2, 1, 0)] + [np.ones((S, S), np.float32)]).astype(np.float32)
        s, c = surf(); c.scale(K, K); far = []
        for _ in range(70):
            near = rng.random() ** 3; r = 1.6 + 2.6 * rng.random() + 13 * near; far.append((r, rng.uniform(0, 1024), rng.uniform(0, 1024), (.75 - .50 * near) * rng.uniform(.55, 1)))
        for r, x, y, a in far:
            g = cairo.RadialGradient(x, y, 0, x, y, r * 1.35); g.add_color_stop_rgba(0, 1, 1, 1, a); g.add_color_stop_rgba(.55, 1, 1, 1, a * .8); g.add_color_stop_rgba(1, 1, 1, 1, 0); c.set_source(g); c.arc(x, y, r * 1.35, 0, math.tau); c.fill()
        out = over(out, arr(s))
    else: out = np.zeros((S, S, 4), np.float32)
    if body:
        m = mark(); a = m[..., 3]
        if sky: out = over(out, tint(blur(np.roll(a, int(12 * K), 0), 16 * K), (.01, .02, .07), .55))
        out = over(out, m)
        # the hat's shade falls on couch only
        sh = blur(np.roll(ha, (int(13 * K), int(9 * K)), (0, 1)), 8 * K); out = over(out, tint(sh * a, (.10, .14, .26), .62))
        sh = blur(np.roll(ha, (int(4 * K), int(3 * K)), (0, 1)), 2.5 * K); out = over(out, tint(sh * a, (.10, .12, .22), .42))
    return over(out, hat)
if __name__ == '__main__':
    how = sys.argv[2] if len(sys.argv) > 2 else ''
    o = paint(sky=how == '', body=how != 'bare'); a = np.clip(o[..., 3:], 1e-6, 1); o = np.dstack([o[..., :3] / a, o[..., 3:]]) if how else o
    im = (np.clip(o, 0, 1) * 255 + .5).astype(np.uint8)
    if how:
        # (scaled with its see-through, so the edges stay clean)
        q = im.astype(np.float32); q[..., :3] *= q[..., 3:] / 255; q = cv2.resize(q, (1024, 1024), interpolation=cv2.INTER_AREA); q[..., :3] = q[..., :3] / np.maximum(q[..., 3:], 1e-3) * 255; im = np.clip(q, 0, 255).astype(np.uint8)
    else: im = cv2.resize(im[..., :3], (1024, 1024), interpolation=cv2.INTER_AREA)
    cv2.imwrite(sys.argv[1], im)
