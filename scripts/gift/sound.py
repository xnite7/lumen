# the gift's sound, made here from nothing: a rattle, the lid, paper, a few glass bells as couch comes up, one as it lands
import numpy as np, wave, sys
from numpy.fft import rfft, irfft, rfftfreq
SR = 44100; DUR = 4.2; N = int(SR * DUR); rng = np.random.default_rng(5)
L = np.zeros((N, 2))
def put(x, at, gain=1., pan=0.):
    i = int(at * SR); x = x[:max(0, N - i)]
    a = (pan + 1) * np.pi / 4
    L[i:i + len(x), 0] += x * gain * np.cos(a) * 1.414; L[i:i + len(x), 1] += x * gain * np.sin(a) * 1.414
def band(n, lo, hi, soft=.35):
    f = rfftfreq(n, 1 / SR); s = rfft(rng.standard_normal(n))
    g = 1 / (1 + (lo / np.maximum(f, 1)) ** (2 / soft)) / (1 + (f / hi) ** (2 / soft)); x = irfft(s * g, n); return x / (np.std(x) + 1e-9)
def env(n, a, d): t = np.arange(n) / SR; return np.minimum(1, t / a) * np.exp(-np.maximum(0, t - a) / d)
# card knocking on card, muffled
def knock(at, g, pan=0):
    n = int(.12 * SR); t = np.arange(n) / SR
    x = band(n, 180, 1100) * env(n, .002, .016) * .5 + np.sin(2 * np.pi * (165 * t + 22 * np.exp(-t / .02))) * env(n, .002, .03) * .8 + np.sin(2 * np.pi * 318 * t) * env(n, .001, .018) * .35
    put(x, at, g, pan)
# a small bell on something that moves
def jingle(at, g, k=5, spread=.05):
    for _ in range(k):
        n = int(.5 * SR); t = np.arange(n) / SR; f0 = rng.uniform(4300, 7600); x = 0
        for r, a, d in ((1, 1, .10), (1.31, .6, .07), (1.74, .45, .05), (2.3, .25, .03)): x = x + a * np.sin(2 * np.pi * f0 * r * t + rng.uniform(0, 6)) * np.exp(-t / d) if f0 * r < 19000 else x
        put(x * np.minimum(1, t / .0008), at + rng.uniform(0, spread), g * rng.uniform(.4, 1), rng.uniform(-.6, .6))
# tissue paper: hundreds of tiny creases
def paper(at, long, g):
    n = int(long * SR); x = np.zeros(n)
    for _ in range(int(long * 420)):
        p = rng.beta(1.5, 3.2) * long; m = int(rng.uniform(.002, .010) * SR); i = int(p * SR)
        if i + m >= n: continue
        x[i:i + m] += rng.standard_normal(m) * np.exp(-np.arange(m) / (m * .25)) * rng.pareto(2.6) * .35
    f = rfftfreq(n, 1 / SR); s = rfft(x) / (1 + (1500 / np.maximum(f, 1)) ** 3) / (1 + (f / 7500) ** 3); x = irfft(s, n)
    x = np.tanh(x / (np.std(x) * 4)) ; put(x * np.minimum(1, (n - np.arange(n)) / (.15 * SR)), at, g, -.1)
# a celesta's note
def note(m, at, g, pan=0, d=1.3):
    f = 440 * 2 ** ((m - 69) / 12); n = int(min(DUR - at, 2.8) * SR); t = np.arange(n) / SR
    x = np.sin(2 * np.pi * f * t) * np.exp(-t / d) + .28 * np.sin(2 * np.pi * f * 2.0 * t) * np.exp(-t / (d * .5)) + .20 * np.sin(2 * np.pi * f * 4.0 * t) * np.exp(-t / (d * .22)) + .10 * np.sin(2 * np.pi * f * 5.43 * t) * np.exp(-t / .06)
    put(x * np.minimum(1, t / .003), at, g, pan)
F = 1 / 60; POP = 80 * F
for f, g in ((27, .20), (31, .34), (34, .30), (37, .20), (41, .10)): knock(f * F, g * .55, -.1)
jingle(29 * F, .012, 4)
for f, g in ((55, .3), (58, .5), (61.5, .62), (65, .55), (68, .4), (72, .22)): knock(f * F, g * .7, .1)
jingle(57 * F, .020, 7, .16)
# the lid: the card gives, air goes, paper comes up after
knock(POP - .012, 1.0); n = int(.5 * SR); t = np.arange(n) / SR
put(np.sin(2 * np.pi * (62 * t + 5.2 * (1 - np.exp(-t / .035)))) * env(n, .003, .07), POP, .70)
w = band(n, 420, 2600) * np.sin(np.pi * np.clip(t / .42, 0, 1)) ** 1.6; put(w, POP - .02, .055, .25)
paper(POP + .02, .85, .11)
# up it comes: D, A, D, F sharp, A, and the warm air under them
for i, (m, g) in enumerate(((69, .10), (74, .13), (81, .15), (86, .14), (90, .12), (93, .09))): note(m, POP + .03 + i * .062, g, -.45 + .18 * i)
jingle(POP + .12, .016, 26, .75)
n = int(2.4 * SR); t = np.arange(n) / SR; pad = sum(np.sin(2 * np.pi * 440 * 2 ** ((m - 69) / 12) * (1 + dt) * t + p) for m, dt, p in ((50, 0, 0), (57, .0011, 1), (62, -.0013, 2), (66, .0009, 3), (69, -.0008, 4)))
put(pad * np.sin(np.pi * np.clip(t / 2.4, 0, 1)) ** 1.3, POP, .022)
# home, in its corner
LAND = 136 * F + .74
note(93, LAND, .075, -.5, .8); note(98, LAND + .055, .05, -.5, .7); jingle(LAND, .007, 3)
# the room
m = int(1.9 * SR); t = np.arange(m) / SR; out = L.copy()
for c in (0, 1):
    ir = rng.standard_normal(m) * np.exp(-t / .42) * np.minimum(1, t / .012); f = rfftfreq(m, 1 / SR); ir = irfft(rfft(ir) / (1 + (f / 5200) ** 2) / (1 + (180 / np.maximum(f, 1)) ** 2), m); ir /= np.sqrt(np.sum(ir ** 2))
    k = N + m; out[:, c] += .20 * irfft(rfft(L[:, c], k) * rfft(ir, k), k)[:N]
out *= np.minimum(1, (N - np.arange(N)) / (.5 * SR))[:, None]
out = np.tanh(out / np.abs(out).max() * 1.25) / np.tanh(1.25) * .72
with wave.open(sys.argv[1], 'wb') as w: w.setnchannels(2); w.setsampwidth(2); w.setframerate(SR); w.writeframes((out * 32767).astype('<i2').tobytes())
print('rms', np.sqrt(np.mean(out ** 2)))
