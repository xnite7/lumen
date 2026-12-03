#!/usr/bin/env python3
"""The phone's launch film, made from couch's own hand-drawn intro (the
midnite sign redrawing itself into the couch): redrawn large and clean,
lit with a soft bloom, a glint that crosses the couch once it lands, and a
rush through the M into the app. Timed to the intro's sound.

    python3 scripts/make-intro.py            -> ios/Couch/Resources/intro.mp4
    python3 scripts/make-intro.py --stills   -> /tmp/intro-stills.png (to look at)
"""
import os
import subprocess
import sys

import cv2
import numpy as np
from PIL import Image
from scipy import ndimage

ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..")
SRC = os.path.join(ROOT, "desktop", "assets", "brand", "intro.webp")
OUT = os.path.join(ROOT, "ios", "Couch", "Resources", "intro.mp4")

W, H, FPS = 1080, 2340, 60
MARK_W = 780                     # how wide the drawing sits on the screen
SS = 3                           # the drawing is kept at 3x for the rush
HOLD, LEAD, PLAY = 0.35, 0.40, 1.22
T_MORPH = HOLD + LEAD            # 0.75
T_LAND = T_MORPH + PLAY          # 1.97
T_RUSH = 2.22
T_END = 3.10
INK = np.array([236, 224, 231], np.float32) / 255      # the strokes
BLOOM = np.array([226, 168, 196], np.float32) / 255    # the light they throw (a dusty rose)
TRAIL = [np.array(c, np.float32) / 255 for c in ([255, 214, 196], [236, 190, 214], [188, 176, 232])]


def ease(x):
    x = min(1.0, max(0.0, x))
    return x * x * (3 - 2 * x)


def strokes():
    """Each drawn frame's strokes, large and clean (the small original, redrawn smooth)."""
    im = Image.open(SRC)
    out = []
    for i in range(im.n_frames):
        im.seek(i)
        a = np.asarray(im.convert("RGBA"))[..., 3].astype(np.float32) / 255
        big = cv2.resize(a, None, fx=8, fy=8, interpolation=cv2.INTER_CUBIC)
        big = cv2.GaussianBlur(big, (0, 0), 5.5)
        big = np.clip((big - 0.42) / 0.16, 0, 1)        # a hard, smooth edge again
        s = MARK_W * SS / big.shape[1]
        out.append(cv2.resize(big, None, fx=s, fy=s, interpolation=cv2.INTER_AREA))
    return out


def place(a, zoom, focus, pull):
    """The drawing on the screen: scaled about `focus` (a point in the drawing, 0..1),
    which slides to the middle of the screen as `pull` goes to 1."""
    h, w = a.shape
    s = zoom / SS
    fx, fy = focus[0] * w, focus[1] * h
    # where the focus point sits on screen: its resting place, then the middle
    rest_x = W / 2 + (fx - w / 2) / SS
    rest_y = H / 2 + (fy - h / 2) / SS
    px = rest_x + (W / 2 - rest_x) * pull
    py = rest_y + (H / 2 - rest_y) * pull
    m = np.array([[s, 0, px - fx * s], [0, s, py - fy * s]], np.float32)
    return cv2.warpAffine(a, m, (W, H), flags=cv2.INTER_LINEAR, borderValue=0)


def lit(a, glint=None, gain=1.0):
    """Strokes with the light they throw."""
    small = cv2.resize(a, (W // 6, H // 6), interpolation=cv2.INTER_AREA)
    near = cv2.resize(cv2.GaussianBlur(small, (0, 0), 5), (W, H), interpolation=cv2.INTER_LINEAR)
    far = cv2.resize(cv2.GaussianBlur(small, (0, 0), 26), (W, H), interpolation=cv2.INTER_LINEAR)
    img = (near[..., None] * 0.30 + far[..., None] * 0.34) * BLOOM
    ink = INK * 0.93
    if glint is not None:
        g = a * glint
        gs = cv2.resize(cv2.GaussianBlur(cv2.resize(g, (W // 6, H // 6), interpolation=cv2.INTER_AREA), (0, 0), 7), (W, H))
        img += gs[..., None] * 0.9 * np.array([1, 0.94, 0.96], np.float32)
        img = img * (1 - a[..., None]) + (ink + (1 - ink) * np.clip(glint, 0, 1)[..., None]) * a[..., None]
    else:
        img = img * (1 - a[..., None]) + ink * a[..., None]
    return img * gain


def frame(t, fr, focus, yy_xx):
    drift = 1 + 0.035 * min(t, T_RUSH) / T_RUSH          # a slow push in, all the way through
    if t < T_MORPH:
        a = place(fr[0], drift * (1.05 - 0.05 * ease(t / 0.45)), focus, 0)
        return lit(a, gain=ease(t / 0.32))
    if t < T_LAND:
        i = min(len(fr) - 1, int((t - T_MORPH) / 0.02))
        return lit(place(fr[i], drift, focus, 0))
    last = fr[-1]
    if t < T_RUSH:
        # landed: a glint crosses it, left to right, a little tilted
        a = place(last, drift, focus, 0)
        u = (t - T_LAND) / (T_RUSH - T_LAND)
        yy, xx = yy_xx
        d = (xx - W / 2) + (yy - H / 2) * 0.45
        at = -MARK_W * 0.75 + MARK_W * 1.5 * ease(u)
        return lit(a, glint=np.exp(-((d - at) / 70.0) ** 2).astype(np.float32))
    # the rush: through the M and out the other side, each stroke stretching into a trail of light
    u = (t - T_RUSH) / (T_END - T_RUSH)
    z = lambda v: drift * np.exp(5.2 * max(0.0, v) ** 2.1)
    n = 48
    shutter = 0.02 + 0.13 * u
    acc = [np.zeros((H, W), np.float32) for _ in range(3)]
    wsum = [0.0, 0.0, 0.0]
    for k in range(n):
        v = u - shutter * k / (n - 1)
        a = place(last, z(v), focus, ease(min(1, v * 2.2)) if v > 0 else 0)
        w = 1.0 - 0.75 * k / (n - 1)
        # the head of the trail is warm, its middle rose, its tail violet
        for c in range(3):
            lo, hi = c * n / 4, c * n / 4 + n / 2
            if lo <= k <= hi:
                acc[c] += a * w
                wsum[c] += w
    head = place(last, z(u), focus, ease(min(1, u * 2.2)))
    spread = min(1.0, u * 3)
    img = np.zeros((H, W, 3), np.float32)
    for c in range(3):
        img += (acc[c] / max(1e-6, wsum[c]))[..., None] * TRAIL[c] * (0.7 + 0.3 * spread)
    base = lit(head)
    img = np.maximum(img * (0.35 + 0.65 * spread) * 1.25 + base * (1 - spread) * 0.6, base * (1 - spread * 0.82))
    out = 1 - ease((u - 0.58) / 0.42)                    # and into the dark, where the app comes up
    return img * out


def main():
    fr = strokes()
    # the rush aims for the gap inside the M, never at a stroke (so the screen ends dark, not white)
    last = fr[-1]
    h, w = last.shape
    free = ndimage.distance_transform_edt(last < 0.05)
    box = np.zeros_like(free)
    box[int(h * 0.36):int(h * 0.62), int(w * 0.36):int(w * 0.66)] = 1
    y, x = np.unravel_index(np.argmax(free * box), free.shape)
    focus = (x / w, y / h)
    grid = np.mgrid[0:H, 0:W].astype(np.float32)
    total = int(round((T_END + 0.12) * FPS))

    if "--stills" in sys.argv:
        ts = [0.2, 0.6, 1.1, 1.5, 1.9, 2.1, 2.4, 2.6, 2.75, 2.9]
        tiles = [cv2.resize(np.clip(frame(t, fr, focus, grid), 0, 1), (W // 4, H // 4)) for t in ts]
        sheet = (np.concatenate(tiles, axis=1) ** (1 / 1.0) * 255).astype(np.uint8)
        Image.fromarray(sheet).save("/tmp/intro-stills.png")
        print("focus", focus)
        return

    ff = subprocess.Popen(
        ["ffmpeg", "-y", "-loglevel", "error", "-f", "rawvideo", "-pix_fmt", "rgb24", "-s", f"{W}x{H}", "-r", str(FPS), "-i", "-",
         "-c:v", "libx264", "-preset", "slow", "-crf", "17", "-pix_fmt", "yuv420p", "-movflags", "+faststart", OUT],
        stdin=subprocess.PIPE)
    for i in range(total):
        t = i / FPS
        img = frame(t, fr, focus, grid) if t < T_END else np.zeros((H, W, 3), np.float32)
        ff.stdin.write((np.clip(img, 0, 1) * 255 + 0.5).astype(np.uint8).tobytes())
    ff.stdin.close()
    ff.wait()
    print("wrote", OUT, os.path.getsize(OUT) // 1024, "KB")


if __name__ == "__main__":
    main()
