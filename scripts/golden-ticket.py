# Draws the golden ticket a watch party invite comes on: the main part, the stub that tears off, and its back.
# A height map (bulbs, sunburst, lettering, crumpled foil) lit like metal. Writes desktop/assets/party/gold-*.webp
#   pip install cairocffi numpy opencv-python pillow; python3 scripts/golden-ticket.py
import math, os, sys
import cairocffi as C, numpy as np, cv2
from PIL import Image, ImageDraw, ImageFont

HERE = os.path.dirname(os.path.abspath(__file__)) + "/../desktop/assets/"
OUT = sys.argv[1] if len(sys.argv) > 1 else HERE + "party/"
S = 2                      # drawn at twice the size it's shown at
W, H, CUT = 700, 300, 548  # the ticket, and where the stub tears off
rng = np.random.default_rng(12)


def layer(draw):
    s = C.ImageSurface(C.FORMAT_A8, C.ImageSurface.format_stride_for_width(C.FORMAT_A8, W * S), H * S)
    c = C.Context(s)
    c.scale(S, S)
    draw(c)
    s.flush()
    a = np.frombuffer(s.get_data(), np.uint8).reshape(H * S, s.get_stride())[:, : W * S]
    return a.astype(np.float32) / 255


def soft(a, r):
    return cv2.GaussianBlur(a, (0, 0), r * S) if r else a


def shape(c):
    # scalloped short sides, like something torn off a roll, and a bite top and bottom where the stub starts
    r, n = 9, 9
    c.rectangle(0, 0, W, H)
    c.fill()
    c.set_operator(C.OPERATOR_CLEAR)
    step = H / n
    for i in range(n + 1):
        for x in (0, W):
            c.arc(x, i * step, r, 0, 7)
            c.fill()
    for y in (0, H):
        c.arc(CUT, y, 13, 0, 7)
        c.fill()


def tear():
    # where it tears: a wobbly line through the holes
    y = np.arange(H * S)
    at = np.arange(0, H * S + 6, 6)
    n = np.interp(y, at, rng.normal(0, 1.5, len(at)))
    return CUT * S + n + 1.5 * np.sin(y / 7.0)


def bulbs(c):
    x0, y0, x1, y1 = 22, 17, W - 22, H - 17
    pts = []
    nx, ny = 34, 13
    for i in range(nx + 1):
        x = x0 + (x1 - x0) * i / nx
        if abs(x - CUT) > 20:
            pts += [(x, y0), (x, y1)]
    for i in range(1, ny):
        y = y0 + (y1 - y0) * i / ny
        pts += [(x0, y), (x1, y)]
    return pts


def words(text, font, size, cx, y, squeeze=1.0, track=0):
    im = Image.new("L", (W * S, H * S))
    d = ImageDraw.Draw(im)
    f = ImageFont.truetype(HERE + "fonts/" + font, int(size * S))
    w = sum(d.textlength(ch, f) + track * S for ch in text) - track * S
    x = cx * S - w / 2
    for ch in text:
        d.text((x, y * S), ch, 255, f)
        x += d.textlength(ch, f) + track * S
    return np.asarray(im, np.float32) / 255


def fit(text, font, wide, cx, y):
    f = ImageFont.truetype(HERE + "fonts/" + font, 200)
    size = 200 * wide / f.getlength(text)
    b = f.getbbox(text)
    k = size / 200
    return words(text, font, size, cx, y - b[1] * k), (b[3] - b[1]) * k


def rays(cx, cy, n):
    yy, xx = np.mgrid[0 : H * S, 0 : W * S].astype(np.float32)
    a = np.arctan2(yy - cy * S, xx - cx * S)
    d = np.hypot(yy - cy * S, xx - cx * S)
    w = np.clip(np.sin(a * n) * d / (14 * S), -1, 1)
    return w


def noise(cell, seed):
    r = np.random.default_rng(seed)
    g = r.normal(0, 1, (H * S // cell + 3, W * S // cell + 3)).astype(np.float32)
    return cv2.resize(g, (W * S, H * S), interpolation=cv2.INTER_CUBIC)


def star(c, x, y, r, turn=0.0):
    for i in range(10):
        a = -math.pi / 2 + turn + i * math.pi / 5
        q = r if i % 2 == 0 else r * 0.45
        (c.move_to if i == 0 else c.line_to)(x + q * math.cos(a), y + q * math.sin(a))
    c.close_path()
    c.fill()


# gold, from the shade to the glare
RAMP = np.array([[0, 46, 22, 2], [0.2, 112, 64, 8], [0.42, 190, 124, 22], [0.62, 232, 178, 58], [0.8, 252, 220, 122], [0.93, 255, 240, 180], [1, 255, 250, 222]], np.float32)


def light(h, bend=1.0):
    gy, gx = np.gradient(h / S)
    yy, xx = np.mgrid[0 : H * S, 0 : W * S].astype(np.float32)
    u, v = xx / (W * S), yy / (H * S)
    # (it isn't quite flat: that's what makes foil look like foil)
    nx = -gx * 0.9 + bend * (0.16 * np.sin(u * 5.2 + v * 1.3 + 0.4) + 0.05 * np.sin(u * 13 - v * 3))
    ny = -gy * 0.9 + bend * (0.10 * np.cos(v * 3.3 + u * 2.1))
    nz = 1.0
    k = 1 / np.sqrt(nx * nx + ny * ny + nz * nz)
    nx, ny, nz = nx * k, ny * k, nz * k
    rx, ry = 2 * nz * nx, 2 * nz * ny
    t = -0.62 * rx - 0.78 * ry
    # a big soft light up and to the left, a thin one beside it, the dark room below
    e = 0.56 + 0.50 * np.tanh(1.7 * t)
    e += 0.30 * np.exp(-(((t - 0.42) / 0.13) ** 2)) - 0.10 * np.exp(-(((t + 0.12) / 0.10) ** 2))
    e = np.clip(0.92 * e, 0, 1)
    out = np.stack([np.interp(e, RAMP[:, 0], RAMP[:, i]) for i in (1, 2, 3)], -1)
    return out


def finish(rgb, a, box, name):
    x0, x1 = box
    im = np.dstack([np.clip(rgb, 0, 255), a * 255]).astype(np.uint8)[:, x0 * S : x1 * S]
    Image.fromarray(im, "RGBA").save(OUT + name, quality=88, method=6)
    print(name, os.path.getsize(OUT + name) // 1024, "KB")


mask = layer(shape)
crumple = 1.0 * noise(170, 1) + 0.42 * noise(64, 2) + 0.10 * noise(22, 3) + 0.018 * noise(6, 4)
edge = cv2.distanceTransform((mask > 0.5).astype(np.uint8), cv2.DIST_L2, 5) / S
rim = 2.2 * np.clip(edge / 3.0, 0, 1)
base = crumple * S + rim * S

# ------------------------------------------------------------------ the front
front = base.copy()
r = rays(110, 175, 13)
inside = layer(lambda c: (c.rectangle(33, 28, W - 66, H - 56), c.fill()))
front += soft(r * inside, 0.8) * 0.75 * S
line = layer(lambda c: (c.set_line_width(1.6), c.rectangle(33, 28, W - 66, H - 56), c.stroke()))
front += soft(line, 0.5) * 2.0 * S
for x, y in bulbs(None):
    yy, xx = np.ogrid[0 : H * S, 0 : W * S]
    d = np.hypot(yy - y * S, xx - x * S) / S
    front += (3.6 * np.sqrt(np.clip(1 - (d / 5.0) ** 2, 0, 1)) - 0.8 * np.exp(-(((d - 6.4) / 1.0) ** 2))) * S
# where the poster goes: pressed in
pos = layer(lambda c: (c.rectangle(46, 42, 144, 216), c.fill()))
front -= soft(pos, 0.7) * 2.6 * S
# the stub: the couch, and what it's good for
mid = (CUT + W - 33) / 2 + 2
logo = Image.open(HERE + "brand/couch-mark.png").convert("RGBA")
lw = 96
la = logo.resize((lw * S, round(lw * S * logo.height / logo.width)), Image.LANCZOS)
la = Image.fromarray((np.asarray(la, np.float32)[..., 0] / 255 * np.asarray(la, np.float32)[..., 3]).astype(np.uint8))
lm = Image.new("L", (W * S, H * S))
lm.paste(la, (round(mid * S - la.width / 2), 42 * S))
y = 42 + la.height / S + 9
stub = np.asarray(lm, np.float32) / 255
for t, w in (("GOOD FOR", 78), ("ONE SPOT", 96), ("ON THE COUCH", 96)):
    m, hh = fit(t, "LeagueGothic.ttf", w, mid, y)
    stub = np.maximum(stub, m)
    y += hh + 7
clear = np.clip(soft(np.maximum(stub, 0), 9) * 3, 0, 1)
front -= soft(r * inside, 0.8) * 0.75 * S * clear
front += soft(stub, 0.55) * 2.4 * S
# the holes it tears along
holes = layer(lambda c: [(c.arc(CUT, 24 + i * 12, 2.3, 0, 7), c.fill()) for i in range(22)])
rgb = light(front)
# (the raised letters are rubbed darker round the edges, so they read)
rgb *= (1 - 0.62 * np.clip(soft(stub, 1.3) * 1.3 - stub * 0.9, 0, 1))[..., None]
DARK, WARM = np.array([0.34, 0.17, 0.02]), np.array([0.55, 1.0, 2.6])
rgb *= 1 - stub[..., None] * (1 - DARK) * 0.8
# every other ray a shade deeper
rgb *= 1 - 0.12 * (np.clip(soft(np.clip(-r, 0, 1), 0.6), 0, 1) * inside * (1 - clear))[..., None] * WARM
yy, xx = np.mgrid[0 : H * S, 0 : W * S]
cut = tear()[:, None]
a = mask * (1 - np.clip(holes * 1.2, 0, 1))
left = np.clip(cut - xx + 0.5, 0, 1)
finish(rgb, a * left, (0, CUT + 6), "gold-main.webp")
finish(rgb, a * (1 - left), (CUT - 6, W), "gold-stub.webp")

# ------------------------------------------------------------------- the back
back = base[:, ::-1].copy()
r = rays(W / 2, H / 2, 16)
back += soft(r * inside, 0.8) * 0.9 * S + soft(line, 0.5) * 2.0 * S
bw = 250
la = logo.resize((bw * S, round(bw * S * logo.height / logo.width)), Image.LANCZOS)
la = Image.fromarray((np.asarray(la, np.float32)[..., 0] / 255 * np.asarray(la, np.float32)[..., 3]).astype(np.uint8))
lm = Image.new("L", (W * S, H * S))
lm.paste(la, (round(W / 2 * S - la.width / 2), round(H / 2 * S - la.height / 2)))
big = np.asarray(lm, np.float32) / 255
back -= soft(r * inside, 0.8) * 0.9 * S * np.clip(soft(big, 8) * 3, 0, 1)
back += soft(big, 0.8) * 4 * S
rgb = light(back)
rgb *= (1 - 0.55 * np.clip(soft(big, 1.6) * 1.3 - big * 0.9, 0, 1))[..., None]
rgb *= 1 - big[..., None] * (1 - DARK) * 0.45
rgb *= 1 - 0.12 * (np.clip(soft(np.clip(-r, 0, 1), 0.6), 0, 1) * inside)[..., None] * WARM
finish(rgb, mask[:, ::-1], (0, W), "gold-back.webp")

# ---------------------------------------- the light that slides over it with the pointer
gw, gh = 320, 244
yy, xx = np.mgrid[0:gh, 0:gw].astype(np.float32)
t = (xx - gw / 2 + (yy - gh / 2) * 0.45) / gw
g = 0.50 * np.exp(-((t / 0.13) ** 2)) + 0.45 * np.exp(-(((t - 0.21) / 0.028) ** 2))
g *= np.clip((0.5 - np.abs(xx / gw - 0.5)) * 7, 0, 1)
im = np.dstack([np.full_like(g, 255), np.full_like(g, 250), np.full_like(g, 226), np.clip(g, 0, 1) * 255]).astype(np.uint8)
Image.fromarray(im, "RGBA").save(OUT + "gold-light.webp", quality=90, method=6)
