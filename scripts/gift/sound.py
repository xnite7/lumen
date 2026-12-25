# The gift's sound: a real box, a lid, tissue paper and air (foley/), put where they happen in the film, and a light shake of
# sleigh bells as the bauble comes out. No chimes, no notes, no chords: Sultan didn't like the ones it had.      python sound.py OUT.wav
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
shake, lid, paper, whoosh, tick, thud, bells = map(load, ('shake', 'lid', 'paper', 'whoosh', 'tick', 'thud', 'bells'))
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
p = f(paper, 500, 9500); put(peak(cut(p, 1.44, 1.92, .010, .10), -11.5), POP + .035, -.22, .0007); put(peak(cut(p, .82, 1.46, .05, .22), -17), POP + .34, .20, .0006); put(peak(slower(np.pad(cut(p, 1.50, 1.90, .03, .20), 600), 1.25), -21), POP + .72, -.10, .0008)
# little sleigh bells, shaken once as it's pulled up and settling while it hangs there (a bit lower and duller than they were recorded)
b = slower(f(cut(bells, .0, 1.02, .004, .22), 1800, 11500), 1.24); u = np.arange(len(b)) / SR; b *= np.exp(-np.maximum(0, u - .16) / 1.05)
put(peak(b, -13.5), POP - .03, .06, .0005)
# the lid lands behind the box
put(peak(f(cut(thud, .0, .42, .001, .20), 60, 3600), -14), LANDS, .45)
# and it goes: air, across to the left, and one small touch of glass as it's hung up
w = f(whoosh, 120, 7000); w = cut(w, .28, 1.34, .30, .34); m = len(w); a = np.linspace(.30, -.55, m); w = peak(w, -13.5); i = int((FLY + .40 - .52) * SR)
L[i:i + m, 0] += (w * np.cos((a + 1) * np.pi / 4) * 1.414)[:N - i]; L[i:i + m, 1] += (w * np.sin((a + 1) * np.pi / 4) * 1.414)[:N - i]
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
