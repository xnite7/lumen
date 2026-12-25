# The gift's sound: a real box, a lid and tissue paper (foley/), then the first three notes of Jingle Bells on real sleigh
# bells as the bauble comes out (ding ding ding), and a vwoom as it flies off, on the next beat. Sultan asked for exactly that;
# he didn't like the made-up chimes and chords it had before.      python sound.py OUT.wav
import numpy as np, wave, sys, os, subprocess
from scipy.signal import butter, sosfiltfilt, resample
SR = 44100; DUR = 4.3; N = int(SR * DUR); rng = np.random.default_rng(3); HERE = os.path.dirname(os.path.abspath(__file__)) + '/foley/'
L = np.zeros((N, 2))
def load(n):
    r = subprocess.run(['ffmpeg', '-v', 'error', '-i', HERE + n + '.flac', '-ar', str(SR), '-ac', '1', '-f', 'f32le', '-'], capture_output=True, check=True).stdout; return np.frombuffer(r, np.float32).astype(float)
def f(x, lo=None, hi=None, o=2):
    if lo: x = sosfiltfilt(butter(o, lo, 'high', fs=SR, output='sos'), x)
    if hi: x = sosfiltfilt(butter(o, hi, 'low', fs=SR, output='sos'), x)
    return x
def cut(x, a, b, i=.003, o=.03):
    y = x[int(a * SR):int(b * SR)].copy(); n, m = max(1, int(i * SR)), max(1, int(o * SR)); y[:n] *= np.linspace(0, 1, n); y[-m:] *= np.linspace(1, 0, m) ** 1.6; return y
def peak(x, db): return x * 10 ** (db / 20) / np.abs(x).max()
def slower(x, k): return resample(x, int(len(x) * k))
def put(x, at, pan=0., wide=0.):
    """`wide`: this many seconds between the ears"""
    a = (pan + 1) * np.pi / 4
    for c, g in ((0, np.cos(a)), (1, np.sin(a))):
        i = int((at + (wide if c else 0)) * SR); y = x[:max(0, N - i)]; L[i:i + len(y), c] += y * g * 1.414
shake, lid, paper, whoosh, tick, thud, ding, bell, vwoom = map(load, ('shake', 'lid', 'paper', 'whoosh', 'tick', 'thud', 'ding', 'handbell', 'vwoom'))
F = 1 / 60; POP = 80 * F; LANDS = POP + .86; FLY = 145 * F; HOME = FLY + .84
# something light in a stiff box: every knock a different one
bumps = [cut(shake, 1.655, 1.86, .002, .09), cut(shake, 1.86, 1.985, .002, .05), cut(thud, .200, .262, .001, .03), cut(thud, .455, .54, .001, .05), cut(thud, .545, .66, .001, .06), cut(shake, 1.70, 1.84, .010, .07)]
def knock(at, db, pan):
    k = rng.integers(len(bumps)); x = np.pad(bumps[k], (400, 900)); x = f(slower(x, rng.uniform(.90, 1.14)), 90, 5200); x[:200] *= np.linspace(0, 1, 200); put(peak(x, db + rng.uniform(-1.5, 1.)), at - 400 / SR + rng.uniform(-.006, .006), pan)
for fr, db in ((27, -25), (31, -20), (34, -21), (37.5, -25), (41, -30)): knock(fr * F, db, -.12)
for fr, db in ((54.5, -21), (58, -16), (61.5, -14), (65, -16), (68.5, -19), (72.5, -24)): knock(fr * F, db, .12)
# the lid gives: card sliding on card, and the pop (a little weight under it)
put(peak(f(cut(lid, .86, 1.40, .10, .16), 70, 9000), -4.5), POP - .29, .05, .0004)
t = np.arange(int(.32 * SR)) / SR; put(np.sin(2 * np.pi * (52 * t + 2.2 * (1 - np.exp(-t / .03)))) * np.minimum(1, t / .004) * np.exp(-t / .075) * .30, POP)
# tissue paper, as it comes up through it
p = f(paper, 500, 9500); put(peak(cut(p, 1.44, 1.92, .010, .10), -18), POP + .035, -.22, .0007); put(peak(cut(p, .82, 1.46, .05, .22), -24), POP + .34, .20, .0006); put(peak(slower(np.pad(cut(p, 1.50, 1.90, .03, .20), 600), 1.25), -28), POP + .72, -.10, .0008)
# ding ding ding: the same note three times, short short long. A little brass hand bell struck once, tuned to a high E, with a
# touch of sleigh bells on it; small and light, each stops when the next is struck, the last rings on
BEAT = 1 / 3; FIRST = FLY - 3 * BEAT
for i, (db, k, pan) in enumerate(((-10.5, 1., -.10), (-11.5, 1.002, .10), (-10, .999, 0.))):
    n = int((1.20 if i == 2 else BEAT + .03) * SR); y = np.zeros(n)
    for src, up, g, lo, hi in ((bell, 2.6056, 1., 1800, 9000), (ding, 1.019, .34, 2200, 8500)):
        x = slower(np.pad(src, (0, 4000)), up * k); x = f(x, lo, hi); x = x[np.argmax(np.abs(x) > .06 * np.abs(x).max()):][:n]; y[:len(x)] += g * x / np.abs(x).max()
    y[:40] *= np.linspace(0, 1, 40); m = int((.9 if i == 2 else .06) * SR); y[-m:] *= np.linspace(1, 0, m) ** 1.5
    put(peak(y, db), FIRST + i * BEAT, pan, .0003)
# the lid lands behind the box
put(peak(f(cut(thud, .0, .42, .001, .20), 60, 3600), -14), LANDS, .45)
# vwoom: the air it moves, opening up and closing again as it goes by, with a low body under it, across to the left
def sweep(x, c, q):
    """a band that moves: `c` its middle in Hz, for every sample"""
    lo = bd = 0.; out = np.empty(len(x)); w = 2 * np.sin(np.pi * np.minimum(c, 6000) / SR)
    for i in range(len(x)): lo += w[i] * bd; hi = x[i] - lo - q * bd; bd += w[i] * hi; out[i] = bd
    return out
MID = FLY + .40; n = int(1.15 * SR); t = np.arange(n) / SR - .50; near = np.exp(-(t / np.where(t < 0, .20, .25)) ** 2)
air = f(cut(whoosh, .22, 1.40, .02, .02), 60, 7000)[:n]; air = np.pad(air, (0, n - len(air))); e = np.sqrt(np.convolve(air ** 2, np.ones(2205) / 2205, 'same')) + 1e-4; air = air / e
v = sweep(air, 170 + 760 * near, .55) * near + .22 * f(air, 900, 6000) * near ** 2; v = v / np.abs(v).max()
low = f(cut(vwoom, .17, 1.32, .10, .30), 48, 260)[:n]; low = np.pad(low, (0, n - len(low))); v = v + .55 * low / np.abs(low).max()
v *= np.minimum(1, np.arange(n) / 2000) * np.minimum(1, (n - np.arange(n)) / 6000); v = peak(v, -5.5); a = np.linspace(.35, -.60, n); i = int((MID - .50) * SR)
L[i:i + n, 0] += v * np.cos((a + 1) * np.pi / 4) * 1.414; L[i:i + n, 1] += v * np.sin((a + 1) * np.pi / 4) * 1.414
g = f(cut(tick, .455, .56, .001, .06), 700, 5200); g *= np.exp(-np.arange(len(g)) / SR / .022); put(peak(g, -25), HOME, -.55)
# a small room round all of it
n = int(.42 * SR); t = np.arange(n) / SR; out = L.copy()
for c in (0, 1):
    ir = f(rng.standard_normal(n) * np.exp(-t / .085) * np.minimum(1, t / .004), 220, 4800); ir /= np.sqrt((ir ** 2).sum()); k = N + n
    out[:, c] += .17 * np.fft.irfft(np.fft.rfft(L[:, c], k) * np.fft.rfft(ir, k), k)[:N]
out *= np.minimum(1, (N - np.arange(N)) / (.3 * SR))[:, None]
out = np.tanh(out * 1.15); out *= .74 / np.abs(out).max()
with wave.open(sys.argv[1], 'wb') as w_: w_.setnchannels(2); w_.setsampwidth(2); w_.setframerate(SR); w_.writeframes((out * 32767).astype('<i2').tobytes())
e = [20 * np.log10(np.sqrt((out[i:i + SR // 10] ** 2).mean()) + 1e-6) for i in range(0, N, SR // 10)]; print('every tenth of a second:', ' '.join(f'{v:.0f}' for v in e))
